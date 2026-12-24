//! Non-blocking update notice, update dialogs and the manual check entry.
use super::*;
use shadewisp::update::{self, ApplyMode, Downloaded, Release};

#[derive(Clone)]
pub(super) enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    CheckFailed(String),
    Available(Release),
    Confirm(Release),
    Downloading(Release),
    Ready(Release, Downloaded),
    Opened(Release, Downloaded),
    Failed(Release, String),
}

fn release_notes(raw: &str) -> String {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut line = line.trim_end().to_owned();
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            line = trimmed.trim_start_matches('#').trim().to_owned();
        }
        line = line.replace("**", "").replace("__", "");
        line = strip_md_links(&line);
        out.push(line);
    }
    out.join("\n").trim().to_owned()
}

fn strip_md_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let Some(mid) = after.find("](") else { break };
        let Some(end) = after[mid + 2..].find(')') else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&after[..mid]);
        rest = &after[mid + 2 + end + 1..];
    }
    out.push_str(rest);
    out
}

fn versions(ui: &Text, release: &Release) -> String {
    ui.update_versions
        .replace("{new}", &release.version.to_string())
        .replace("{cur}", update::CURRENT_VERSION)
}

fn card() -> Div {
    col()
        .w(px(470.))
        .gap(px(12.))
        .p(px(20.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(LINE))
        .bg(rgb(PANEL))
        .shadow_lg()
}

fn overlay(content: Div) -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x101116cc))
        .child(content)
}

fn path_line(id: &'static str, path: &std::path::Path, cx: &Context<Studio>) -> Div {
    selectable(id, path.display().to_string(), cx)
        .w_full()
        .p(px(8.))
        .rounded(px(6.))
        .bg(rgb(SURFACE))
        .text_size(px(12.))
        .text_color(rgb(TEXT))
}

impl Studio {
    /// Background check on startup. Failures stay silent.
    pub(super) fn start_update_check(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(
            self.update,
            UpdateState::Checking | UpdateState::Downloading(_)
        ) {
            return;
        }
        if manual {
            self.update = UpdateState::Checking;
        }
        let runtime = self.runtime.handle().clone();
        cx.spawn(async move |this, cx| {
            let result = runtime.spawn(update::fetch_latest(manual)).await;
            let _ = this.update(cx, |s, cx| {
                // Do not interrupt a download or a dialog the user opened.
                if !matches!(
                    (&s.update, manual),
                    (UpdateState::Checking, true) | (UpdateState::Idle, false)
                ) {
                    return;
                }
                s.update = match result {
                    Ok(Ok(release))
                        if update::is_newer(update::CURRENT_VERSION, &release.version) =>
                    {
                        UpdateState::Available(release)
                    }
                    Ok(Ok(_)) if manual => UpdateState::UpToDate,
                    Ok(Err(err)) if manual => UpdateState::CheckFailed(err.to_string()),
                    Err(_) if manual => UpdateState::CheckFailed("更新检查中断".into()),
                    _ => s.update.clone(),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn begin_update_download(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Confirm(release) = self.update.clone() else {
            return;
        };
        self.update = UpdateState::Downloading(release.clone());
        let platform = self.update_platform;
        let runtime = self.runtime.handle().clone();
        cx.spawn(async move |this, cx| {
            let job = release.clone();
            let result = runtime
                .spawn(async move { update::download_verified(&job, platform).await })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.update = match result {
                    Ok(Ok(done)) => UpdateState::Ready(release, done),
                    Ok(Err(e)) => UpdateState::Failed(release, e.to_string()),
                    Err(_) => UpdateState::Failed(release, "下载更新中断，请检查网络".into()),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Small floating card, bottom-right. Never blocks the workspace.
    pub(super) fn update_notice(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let (title, detail, actions): (String, String, Div) = match &self.update {
            UpdateState::Available(release) => (
                ui.update_available.into(),
                versions(ui, release),
                row()
                    .gap(px(8.))
                    .justify_end()
                    .child(
                        Button::new("update-later")
                            .small()
                            .ghost()
                            .label(ui.update_later)
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let UpdateState::Available(r) = s.update.clone() {
                                    s.update_hidden = Some(r.version);
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("update-now")
                            .small()
                            .primary()
                            .label(ui.update_now)
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let UpdateState::Available(r) = s.update.clone() {
                                    s.update = UpdateState::Confirm(r);
                                }
                                cx.notify();
                            })),
                    ),
            ),
            UpdateState::UpToDate if self.page == Page::Settings => (
                ui.up_to_date.into(),
                format!("{} {}", ui.current_version, update::CURRENT_VERSION),
                row(),
            ),
            UpdateState::CheckFailed(reason) if self.page == Page::Settings => {
                (ui.update_check_failed.into(), ui.message(reason), row())
            }
            UpdateState::Downloading(release) => {
                (ui.update_downloading.into(), versions(ui, release), row())
            }
            _ => return div(),
        };
        let dismiss = !matches!(self.update, UpdateState::Downloading(_));
        div()
            .absolute()
            .right(px(RIGHT + 18.))
            .bottom(px(64.))
            .child(
                col()
                    .w(px(330.))
                    .gap(px(8.))
                    .p(px(14.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(PANEL))
                    .shadow_lg()
                    .child(
                        row()
                            .gap(px(8.))
                            .child(icon(I::Download, 15., ACCENT))
                            .child(title_label(title))
                            .child(spacer())
                            .when(dismiss, |v| {
                                v.child(icon_button(
                                    "update-dismiss",
                                    I::X,
                                    ui.close,
                                    cx,
                                    |s, _, _| match s.update.clone() {
                                        UpdateState::Available(r) => {
                                            s.update_hidden = Some(r.version)
                                        }
                                        _ => s.update = UpdateState::Idle,
                                    },
                                ))
                            }),
                    )
                    .when(!detail.is_empty(), |v| v.child(small(detail)))
                    .child(actions),
            )
    }

    /// Modal steps: confirm download, confirm opening an installer, show the
    /// saved package location, or show a failure.
    pub(super) fn update_dialog(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let close = |s: &mut Studio| {
            s.update = match s.update.clone() {
                UpdateState::Confirm(r)
                | UpdateState::Ready(r, _)
                | UpdateState::Opened(r, _)
                | UpdateState::Failed(r, _) => UpdateState::Available(r),
                other => other,
            };
        };
        match &self.update {
            UpdateState::Confirm(release) => {
                let notes = release_notes(&release.notes);
                let notes = if notes.is_empty() {
                    ui.update_notes_empty.to_owned()
                } else {
                    notes
                };
                overlay(
                    card()
                        .child(title(ui.update_confirm_title))
                        .child(small(versions(ui, release)))
                        .child(small(ui.update_notes))
                        .child(
                            div()
                                .id("update-notes")
                                .max_h(px(220.))
                                .overflow_y_scroll()
                                .child(selectable("update-notes-text", notes, cx)),
                        )
                        .child(
                            row()
                                .gap(px(10.))
                                .justify_end()
                                .child(
                                    Button::new("update-release-page")
                                        .ghost()
                                        .label(ui.update_release_page)
                                        .on_click(cx.listener(|s, _, _, _| {
                                            if let UpdateState::Confirm(r) = &s.update {
                                                let _ = update::open_release_page(&r.page);
                                            }
                                        })),
                                )
                                .child(spacer())
                                .child(Button::new("update-cancel").label(ui.cancel).on_click(
                                    cx.listener(move |s, _, _, cx| {
                                        close(s);
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    Button::new("update-download")
                                        .primary()
                                        .label(ui.update_start_download)
                                        .on_click(
                                            cx.listener(|s, _, _, cx| s.begin_update_download(cx)),
                                        ),
                                ),
                        ),
                )
            }
            UpdateState::Ready(release, done) | UpdateState::Opened(release, done) => {
                let opened = matches!(self.update, UpdateState::Opened(_, _));
                let body = match done.mode {
                    ApplyMode::LaunchInstaller => ui.update_ready_installer,
                    ApplyMode::OpenDebFolder => ui.update_saved_deb,
                    ApplyMode::SavePortable => ui.update_saved_portable,
                };
                let installer = done.mode == ApplyMode::LaunchInstaller && !opened;
                let path = done.path.clone();
                overlay(
                    card()
                        .child(title(ui.update_ready_title))
                        .child(small(versions(ui, release)))
                        .child(label(body).text_color(rgb(TEXT)))
                        .child(path_line("update-path", &done.path, cx))
                        .child(
                            row()
                                .gap(px(10.))
                                .justify_end()
                                .child(
                                    Button::new("update-show-folder")
                                        .label(ui.update_show_folder)
                                        .on_click(move |_, _, _| {
                                            let _ = update::reveal(&path);
                                        }),
                                )
                                .child(spacer())
                                .child(
                                    Button::new("update-done")
                                        .when(!installer, |b| b.primary())
                                        .label(ui.close)
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            close(s);
                                            cx.notify();
                                        })),
                                )
                                .when(installer, |v| {
                                    v.child(
                                        Button::new("update-open-installer")
                                            .primary()
                                            .label(ui.update_open_installer)
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                if let UpdateState::Ready(r, d) = s.update.clone() {
                                                    s.update = match update::open_installer(&d.path)
                                                    {
                                                        Ok(()) => UpdateState::Opened(r, d),
                                                        Err(e) => {
                                                            UpdateState::Failed(r, e.to_string())
                                                        }
                                                    };
                                                }
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                )
            }
            UpdateState::Failed(release, message) => overlay(
                card()
                    .child(title(ui.update_failed_title))
                    .child(small(versions(ui, release)))
                    .child(
                        selectable("update-error", ui.message(message), cx)
                            .text_color(rgb(WARNING)),
                    )
                    .child(small(ui.update_failed_hint))
                    .child(
                        row()
                            .gap(px(10.))
                            .justify_end()
                            .child(
                                Button::new("update-failed-page")
                                    .ghost()
                                    .label(ui.update_release_page)
                                    .on_click(cx.listener(|s, _, _, _| {
                                        if let UpdateState::Failed(r, _) = &s.update {
                                            let _ = update::open_release_page(&r.page);
                                        }
                                    })),
                            )
                            .child(spacer())
                            .child(
                                Button::new("update-failed-close")
                                    .primary()
                                    .label(ui.close)
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        close(s);
                                        cx.notify();
                                    })),
                            ),
                    ),
            ),
            _ => div(),
        }
    }

    /// Settings footer: current version and a manual check button.
    pub(super) fn update_settings_entry(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let status = match &self.update {
            UpdateState::Checking => Some(ui.checking_updates.to_owned()),
            UpdateState::UpToDate => Some(ui.up_to_date.to_owned()),
            UpdateState::CheckFailed(reason) => Some(ui.message(reason)),
            UpdateState::Available(r) => Some(format!("{} · {}", ui.update_available, r.version)),
            _ => None,
        };
        let checking = matches!(self.update, UpdateState::Checking);
        // Stacked: the left settings column is too narrow for one row.
        col()
            .gap(px(6.))
            .items_start()
            .child(small(format!(
                "{} {}",
                ui.current_version,
                update::CURRENT_VERSION
            )))
            .child(
                Button::new("check-updates")
                    .small()
                    .label(ui.check_updates)
                    .disabled(checking)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.update_hidden = None;
                        if let UpdateState::Available(_) = s.update {
                            cx.notify();
                            return;
                        }
                        s.start_update_check(true, cx)
                    })),
            )
            .when_some(status, |v, text| v.child(small(text)))
    }

    pub(super) fn update_overlays(&self, cx: &Context<Self>) -> Vec<Div> {
        let hidden = matches!(&self.update, UpdateState::Available(r) if self.update_hidden.as_ref() == Some(&r.version));
        // Returned as siblings, without a full-size wrapper that would
        // swallow clicks meant for the workspace.
        let mut layers = Vec::new();
        if !hidden {
            layers.push(self.update_notice(cx));
        }
        layers.push(self.update_dialog(cx));
        layers
    }
}

fn title_label(text: String) -> Div {
    label(text)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT))
        .text_size(px(13.))
}
