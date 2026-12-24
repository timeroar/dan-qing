use super::{Connection, Draft, Kind, Mode, Provider, loopback};
use crate::{
    image::{self, Picture, Stroke},
    tools::Tool,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{
    Client, Response, Url,
    multipart::{Form, Part},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};

pub struct Job {
    pub provider: Provider,
    pub draft: Draft,
    pub sources: Vec<PathBuf>,
    pub strokes: Vec<Stroke>,
}

// Separate the serialized parts from the transport, so all request paths can
// be inspected in tests without opening a connection.
struct Payload {
    endpoint: String,
    fields: Value,
    files: Vec<(&'static str, Vec<u8>)>,
}

impl Job {
    fn local_icon(&self) -> bool {
        self.provider.kind == Kind::OpenAI
            && self.draft.size == "512x512"
            && self.draft.tool != Some(Tool::Outpaint)
    }

    fn prepare(&mut self) -> Result<Payload> {
        self.provider.validate()?;
        let d = &self.draft;
        let grok = self.provider.kind == Kind::Grok;
        let editing = d.mode != Mode::TextToImage;
        ensure!(!d.prompt.trim().is_empty(), "请先输入提示词");
        ensure!((1..=4).contains(&d.count), "数量须为 1 至 4");
        ensure!(editing != self.sources.is_empty(), "请添加源图或参考图");
        ensure!(
            self.sources.len() <= if grok { 5 } else { 16 },
            "参考图过多，请减少输入图片"
        );
        ensure!(d.tool != Some(Tool::Collage), "拼图仅允许本地合成");
        if d.tool.is_some_and(Tool::brush) {
            ensure!(!self.strokes.is_empty(), "请先标记选区");
        }
        ensure!(
            !grok || self.strokes.is_empty(),
            "当前 Grok 接口不支持选区蒙版，请更换支持蒙版的供应商"
        );
        let action = if editing { "edits" } else { "generations" };
        let endpoint = format!("{}/images/{action}", self.provider.base_url);
        let mut fields = json!({"prompt":d.prompt.trim(),"model":self.provider.model,"n":d.count});
        let expanding = d.tool == Some(Tool::Outpaint);
        if !grok {
            if !expanding {
                let size = if self.local_icon() {
                    "1024x1024".to_owned()
                } else {
                    d.size_value()?
                };
                if d.size == "custom"
                    && self.provider.kind == Kind::OpenAI
                    && self.provider.model.starts_with("gpt-image-")
                {
                    let (w, h) = size.split_once('x').context("尺寸无效")?;
                    let (w, h) = (w.parse::<u32>()?, h.parse::<u32>()?);
                    ensure!(
                        w % 16 == 0
                            && h % 16 == 0
                            && w.max(h) <= 3840
                            && w.max(h) <= w.min(h) * 3
                            && (655_360..=8_294_400).contains(&(w * h)),
                        "尺寸超出当前模型范围，请用 16 的倍数，最长边 3840，比例不超过 3:1，总像素 655360 至 8294400"
                    );
                }
                fields["size"] = size.into();
            } else {
                fields["size"] = "auto".into();
            }
        }
        if d.tool == Some(Tool::Cutout)
            && self.provider.kind == Kind::OpenAI
            && self.provider.model.starts_with("gpt-image-")
        {
            fields["background"] = "transparent".into();
            fields["output_format"] = "png".into();
        }
        if self.provider.supports_quality()
            && d.quality != "auto"
            && (!grok || matches!(d.quality.as_str(), "low" | "medium"))
        {
            fields["quality"] = d.quality.clone().into();
        }
        if !grok && (!editing || self.provider.kind == Kind::OpenAI) && d.moderation != "auto" {
            fields["moderation"] = d.moderation.clone().into();
        }
        if grok {
            fields["response_format"] = "b64_json".into();
            let ratio = if expanding {
                let [a, b] = d.expansion.ratio;
                Some(format!("{a}:{b}"))
            } else {
                super::SIZES[1..4]
                    .iter()
                    .find(|(_, s)| *s == d.size)
                    .map(|(r, _)| r.to_string())
            };
            if let Some(ratio) = ratio {
                fields["aspect_ratio"] = ratio.into();
            }
        }
        let mut mask = None;
        let mut files = vec![];
        let mut inputs = vec![];
        let mut total = 0;
        let mut upload_size = 0;
        for (i, path) in self.sources.iter().enumerate() {
            let length = path.metadata().context("源文件不存在，请重新导入")?.len();
            ensure!(length <= image::MAX_BYTES as u64, "单张图片不能超过 40 MiB");
            let mut bytes = std::fs::read(path).context("源文件不存在，请重新导入")?;
            total += bytes.len();
            ensure!(total <= 80 * 1024 * 1024, "输入图片总大小超过 80 MiB");
            if i == 0 && expanding {
                let (padded, border) = d.expansion.prepare(&bytes)?;
                bytes = padded;
                if !grok {
                    mask = Some(border)
                }
            } else {
                // Decode before deriving mask dimensions, including orientation on JPEG inputs.
                let pixels = image::decode(&bytes)?;
                if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                    bytes = image::png(&pixels)?;
                }
                if i == 0 && !self.strokes.is_empty() {
                    mask = Some(image::paint_mask(
                        pixels.width(),
                        pixels.height(),
                        &self.strokes,
                    )?);
                }
            }
            upload_size += bytes.len();
            ensure!(
                upload_size <= 80 * 1024 * 1024,
                "转换后的图片总大小超过 80 MiB"
            );
            if grok {
                inputs.push(json!({"type":"image_url","url":format!("data:image/png;base64,{}",STANDARD.encode(bytes))}));
            } else {
                files.push((
                    if self.sources.len() == 1 {
                        "image"
                    } else {
                        "image[]"
                    },
                    bytes,
                ));
            }
        }
        if inputs.len() == 1 {
            fields["image"] = inputs.remove(0)
        } else if !inputs.is_empty() {
            fields["images"] = inputs.into()
        }
        if let Some(bytes) = mask {
            files.push(("mask", bytes))
        }
        Ok(Payload {
            endpoint,
            fields,
            files,
        })
    }
}

impl Payload {
    fn request(self, client: &Client, provider: &Provider) -> Result<reqwest::RequestBuilder> {
        let request = client.post(self.endpoint).bearer_auth(&provider.api_key);
        if self.files.is_empty() {
            return Ok(request.json(&self.fields));
        }
        let mut form = Form::new();
        for (name, value) in self.fields.as_object().context("参数无效")? {
            let text = value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string());
            form = form.text(name.clone(), text);
        }
        for (i, (name, bytes)) in self.files.into_iter().enumerate() {
            let part = Part::bytes(bytes)
                .file_name(format!("input-{i}.png"))
                .mime_str("image/png")?;
            form = form.part(name, part);
        }
        Ok(request.multipart(form))
    }
}

#[derive(Deserialize)]
struct Output {
    data: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    b64_json: Option<String>,
    url: Option<String>,
}

/// Marks a message that came from the provider's own error body. The marker is
/// invisible and is removed by the UI before display. It lets the UI tell a
/// provider message apart from unknown stored text, which stays hidden.
pub(crate) const PROVIDER_MARK: char = '\u{2063}';
/// Largest error body read from a failed response.
const ERROR_BODY_LIMIT: usize = 16 * 1024;
/// Longest provider message kept for display, in characters.
const PROVIDER_MESSAGE_CHARS: usize = 300;

/// Builds "HTTP <status> · <hint>", replacing the hint with the provider's own
/// message when the bounded error body contains a usable one.
async fn http_failure(response: &mut Response, hint: &str, secret: &str) -> String {
    let status = response.status().as_u16();
    match read_error_body(response)
        .await
        .and_then(|body| provider_message(&body, secret))
    {
        Some(message) => format!("HTTP {status} · {PROVIDER_MARK}{message}"),
        None => format!("HTTP {status} · {hint}"),
    }
}

async fn read_error_body(response: &mut Response) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    // Stop at the limit instead of failing, so a huge error page never loads fully.
    while bytes.len() < ERROR_BODY_LIMIT {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let take = chunk.len().min(ERROR_BODY_LIMIT - bytes.len());
                bytes.extend_from_slice(&chunk[..take]);
            }
            Ok(None) => break,
            Err(_) => return None,
        }
    }
    Some(bytes)
}

/// Extracts a user-facing message: JSON `error.message`, otherwise JSON
/// `message`, otherwise short plain text that is not HTML or JSON.
fn provider_message(body: &[u8], secret: &str) -> Option<String> {
    let text = String::from_utf8_lossy(body);
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return None;
    }
    let raw = if text.starts_with("{") || text.starts_with("[") {
        let value: Value = serde_json::from_str(text).ok()?;
        let error = value.get("error");
        let message = error
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .or_else(|| error.and_then(Value::as_str))
            .or_else(|| value.get("message").and_then(Value::as_str))?;
        message.to_owned()
    } else {
        let lower = text.get(..512).unwrap_or(text).to_ascii_lowercase();
        if text.starts_with('<')
            || lower.contains("<!doctype")
            || lower.contains("<html")
            || lower.contains("<body")
        {
            return None;
        }
        // Only short plain text; anything longer is not a readable message.
        if text.chars().count() > PROVIDER_MESSAGE_CHARS * 2 {
            return None;
        }
        text.to_owned()
    };
    let cleaned = clean_message(&raw);
    let redacted = redact_secrets(&cleaned, secret);
    let redacted = redacted.trim();
    if redacted.is_empty() {
        return None;
    }
    let mut chars = redacted.chars();
    let mut out: String = chars.by_ref().take(PROVIDER_MESSAGE_CHARS).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    Some(out)
}

/// Keeps one readable paragraph: control characters and the marker become
/// spaces, runs of whitespace collapse.
fn clean_message(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || c == PROVIDER_MARK || c == '\u{200b}' {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn redact_secrets(text: &str, secret: &str) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            // Authorization values: "Bearer xxx", "Basic xxx".
            r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{4,}",
            // Prefixed API keys such as sk-..., sk-proj-..., xai-...
            r"\b(sk|xai|rk|pk|ghp|gho|ghu|ghs|github_pat|glpat|AIza)[-_][A-Za-z0-9_-]{6,}",
            // key=value / "key": "value" credentials.
            r"(?i)\b(api[_-]?key|apikey|access[_-]?token|refresh[_-]?token|token|secret|password|passwd|authorization|x-api-key|x-goog-api-key)[\x22\x27]?\s*[:=]\s*[\x22\x27]?\S{4,}",
            // JSON web tokens.
            r"\beyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}(\.[A-Za-z0-9_-]*)?",
        ]
        .iter()
        .map(|p| Regex::new(p).expect("redaction pattern"))
        .collect()
    });
    let mut out = text.to_owned();
    let secret = secret.trim();
    if secret.len() >= 4 {
        out = out.replace(secret, "***");
    }
    for pattern in PATTERNS.iter() {
        out = pattern
            .replace_all(&out, |caps: &regex::Captures| {
                // Keep the credential label so the message stays readable.
                match caps.get(1) {
                    Some(label)
                        if !matches!(
                            label.as_str(),
                            "sk" | "xai"
                                | "rk"
                                | "pk"
                                | "ghp"
                                | "gho"
                                | "ghu"
                                | "ghs"
                                | "github_pat"
                                | "glpat"
                                | "AIza"
                        ) =>
                    {
                        let whole = caps.get(0).unwrap();
                        let sep = whole.as_str()[label.end() - whole.start()..]
                            .chars()
                            .find(|c| matches!(c, ':' | '='))
                            .map(|c| format!("{c} "))
                            .unwrap_or_else(|| " ".into());
                        format!("{}{sep}***", label.as_str())
                    }
                    _ => "***".into(),
                }
            })
            .into_owned();
    }
    out
}

async fn read_limited(response: Response, limit: usize) -> Result<Vec<u8>> {
    read_limited_with_secret(response, limit, "").await
}

async fn read_limited_with_secret(
    mut response: Response,
    limit: usize,
    secret: &str,
) -> Result<Vec<u8>> {
    let status = response.status();
    if !status.is_success() {
        let hint = match status.as_u16() {
            401 | 403 => "请检查密钥和模型权限",
            404 => "请检查 Base URL 和模型",
            429 => "供应商限流或余额不足",
            400 | 422 => "请检查尺寸、输入图片、模型与可选参数",
            300..=399 => "请使用直达地址，不支持跳转",
            _ => "请检查供应商状态",
        };
        bail!("{}", http_failure(&mut response, hint, secret).await);
    }
    ensure!(
        response.content_length().is_none_or(|n| n <= limit as u64),
        "供应商返回的内容过大"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        if e.is_timeout() {
            anyhow::anyhow!("响应读取超时")
        } else {
            anyhow::anyhow!("响应读取中断")
        }
    })? {
        ensure!(bytes.len() + chunk.len() <= limit, "供应商返回的内容过大");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn public_address(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v) => {
            let [a, b, ..] = v.octets();
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_documentation()
                && a > 0
                && a < 224
                && !(a == 100 && (64..128).contains(&b))
                && !(a == 198 && (18..=19).contains(&b))
        }
        IpAddr::V6(v) => v.to_ipv4_mapped().map_or_else(
            || v.segments()[0] & 0xe000 == 0x2000 && v.segments()[..2] != [0x2001, 0xdb8],
            |ip| public_address(ip.into()),
        ),
    }
}

async fn download_client(url: &Url, local: bool, timeout: Duration) -> Result<Client> {
    let host = url
        .host_str()
        .context("图片地址无效")?
        .trim_matches(['[', ']']);
    let mut builder = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout);
    if !(local && loopback(url)) {
        ensure!(!loopback(url), "禁止下载本地网络资源");
        let port = url.port_or_known_default().context("图片端口无效")?;
        // Pin validated DNS results to this one download to prevent a second lookup.
        let ips = tokio::time::timeout(
            timeout.min(Duration::from_secs(15)),
            tokio::net::lookup_host((host, port)),
        )
        .await
        .map_err(|_| anyhow::anyhow!("图片地址解析超时"))?
        .map_err(|_| anyhow::anyhow!("图片地址解析失败"))?
        .collect::<Vec<_>>();
        ensure!(
            !ips.is_empty() && ips.iter().all(|a| public_address(a.ip())),
            "禁止下载本地网络资源"
        );
        builder = builder.resolve_to_addrs(host, &ips);
    }
    builder.build().context("无法初始化图片下载")
}

async fn picture(item: Item, local: bool, icon: bool, timeout: Duration) -> Result<Picture> {
    let bytes = if let Some(encoded) = item.b64_json.filter(|s| !s.is_empty()) {
        let data = encoded
            .split_once(";base64,")
            .map_or(encoded.as_str(), |(_, s)| s);
        ensure!(
            data.len() <= image::MAX_BYTES.div_ceil(3) * 4,
            "返回图片过大"
        );
        STANDARD
            .decode(data)
            .map_err(|_| anyhow::anyhow!("无法解析图片编码"))?
    } else if let Some(location) = item.url {
        let url = Url::parse(&location).map_err(|_| anyhow::anyhow!("图片地址无效"))?;
        ensure!(
            url.has_host()
                && url.fragment().is_none()
                && url.username().is_empty()
                && url.password().is_none()
                && (url.scheme() == "https" || (local && loopback(&url) && url.scheme() == "http")),
            "请使用安全的返回图片地址"
        );
        // Signed result links are fetched independently, without authorization.
        let response = download_client(&url, local, timeout)
            .await?
            .get(url)
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("下载图片失败"))?;
        read_limited(response, image::MAX_BYTES).await?
    } else {
        bail!("结果缺少 b64_json 或 url")
    };
    tokio::task::spawn_blocking(move || {
        if icon {
            Picture::icon(&bytes)
        } else {
            Picture::parse(&bytes)
        }
    })
    .await
    .context("图片处理已中断")?
}

fn parse_output(body: &[u8]) -> Result<Output> {
    let output: Output = serde_json::from_slice(body)
        .map_err(|_| anyhow::anyhow!("供应商未返回标准的 data 列表"))?;
    ensure!(!output.data.is_empty(), "供应商未返回图片");
    Ok(output)
}

fn provider_client(local: bool, timeout: Duration) -> Result<Client> {
    let mut builder = Client::builder();
    if local {
        builder = builder.no_proxy();
    }
    builder
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| anyhow::anyhow!("无法初始化网络"))
}

#[derive(Deserialize)]
struct ModelList {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ModelEntry {
    Name(String),
    Object { id: String },
}

fn looks_like_image_model(name: &str) -> bool {
    // "image" also matches Imagen and Hunyuan-Image.
    const HINTS: &[&str] = &[
        "image",
        "dall-e",
        "flux",
        "stable-diffusion",
        "sdxl",
        "seedream",
        "kolors",
        "ideogram",
        "recraft",
        "cogview",
        "wanx",
    ];
    let lower = name.to_ascii_lowercase();
    HINTS.iter().any(|hint| lower.contains(hint))
}

impl Connection {
    pub async fn fetch_models(self) -> Result<Vec<String>> {
        let local =
            loopback(&Url::parse(&self.base_url).map_err(|_| anyhow::anyhow!("服务地址无效"))?);
        let response = provider_client(local, Duration::from_secs(20))?
            .get(format!("{}/models", self.base_url))
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    anyhow::anyhow!("获取模型列表超时")
                } else {
                    anyhow::anyhow!("连接失败，请检查网络和供应商设置")
                }
            })?;
        let status = response.status().as_u16();
        let hint = match status {
            401 | 403 => Some("密钥无效或没有获取模型列表的权限"),
            400 | 404 | 405 | 422 => Some("该地址不支持 /models，请检查 Base URL 或手动添加模型"),
            _ => None,
        };
        if let Some(hint) = hint {
            let mut response = response;
            bail!("{}", http_failure(&mut response, hint, &self.api_key).await);
        }
        let body = read_limited_with_secret(response, 2 * 1024 * 1024, &self.api_key).await?;
        let list: ModelList =
            serde_json::from_slice(&body).map_err(|_| anyhow::anyhow!("模型列表返回格式不正确"))?;
        let names = super::model_names(list.data.iter().map(|item| match item {
            ModelEntry::Name(id) | ModelEntry::Object { id } => id.as_str(),
        }));
        let (mut images, others): (Vec<_>, Vec<_>) = names
            .into_iter()
            .partition(|name| looks_like_image_model(name));
        images.extend(others);
        Ok(images)
    }
}

pub async fn generate(job: Job) -> Result<Vec<Picture>> {
    generate_with_limits(job, Duration::from_secs(300), 160 * 1024 * 1024).await
}
async fn generate_with_limits(
    mut job: Job,
    timeout: Duration,
    max_body: usize,
) -> Result<Vec<Picture>> {
    // Keep the network workers responsive to cancellation during CPU-heavy PNG encoding.
    let (job, payload) = tokio::task::spawn_blocking(move || {
        let payload = job.prepare()?;
        Ok::<_, anyhow::Error>((job, payload))
    })
    .await
    .context("请求准备中断")??;
    let local = loopback(&Url::parse(&payload.endpoint)?);
    let client = provider_client(local, timeout)?;
    let request = payload.request(&client, &job.provider)?;
    let response = request.send().await.map_err(|e| {
        if e.is_timeout() {
            anyhow::anyhow!("生成超时")
        } else {
            anyhow::anyhow!("连接失败，请检查网络和供应商设置")
        }
    })?;
    let body = read_limited_with_secret(response, max_body, &job.provider.api_key).await?;
    let output = tokio::task::spawn_blocking(move || parse_output(&body))
        .await
        .context("响应处理中断")??;
    let mut results = Vec::new();
    for item in output.data.into_iter().take(job.draft.count as usize) {
        results.push(picture(item, local, job.local_icon(), timeout).await?);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Selection;
    fn job(kind: Kind) -> Job {
        let mut provider = kind.preset();
        provider.api_key = "placeholder".into();
        Job {
            provider,
            draft: Draft {
                prompt: "山谷".into(),
                count: 2,
                size: "1536x1024".into(),
                quality: "medium".into(),
                moderation: "low".into(),
                ..Draft::default()
            },
            sources: vec![],
            strokes: vec![],
        }
    }
    #[test]
    fn text_request_is_json_and_uses_bearer() {
        let mut j = job(Kind::OpenAI);
        let p = j.prepare().unwrap();
        assert!(p.endpoint.ends_with("/v1/images/generations"));
        assert_eq!(
            p.fields,
            json!({"model":j.provider.model,"prompt":"山谷","n":2,"size":"1536x1024","quality":"medium","moderation":"low"})
        );
        let req = p
            .request(&Client::new(), &j.provider)
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(req.method(), "POST");
        assert!(
            req.headers()["authorization"]
                .as_bytes()
                .starts_with(b"Bearer ")
        );
        assert!(req.headers()["authorization"].is_sensitive());
    }
    #[test]
    fn edits_use_png_and_optional_mask() {
        let mut j = job(Kind::OpenAI);
        j.draft.mode = Mode::ImageEdit;
        assert!(j.prepare().is_err());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photo.png");
        ::image::RgbaImage::new(16, 16).save(&path).unwrap();
        j.sources.push(path.clone());
        let mut selection = Selection::default();
        selection.begin([2., 2.], 1.);
        j.strokes = selection.strokes;
        let p = j.prepare().unwrap();
        assert!(p.endpoint.ends_with("/v1/images/edits"));
        assert_eq!(p.files[0].0, "image");
        assert_eq!(p.files[1].0, "mask");
        assert_eq!(p.fields["moderation"], "low");
        let req = p
            .request(&Client::new(), &j.provider)
            .unwrap()
            .build()
            .unwrap();
        assert!(
            req.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with("multipart/form-data; boundary=")
        );
        j.sources.push(path);
        j.strokes.clear();
        assert!(j.prepare().unwrap().files.iter().all(|f| f.0 == "image[]"));
    }
    #[test]
    fn grok_uses_inline_json_for_images() {
        let mut j = job(Kind::Grok);
        j.draft.mode = Mode::ImageToImage;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photo.png");
        ::image::RgbaImage::new(8, 8).save(&path).unwrap();
        j.sources.push(path.clone());
        let p = j.prepare().unwrap();
        assert!(p.files.is_empty());
        assert!(
            p.fields["image"]["url"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert_eq!(p.fields["aspect_ratio"], "3:2");
        assert!(p.fields.get("size").is_none());
        j.sources.push(path);
        assert_eq!(
            j.prepare().unwrap().fields["images"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn parses_base64_and_rejects_untrusted_results_without_fetching() {
        let encoded = STANDARD.encode(include_bytes!("../../assets/style3.png"));
        let body = json!({"data":[{"b64_json":format!("data:image/png;base64,{encoded}")},{"url":"file:///not-an-image"},{"url":"http://example.org/image"}]});
        let output = parse_output(&serde_json::to_vec(&body).unwrap()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut items = output.data.into_iter();
        let run = |item| runtime.block_on(picture(item, false, false, Duration::from_secs(1)));
        let image = run(items.next().unwrap()).unwrap();
        assert_eq!((image.width, image.height), (90, 90));
        for item in items {
            assert!(run(item).is_err());
        }
        for malformed in [
            r#"{"error":{"message":"internal"}}"#,
            r#"{"data":[]}"#,
            "not JSON",
        ] {
            assert!(parse_output(malformed.as_bytes()).is_err());
        }
    }

    #[test]
    fn supported_size_is_requested_for_icons_and_custom_values_checked() {
        let mut j = job(Kind::OpenAI);
        j.draft.size = "512x512".into();
        assert!(j.local_icon());
        assert_eq!(j.prepare().unwrap().fields["size"], "1024x1024");
        j.draft.size = "custom".into();
        j.draft.custom = "111x900".into();
        assert!(j.prepare().is_err());
        j.draft.custom = "1600x1024".into();
        assert_eq!(j.prepare().unwrap().fields["size"], "1600x1024");
        assert!(!j.local_icon());
    }

    #[test]
    fn collage_is_blocked_even_with_two_valid_inputs() {
        let dir = tempfile::tempdir().unwrap();
        let mut j = job(Kind::OpenAI);
        j.draft.mode = Mode::ImageToImage;
        j.draft.tool = Some(Tool::Collage);
        for i in 0..2 {
            let path = dir.path().join(format!("{i}.png"));
            ::image::RgbaImage::new(20, 16).save(&path).unwrap();
            j.sources.push(path);
        }
        assert!(j.prepare().err().unwrap().to_string().contains("本地合成"));
    }

    #[test]
    fn fully_erased_selection_never_turns_into_a_whole_image_edit() {
        let mut j = job(Kind::OpenAI);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.png");
        ::image::RgbaImage::new(20, 10).save(&path).unwrap();
        j.sources.push(path);
        j.draft.mode = Mode::ImageEdit;
        j.draft.tool = Some(Tool::Watermark);
        assert!(j.prepare().is_err());
        let mut sel = Selection::default();
        sel.begin([9., 4.], 3.);
        sel.erase([9., 4.], 3.);
        j.strokes = sel.strokes;
        assert!(j.prepare().err().unwrap().to_string().contains("选区为空"));
    }

    #[test]
    fn all_expansion_payloads_pair_identically_sized_source_and_mask() {
        let mut j = job(Kind::OpenAI);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.png");
        ::image::RgbaImage::from_pixel(80, 48, ::image::Rgba([255; 4]))
            .save(&path)
            .unwrap();
        j.sources.push(path);
        j.draft.mode = Mode::ImageEdit;
        j.draft.tool = Some(Tool::Outpaint);
        for ratio in image::RATIOS {
            j.draft.expansion.ratio = ratio;
            let payload = j.prepare().unwrap();
            assert_eq!(payload.files[1].0, "mask");
            let source = image::decode(&payload.files[0].1).unwrap();
            let mask = image::decode(&payload.files[1].1).unwrap();
            assert_eq!(source.dimensions(), mask.dimensions());
            assert!(mask.pixels().any(|p| p[3] == 0));
            assert_eq!(mask.pixels().filter(|p| p[3] == 255).count(), 80 * 48);
            assert!(
                source
                    .pixels()
                    .zip(mask.pixels())
                    .all(|(a, b)| a[3] == b[3])
            );
        }
    }

    #[test]
    fn bad_inputs_stop_before_sending() {
        let mut j = job(Kind::Grok);
        j.draft.mode = Mode::ImageToImage;
        j.draft.tool = Some(Tool::Collage);
        j.sources.push(PathBuf::new());
        assert!(j.prepare().err().unwrap().to_string().contains("本地合成"));
        j.sources.resize(6, PathBuf::new());
        assert!(
            j.prepare()
                .err()
                .unwrap()
                .to_string()
                .contains("参考图过多")
        );
        j.draft.prompt.clear();
        assert!(j.prepare().err().unwrap().to_string().contains("提示词"));
    }

    fn failed_response(status: u16, body: impl Into<Vec<u8>>) -> String {
        failed_response_with_key(status, body, "")
    }
    fn failed_response_with_key(status: u16, body: impl Into<Vec<u8>>, key: &str) -> String {
        let response = reqwest::Response::from(
            http::Response::builder()
                .status(status)
                .body(body.into())
                .unwrap(),
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime
            .block_on(read_limited_with_secret(response, 1024, key))
            .unwrap_err()
            .to_string()
    }
    const POLICY: &str =
        "非常抱歉，该提示可能违反了我们的内容政策。如果你认为此判断有误，请重试或修改提示词。";
    const GENERIC_400: &str = "HTTP 400 · 请检查尺寸、输入图片、模型与可选参数";

    #[test]
    fn failed_response_shows_provider_error_message() {
        let body =
            serde_json::json!({"error": {"message": POLICY, "type": "invalid_request_error"}})
                .to_string();
        let err = failed_response(400, body);
        assert_eq!(
            err,
            format!("HTTP 400 · {}{POLICY}", crate::provider::PROVIDER_MARK)
        );
        let ui = crate::i18n::Language::Zh.text();
        assert_eq!(
            format!("失败 · {}", ui.message(&err)),
            format!("失败 · HTTP 400 · {POLICY}")
        );
        // A top-level "message" is used when there is no error.message.
        let err = failed_response(400, r#"{"message":"model not found"}"#);
        assert!(err.ends_with("model not found"), "{err}");
        // Short plain text that is not HTML is shown too.
        let err = failed_response(400, "remote text");
        assert!(err.ends_with("remote text"), "{err}");
    }

    #[test]
    fn missing_or_unusable_error_body_keeps_generic_hint() {
        for body in [
            "",
            "   \n ",
            "<html><body>502 Bad Gateway</body></html>",
            r#"{"error":{"code":"bad"}}"#,
            r#"{"error":{"message":""}}"#,
            r#"{"error": truncated"#,
        ] {
            assert_eq!(failed_response(400, body), GENERIC_400, "{body:?}");
        }
        let long = "x".repeat(2000);
        assert_eq!(failed_response(400, long), GENERIC_400);
        assert_eq!(failed_response(429, ""), "HTTP 429 · 供应商限流或余额不足");
    }

    #[test]
    fn error_body_read_is_bounded() {
        // A message beyond the read limit is not loaded, so the generic hint stays.
        let body = format!("{{\"message\":\"{}\"}}", "a".repeat(64 * 1024));
        assert_eq!(failed_response(400, body), GENERIC_400);
        // A long but bounded message is shortened for display.
        let body = serde_json::json!({"error": {"message": "很长".repeat(200)}}).to_string();
        let err = failed_response(400, body);
        assert!(err.ends_with('…'));
        assert!(err.chars().count() < 330);
    }

    #[test]
    fn secrets_in_provider_message_are_redacted() {
        let key = "custom-key-value-123";
        let body = serde_json::json!({"error": {"message": format!(
            "bad key {key}; Authorization: Bearer abcdef123456; sk-proj-ABCDEF123456; api_key=zzzz9999; plain sk-TESTKEY0987"
        )}})
        .to_string();
        let err = failed_response_with_key(401, body, key);
        for leaked in [
            key,
            "abcdef123456",
            "ABCDEF123456",
            "zzzz9999",
            "TESTKEY0987",
        ] {
            assert!(!err.contains(leaked), "{err}");
        }
        assert!(err.contains("***"), "{err}");
        assert!(err.starts_with("HTTP 401 · "), "{err}");
        let shown = crate::i18n::Language::Zh.text().message(&err);
        assert!(!shown.contains(key) && !shown.contains("abcdef123456"));
    }
}

#[cfg(test)]
mod transport;
