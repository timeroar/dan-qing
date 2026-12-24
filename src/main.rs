#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod ui;
use gpui_kit::*;
use shadewisp::{image, protocol, provider, storage, tools};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

fn main() -> ExitCode {
    diagnostics::init();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            diagnostics::report("启动失败", &e);
            ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    let store =
        storage::Store::local().inspect_err(|e| diagnostics::report("无法定位本机数据目录", e))?;
    protocol::ensure_user_protocol_handler();

    let startup_url = protocol::url_from_args(std::env::args());
    let primary = protocol::claim_primary(store.config_dir(), startup_url.as_deref())?;
    if primary.is_none() {
        // Another live instance holds the lock. When we had a protocol URL it was
        // forwarded as a pending file; exit so we do not open a second writer.
        if startup_url.is_some() {
            return Ok(());
        }
        // No URL: keep historical behaviour and allow a secondary window, but it
        // will not poll pending protocol URLs.
    }
    // Keep the lock alive for the process lifetime when we are primary.
    let _instance_lock = primary;

    let inbound_urls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    if let Some(url) = startup_url {
        inbound_urls.lock().expect("url queue").push(url);
    }
    if let Some(url) = protocol::take_pending_url(store.config_dir()) {
        inbound_urls.lock().expect("url queue").push(url);
    }

    let language = store.language();
    #[cfg(target_os = "linux")]
    let icon = ::image::load_from_memory(include_bytes!("../assets/logo/danqing-final-128.png"))?
        .into_rgba8();
    let work = store
        .load()
        .inspect_err(|e| diagnostics::report("工作区载入失败，请检查数据目录权限", e))?;
    let providers = store
        .providers()
        .inspect_err(|e| diagnostics::report("供应商配置载入失败，请检查配置目录权限", e))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let failed = std::rc::Rc::new(std::cell::Cell::new(false));
    let open_failed = failed.clone();
    let urls_for_open = inbound_urls.clone();
    let config_dir = store.config_dir().to_path_buf();
    let app = gpui_kit::application().with_assets(gpui_kit::assets::AllAssets);
    app.on_open_urls({
        let urls_for_open = urls_for_open.clone();
        let config_dir = config_dir.clone();
        move |urls| {
            for url in urls {
                if url.to_ascii_lowercase().starts_with("trdanqing://") {
                    if let Ok(mut queue) = urls_for_open.lock() {
                        queue.push(url);
                    } else {
                        let _ = protocol::write_pending_url(&config_dir, &url);
                    }
                }
            }
        }
    });
    app.run(move |cx| {
            gpui_kit::init(cx);
            ui::theme::install(cx);
            ui::install_language(language, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1260.), px(786.)), cx);
            let open_urls = inbound_urls.clone();
            let open = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1000.), px(650.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some(language.text().app.into()),
                        ..Default::default()
                    }),
                    app_id: Some("danqing".into()),
                    #[cfg(target_os = "linux")]
                    icon: Some(icon.into()),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    window.set_window_title(language.text().app);
                    cx.activate(true);
                    ui::workspace(store, work, providers, runtime, open_urls, window, cx)
                },
            );
            cx.spawn(async move |cx| {
                if let Err(error) = open.await {
                    diagnostics::report("工作区窗口创建失败，请检查显示和显卡驱动", &error);
                    open_failed.set(true);
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    anyhow::ensure!(!failed.get(), "窗口创建失败");
    Ok(())
}
