mod session;
pub use session::*;
#[cfg(test)]
mod tests;
use crate::{
    image::{Picture, Selection, Tile, compose},
    provider::{Draft, Job, Kind, Mode, Providers},
    tools::Tool,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone)]
pub struct Store {
    config: PathBuf,
    data: PathBuf,
    notice: std::cell::Cell<Option<&'static str>>,
}

fn read<T: DeserializeOwned>(store: &Store, path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(raw) => match serde_json::from_slice(&raw) {
            Ok(parsed) => Ok(Some(parsed)),
            Err(_) => {
                store.backup(path)?;
                Ok(None)
            }
        },
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => anyhow::bail!("无法读取本地数据，请检查访问权限"),
    }
}

fn write(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().context("目录不存在")?;
    fs::create_dir_all(dir)?;
    // Same directory for atomic replacement. NamedTempFile is 0600 on Unix.
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

impl Store {
    fn backup(&self, path: &Path) -> Result<()> {
        let dest = path.with_extension(format!("json.corrupt.{}", Uuid::new_v4()));
        fs::rename(path, &dest).context("损坏文件备份失败，原文件已保留")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dest, fs::Permissions::from_mode(0o600))?;
        }
        self.notice.set(Some(
            "发现损坏的本地数据，原文件已备份为 .corrupt 文件，已恢复默认值。",
        ));
        Ok(())
    }

    pub fn notice(&self) -> Option<&'static str> {
        self.notice.take()
    }

    pub fn at(data: PathBuf, config: PathBuf) -> Self {
        Self {
            data,
            config,
            notice: Default::default(),
        }
    }
    pub fn config_dir(&self) -> &Path {
        &self.config
    }

    pub fn local() -> Result<Self> {
        let config = dirs::config_dir()
            .context("无法定位用户配置目录")?
            .join("shadewisp");
        let data = dirs::data_local_dir()
            .context("无法定位用户数据目录")?
            .join("shadewisp");
        Ok(Self::at(data, config))
    }

    // A separate preference keeps both existing JSON indexes compatible.
    pub fn language(&self) -> crate::i18n::Language {
        fs::read(self.config.join("language.json"))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_else(crate::i18n::Language::system)
    }

    pub fn save_language(&self, language: crate::i18n::Language) -> Result<()> {
        write(
            &self.config.join("language.json"),
            &serde_json::to_vec(&language)?,
        )
        .context("语言设置保存失败，请检查配置目录权限")
    }

    pub fn providers(&self) -> Result<Providers> {
        let mut providers: Providers =
            read(self, &self.config.join("providers.json"))?.unwrap_or_default();
        for provider in &mut providers.items {
            provider.normalize_models();
        }
        Ok(providers)
    }

    pub fn save_providers(&self, providers: &Providers) -> Result<()> {
        write(
            &self.config.join("providers.json"),
            &serde_json::to_vec_pretty(providers)?,
        )
    }

    pub fn switch_model(&self, providers: &mut Providers, id: Uuid, name: &str) -> Result<()> {
        let active = providers.active().context("请先配置供应商")?;
        if active.id == id && active.model == name {
            return Ok(());
        }
        let mut next = providers.clone();
        next.items
            .iter_mut()
            .find(|p| p.id == id)
            .context("请选择供应商")?
            .select_model(name)?;
        if active.id != id {
            next.default = Some(id);
        }
        self.save_providers(&next).context("无法写入用户配置目录")?;
        *providers = next;
        Ok(())
    }

    pub fn load(&self) -> Result<Workspace> {
        let mut work: Workspace =
            read(self, &self.data.join("workspace.json"))?.unwrap_or_default();
        use std::collections::HashSet;
        let mut sessions = HashSet::new();
        let mut ids = HashSet::new();
        if work.sessions.is_empty()
            || work.active >= work.sessions.len()
            || work.sessions.iter().any(|s| !sessions.insert(s.id))
            || work.assets.iter().any(|a| !ids.insert(a.id))
        {
            self.backup(&self.data.join("workspace.json"))?;
            return Ok(Workspace::default());
        }
        work.assets.retain(|a| {
            a.w > 0
                && a.h > 0
                && a.w <= 8192
                && a.h <= 8192
                && u64::from(a.w) * u64::from(a.h) <= 24_000_000
                && self.path(a.id).is_file()
        });
        ids = work.assets.iter().map(|a| a.id).collect();
        for session in &mut work.sessions {
            if !crate::image::RATIOS.contains(&session.draft.expansion.ratio) {
                session.draft.expansion = Default::default();
            }
            if session.draft.count > 4 {
                session.draft.count = 0;
            }
            if !session.custom_name && session.name == "未命名会话" {
                session.name = "新图片".into();
            }
            let repair = |layers: &mut Vec<Layer>| {
                let mut seen = HashSet::new();
                layers.retain_mut(|l| {
                    // In 0.1 the layer ID doubled as the asset ID.
                    if l.asset.is_nil() {
                        l.asset = l.id
                    }
                    let valid = |s: &Snapshot| {
                        ids.contains(&s.asset)
                            && s.scale > 0.
                            && s.scale <= 8192.
                            && s.offset.iter().all(|x| x.abs() < 1e7)
                    };
                    l.undo.retain(valid);
                    l.redo.retain(valid);
                    ids.contains(&l.asset)
                        && seen.insert(l.id)
                        && l.scale > 0.
                        && l.scale <= 8192.
                        && l.offset.iter().all(|x| x.abs() < 1e7)
                });
            };
            repair(&mut session.layers);
            if let Some(layout) = &mut session.layout {
                repair(&mut layout.layers);
                if layout.size != [2048, 1536] {
                    session.cancel_collage();
                }
            }
            session.draft.refs.retain(|id| ids.contains(id));
            session.repair_selection();
            for entry in &mut session.history {
                if entry.status == Status::Running {
                    entry.status = Status::Failed("上次运行已中断，请重新提交".into());
                }
                entry.refs.retain(|id| ids.contains(id));
                entry.results.retain(|id| ids.contains(id));
            }
        }
        if !work.pending_removal.is_empty() && self.cleanup(&mut work).is_err() {
            self.notice
                .set(Some("上次删除的图片仍有文件待清理，请检查目录权限。"));
        }
        Ok(work)
    }

    /// Recheck borrowed assets when the last chip, layer or undo version goes away.
    pub fn checkpoint(&self, work: &mut Workspace) -> Result<()> {
        if work
            .assets
            .iter()
            .any(|a| a.owner.is_nil() && !work.sessions.iter().any(|s| s.uses(a.id)))
        {
            return self.commit_removals(work, work.clone());
        }
        self.save(work)
    }

    pub fn save(&self, work: &Workspace) -> Result<()> {
        write(
            &self.data.join("workspace.json"),
            &serde_json::to_vec(work)?,
        )
        .context("本机保存失败，请检查可用空间和目录权限")
    }

    pub fn path(&self, id: Uuid) -> PathBuf {
        self.data.join("images").join(format!("{id}.png"))
    }

    fn thumbnail_path(&self, id: Uuid) -> PathBuf {
        self.data.join("thumbnails").join(format!("{id}.png"))
    }
    pub fn preview(&self, id: Uuid) -> PathBuf {
        let path = self.thumbnail_path(id);
        if path.is_file() { path } else { self.path(id) }
    }

    /// Stage complete images before committing the index and its linked message together.
    fn insert(
        &self,
        work: &mut Workspace,
        owner: Uuid,
        items: Vec<(String, Picture)>,
        imported: bool,
        apply: impl FnOnce(&mut Workspace, &[Uuid]),
    ) -> Result<Vec<Uuid>> {
        ensure!(!items.is_empty(), "没有可保存的图片");
        let mut next = work.clone();
        let mut ids = vec![];
        let result = (|| {
            for (name, pic) in items {
                ensure!(pic.width > 0 && pic.height > 0, "图像尺寸无效");
                let id = Uuid::new_v4();
                write(&self.path(id), &pic.bytes).context("保存图片失败，请检查本地空间")?;
                ids.push(id);
                if let Some(preview) = pic.thumbnail {
                    write(&self.thumbnail_path(id), &preview)
                        .context("保存图片失败，请检查本地空间")?;
                }
                next.assets.push(Asset {
                    id,
                    owner,
                    imported: imported && !name.is_empty(),
                    name: if name.is_empty() {
                        "本地图片".into()
                    } else {
                        name
                    },
                    w: pic.width,
                    h: pic.height,
                });
            }
            apply(&mut next, &ids);
            self.save(&next)
        })();
        if let Err(e) = result {
            for id in ids {
                let _ = fs::remove_file(self.path(id));
                let _ = fs::remove_file(self.thumbnail_path(id));
            }
            return Err(e);
        }
        *work = next;
        Ok(ids)
    }

    pub fn add_pictures(
        &self,
        work: &mut Workspace,
        items: Vec<(String, Picture)>,
        reference: bool,
    ) -> Result<Vec<Uuid>> {
        self.insert(work, work.current().id, items, true, |w, ids| {
            for &id in ids {
                if reference {
                    w.current_mut().add_ref(id)
                } else {
                    w.current_mut().open(id)
                }
            }
        })
    }

    /// Snapshot the active provider for both Chat and toolbar submissions.
    pub fn prepare_job(
        &self,
        work: &Workspace,
        providers: &Providers,
        edit: Option<(Tool, String)>,
    ) -> Result<Job> {
        let provider = providers.active().context("请先配置供应商")?.clone();
        let mut draft = work.chat_draft();
        let mut strokes = vec![];
        if let Some((t, prompt)) = edit {
            let a = work.selected().context("请先选择可见图片")?;
            ensure!(t != Tool::Collage, "拼图仅在本地完成");
            draft.mode = Mode::ImageEdit;
            draft.tool = Some(t);
            draft.size = "auto".into();
            draft.count = 1;
            draft.refs = vec![a.id];
            draft.prompt = prompt;
            if t == Tool::Outpaint {
                draft.expansion.request(a.w, a.h)?;
                let [x, y] = draft.expansion.ratio;
                draft
                    .prompt
                    .push_str(&format!(" 延展至 {x}:{y}，只填充透明区域。"));
            }
            if t.brush() {
                ensure!(
                    provider.kind != Kind::Grok,
                    "当前 Grok 接口不支持选区蒙版，请更换供应商"
                );
                strokes = work.current().selection.strokes.clone();
                ensure!(!strokes.is_empty(), "请先选择需要处理的区域");
            }
        }
        ensure!(!draft.prompt.trim().is_empty(), "请先输入提示词");
        let sources = draft.refs.iter().map(|id| self.path(*id)).collect();
        Ok(Job {
            provider,
            draft,
            sources,
            strokes,
        })
    }

    pub fn finish(
        &self,
        work: &mut Workspace,
        t: Ticket,
        result: Result<Vec<Picture>>,
        elapsed: u64,
    ) -> Result<bool> {
        let Some((i, j)) = work.locate(t) else {
            return Ok(false);
        };
        let s = &work.sessions[i];
        let target_ok = t.target_layer_id.is_none_or(|id| {
            s.layers
                .iter()
                .any(|l| l.id == id && Some(l.asset) == t.source)
        });
        let failure = if !target_ok {
            "目标图层已删除或版本已更改，结果已丢弃".into()
        } else {
            match result {
                Ok(pics) if !pics.is_empty() => {
                    let action = &s.history[j].action;
                    let items = pics
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| (format!("{} {:02}", action, i + 1), p))
                        .collect();
                    if self
                        .insert(work, t.session_id, items, false, |w, ids| {
                            w.apply(t, ids.to_vec(), Status::Done, elapsed)
                        })
                        .is_ok()
                    {
                        return Ok(true);
                    }
                    "保存图片失败，请检查本地空间".into()
                }
                Ok(_) => "供应商未返回图片".into(),
                Err(e) => e.to_string(),
            }
        };
        work.apply(t, vec![], Status::Failed(failure), elapsed);
        self.save(work)?;
        Ok(false)
    }

    pub fn collage(&self, s: &Session) -> Result<Composition> {
        let layout = s.layout.as_ref().context("请先进入拼图")?;
        let tiles = s
            .layers
            .iter()
            .filter(|l| l.visible)
            .map(|l| Tile {
                path: self.path(l.asset),
                offset: l.offset,
                scale: l.scale,
            })
            .collect::<Vec<_>>();
        ensure!(!tiles.is_empty(), "请先添加拼图图片");
        Ok(Composition {
            owner: s.id,
            id: layout.id,
            size: layout.size,
            background: layout.background,
            tiles,
        })
    }

    pub fn finish_collage(
        &self,
        work: &mut Workspace,
        job: &Composition,
        picture: Picture,
        elapsed_ms: u64,
    ) -> Result<bool> {
        let Some(index) = work
            .sessions
            .iter()
            .position(|s| s.id == job.owner && s.layout.as_ref().is_some_and(|c| c.id == job.id))
        else {
            return Ok(false);
        };
        ensure!(
            self.collage(&work.sessions[index])? == *job,
            "排版已更改，请重新完成拼图"
        );
        self.insert(
            work,
            work.sessions[index].id,
            vec![("本地拼图".into(), picture)],
            false,
            |w, ids| w.sessions[index].apply_collage(ids[0], elapsed_ms),
        )?;
        Ok(true)
    }

    pub fn delete_session(&self, work: &mut Workspace) -> Result<()> {
        let mut next = work.clone();
        let index = next.active;
        let removed = next.sessions.remove(index);
        if next.sessions.is_empty() {
            next.new_session()
        }
        next.active = next.active.min(next.sessions.len() - 1);
        for a in &mut next.assets {
            if a.owner == removed.id {
                a.owner = Uuid::nil();
            }
        }
        self.commit_removals(work, next)
    }

    pub fn delete_picture(&self, work: &mut Workspace, id: Uuid) -> Result<()> {
        let mut next = work.clone();
        let owner = next.asset(id).context("素材已不存在")?.owner;
        ensure!(
            next.sessions.iter().all(|s| !s.uses(id)
                || (s.id == next.current().id
                    && (s.id == owner || owner.is_nil())
                    && s.layout.is_none()
                    && s.running().is_none())),
            "其他会话、拼图或正在运行的任务仍在使用此素材"
        );
        next.current_mut().forget(id);
        next.assets
            .iter_mut()
            .filter(|a| a.id == id)
            .for_each(|a| a.owner = Uuid::nil());
        self.commit_removals(work, next)
    }

    fn commit_removals(&self, work: &mut Workspace, mut next: Workspace) -> Result<()> {
        next.assets.retain(|a| {
            // A nil owner explicitly records a deletion. Preserve older gallery-only assets
            // whose originating session disappeared before reference tracking was introduced.
            if a.owner.is_nil() && !next.sessions.iter().any(|s| s.uses(a.id)) {
                next.pending_removal.push(a.id);
                false
            } else {
                true
            }
        });
        // Persist a retry list first. A crash between either unlink never restores a broken index.
        self.save(&next)?;
        *work = next;
        self.cleanup(work)
    }

    fn cleanup(&self, work: &mut Workspace) -> Result<()> {
        work.pending_removal.retain(|&id| {
            if work.assets.iter().any(|a| a.id == id) {
                return false;
            }
            [self.path(id), self.thumbnail_path(id)]
                .iter()
                .any(|path| matches!(fs::remove_file(path),Err(e) if e.kind()!=ErrorKind::NotFound))
        });
        self.save(work)?;
        ensure!(
            work.pending_removal.is_empty(),
            "部分图片删除失败，将在下次启动重试"
        );
        Ok(())
    }
}

#[derive(PartialEq)]
pub struct Composition {
    owner: Uuid,
    pub id: Uuid,
    size: [u32; 2],
    background: [u8; 4],
    tiles: Vec<Tile>,
}
impl Composition {
    pub fn render(&self) -> Result<Picture> {
        compose(self.size, self.background, &self.tiles)
    }
}
