//! App-owned strings are selected at render time. Persisted action names,
//! model IDs, prompts and transport errors keep their original wire format.
mod history;
mod messages;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Zh,
    En,
}

impl Language {
    pub fn text(self) -> &'static Text {
        match self {
            Self::Zh => &ZH,
            Self::En => &EN,
        }
    }

    #[cfg(any(not(windows), test))]
    fn from_locales(locales: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        for locale in locales {
            let locale = locale.as_ref().trim();
            if !locale.is_empty() {
                return if locale
                    .get(..2)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("zh"))
                {
                    Self::Zh
                } else {
                    Self::En
                };
            }
        }
        Self::En
    }

    #[cfg(not(windows))]
    pub fn system() -> Self {
        Self::from_locales(
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(|key| std::env::var(key).ok()),
        )
    }

    #[cfg(windows)]
    pub fn system() -> Self {
        // SAFETY: GetUserDefaultUILanguage takes no pointers or handles.
        let lang_id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        // PRIMARYLANGID is the low 10 bits. LANG_CHINESE includes all sublanguages.
        if lang_id & 0x03ff == 0x04 {
            Self::Zh
        } else {
            Self::En
        }
    }
}

// A field cannot be added to one locale without supplying the other.
macro_rules! strings {
    ($($field:ident: $zh:literal, $en:literal;)*) => {
        pub struct Text {
            pub language: Language,
            $(pub $field: &'static str,)*
        }
        static ZH: Text = Text { language: Language::Zh, $($field: $zh,)* };
        static EN: Text = Text { language: Language::En, $($field: $en,)* };
        #[cfg(test)]
        #[test]
        fn all_labels_have_both_languages() {
            $(assert!(!ZH.$field.is_empty());
              assert!(!EN.$field.is_empty() && !has_han(EN.$field), "{}", stringify!($field));)*
        }
    };
}

strings! {
    locale: "zh-CN", "en";
    app: "丹青", "DanQing";
    export_image: "导出图片", "Export image";
    export_file: "丹青.png", "DanQing.png";
    export: "导出", "Export";
    pick_image: "选择 PNG、JPEG 或 WebP 图片", "Choose PNG, JPEG or WebP images";
    close: "关闭", "Close";
    cancel: "取消", "Cancel";
    delete: "删除", "Delete";
    confirm_delete: "确认删除", "Confirm delete";
    download: "下载", "Download";
    scroll_left: "向左滚动", "Scroll left";
    scroll_right: "向右滚动", "Scroll right";
    no_provider: "未配置供应商", "No provider";
    language_label: "语言", "Language";
    settings: "供应商设置", "Provider settings";
    workspace: "返回工作区", "Back to workspace";
    switch_model: "切换模型", "Switch model";
    switch_default: "切换供应商会同步更新默认供应商", "Switching providers also changes the default.";
    future_only: "切换仅对后续任务生效", "Only new requests use this change.";
    providers: "我的供应商", "My providers";
    default: "默认", "Default";
    no_providers: "还没有供应商", "No providers yet";
    provider_help: "填写右侧信息，保存后即可使用。", "Fill in the form and save to start.";
    add_provider: "添加供应商", "Add provider";
    plain_key: "密钥在本机以明文保存", "Keys saved locally as plain text";
    compatible: "OpenAI 兼容", "OpenAI compatible";
    edit_provider: "编辑供应商", "Edit provider";
    new_provider: "新增供应商", "New provider";
    set_default: "设为默认供应商", "Set as default provider";
    api_type: "接口类型", "API type";
    name: "名称", "Name";
    provider_name: "供应商名称", "Provider name";
    base_url: "服务地址 · Base URL", "Base URL";
    url_hint: "请使用 HTTPS 地址。末尾的 /v1 可省略，本机回环支持 HTTP。", "Use HTTPS. The /v1 suffix is optional. HTTP works on loopback only.";
    key: "密钥 · API Key", "API key";
    existing_key: "••••••••   地址不变时，留空保留原密钥", "••••••••   Leave blank to keep the key if the URL is unchanged";
    new_key: "输入供应商提供的密钥", "Enter your provider’s API key";
    no_request: "保存时不会发送请求", "Saving sends no requests";
    save_provider: "保存供应商", "Save provider";
    manual_model: "手动输入模型名，按回车添加", "Type a model name and press Enter";
    models: "图像模型", "Image models";
    no_models: "未返回模型，可手动添加", "No models found. Add one manually.";
    fetching: "获取中…", "Fetching…";
    fetch: "获取模型列表", "Fetch models";
    add: "添加", "Add";
    selected_models: "已选模型", "Selected models";
    save_hint: "保存供应商后生效", "Save provider to apply";
    select_models: "请勾选或手动添加至少一个模型", "Select or add at least one model.";
    current: "当前", "Current";
    use_model: "设为当前", "Use model";
    remove_model: "移除模型", "Remove model";

    manage: "会话管理", "Manage session";
    session_name: "会话名称", "Session name";
    save_name: "保存名称", "Save name";
    delete_session_hint: "将同时删除本会话独占的图片及缩略图", "Images and thumbnails used only here will also be deleted.";
    just_now: "刚刚", "Now";
    processing: "处理中…", "Processing…";
    session_actions: "会话操作", "Session actions";
    as_ref: "设为参考图", "Reference";
    rename: "重命名", "Rename";
    visibility: "显示或隐藏", "Show or hide";
    empty_layers: "导入或生成图片后，图层会显示在这里", "Import or generate images to see layers here.";
    sessions: "图片会话", "Sessions";
    new_session: "+ 新建", "+ New";
    library: "图片库", "Library";
    layers: "图层", "Layers";
    up: "上移", "Up";
    down: "下移", "Down";
    remove: "移除", "Remove";
    back_canvas: "返回画布", "Back to canvas";
    open_canvas: "在画布打开", "Open on canvas";
    delete_forever: "确认永久删除", "Delete forever";
    empty_library: "这里还没有图片。导入或生成后，图片会保存在图库中。", "Your imported and generated images will appear here.";
    all: "全部", "All";
    this_session: "当前会话", "This session";
    previous: "上一页", "Previous page";
    next: "下一页", "Next page";

    add_tiles: "添加拼图图片", "Add images to your collage";
    start: "开始创作", "Start creating";
    collage_hint: "拖入多张图片，在本机完成拼图", "Drop images here to make a collage locally.";
    tool_hint: "请先导入要处理的图片，或从图片库中选择", "Import an image or choose one from the library.";
    start_hint: "拖入图片，或在右侧输入提示词", "Drop an image here or enter a prompt on the right.";
    import_local: "导入本地图片", "Import images";
    browse: "打开图片库", "Open library";
    blank: "空白画布", "Blank canvas";
    canvas_hint: "滚轮缩放  ·  拖动平移  ·  双击预览", "Scroll to zoom  ·  Drag to pan  ·  Double-click to preview";
    hover_hint: "悬停或按 Tab 聚焦工具，预览效果", "Hover or press Tab to preview a tool";
    detecting: "识别中…", "Detecting…";
    zoom_out: "缩小", "Zoom out";
    zoom_in: "放大", "Zoom in";
    fit: "适应画布", "Fit to canvas";
    select: "选择", "Select";
    pan: "平移", "Pan";
    undo: "撤销", "Undo";
    redo: "重做", "Redo";
    preview: "大图预览", "Preview";
    import: "导入图片", "Import";
    load_failed: "原图载入失败，请检查图片文件", "Could not load the original. Check the image file.";
    rotating: "旋转中", "Rotating…";
    rotate: "旋转 90°", "Rotate 90°";

    chat: "AI 修图 Chat", "AI Image Chat";
    welcome: "今天想创作什么？", "What would you like to create?";
    welcome_hint: "输入想法，或添加图片继续修图。", "Describe an idea or add an image to edit.";
    lake: "生成一张清晨山间的湖泊照片", "Alpine sunrise over a lake, photorealistic";
    poster: "画两张极简风格的植物海报", "Design two minimalist botanical posters";
    evening: "把画面改成温暖的傍晚光线", "Give the scene a warm evening glow";
    prompt: "描述你想生成或处理的图片内容", "Describe the image or edit you want";
    failed: "失败", "Failed";
    unknown_error: "发生未知错误，请重试", "Unexpected error. Please try again.";
    cancelled: "已取消 · 迟到结果将被忽略", "Cancelled · Late results will be ignored";
    retry: "复用提示词", "Reuse prompt";
    removed: "本地结果已移除", "Local result removed";
    edit: "修图", "Edit";
    view: "查看", "View";
    reuse: "复用", "Reuse";
    resolution: "分辨率", "Resolution";
    dimensions: "宽 x 高", "Width x height";
    count: "数量", "Count";
    auto: "自动", "Auto";
    custom: "自定", "Custom";
    quality: "质量", "Quality";
    moderation: "内容审核", "Moderation";
    lower: "较低", "Low";
    grok_params: "Grok 按比例出图，不发送审核参数", "Grok uses aspect ratio and omits moderation.";
    current_canvas: "当前画布", "Current canvas";
    reference: "+ 参考图", "+ Reference";
    attach: "+ 引用当前画布", "+ Canvas";
    collapse: "收起参数", "Hide options";
    parameters: "参数设置", "Options";
    busy: "处理中", "Working";
    send: "发送", "Send";
    seconds: "秒", "s";
    local_collage: "本地拼图", "Local collage";
    collage_action: "拼图 · 本地合成", "Collage · Local";
    image_edit: "图片编辑", "Image edit";

    fewer: "收起 ↑", "Less ↑";
    more: "更多 ↓", "More ↓";
    local: "＋ 本地图片", "+ Images";
    composing: "合成中", "Merging…";
    finish_collage: "完成拼图", "Finish collage";
    apply: "确认执行", "Apply";
    grok_mask: "Grok 接口不支持蒙版，请切换供应商", "Grok does not support masks. Switch providers.";
    creativity: "创意强度", "Creativity";
    similarity: "相似度", "Similarity";
    original: "原文字", "Original text";
    replacement: "替换文字", "Replacement text";
    style_hint: "补充自定义风格描述（可选）", "Describe your custom style (optional)";
    replace_hint: "输入替换内容", "Describe the replacement";
    brush: "画笔", "Brush";
    eraser: "橡皮擦", "Eraser";
    wand: "智能选区", "Magic wand";
    detect_background: "识别背景", "Select background";
    add_area: "追加", "Add";
    subtract: "减去", "Subtract";
    invert: "反选", "Invert";
    undo_area: "撤销选区", "Undo selection";
    redo_area: "重做选区", "Redo selection";
    clear: "清空", "Clear";
    brush_size: "笔刷", "Brush size";
    tolerance: "容差", "Tolerance";
    direction: "延展方向", "Direction";
    horizontal: "水平", "Horizontal";
    vertical: "垂直", "Vertical";
    all_sides: "四向", "All sides";
    background: "背景", "Background";
    white: "白", "White";
    black: "黑", "Black";
    transparent: "透明", "Transparent";
    gap: "间距", "Gap";
    grid: "网格对齐", "Grid";
    arrange: "拖动排版 · 拖角缩放 · 左侧调整层级", "Drag to move · Drag corners to resize · Reorder in Layers";
    cafe: "咖 啡", "Café";
    flowers: "花 店", "Florist";
    sample: "样 张", "SAMPLE";
}

impl Text {
    pub fn detail_hint(&self, tool: Option<crate::tools::Tool>) -> &'static str {
        match tool {
            Some(crate::tools::Tool::TextReplace) => self.replacement,
            Some(crate::tools::Tool::ChangeStyle) => self.style_hint,
            _ => self.replace_hint,
        }
    }

    pub fn kind(&self, kind: crate::provider::Kind) -> &'static str {
        match kind {
            crate::provider::Kind::Compatible => self.compatible,
            _ => kind.label(),
        }
    }

    pub fn parameter(&self, value: &'static str) -> &'static str {
        if self.language == Language::Zh {
            return value;
        }
        match value {
            "自动" => self.auto,
            "自定" => self.custom,
            "图标" => "Icon",
            "低" => "Low",
            "中" => "Medium",
            "高" => "High",
            _ => value, // numeric ratios
        }
    }

    pub fn age(&self, secs: u64) -> String {
        let (value, zh, en) = match secs {
            0..60 => return self.just_now.into(),
            60..3600 => (secs / 60, "分钟前", "m"),
            3600..86400 => (secs / 3600, "小时前", "h"),
            _ => (secs / 86400, "天前", "d"),
        };
        match self.language {
            Language::Zh => format!("{value} {zh}"),
            Language::En => format!("{value}{en}"),
        }
    }

    pub fn image_count(&self, auto: bool, n: u8) -> String {
        match self.language {
            Language::Zh => format!("{}{n} 张", if auto { "自动 " } else { "" }),
            Language::En => format!(
                "{n} {}{}",
                if n == 1 { "image" } else { "images" },
                if auto { " (auto)" } else { "" }
            ),
        }
    }

    pub fn waiting(&self, elapsed: u64) -> String {
        match self.language {
            Language::Zh => format!("处理中 · 已等待 {elapsed} 秒"),
            Language::En => format!("Processing · {elapsed} s elapsed"),
        }
    }

    pub fn model_count(&self, n: usize) -> String {
        match self.language {
            Language::Zh => format!("等 {n} 个"),
            Language::En => format!("+{}", n.saturating_sub(1)),
        }
    }

    pub fn model_status(&self, n: usize) -> String {
        match self.language {
            Language::Zh => format!("已获取 {n} 个 · 图像模型优先，勾选添加"),
            Language::En => format!("{n} found · Image models first · Check to add"),
        }
    }
}

#[cfg(test)]
fn has_han(value: &str) -> bool {
    value
        .chars()
        .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
}

#[cfg(test)]
#[test]
fn locale_precedence_and_variants() {
    use Language::*;
    for code in ["zh", "zh_CN.UTF-8", "zh-Hans", "zh_TW", "ZH-hant", "zh-HK"] {
        assert_eq!(Language::from_locales(["", code, "en_US"]), Zh);
        assert_eq!(Language::from_locales(["C", code]), En);
    }
    assert_eq!(Language::from_locales(["", "", ""]), En);
    assert_eq!(Language::from_locales(["ja_JP", "zh"]), En);
}
