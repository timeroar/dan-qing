use super::*;

impl Studio {
    pub(super) fn import(&mut self, reference: bool, window: &Window, cx: &mut Context<Self>) {
        let picker = dialogs::open(window, cx);
        let owner = self.session().id;
        let layout = self.session().layout.as_ref().map(|l| l.id);
        cx.spawn(async move |this, cx| {
            let files = match picker.await {
                Ok(Some(files)) => files,
                Ok(None) => return,
                _ => {
                    let _ = this.update(cx, |s, cx| {
                        diagnostics::event("无法打开文件选择器，请检查桌面门户");
                        s.message = "无法打开文件选择器，请检查桌面门户，或拖放图片到画布".into();
                        cx.notify()
                    });
                    return;
                }
            };
            let _ = this.update(cx, |s, cx| {
                if s.session().id == owner && s.session().layout.as_ref().map(|l| l.id) == layout {
                    s.import_files(files, reference, cx)
                }
            });
        })
        .detach();
    }

    pub(super) fn import_files(
        &mut self,
        files: Vec<std::path::PathBuf>,
        reference: bool,
        cx: &mut Context<Self>,
    ) {
        let owner = self.session().id;
        let layout = self.session().layout.as_ref().map(|l| l.id);
        let task = self.runtime.spawn_blocking(move || {
            ensure!(files.len() <= 16, "一次最多导入 16 张图片");
            let mut items = Vec::new();
            let mut total = 0;
            for path in files {
                let picture = Picture::read(&path)?;
                total += picture.bytes.len();
                ensure!(total <= 120 * 1024 * 1024, "本次导入过大，请分批选择");
                let name = path
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string();
                items.push((name, picture));
            }
            Ok::<_, anyhow::Error>(items)
        });
        self.message = "正在导入图片…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await.context("导入中断").and_then(|x| x);
            let _ = this.update(cx, |s, cx| {
                if s.session().id != owner || s.session().layout.as_ref().map(|l| l.id) != layout {
                    return;
                }
                let result =
                    result.and_then(|items| s.store.add_pictures(&mut s.work, items, reference));
                match result {
                    Ok(_) => {
                        s.page(Page::Canvas);
                        if !reference {
                            s.view.reset();
                            if layout.is_some() {
                                s.arrange();
                            }
                        }
                    }
                    Err(error) => {
                        diagnostics::report("图片导入失败", &error);
                        s.message = error.to_string()
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn export(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(asset) = self.work.selected() else {
            return;
        };
        self.download(asset.id, 0, window, cx)
    }

    /// Removes one layer, the same way the layer panel's remove button does.
    pub(super) fn delete_layer(&mut self, id: Uuid) {
        if self.session().layers.iter().any(|l| l.id == id) {
            self.work.current_mut().remove_layer(id);
            self.save();
        }
    }

    fn layer_asset(&self, layer: Uuid) -> Option<Uuid> {
        self.session()
            .layers
            .iter()
            .find(|l| l.id == layer)
            .map(|l| l.asset)
    }

    /// Saves the original image of one layer through the save dialog.
    pub(super) fn export_layer(&mut self, layer: Uuid, window: &Window, cx: &mut Context<Self>) {
        if let Some(asset) = self.layer_asset(layer) {
            self.download(asset, 0, window, cx)
        }
    }

    /// Puts the original image of one layer on the system clipboard.
    pub(super) fn copy_layer_image(&mut self, layer: Uuid, cx: &mut Context<Self>) {
        let Some(asset) = self.layer_asset(layer) else {
            return;
        };
        let source = self.store.path(asset);
        let job = self.runtime.spawn_blocking(move || std::fs::read(&source));
        cx.spawn(async move |this, cx| {
            let png = job.await.ok().and_then(|r| r.ok());
            let _ = this.update(cx, |s, cx| {
                let ok = png.is_some_and(|png| write_image_clipboard(png, cx).is_ok());
                s.message = if ok {
                    "图片已复制".into()
                } else {
                    diagnostics::event("图片复制失败");
                    "无法复制图片到剪贴板".into()
                };
                cx.notify()
            });
        })
        .detach();
    }

    pub(super) fn download(
        &mut self,
        id: Uuid,
        turns: u8,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let source = self.store.path(id);
        let folder = dirs::picture_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let picker = dialogs::save(window, folder, cx);
        let runtime = self.runtime.handle().clone();
        cx.spawn(async move |this, cx| {
            let message = match picker.await {
                Ok(Some(mut file)) => {
                    if file.extension().is_none() {
                        file.set_extension("png");
                    }
                    let result = runtime
                        .spawn_blocking(move || {
                            let dir = file
                                .parent()
                                .context("导出路径无效")?
                                .canonicalize()
                                .context("导出路径无效")?;
                            let data = source
                                .parent()
                                .and_then(|p| p.parent())
                                .context("本地目录无效")?
                                .canonicalize()
                                .context("本地目录无效")?;
                            ensure!(!dir.starts_with(data), "请选择图片库以外的目录");
                            image::export(&source, &file, turns)
                        })
                        .await;
                    match result {
                        Ok(Ok(())) => "已导出图片".into(),
                        Ok(Err(e)) => {
                            diagnostics::report("图片导出失败", &e);
                            e.to_string()
                        }
                        Err(_) => {
                            diagnostics::event("导出任务中断");
                            "导出任务中断".into()
                        }
                    }
                }
                Ok(None) => return,
                _ => {
                    diagnostics::event("无法打开保存对话框");
                    "无法打开保存对话框，请检查桌面门户".into()
                }
            };
            let _ = this.update(cx, |s, cx| {
                s.message = message;
                cx.notify()
            });
        })
        .detach();
    }

    fn prepare_job(&self, tool: Option<Tool>, cx: &Context<Self>) -> Result<Job> {
        let edit = if let Some(t) = tool {
            let prompt = t.instruction(
                self.style,
                self.strength.read(cx).value().start() as u8,
                &self.original.read(cx).value(),
                &self.detail.read(cx).value(),
            )?;
            Some((t, prompt))
        } else {
            None
        };
        self.store.prepare_job(&self.work, &self.providers, edit)
    }

    pub(super) fn submit(&mut self, tool: Option<Tool>, w: &mut Window, cx: &mut Context<Self>) {
        if self.session().running().is_some() || self.session().layout.is_some() {
            return;
        }
        if self.providers.active().is_none() {
            self.show_settings(w, cx);
            return;
        }
        let result = self.prepare_job(tool, cx).and_then(|job| {
            let ticket = match tool {
                Some(t) => self.work.start_tool(t, job.draft.prompt.clone())?,
                None => self.work.start_chat()?,
            };
            Ok((ticket, job))
        });
        let (ticket, job) = match result {
            Ok(v) => v,
            Err(e) => {
                self.message = e.to_string();
                cx.notify();
                return;
            }
        };
        self.page(Page::Canvas);
        if tool.is_none() {
            self.set_prompt(String::new(), None, w, cx);
        }
        self.close_tool();
        self.chat_scroll.scroll_to_bottom();
        let start = std::time::Instant::now();
        let job_task = self.runtime.spawn(provider::generate(job));
        self.pending.insert(
            ticket.request_id,
            Pending {
                ticket,
                handle: job_task.abort_handle(),
                start,
            },
        );
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                if !this
                    .update(cx, |s, cx| {
                        if !s.pending.contains_key(&ticket.request_id) {
                            return false;
                        }
                        if s.session().id == ticket.session_id
                            && s.page != Page::Settings
                            && s.preview.is_none()
                        {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = job_task.await.context("生成任务中断").and_then(|r| r);
            let _ = this.update(cx, |s, cx| {
                if s.pending.remove(&ticket.request_id).is_none() {
                    return;
                }
                let active = s.session().id == ticket.session_id;
                let received = result.is_ok();
                if let Err(error) = &result {
                    diagnostics::report("图像请求失败，详情见对应会话", error);
                }
                match s.store.finish(
                    &mut s.work,
                    ticket,
                    result,
                    start.elapsed().as_millis() as u64,
                ) {
                    Ok(true) if active => {
                        s.view.reset();
                        s.view.pointer = Pointer::Select;
                    }
                    Ok(false) if received => {
                        diagnostics::event("图像任务未写入结果，详情见对应会话")
                    }
                    Err(e) => {
                        diagnostics::report("无法更新本地记录，请检查存储空间", &e);
                        s.message = "无法更新本地记录，请检查存储空间".into()
                    }
                    _ => {}
                }
                if active {
                    s.chat_scroll.scroll_to_bottom()
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn cancel_request(&mut self, id: Uuid) {
        if let Some(pending) = self.pending.remove(&id) {
            self.work.cancel(pending.ticket);
            pending.handle.abort();
            if pending.ticket.session_id == self.session().id {
                self.chat_scroll.scroll_to_bottom()
            }
            self.save()
        }
    }

    pub(super) fn edit_name(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let ui = tr(cx);
        self.session_menu = None;
        self.name = Some(field(
            &ui.session_name(self.session()),
            ui.session_name,
            w,
            cx,
        ));
        self.confirm = None;
    }
    pub(super) fn delete_current(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = self.session().id;
        let task = self.session().running();
        let result = self.store.delete_session(&mut self.work);
        if self.session().id != owner {
            if let Some(id) = task {
                self.cancel_request(id);
            }
            self.switch_session(w, cx);
        }
        if let Err(e) = result {
            diagnostics::report("删除会话失败", &e);
            self.message = e.to_string()
        }
    }
    pub(super) fn open_asset(&mut self, id: Uuid) {
        if self.work.asset(id).is_none() {
            return;
        }
        self.work.current_mut().open(id);
        self.view.reset();
        self.page(Page::Canvas);
        if self.session().layout.is_some() {
            self.arrange()
        }
        self.save();
    }
    pub(super) fn remove_asset(&mut self, id: Uuid) {
        if self.confirm != Some(Deletion::Asset(id)) {
            self.confirm = Some(Deletion::Asset(id));
            return;
        }
        if let Err(e) = self.store.delete_picture(&mut self.work, id) {
            diagnostics::report("删除图片失败", &e);
            self.message = e.to_string();
        }
        self.confirm = None;
    }

    pub(super) fn arrange(&mut self) {
        let Some(layout) = &self.session().layout else {
            return;
        };
        let layers = self
            .session()
            .layers
            .iter()
            .filter(|l| l.visible)
            .collect::<Vec<_>>();
        let positions = layers
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let a = self.work.asset(l.asset).context("图片不存在")?;
                let pos = image::grid_cell(layout.size, layout.gap, layers.len(), i, [a.w, a.h])?;
                Ok((l.id, pos))
            })
            .collect::<Result<Vec<_>>>();
        match positions {
            Ok(positions) => {
                let session = self.work.current_mut();
                for (id, (offset, scale)) in positions {
                    if let Some(l) = session.layers.iter_mut().find(|l| l.id == id) {
                        l.offset = offset;
                        l.scale = scale;
                    }
                }
                self.view.reset();
                self.save();
            }
            Err(e) => self.message = e.to_string(),
        }
    }

    pub(super) fn compose(&mut self, cx: &mut Context<Self>) {
        let job = match self.store.collage(self.session()) {
            Ok(job) => job,
            Err(e) => {
                self.message = e.to_string();
                cx.notify();
                return;
            }
        };
        let id = job.id;
        let start = std::time::Instant::now();
        if !self.collaging.insert(id) {
            return;
        }
        let task = self.runtime.spawn_blocking(move || {
            let result = job.render();
            (job, result)
        });
        cx.spawn(async move |this, cx| {
            let r = task.await.context("拼图中断");
            let _ = this.update(cx, |s, cx| {
                s.collaging.remove(&id);
                let active = s.session().layout.as_ref().is_some_and(|l| l.id == id);
                let result = r.and_then(|(job, photo)| {
                    s.store.finish_collage(
                        &mut s.work,
                        &job,
                        photo?,
                        start.elapsed().as_millis() as u64,
                    )
                });
                if let Err(error) = &result {
                    diagnostics::report("本地拼图合成失败", error);
                }
                if active {
                    match result {
                        Ok(true) => {
                            s.close_tool();
                            s.view.reset();
                            s.chat_scroll.scroll_to_bottom();
                        }
                        Err(e) => s.message = e.to_string(),
                        _ => {}
                    }
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
}

#[cfg(not(target_os = "linux"))]
fn write_image_clipboard(png: Vec<u8>, cx: &mut App) -> Result<()> {
    cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
        ImageFormat::Png,
        png,
    )));
    Ok(())
}

/// GPUI's Linux clipboard only publishes text, so images go through arboard.
/// The clipboard object is kept alive because X11 serves the image from this
/// process until another application takes the clipboard.
#[cfg(target_os = "linux")]
fn write_image_clipboard(png: Vec<u8>, _: &mut App) -> Result<()> {
    use std::sync::{Mutex, OnceLock};
    static CLIPBOARD: OnceLock<Mutex<Option<arboard::Clipboard>>> = OnceLock::new();
    let pixels = ::image::load_from_memory(&png)
        .context("图片解码失败")?
        .to_rgba8();
    let (width, height) = pixels.dimensions();
    let mut slot = CLIPBOARD
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new().map_err(|e| anyhow::anyhow!("{e}"))?);
    }
    slot.as_mut()
        .context("剪贴板不可用")?
        .set_image(arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: pixels.into_raw().into(),
        })
        .map_err(|e| anyhow::anyhow!("{e}"))
}
