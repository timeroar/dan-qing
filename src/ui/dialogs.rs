//! GPUI 0.3 hardcodes “Open File” and “Save File” on Linux. Use the same
//! desktop portal and window parent with localized titles and accept labels.
use super::*;
use std::path::PathBuf;

#[cfg(target_os = "linux")]
use ashpd::{
    WindowIdentifier,
    desktop::{Request, file_chooser::SelectedFiles},
};

#[cfg(target_os = "linux")]
fn parent(window: &Window) -> impl Future<Output = Option<WindowIdentifier>> + use<> {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
    let handle = HasWindowHandle::window_handle(window)
        .ok()
        .map(|h| h.as_raw());
    let display = window.display_handle().ok().map(|h| h.as_raw());
    async move { WindowIdentifier::from_raw_handle(&handle?, display.as_ref()).await }
}

#[cfg(target_os = "linux")]
fn paths(request: Request<SelectedFiles>) -> Result<Option<Vec<PathBuf>>> {
    match request.response() {
        Ok(selection) => Ok(Some(
            selection
                .uris()
                .iter()
                .filter_map(|uri| reqwest::Url::parse(uri.as_str()).ok()?.to_file_path().ok())
                .collect(),
        )),
        Err(ashpd::Error::Response(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(target_os = "linux")]
pub(super) fn open(
    window: &Window,
    cx: &mut App,
) -> impl Future<Output = Result<Option<Vec<PathBuf>>>> + use<> {
    let ui = tr(cx);
    let parent = parent(window);
    async move {
        let request = SelectedFiles::open_file()
            .identifier(parent.await)
            .modal(true)
            .title(ui.pick_image)
            .accept_label(ui.import)
            .multiple(true)
            .directory(false)
            .send()
            .await?;
        paths(request)
    }
}

#[cfg(target_os = "linux")]
pub(super) fn save(
    window: &Window,
    folder: PathBuf,
    cx: &mut App,
) -> impl Future<Output = Result<Option<PathBuf>>> + use<> {
    let ui = tr(cx);
    let name = shadewisp::i18n::export_file_name(ui.export_file);
    let parent = parent(window);
    async move {
        let request = SelectedFiles::save_file()
            .identifier(parent.await)
            .modal(true)
            .title(ui.export_image)
            .accept_label(ui.export)
            .current_name(name.as_str())
            .current_folder(folder)?
            .send()
            .await?;
        Ok(paths(request)?.and_then(|items| items.into_iter().next()))
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn open(
    _: &Window,
    cx: &mut App,
) -> impl Future<Output = Result<Option<Vec<PathBuf>>>> + use<> {
    let picker = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: Some(tr(cx).pick_image.into()),
    });
    async move { picker.await? }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn save(
    _: &Window,
    folder: PathBuf,
    cx: &mut App,
) -> impl Future<Output = Result<Option<PathBuf>>> + use<> {
    let name = shadewisp::i18n::export_file_name(tr(cx).export_file);
    let picker = cx.prompt_for_new_path(&folder, Some(&name));
    async move { picker.await? }
}
