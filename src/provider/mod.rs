mod client;
pub(crate) use client::PROVIDER_MARK;

use crate::{image::Expansion, tools::Tool};
use anyhow::{Result, ensure};
pub use client::{Job, generate};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
pub enum Kind {
    OpenAI,
    Grok,
    Compatible,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::OpenAI, Self::Grok, Self::Compatible];
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAI => "OpenAI",
            Self::Grok => "Grok (xAI)",
            Self::Compatible => "OpenAI 兼容",
        }
    }
    pub fn preset(self) -> Provider {
        let (base, model) = match self {
            Self::OpenAI => ("https://api.openai.com/v1", "gpt-image-1"),
            Self::Grok => ("https://api.x.ai/v1", "grok-2-image"),
            Self::Compatible => ("", ""),
        };
        Provider {
            id: Uuid::new_v4(),
            kind: self,
            name: self.label().into(),
            base_url: base.into(),
            api_key: String::new(),
            model: model.into(),
            models: model_names([model]),
        }
    }
}

// Deliberately not Debug. This type belongs only in the local configuration.
#[derive(Clone, Serialize, Deserialize)]
pub struct Provider {
    pub id: Uuid,
    pub kind: Kind,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub models: Vec<String>,
}

// Only a validated address and key are needed to discover models.
pub struct Connection {
    base_url: String,
    api_key: String,
}

fn loopback(url: &Url) -> bool {
    url.host_str().is_some_and(|s| {
        s == "localhost"
            || s.trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    })
}

pub fn normalize_base(raw: &str) -> Result<String> {
    let url = Url::parse(raw.trim()).map_err(|_| anyhow::anyhow!("请填写完整的 Base URL"))?;
    ensure!(
        url.has_host() && (url.scheme() == "https" || (url.scheme() == "http" && loopback(&url))),
        "请使用 HTTPS，本机回环地址可用 HTTP"
    );
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Base URL 不能包含凭据、查询参数或片段"
    );
    let base = url.as_str().trim_end_matches('/');
    let base = base
        .strip_suffix("/images/generations")
        .or_else(|| base.strip_suffix("/images/edits"))
        .unwrap_or(base)
        .trim_end_matches('/');
    Ok(if base.ends_with("/v1") {
        base.to_string()
    } else {
        format!("{base}/v1")
    })
}

fn model_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .map(str::trim)
        .filter(|name| !name.is_empty() && seen.insert(*name))
        .map(str::to_owned)
        .collect()
}

impl Provider {
    pub(crate) fn normalize_models(&mut self) {
        self.model = self.model.trim().into();
        self.models = model_names(self.models.iter().map(String::as_str));
        if self.models.is_empty() && !self.model.is_empty() {
            // Older configurations only stored the active model.
            self.models.push(self.model.clone());
        } else if !self.models.contains(&self.model) {
            self.model = self.models.first().cloned().unwrap_or_default();
        }
    }

    pub fn add_model(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.models.iter().any(|id| id == name) {
            return;
        }
        if self.models.is_empty() {
            self.model = name.into();
        }
        self.models.push(name.into());
    }

    pub fn remove_model(&mut self, name: &str) {
        self.models.retain(|id| id != name);
        if self.model == name {
            self.model = self.models.first().cloned().unwrap_or_default();
        }
    }

    pub fn select_model(&mut self, name: &str) -> Result<()> {
        ensure!(self.models.iter().any(|id| id == name), "请先添加该模型");
        self.model = name.into();
        Ok(())
    }

    pub fn supports_quality(&self) -> bool {
        self.kind != Kind::Grok || self.model == "grok-imagine-image-2.0"
    }

    pub fn validate(&mut self) -> Result<()> {
        self.validate_with(&Providers::default())
    }

    fn validate_with(&mut self, saved: &Providers) -> Result<()> {
        self.name = self.name.trim().into();
        self.normalize_models();
        ensure!(!self.name.is_empty(), "请填写供应商名称");
        ensure!(!self.model.is_empty(), "请至少添加一个图像模型");
        let connection = saved.connection(self.id, &self.base_url, &self.api_key)?;
        self.base_url = connection.base_url;
        self.api_key = connection.api_key;
        Ok(())
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Providers {
    pub items: Vec<Provider>,
    pub default: Option<Uuid>,
}
impl Providers {
    pub fn connection(&self, id: Uuid, base: &str, key: &str) -> Result<Connection> {
        let key = key.trim();
        let (base_url, key) = if key.is_empty() {
            let Some(old) = self
                .items
                .iter()
                .find(|p| p.id == id && !p.api_key.trim().is_empty())
            else {
                anyhow::bail!("请先填写 API Key");
            };
            let base_url = normalize_base(base)?;
            ensure!(
                normalize_base(&old.base_url)? == base_url,
                "已更换服务地址，请重新输入 API Key"
            );
            (base_url, old.api_key.trim())
        } else {
            (normalize_base(base)?, key)
        };
        ensure!(
            key.bytes().all(|b| b.is_ascii_graphic()),
            "请填写有效的 API Key"
        );
        Ok(Connection {
            base_url,
            api_key: key.into(),
        })
    }

    pub fn active(&self) -> Option<&Provider> {
        self.items
            .iter()
            .find(|p| Some(p.id) == self.default)
            .or_else(|| self.items.first())
    }

    pub fn save(&mut self, mut p: Provider, make_default: bool) -> Result<()> {
        p.validate_with(self)?;
        if make_default || self.items.is_empty() {
            self.default = Some(p.id)
        }
        if let Some(old) = self.items.iter_mut().find(|old| old.id == p.id) {
            *old = p;
        } else {
            self.items.push(p)
        }
        Ok(())
    }

    pub fn remove(&mut self, id: Uuid) {
        self.items.retain(|p| p.id != id);
        if self.default == Some(id) {
            self.default = self.items.first().map(|p| p.id)
        }
    }
}

#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    TextToImage,
    ImageToImage,
    ImageEdit,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::TextToImage => "文生图",
            Self::ImageToImage => "图生图",
            Self::ImageEdit => "图片编辑",
        }
    }
}

pub const SIZES: [(&str, &str); 6] = [
    ("自动", "auto"),
    ("1:1", "1024x1024"),
    ("3:2", "1536x1024"),
    ("2:3", "1024x1536"),
    ("图标", "512x512"),
    ("自定", "custom"),
];
pub const QUALITIES: [(&str, &str); 4] = [
    ("自动", "auto"),
    ("低", "low"),
    ("中", "medium"),
    ("高", "high"),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    #[serde(skip)]
    pub mode: Mode,
    pub prompt: String,
    /// Display metadata for a reused tool instruction, independent of the request mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tool: Option<Tool>,
    pub count: u8,
    pub size: String,
    pub custom: String,
    pub quality: String,
    pub moderation: String,
    pub refs: Vec<Uuid>,
    #[serde(skip)]
    pub tool: Option<Tool>,
    pub expansion: Expansion,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            prompt: String::new(),
            prompt_tool: None,
            count: 0,
            size: "auto".into(),
            custom: "1280x768".into(),
            quality: "auto".into(),
            moderation: "auto".into(),
            refs: vec![],
            tool: None,
            expansion: Expansion::default(),
        }
    }
}
pub fn infer_chat_mode(
    has_refs: bool,
    include_current_canvas: bool,
    visible_selection: bool,
) -> Mode {
    if has_refs || (include_current_canvas && visible_selection) {
        Mode::ImageToImage
    } else {
        Mode::TextToImage
    }
}

pub fn infer_image_count_from_prompt(text: &str) -> u8 {
    if text.is_empty() {
        return 1;
    }
    use std::sync::LazyLock;
    static COUNT: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
        r"(?i)(?:^|[^0-9一二两三四五六七八九十])([1-4一二两三四]|\b(?:one|two|three|four))\s*(?:张|幅|个|组|images?\b|pictures?\b|photos?\b|versions?\b|variations?\b|illustrations?\b|icons?\b)"
    ).unwrap()
    });
    if let Some(m) = COUNT.captures(text) {
        match m[1].to_lowercase().as_str() {
            "2" | "二" | "两" | "two" => return 2,
            "3" | "三" | "three" => return 3,
            "4" | "四" | "four" => return 4,
            _ => {}
        }
    }
    if ["多张", "几张", "多幅", "一组", "组图"]
        .iter()
        .any(|s| text.contains(s))
    {
        3
    } else {
        1
    }
}

impl Draft {
    pub fn image_count(&self) -> u8 {
        if (1..=4).contains(&self.count) {
            self.count
        } else {
            infer_image_count_from_prompt(&self.prompt)
        }
    }

    pub fn size_value(&self) -> Result<String> {
        if self.size == "auto" {
            return Ok("auto".into());
        }
        let size = if self.size == "custom" {
            &self.custom
        } else {
            &self.size
        };
        let size = size.replace(['X', '×'], "x");
        let (w, h) = size
            .split_once('x')
            .ok_or_else(|| anyhow::anyhow!("尺寸示例 1280x768"))?;
        let dim = |d: &str| {
            d.trim()
                .parse::<u32>()
                .ok()
                .filter(|n| (16..=8192).contains(n))
        };
        match (dim(w), dim(h)) {
            (Some(w), Some(h)) => Ok(format!("{w}x{h}")),
            _ => anyhow::bail!("宽高须为 16 至 8192 的整数"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_editable_account_defaults() {
        for (kind, base, model) in [
            (Kind::OpenAI, "https://api.openai.com/v1", "gpt-image-1"),
            (Kind::Grok, "https://api.x.ai/v1", "grok-2-image"),
            (Kind::Compatible, "", ""),
        ] {
            let p = kind.preset();
            assert_eq!(p.base_url, base);
            assert_eq!(p.model, model);
        }
    }
    #[test]
    fn editing_models_preserves_the_selection_until_it_is_removed() {
        let mut p = Kind::Compatible.preset();
        p.add_model(" first ");
        p.add_model("second");
        p.add_model("first");
        p.add_model(" ");
        assert_eq!(p.models, ["first", "second"]);
        assert_eq!(p.model, "first");
        p.select_model("second").unwrap();
        assert!(p.select_model("unknown").is_err());
        p.add_model("third");
        p.remove_model("first");
        assert_eq!(p.model, "second");
        p.remove_model("second");
        assert_eq!(p.model, "third");
        p.remove_model("third");
        assert!(p.models.is_empty() && p.model.is_empty());
    }

    #[test]
    fn saved_key_is_reused_only_for_the_same_provider_and_normalized_base() {
        let mut all = Providers::default();
        let mut p = Kind::OpenAI.preset();
        p.base_url = "http://127.0.0.1:9000".into();
        p.api_key = "placeholder".into();
        all.save(p.clone(), true).unwrap();
        p.base_url = "http://127.0.0.1:9000/v1/".into();
        p.api_key.clear();
        all.save(p.clone(), false).unwrap();
        assert!(all.active().unwrap().api_key == "placeholder");
        p.base_url = "http://127.0.0.1:9000/other".into();
        assert!(all.save(p.clone(), false).is_err());
        p.api_key = "replacement-placeholder".into();
        all.save(p.clone(), false).unwrap();
        assert!(all.active().unwrap().api_key == "replacement-placeholder");
        p.id = Uuid::new_v4();
        p.api_key.clear();
        assert!(all.save(p, false).is_err());
    }

    #[test]
    fn default_count_follows_prompt_and_explicit_count_wins() {
        let mut draft = Draft {
            prompt: "做两张".into(),
            ..Draft::default()
        };
        assert_eq!(draft.image_count(), 2);
        draft.count = 1;
        assert_eq!(draft.image_count(), 1);
    }
    #[test]
    fn loopback_is_an_address_and_not_a_domain_prefix() {
        assert!(normalize_base("http://127.2.0.1:8080").is_ok());
        assert!(normalize_base("http://127.0.0.1.example.com").is_err());
    }

    #[test]
    fn canonical_base_retains_gateway_prefix_and_one_version() {
        for s in [
            "https://example.org",
            " https://example.org/v1/ ",
            "https://example.org/v1///",
            "https://example.org/v1/images/edits",
        ] {
            assert_eq!(normalize_base(s).unwrap(), "https://example.org/v1");
        }
        assert_eq!(
            normalize_base("http://127.0.0.1:9000/proxy/").unwrap(),
            "http://127.0.0.1:9000/proxy/v1"
        );
        for s in [
            "",
            "file:///a",
            "https://example.org/?q=1",
            "https://user@example.org",
            "http://example.org",
        ] {
            assert!(normalize_base(s).is_err())
        }
    }

    #[test]
    fn english_counts_are_case_insensitive() {
        for (p, n) in [
            ("TWO pictures", 2),
            ("draw three images", 3),
            ("4 photos", 4),
            ("four variations", 4),
            ("14 images", 1),
        ] {
            assert_eq!(infer_image_count_from_prompt(p), n);
        }
    }
    #[test]
    fn chinese_counts_and_group_fallback() {
        for (p, n) in [
            ("做两张图", 2),
            ("3张", 3),
            ("4 张", 4),
            ("四幅", 4),
            ("一组", 3),
            ("多张", 3),
            ("12 张", 1),
            ("风景", 1),
        ] {
            assert_eq!(infer_image_count_from_prompt(p), n);
        }
    }
    #[test]
    fn credential_fragment_and_non_loopback_are_rejected() {
        for url in [
            "https://user:pass@example.com",
            "https://example.org/#x",
            "http://localhost.example.org",
            "http://192.168.1.1",
            "https://example.org/?",
        ] {
            assert!(normalize_base(url).is_err());
        }
        for url in ["http://[::1]:4444", "http://localhost:8001"] {
            assert!(normalize_base(url).is_ok());
        }
    }
    #[test]
    fn custom_size_validation() {
        let mut d = Draft {
            size: "custom".into(),
            custom: " 720 × 1024".into(),
            ..Default::default()
        };
        assert_eq!(d.size_value().unwrap(), "720x1024");
        d.custom = "0x1000".into();
        assert!(d.size_value().is_err());
    }
}
