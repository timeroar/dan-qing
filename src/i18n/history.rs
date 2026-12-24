use super::{Language, Text};
use crate::{
    storage::{Asset, Entry, Session},
    tools::{STYLES, Tool},
};

const EN_STYLES: [(&str, &str); STYLES.len()] = [
    (
        "Pixar",
        "Rounded 3D animation shapes and warm cinematic light",
    ),
    (
        "Fantasy cartoon",
        "Dreamy picture-book colors and soft outlines",
    ),
    (
        "Clay",
        "Handmade clay textures, miniature sets and soft shadows",
    ),
    (
        "Ghibli",
        "Luminous watercolor, detailed hand-drawn scenery and natural light",
    ),
    (
        "Miyazaki",
        "Lush landscapes, warm hand-painted backgrounds and nostalgic film framing",
    ),
    (
        "Van Gogh",
        "Swirling brushwork, thick paint and bold complementary colors",
    ),
    (
        "Oil painting",
        "Layered classical brushwork, dramatic light and realistic texture",
    ),
    (
        "Vivid illustration",
        "Glowing saturated colors and intricate fantasy linework",
    ),
    (
        "Romantic sculpture",
        "Smooth porcelain, dreamy pastels and delicate highlights",
    ),
    (
        "Fauvism",
        "Bold simple shapes, expressive color and loose brushwork",
    ),
    (
        "Water spirit",
        "Transparent watercolor washes and softly flowing forms",
    ),
    (
        "Fairytale town",
        "Illustrated storybook streets, glowing windows and detailed buildings",
    ),
    (
        "French chic",
        "Fashion magazine framing, elegant colors and gentle daylight",
    ),
    (
        "American poster",
        "Vintage poster art with bright portrait lighting, crisp outlines and fine halftones",
    ),
    (
        "Vintage film",
        "Warm grain, soft highlights and nostalgic analog colors",
    ),
    (
        "Luminous",
        "Bright airy light, glowing contours and soft halos",
    ),
    (
        "Moonlight",
        "Hazy silver-blue moonlight and a quiet portrait mood",
    ),
];

fn saved_tool(action: &str) -> Option<Tool> {
    if action == "拼图 · 本地合成" {
        return Some(Tool::Collage);
    }
    // Some pre-release workspaces used a longer spelling for Line Art.
    if action == "提取线稿" {
        return Some(Tool::LineArt);
    }
    Tool::ALL.into_iter().find(|tool| tool.label() == action)
}

impl Text {
    pub fn tool(&self, tool: Tool) -> &'static str {
        if self.language == Language::Zh {
            return tool.label();
        }
        match tool {
            Tool::Enhance => "Enhance",
            Tool::Erase => "Erase",
            Tool::Watermark => "Remove Watermark",
            Tool::Cutout => "Cutout",
            Tool::Outpaint => "Outpaint",
            Tool::Collage => "Collage",
            Tool::LocalReplace => "Local Replace",
            Tool::TextReplace => "Text Replace",
            Tool::Repair => "Repair",
            Tool::ChangeStyle => "Change Style",
            Tool::Redraw => "AI Redraw",
            Tool::Similar => "Similar",
            Tool::LineArt => "Line Art",
        }
    }

    pub fn style(&self, index: usize) -> &'static str {
        match self.language {
            Language::Zh => STYLES[index].0,
            Language::En => EN_STYLES[index].0,
        }
    }

    pub fn style_detail(&self, index: usize) -> &'static str {
        match self.language {
            Language::Zh => STYLES[index].1,
            Language::En => EN_STYLES[index].1,
        }
    }

    pub fn description(&self, tool: Tool) -> &'static str {
        if self.language == Language::Zh {
            return tool.prompt();
        }
        match tool {
            Tool::Enhance => {
                "Sharpen details and reduce noise while keeping the original texture, composition and colors."
            }
            Tool::Erase => {
                "Remove the marked object and fill in the background to match the surrounding light and texture."
            }
            Tool::Watermark => "Remove the watermark and restore the details beneath it.",
            Tool::Cutout => {
                "Isolate the subject on a transparent background, preserving fine edges and hair."
            }
            Tool::Outpaint => "Extend the scene with consistent light, color and perspective.",
            Tool::Collage => "Arrange the images and merge them locally.",
            Tool::LocalReplace => {
                "Replace the selection to match the original light and perspective."
            }
            Tool::TextReplace => {
                "Replace the selected text, matching its typography, color and perspective."
            }
            Tool::Repair => {
                "Restore scratches and missing details while preserving the natural texture."
            }
            Tool::ChangeStyle => "Restyle the image while keeping its subject and composition.",
            Tool::Redraw => {
                "Redraw the scene with the same composition, refining shapes and details."
            }
            Tool::Similar => "Create a new image with the same theme, mood and colors.",
            Tool::LineArt => {
                "Draw clean black outlines on white, keeping varied line weights and removing shadows."
            }
        }
    }

    pub fn caption(&self, tool: Tool) -> &'static str {
        let (zh, en) = match tool {
            Tool::Enhance => ("模糊 → 清晰", "Soft → Sharp"),
            Tool::Erase => ("擦掉遮阳伞，补全沙滩", "Erase the umbrella, fill in sand"),
            Tool::Watermark => ("淡去水印，保留夜景", "Keep the night sky"),
            Tool::Cutout => ("分离耳机，背景透明", "Make the background transparent"),
            Tool::Outpaint => ("从虚线框向外延展", "Extend beyond the frame"),
            Tool::Collage => ("三张图片，自动排版", "Auto-arrange three images"),
            Tool::LocalReplace => ("选区内的杯子换成盆栽", "Swap the mug for a plant"),
            Tool::TextReplace => ("招牌「咖啡」改成「花店」", "Change Café to Florist"),
            Tool::Repair => ("修补老照片的裂痕和缺角", "Restore a cracked photo"),
            Tool::ChangeStyle => ("暖色日落 → 冷调夜景", "Warm sunset → Cool night"),
            Tool::Redraw => ("按草图重绘火箭和星空", "Redraw the rocket and stars"),
            Tool::Similar => ("保留构图，变化花色", "Vary the flower colors"),
            Tool::LineArt => ("彩色原图 → 黑白轮廓", "Color → Black outlines"),
        };
        match self.language {
            Language::Zh => zh,
            Language::En => en,
        }
    }

    pub fn action(&self, action: &str) -> Option<&'static str> {
        match action {
            "" | "文生图" | "图生图" => None,
            "图片编辑" => Some(self.image_edit),
            "拼图 · 本地合成" => Some(self.collage_action),
            _ => saved_tool(action).map(|tool| self.tool(tool)),
        }
    }

    // Only anchored, known templates qualify. In particular, never translate
    // a substring of a user title or the file stem of a new import.
    fn automatic_name(&self, name: &str) -> String {
        let (base, suffix) = match name.rsplit_once(' ') {
            Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                (base, &name[base.len()..])
            }
            _ => (name, ""),
        };
        if self.language == Language::Zh {
            if !suffix.is_empty() && saved_tool(base) == Some(Tool::LineArt) {
                return format!("{}{suffix}", self.tool(Tool::LineArt));
            }
            return name.into();
        }
        let label = match base {
            "新图片" => "New image",
            "未命名" | "未命名会话" => "Untitled",
            "本地图片" => "Local image",
            "本地拼图" => self.local_collage,
            "图层" => "Layer",
            "文生图" => "Text to image",
            "图生图" => "Image to image",
            "图片编辑" => self.image_edit,
            _ if !suffix.is_empty() => match saved_tool(base) {
                Some(tool) => self.tool(tool),
                None => return name.into(),
            },
            _ => return name.into(),
        };
        format!("{label}{suffix}")
    }

    pub fn session_name(&self, session: &Session) -> String {
        if session.custom_name || self.language == Language::Zh {
            return session.name.clone();
        }
        // Legacy workspaces lack a rename flag. Recognize a first-prompt title
        // before trying templates, even when the prompt itself says “图层 1”.
        if let Some(first) = session
            .history
            .iter()
            .find(|e| matches!(e.action.as_str(), "文生图" | "图生图"))
            && session.name == crate::storage::prompt_title(&first.prompt)
        {
            return crate::storage::prompt_title(&self.history_prompt(first));
        }
        self.automatic_name(&session.name)
    }

    pub fn asset_name(&self, asset: &Asset) -> String {
        if asset.imported {
            asset.name.clone()
        } else {
            self.automatic_name(&asset.name)
        }
    }

    pub fn history_prompt(&self, entry: &Entry) -> String {
        self.display_prompt(entry.source_tool(), &entry.prompt)
    }

    /// The saved and transmitted instruction always stays in its original form.
    /// Only render the generated portions in English, keeping user text intact.
    pub fn display_prompt(&self, tool: Option<Tool>, raw: &str) -> String {
        let Some(tool) = tool.filter(|_| self.language == Language::En) else {
            return raw.into();
        };
        if tool == Tool::Collage && raw == "本地拼图" {
            return self.local_collage.into();
        }
        let Some(rest) = raw.strip_prefix(tool.prompt()) else {
            return raw.into();
        };
        let base = self.description(tool);
        match tool {
            Tool::LocalReplace => {
                if let Some(text) = rest
                    .strip_prefix(" 替换为「")
                    .and_then(|s| s.strip_suffix("」。"))
                {
                    return format!("{base} Replace with “{text}”.");
                }
            }
            Tool::TextReplace => {
                if let Some((old, new)) = rest
                    .strip_prefix(" 将「")
                    .and_then(|s| s.strip_suffix("」。"))
                    .and_then(|s| s.split_once("」换成「"))
                {
                    return format!("{base} Change “{old}” to “{new}”.");
                }
            }
            Tool::ChangeStyle => {
                for (index, (name, description)) in STYLES.iter().enumerate() {
                    if let Some(extra) = rest.strip_prefix(&format!(" {name}，{description}。")) {
                        let (style, details) = EN_STYLES[index];
                        return format!("{base} {style}. {details}. {extra}")
                            .trim_end()
                            .into();
                    }
                }
            }
            Tool::Redraw | Tool::Similar => {
                if let Some((strength, similarity)) = rest
                    .strip_prefix(" 创意变化强度 ")
                    .and_then(|s| s.strip_suffix("%。"))
                    .and_then(|s| s.split_once("%，原图相似度 "))
                {
                    return format!("{base} Creativity {strength}%, similarity {similarity}%.");
                }
            }
            Tool::Outpaint => {
                if let Some(ratio) = rest
                    .strip_prefix(" 延展至 ")
                    .and_then(|s| s.strip_suffix("，只填充透明区域。"))
                {
                    return format!("{base} Expand to {ratio}, filling only transparent areas.");
                }
            }
            _ => {}
        }
        base.into()
    }
}

impl Entry {
    pub fn source_tool(&self) -> Option<Tool> {
        self.prompt_tool.or_else(|| saved_tool(&self.action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::has_han;
    use crate::provider::{Kind, QUALITIES, SIZES};

    #[test]
    fn tool_names_captions_styles_and_parameters_are_bilingual() {
        let en = Language::En.text();
        let zh = Language::Zh.text();
        assert_eq!(zh.tool(Tool::LineArt), "提线稿");
        assert_eq!(en.tool(Tool::LineArt), "Line Art");
        assert_eq!(zh.action("提取线稿"), Some("提线稿"));
        assert_eq!(en.action("提取线稿"), Some("Line Art"));
        for tool in Tool::ALL {
            assert_eq!(zh.tool(tool), tool.label());
            assert_eq!(en.action(tool.label()), Some(en.tool(tool)));
            for label in [en.tool(tool), en.caption(tool), en.description(tool)] {
                assert!(!label.is_empty() && !has_han(label), "{label}");
            }
        }
        for (zh_label, _) in SIZES.into_iter().chain(QUALITIES) {
            assert!(!has_han(en.parameter(zh_label)));
        }
        for kind in Kind::ALL {
            assert!(!has_han(en.kind(kind)));
        }
        for (i, (label, _)) in STYLES.iter().enumerate() {
            assert_eq!(zh.style(i), *label);
            assert!(!has_han(en.style(i)));
        }
    }

    #[test]
    fn generated_instructions_keep_user_values_and_localize_only_for_display() {
        let en = Language::En.text();
        let zh = Language::Zh.text();
        for tool in Tool::ALL {
            let mut original = if tool == Tool::Collage {
                "本地拼图".to_string()
            } else {
                tool.instruction(0, 37, "old", "new").unwrap()
            };
            if tool == Tool::Outpaint {
                original.push_str(" 延展至 16:9，只填充透明区域。");
            }
            let translated = en.display_prompt(Some(tool), &original);
            assert!(!has_han(&translated), "{translated}");
            assert_eq!(zh.display_prompt(Some(tool), &original), original);
            assert_eq!(en.display_prompt(None, &original), original);
            match tool {
                Tool::Redraw | Tool::Similar => {
                    assert!(translated.contains("37%") && translated.contains("63%"))
                }
                Tool::Outpaint => assert!(translated.contains("16:9")),
                Tool::TextReplace => {
                    assert!(translated.contains("old") && translated.contains("new"))
                }
                Tool::LocalReplace => assert!(translated.contains("new")),
                _ => {}
            }
        }
        for (i, &(name, details)) in EN_STYLES.iter().enumerate() {
            let raw = Tool::ChangeStyle.instruction(i, 50, "", "逆光").unwrap();
            let display = en.display_prompt(Some(Tool::ChangeStyle), &raw);
            assert!(
                display.contains(name) && display.contains(details) && display.ends_with("逆光")
            );
        }
        let raw = Tool::TextReplace
            .instruction(0, 50, "灯塔", "海岸")
            .unwrap();
        assert!(
            en.display_prompt(Some(Tool::TextReplace), &raw)
                .ends_with("Change “灯塔” to “海岸”.")
        );
    }

    #[test]
    fn legacy_templates_require_exact_names_and_numeric_suffixes() {
        let en = Language::En.text();
        for (name, label) in [
            ("文生图 01", "Text to image 01"),
            ("图生图 01", "Image to image 01"),
            ("图层 1", "Layer 1"),
            ("未命名", "Untitled"),
            ("提线稿 03", "Line Art 03"),
            ("本地拼图", "Local collage"),
            ("新图片", "New image"),
            ("我的文生图 01", "我的文生图 01"),
            ("图层 1 草稿", "图层 1 草稿"),
            ("文生图 02a", "文生图 02a"),
        ] {
            assert_eq!(en.automatic_name(name), label);
        }
    }
}
