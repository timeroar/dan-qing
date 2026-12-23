#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod diagnostics;
mod ui;
use gpui_kit::*;
use shadewisp::{image, provider, storage, tools};
use std::process::ExitCode;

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
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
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
                    ui::workspace(store, work, providers, runtime, window, cx)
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
