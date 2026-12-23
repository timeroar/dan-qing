use super::*;
use crate::{
    provider::{Mode, infer_chat_mode},
    tools::Tool,
};
use std::time::{SystemTime, UNIX_EPOCH};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub sessions: Vec<Session>,
    pub active: usize,
    pub assets: Vec<Asset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) pending_removal: Vec<Uuid>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            sessions: vec![Session::new()],
            active: 0,
            assets: vec![],
            pending_removal: vec![],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Asset {
    pub id: Uuid,
    pub owner: Uuid,
    pub name: String,
    /// Imported filenames are user content, even when they look generated.
    #[serde(default)]
    pub imported: bool,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Snapshot {
    pub asset: Uuid,
    pub offset: [f32; 2],
    pub scale: f32,
}

fn unit() -> f32 {
    1.
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Layer {
    pub id: Uuid,
    #[serde(default)]
    pub asset: Uuid,
    pub offset: [f32; 2],
    #[serde(default = "unit")]
    pub scale: f32,
    pub visible: bool,
    #[serde(default)]
    pub undo: Vec<Snapshot>,
    #[serde(default)]
    pub redo: Vec<Snapshot>,
}

impl Layer {
    fn new(asset: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            asset,
            offset: [0.; 2],
            scale: 1.,
            visible: true,
            undo: vec![],
            redo: vec![],
        }
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            asset: self.asset,
            offset: self.offset,
            scale: self.scale,
        }
    }
    fn restore(&mut self, v: Snapshot) {
        self.asset = v.asset;
        self.offset = v.offset;
        self.scale = v.scale;
    }
    fn replace(&mut self, asset: Uuid) {
        self.undo.push(self.snapshot());
        self.redo.clear();
        self.asset = asset;
    }
    fn step(&mut self, redo: bool) -> bool {
        let before = self.snapshot();
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(v) = from.pop() else { return false };
        to.push(before);
        self.restore(v);
        true
    }
    fn uses(&self, id: Uuid) -> bool {
        self.asset == id || self.undo.iter().chain(&self.redo).any(|s| s.asset == id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Status {
    #[serde(alias = "generating", alias = "Generating", alias = "running")]
    Running,
    Done,
    Cancelled,
    Failed(String),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default = "Uuid::new_v4")]
    pub request_id: Uuid,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_tool: Option<Tool>,
    pub action: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub refs: Vec<Uuid>,
    pub results: Vec<Uuid>,
    pub status: Status,
    #[serde(default)]
    pub elapsed_ms: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Layout {
    pub id: Uuid,
    pub size: [u32; 2],
    pub background: [u8; 4],
    pub gap: u32,
    pub(super) layers: Vec<Layer>,
    selected: Option<Uuid>,
    selection: Selection,
    include: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub custom_name: bool,
    pub draft: Draft,
    pub layers: Vec<Layer>,
    pub selected: Option<Uuid>,
    #[serde(default)]
    pub selection: Selection,
    pub history: Vec<Entry>,
    #[serde(default = "enabled")]
    pub include_current_canvas: bool,
    #[serde(default = "now")]
    pub updated: u64,
    #[serde(default)]
    pub layout: Option<Layout>,
}

fn enabled() -> bool {
    true
}

impl Session {
    fn new() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "新图片".into(),
            custom_name: false,
            draft: Draft::default(),
            layers: vec![],
            selected: None,
            selection: Selection::default(),
            history: vec![],
            include_current_canvas: false,
            updated: now(),
            layout: None,
        }
    }
    pub fn rename(&mut self, name: String) {
        self.name = name;
        self.custom_name = true;
    }

    pub fn selected_layer(&self) -> Option<&Layer> {
        self.layers
            .iter()
            .find(|l| Some(l.id) == self.selected && l.visible)
    }
    pub fn selected_mut(&mut self) -> Option<&mut Layer> {
        self.layers
            .iter_mut()
            .find(|l| Some(l.id) == self.selected && l.visible)
    }
    pub fn running(&self) -> Option<Uuid> {
        self.history
            .iter()
            .find(|e| e.status == Status::Running)
            .map(|e| e.request_id)
    }
    pub fn open(&mut self, asset: Uuid) {
        let layer = Layer::new(asset);
        let id = layer.id;
        self.layers.push(layer);
        self.select(Some(id));
        self.updated = now();
    }
    pub fn focus(&mut self, asset: Uuid) {
        let target = self
            .layers
            .iter()
            .rev()
            .find(|l| l.asset == asset)
            .map(|l| l.id);
        for l in &mut self.layers {
            l.visible = Some(l.id) == target;
        }
        if target.is_some() {
            self.select(target);
            self.include_current_canvas = true;
        } else {
            self.open(asset)
        }
    }
    pub fn select(&mut self, id: Option<Uuid>) {
        let next = id.filter(|id| self.layers.iter().any(|l| l.visible && l.id == *id));
        if self.selected != next {
            self.selection = Selection::default();
            self.selected = next;
            self.include_current_canvas = next.is_some();
        } else if next.is_none() {
            self.include_current_canvas = false;
            self.selection = Selection::default();
        }
    }
    pub fn repair_selection(&mut self) {
        if self.selected_layer().is_none() {
            self.select(self.layers.iter().rev().find(|l| l.visible).map(|l| l.id));
        }
    }
    pub fn toggle_visibility(&mut self, id: Uuid) {
        if let Some(l) = self.layers.iter_mut().find(|l| l.id == id) {
            l.visible = !l.visible;
            self.repair_selection();
        }
    }
    pub fn remove_layer(&mut self, id: Uuid) {
        self.layers.retain(|l| l.id != id);
        self.repair_selection();
    }
    pub fn reorder(&mut self, delta: isize) {
        if let Some(i) = self.layers.iter().position(|l| Some(l.id) == self.selected) {
            let j = i.saturating_add_signed(delta).min(self.layers.len() - 1);
            self.layers.swap(i, j);
        }
    }
    pub fn step_layer(&mut self, redo: bool) {
        if self.layout.is_none() && self.selected_mut().is_some_and(|l| l.step(redo)) {
            self.selection = Selection::default();
            self.include_current_canvas = true;
            self.updated = now();
        }
    }
    pub fn add_ref(&mut self, id: Uuid) {
        if !self.draft.refs.contains(&id) {
            self.draft.refs.push(id)
        }
    }
    pub fn uses(&self, id: Uuid) -> bool {
        self.draft.refs.contains(&id)
            || self.layers.iter().any(|l| l.uses(id))
            || self
                .layout
                .as_ref()
                .is_some_and(|c| c.layers.iter().any(|l| l.uses(id)))
            || self
                .history
                .iter()
                .any(|e| e.results.contains(&id) || e.refs.contains(&id))
    }
    pub fn begin_collage(&mut self) -> Result<()> {
        ensure!(
            self.running().is_none() && self.layout.is_none(),
            "请先结束当前任务"
        );
        self.layout = Some(Layout {
            id: Uuid::new_v4(),
            size: [2048, 1536],
            background: [255; 4],
            gap: 16,
            layers: self.layers.clone(),
            selected: self.selected,
            selection: std::mem::take(&mut self.selection),
            include: self.include_current_canvas,
        });
        self.layers.retain(|l| l.visible);
        Ok(())
    }
    pub fn cancel_collage(&mut self) {
        if let Some(old) = self.layout.take() {
            self.layers = old.layers;
            self.selected = old.selected;
            self.selection = old.selection;
            self.include_current_canvas = old.include;
            self.repair_selection();
        }
    }
    pub(super) fn apply_collage(&mut self, asset: Uuid, elapsed_ms: u64) {
        let refs = self
            .layers
            .iter()
            .filter(|l| l.visible)
            .map(|l| l.asset)
            .collect();
        self.cancel_collage();
        if let Some(layer) = self.selected_mut() {
            layer.replace(asset);
            layer.scale = 1.;
            layer.offset = [0.; 2];
        }
        self.focus(asset);
        self.selection = Selection::default();
        self.updated = now();
        self.history.push(Entry {
            request_id: Uuid::new_v4(),
            prompt: "本地拼图".into(),
            prompt_tool: Some(Tool::Collage),
            action: "拼图 · 本地合成".into(),
            mode: Mode::ImageEdit,
            refs,
            results: vec![asset],
            status: Status::Done,
            elapsed_ms,
        });
    }
    pub(super) fn forget(&mut self, id: Uuid) {
        self.layers.retain(|l| l.asset != id);
        for layer in &mut self.layers {
            layer.undo.retain(|v| v.asset != id);
            layer.redo.retain(|v| v.asset != id);
        }
        self.draft.refs.retain(|r| *r != id);
        for e in &mut self.history {
            e.refs.retain(|r| *r != id);
            e.results.retain(|r| *r != id);
        }
        self.repair_selection();
    }
}

/// An opaque receipt is valid only while this exact message is running.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ticket {
    pub session_id: Uuid,
    pub request_id: Uuid,
    pub target_layer_id: Option<Uuid>,
    pub(super) source: Option<Uuid>,
}

pub(crate) fn prompt_title(prompt: &str) -> String {
    prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(14)
        .collect()
}

impl Workspace {
    pub fn current(&self) -> &Session {
        &self.sessions[self.active]
    }
    pub fn current_mut(&mut self) -> &mut Session {
        &mut self.sessions[self.active]
    }
    pub fn asset(&self, id: Uuid) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|a| a.id == id && a.w > 0 && a.h > 0)
    }
    pub fn selected(&self) -> Option<&Asset> {
        self.asset(self.current().selected_layer()?.asset)
    }
    pub fn new_session(&mut self) {
        self.sessions.insert(0, Session::new());
        self.active = 0
    }
    pub fn chat_draft(&self) -> Draft {
        let s = self.current();
        let mut d = s.draft.clone();
        d.refs.retain(|id| self.asset(*id).is_some());
        let source = self.selected();
        d.mode = infer_chat_mode(
            !d.refs.is_empty(),
            s.include_current_canvas,
            source.is_some(),
        );
        if s.include_current_canvas
            && let Some(a) = source
        {
            d.refs.retain(|r| *r != a.id);
            d.refs.insert(0, a.id);
        }
        d.count = d.image_count();
        d.tool = None;
        d
    }
    pub fn start_chat(&mut self) -> Result<Ticket> {
        let draft = self.chat_draft();
        let ticket = self.start(&draft)?;
        self.current_mut().draft.prompt.clear();
        self.current_mut().draft.prompt_tool = None;
        Ok(ticket)
    }
    pub fn start_tool(&mut self, tool: Tool, prompt: String) -> Result<Ticket> {
        ensure!(tool != Tool::Collage, "拼图仅支持本地合成");
        let source = self.selected().context("请先选择可见图片")?.id;
        self.start(&Draft {
            tool: Some(tool),
            mode: Mode::ImageEdit,
            refs: vec![source],
            prompt,
            count: 1,
            ..Default::default()
        })
    }
    fn start(&mut self, d: &Draft) -> Result<Ticket> {
        ensure!(!d.prompt.trim().is_empty(), "请先输入提示词");
        ensure!(
            self.sessions
                .iter()
                .filter(|s| s.running().is_some())
                .count()
                < 5,
            "最多同时运行 5 个任务"
        );
        let s = self.current_mut();
        ensure!(
            s.running().is_none() && s.layout.is_none(),
            "请先结束当前任务或拼图"
        );
        let target = d.tool.and_then(|_| s.selected_layer());
        let ticket = Ticket {
            session_id: s.id,
            request_id: Uuid::new_v4(),
            target_layer_id: target.map(|l| l.id),
            source: target.map(|l| l.asset),
        };
        if d.tool.is_none()
            && !s.custom_name
            && s.name == "新图片"
            && s.history.iter().all(|e| e.mode == Mode::ImageEdit)
        {
            s.custom_name = d.prompt_tool.is_none();
            s.name = prompt_title(&d.prompt);
        }
        s.updated = now();
        s.history.push(Entry {
            request_id: ticket.request_id,
            prompt: d.prompt.clone(),
            prompt_tool: d.tool.or(d.prompt_tool),
            action: d.tool.map_or(d.mode.label(), Tool::label).into(),
            mode: d.mode,
            refs: d.refs.clone(),
            results: vec![],
            status: Status::Running,
            elapsed_ms: 0,
        });
        Ok(ticket)
    }
    pub(super) fn locate(&self, t: Ticket) -> Option<(usize, usize)> {
        let i = self.sessions.iter().position(|s| s.id == t.session_id)?;
        let j = self.sessions[i]
            .history
            .iter()
            .position(|e| e.request_id == t.request_id && e.status == Status::Running)?;
        Some((i, j))
    }
    pub fn cancel(&mut self, t: Ticket) -> bool {
        if let Some((i, j)) = self.locate(t) {
            self.sessions[i].history[j].status = Status::Cancelled;
            true
        } else {
            false
        }
    }
    pub(super) fn apply(&mut self, t: Ticket, ids: Vec<Uuid>, status: Status, elapsed: u64) {
        let Some((i, j)) = self.locate(t) else { return };
        let s = &mut self.sessions[i];
        if let Some(&asset) = ids.first() {
            if let Some(id) = t.target_layer_id {
                if let Some(layer) = s.layers.iter_mut().find(|l| l.id == id) {
                    layer.replace(asset);
                    if s.selected == Some(id) {
                        s.selection = Selection::default();
                        s.include_current_canvas = true;
                    }
                }
            } else {
                s.focus(asset);
            }
        }
        s.updated = now();
        let e = &mut s.history[j];
        e.status = status;
        e.results = ids;
        e.elapsed_ms = elapsed;
    }
}
