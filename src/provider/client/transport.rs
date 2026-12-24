// Real sockets, local fixture responses only. Never retain request header values.
use super::*;
use crate::provider::Providers;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
};

fn receive(server: &TcpListener) -> (TcpStream, bool) {
    receive_checked(server, |_, _| {})
}

fn receive_checked(server: &TcpListener, check: impl FnOnce(&str, &[u8])) -> (TcpStream, bool) {
    server.set_nonblocking(true).unwrap();
    let start = std::time::Instant::now();
    let (mut stream, _) = loop {
        match server.accept() {
            Ok(pair) => break pair,
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    && start.elapsed() < Duration::from_secs(4) =>
            {
                thread::sleep(Duration::from_millis(2))
            }
            Err(_) => panic!("mock HTTP request missing"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut raw = Vec::new();
    let mut buf = [0; 2048];
    loop {
        let n = stream.read(&mut buf).unwrap();
        assert_ne!(n, 0);
        raw.extend_from_slice(&buf[..n]);
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
            let len = head
                .lines()
                .find_map(|s| s.strip_prefix("content-length: "))
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            if raw.len() >= i + 4 + len {
                check(
                    &String::from_utf8_lossy(&raw[..i]),
                    &raw[i + 4..i + 4 + len],
                );
                return (stream, head.contains("\r\nauthorization:"));
            }
        }
    }
}

fn models(status: u16, body: impl Into<Vec<u8>>) -> Result<Vec<String>> {
    let body = body.into();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1/", server.local_addr().unwrap());
    let mut provider = Kind::OpenAI.preset();
    provider.base_url = base.clone();
    provider.api_key = "placeholder".into();
    let mut providers = Providers::default();
    providers.save(provider.clone(), true).unwrap();
    let connection = providers.connection(provider.id, &base, "")?;
    let worker = thread::spawn(move || {
        let (stream, _) = receive_checked(&server, |head, _| {
            assert!(head.starts_with("GET /v1/models HTTP/1.1\r\n"));
            assert!(
                head.lines()
                    .any(|line| line.split_once(": ").is_some_and(|(k, v)| {
                        k.eq_ignore_ascii_case("authorization") && v == "Bearer placeholder"
                    }))
            );
        });
        respond(stream, status, &body);
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let result = runtime.block_on(connection.fetch_models());
    worker.join().unwrap();
    result
}

#[test]
fn no_model_request_for_missing_key_or_changed_address() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let mut providers = Providers::default();
    let mut provider = Kind::Grok.preset();
    provider.base_url = format!("{base}/another");
    let id = provider.id;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let fetch = |saved: &Providers| {
        runtime.block_on(async { saved.connection(id, &base, "  ")?.fetch_models().await })
    };
    assert!(
        fetch(&providers)
            .unwrap_err()
            .to_string()
            .contains("请先填写 API Key")
    );
    provider.api_key = "placeholder".into();
    providers.save(provider, true).unwrap();
    assert!(
        fetch(&providers)
            .unwrap_err()
            .to_string()
            .contains("重新输入")
    );
    assert_eq!(
        server.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn model_discovery_limits_response_size() {
    let error = models(200, vec![b' '; 2 * 1024 * 1024 + 1]).unwrap_err();
    assert!(error.to_string().contains("过大"));
}

#[test]
fn model_discovery_reports_only_safe_status_and_format_errors() {
    for (status, hint) in [
        (401, "密钥"),
        (403, "权限"),
        (404, "/models"),
        (307, "跳转"),
        (500, "500"),
        (200, "格式"),
    ] {
        let error = models(
            status,
            r#"{"error":"sensitive response: Bearer placeholder"}"#,
        )
        .unwrap_err();
        let message = format!("{error:#}");
        // The provider's own message is shown, with credentials redacted.
        if status == 200 {
            assert!(message.contains(hint));
            assert!(!message.contains("sensitive"));
        } else {
            assert!(message.contains("sensitive response"), "{message}");
            assert!(message.contains("Bearer ***"), "{message}");
        }
        assert!(!message.contains("placeholder"));
    }
    for body in [
        "not json",
        r#"{"data":[{"name":"placeholder"}]}"#,
        r#"{"data":{}}"#,
    ] {
        let message = models(200, body).unwrap_err().to_string();
        assert!(message.contains("格式") && !message.contains(body));
    }
}

#[test]
fn model_discovery_preserves_both_groups_and_accepts_strings() {
    let names = models(
        200,
        r#"{"data":[
        "text-A", "FLUX.1", "text-B", "gpt-IMAGE-1", "dall-E-3", "Imagen",
        " stable-diffusion ", "SDXL", "seedream", "KOLORS", "ideogram",
        "recraft", "CogView", "hunyuan-image", "WanX", "text-A", " ", "other"
    ]}"#,
    )
    .unwrap();
    assert_eq!(
        names,
        [
            "FLUX.1",
            "gpt-IMAGE-1",
            "dall-E-3",
            "Imagen",
            "stable-diffusion",
            "SDXL",
            "seedream",
            "KOLORS",
            "ideogram",
            "recraft",
            "CogView",
            "hunyuan-image",
            "WanX",
            "text-A",
            "text-B",
            "other"
        ]
    );
}

#[test]
fn fetch_models_uses_normalized_get_and_bearer() {
    let names = models(200, r#"{"data":[{"id":"first"},{"id":"second"}]}"#).unwrap();
    assert_eq!(names, ["first", "second"]);
}

fn respond(mut stream: TcpStream, status: u16, body: &[u8]) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status} mock\r\nContent-Length: {}\r\nLocation: /redirect\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(body);
}

fn run(
    timeout_ms: u64,
    limit: usize,
    serve: impl FnOnce(TcpListener, String) + Send + 'static,
) -> Result<Vec<Picture>> {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let mut provider = Kind::OpenAI.preset();
    provider.base_url = base.clone();
    provider.api_key = "fixture-placeholder".into();
    let job = Job {
        provider,
        draft: Draft {
            prompt: "demo".into(),
            count: 1,
            ..Default::default()
        },
        sources: vec![],
        strokes: vec![],
    };
    let worker = thread::spawn(move || serve(server, base));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let result = runtime.block_on(generate_with_limits(
        job,
        Duration::from_millis(timeout_ms),
        limit,
    ));
    worker.join().unwrap();
    if let Err(e) = &result {
        let s = format!("{e:#}").to_lowercase();
        assert!(
            !s.contains("fixture-placeholder")
                && !s.contains("authorization")
                && !s.contains("bearer")
        );
    }
    result
}

fn once(status: u16, body: impl Into<Vec<u8>>) -> Result<Vec<Picture>> {
    let raw = body.into();
    run(2500, 1024 * 1024, move |server, _| {
        let (s, auth) = receive(&server);
        assert!(auth);
        respond(s, status, &raw);
    })
}
fn error(r: Result<Vec<Picture>>) -> String {
    r.err().expect("expected a rejected response").to_string()
}

#[test]
fn switching_providers_routes_the_next_chat_job_to_the_selected_model() -> Result<()> {
    use crate::storage::{Store, Workspace};

    let root = tempfile::tempdir()?;
    let store = Store::at(root.path().join("data"), root.path().join("config"));
    let server = TcpListener::bind("127.0.0.1:0")?;
    let mut providers = Providers::default();
    for name in ["first", "second"] {
        let mut p = Kind::Compatible.preset();
        p.name = name.into();
        p.base_url = format!("http://{}/{name}", server.local_addr()?);
        p.api_key = "placeholder".into();
        p.add_model("shared");
        if name == "second" {
            p.add_model("detail");
        }
        providers.save(p, false)?;
    }
    assert_eq!(providers.active().unwrap().models, ["shared"]);
    let first = providers.items[0].id;
    let second = providers.items[1].id;
    let mut work = Workspace::default();
    work.current_mut().draft.prompt = "lake".into();
    store.switch_model(&mut providers, second, "detail")?;
    let job = store.prepare_job(&work, &providers, None)?;
    assert_eq!(job.provider.id, second);
    assert_eq!(job.provider.model, "detail");

    // Selecting the first provider's already-current model must still switch providers.
    // The job that was prepared above must keep its own destination and model.
    store.switch_model(&mut providers, first, "shared")?;
    assert_eq!(providers.active().unwrap().id, first);
    let next = store.prepare_job(&work, &store.providers()?, None)?;
    assert_eq!(next.provider.id, first);
    assert_eq!(next.provider.model, "shared");
    let worker = thread::spawn(move || {
        let (stream, _) = receive_checked(&server, |head, body| {
            assert!(head.starts_with("POST /second/v1/images/generations "));
            let fields: Value = serde_json::from_slice(body).unwrap();
            assert_eq!(fields["model"], "detail");
        });
        let body = json!({"data":[{"b64_json":STANDARD.encode(include_bytes!("../../../assets/style1.png"))}]});
        respond(stream, 200, body.to_string().as_bytes());
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(generate(job));
    worker.join().unwrap();
    assert_eq!(result?.len(), 1);
    Ok(())
}

#[test]
fn generation_sends_only_the_selected_model() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut provider = Kind::OpenAI.preset();
    provider.api_key = "placeholder".into();
    provider.base_url = format!("http://{}", server.local_addr().unwrap());
    provider.add_model("second-image");
    provider.select_model("second-image").unwrap();
    let worker = thread::spawn(move || {
        let (stream, _) = receive_checked(&server, |head, body| {
            assert!(head.starts_with("POST /v1/images/generations "));
            let fields: Value = serde_json::from_slice(body).unwrap();
            assert_eq!(fields["model"], "second-image");
            assert!(fields.get("models").is_none());
        });
        let body = json!({"data":[{"b64_json":STANDARD.encode(include_bytes!("../../../assets/style1.png"))}]});
        respond(stream, 200, body.to_string().as_bytes());
    });
    let job = Job {
        provider,
        draft: Draft {
            prompt: "demo".into(),
            count: 1,
            ..Default::default()
        },
        sources: vec![],
        strokes: vec![],
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let result = runtime.block_on(generate(job));
    worker.join().unwrap();
    assert_eq!(result.unwrap().len(), 1);
}

#[test]
fn base64_round_trip() {
    let body = json!({"data":[{"b64_json":STANDARD.encode(include_bytes!("../../../assets/style1.png"))}]});
    assert_eq!(once(200, body.to_string()).unwrap()[0].width, 90);
}
fn download(code: u16) -> Result<Vec<Picture>> {
    run(2500, 1024 * 1024, move |server, base| {
        let (s, auth) = receive(&server);
        assert!(auth);
        let body =
            json!({"data":[{"url":format!("{base}/image.png?signature=fixture-placeholder")}]});
        respond(s, 200, body.to_string().as_bytes());
        let (s, auth) = receive(&server);
        assert!(!auth, "image download must never forward credentials");
        respond(s, code, include_bytes!("../../../assets/style2.png"));
    })
}
#[test]
fn url_download_is_independent() {
    assert_eq!(download(200).unwrap()[0].height, 84);
}
#[test]
fn url_errors_redact_signed_query() {
    assert!(error(download(403)).contains("403"));
}
#[test]
fn image_redirect_blocked() {
    assert!(error(download(302)).contains("跳转"));
}
#[test]
fn post_redirect_blocked() {
    assert!(error(once(307, "")).contains("跳转"));
}
#[test]
fn http_failures_discard_echoed_headers() {
    for code in [401, 403, 429, 500, 502, 503] {
        let msg = error(once(
            code,
            "<html>Authorization: Bearer fixture-placeholder</html>",
        ));
        assert!(msg.contains(&code.to_string()));
    }
}
#[test]
fn html_with_success_status_is_not_json() {
    assert!(error(once(200, "<html>fixture-placeholder</html>")).contains("data"));
}
#[test]
fn invalid_base64_is_rejected() {
    assert!(error(once(200, r#"{"data":[{"b64_json":"!!"}]}"#)).contains("编码"));
}
#[test]
fn invalid_image_data_is_rejected() {
    assert!(once(200, r#"{"data":[{"b64_json":"YmFk"}]}"#).is_err());
}
#[test]
fn local_network_and_credentials_blocked() {
    for url in [
        "https://10.0.0.2/p",
        "https://[::ffff:127.0.0.1]/",
        "https://user@localhost/a",
        "file:///a",
        "http://example.org/a",
    ] {
        assert!(once(200, json!({"data":[{"url":url}]}).to_string()).is_err());
    }
}
#[test]
fn declared_length_is_checked_before_buffering() {
    let result = run(2000, 255, |server, _| {
        let (mut s, _) = receive(&server);
        write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 900000000\r\n\r\n").unwrap();
    });
    assert!(error(result).contains("过大"));
}
#[test]
fn streaming_limit_does_not_trust_missing_length() {
    let result = run(2000, 7, |server, _| {
        let (mut s, _) = receive(&server);
        write!(s,"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n1234\r\n4\r\n5678\r\n0\r\n\r\n").unwrap();
    });
    assert!(error(result).contains("过大"));
}
#[test]
fn timeout_is_clear() {
    let result = run(120, 1024, |server, _| {
        let (_s, _) = receive(&server);
        thread::sleep(Duration::from_millis(220));
    });
    assert!(error(result).contains("超时"));
}

#[test]
fn model_discovery_shows_provider_message_or_keeps_hint() {
    let body = r#"{"error":{"message":"该分组没有可用渠道"}}"#;
    let message = models(404, body).unwrap_err().to_string();
    assert_eq!(
        crate::i18n::Language::Zh.text().message(&message),
        "HTTP 404 · 该分组没有可用渠道"
    );
    let message = models(404, "").unwrap_err().to_string();
    assert_eq!(
        message,
        "HTTP 404 · 该地址不支持 /models，请检查 Base URL 或手动添加模型"
    );
}
