use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    Enhance,
    Erase,
    Watermark,
    Cutout,
    Outpaint,
    Collage,
    LocalReplace,
    TextReplace,
    Repair,
    ChangeStyle,
    Redraw,
    Similar,
    LineArt,
}

impl Tool {
    pub const ALL: [Self; 13] = [
        Self::Enhance,
        Self::Erase,
        Self::Watermark,
        Self::Cutout,
        Self::Outpaint,
        Self::Collage,
        Self::LocalReplace,
        Self::TextReplace,
        Self::Repair,
        Self::ChangeStyle,
        Self::Redraw,
        Self::Similar,
        Self::LineArt,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Enhance => "变清晰",
            Self::Erase => "消除",
            Self::Watermark => "去水印",
            Self::Cutout => "抠图",
            Self::Outpaint => "扩图",
            Self::Collage => "拼图",
            Self::LocalReplace => "局部替换",
            Self::TextReplace => "文字替换",
            Self::Repair => "图片修复",
            Self::ChangeStyle => "换风格",
            Self::Redraw => "AI 重绘",
            Self::Similar => "相似图",
            Self::LineArt => "提线稿",
        }
    }

    pub fn brush(self) -> bool {
        matches!(
            self,
            Self::Erase | Self::Watermark | Self::LocalReplace | Self::TextReplace | Self::Repair
        )
    }

    pub fn prompt(self) -> &'static str {
        match self {
            Self::Enhance => "提升细节清晰度，减少噪点和压缩痕迹，保留原有质感、构图与色彩。",
            Self::Erase => "移除标记区域内的物体，按周围纹理、透视和光线自然补全背景。",
            Self::Watermark => "移除画面中的水印，依据相邻像素补足被遮挡的细节，保持其他部分不变。",
            Self::Cutout => "精细提取前景主体，保留发丝、边缘和半透明细节，去除背景并输出透明底。",
            Self::Outpaint => "保留原图，在新增空间中自然延伸场景，使光线、色彩、透视与纹理连续。",
            Self::Collage => "拖动图片排版，完成后在本地合成。",
            Self::LocalReplace => "替换标记区域，匹配原图光线与视角，不改动其余区域。",
            Self::TextReplace => "替换标记区域的文字，保持原字体、字号、颜色、排版与透视。",
            Self::Repair => "修复标记区域的划痕、破损和缺失细节，保留自然纹理，避免过度磨皮。",
            Self::ChangeStyle => "保持主体和构图，根据以下风格重绘画面。",
            Self::Redraw => "按原图构图重新绘制画面，让形体更加准确，增加层次与细节。",
            Self::Similar => "创作一张同主题的新图，延续原图氛围和配色。",
            Self::LineArt => {
                "提取主体轮廓和结构线，输出干净的白底黑色线稿，保留线条粗细变化，去掉阴影。"
            }
        }
    }

    pub fn instruction(
        self,
        style: usize,
        strength: u8,
        original: &str,
        detail: &str,
    ) -> anyhow::Result<String> {
        use anyhow::{Context, ensure};
        let extra = detail.trim();
        let base = self.prompt();
        Ok(match self {
            Self::LocalReplace => {
                ensure!(!extra.is_empty(), "请填写替换内容");
                format!("{base} 替换为「{extra}」。")
            }
            Self::TextReplace => {
                ensure!(
                    !original.trim().is_empty() && !extra.is_empty(),
                    "请填写原文字和替换文字"
                );
                format!("{base} 将「{}」换成「{extra}」。", original.trim())
            }
            Self::ChangeStyle => {
                let (name, prompt) = STYLES.get(style).context("风格无效")?;
                format!("{base} {name}，{prompt}。{extra}")
            }
            Self::Redraw | Self::Similar => {
                let strength = strength.min(100);
                format!(
                    "{base} 创意变化强度 {strength}%，原图相似度 {}%。",
                    100 - strength
                )
            }
            Self::Collage => anyhow::bail!("拼图仅在本地合成"),
            _ => base.into(),
        })
    }
}

pub const STYLES: [(&str, &str); 17] = [
    ("皮克斯", "三维动画电影质感，生动圆润的造型与温暖电影光"),
    ("奇幻卡通", "梦幻配色与柔和描边，充满童趣的故事绘本"),
    ("橡皮泥风", "手作黏土的触感，微缩场景与柔软的阴影"),
    ("吉卜力风", "清透水彩、细腻的手绘场景与自然光"),
    ("宫崎骏风", "繁茂自然与温暖的手绘背景，怀旧电影构图"),
    ("梵高", "富有动势的旋转笔触、厚涂肌理与强烈互补色"),
    ("油画风", "古典油画的多层笔触、明暗对比和真实质感"),
    ("炫彩插画", "高饱和发光色彩与精细的幻想线条"),
    ("浪漫雕塑", "瓷雕般光滑表面，梦幻粉彩与细腻高光"),
    ("野兽派", "大胆简练的形体，强烈的非写实色彩和奔放笔触"),
    ("水神", "水彩的透明晕染与水流形态，柔和神秘"),
    ("童话镇", "童话小镇插画，温暖窗光与精致建筑"),
    ("法式风情", "法式时尚杂志构图，雅致的色彩与柔和日光"),
    ("美式画报", "复古商业画报，明快人像布光、清晰轮廓和细网点"),
    ("复古胶片", "暖色颗粒、柔和高光与怀旧的模拟胶片色调"),
    ("光的气息", "通透高调光线，发光轮廓与轻柔光晕"),
    ("白月光", "银蓝色的朦胧月光与安静的肖像氛围"),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tools_and_selection_groups_match_toolbar() {
        assert_eq!(
            Tool::ALL.map(Tool::label),
            [
                "变清晰",
                "消除",
                "去水印",
                "抠图",
                "扩图",
                "拼图",
                "局部替换",
                "文字替换",
                "图片修复",
                "换风格",
                "AI 重绘",
                "相似图",
                "提线稿"
            ]
        );
        assert_eq!(Tool::ALL.into_iter().filter(|t| t.brush()).count(), 5);
        assert!(Tool::Watermark.brush());
        assert!(Tool::Collage.instruction(0, 0, "", "").is_err());
    }
    #[test]
    fn style_order_and_custom_description() {
        assert_eq!(
            STYLES.map(|s| s.0),
            [
                "皮克斯",
                "奇幻卡通",
                "橡皮泥风",
                "吉卜力风",
                "宫崎骏风",
                "梵高",
                "油画风",
                "炫彩插画",
                "浪漫雕塑",
                "野兽派",
                "水神",
                "童话镇",
                "法式风情",
                "美式画报",
                "复古胶片",
                "光的气息",
                "白月光"
            ]
        );
        let p = Tool::ChangeStyle.instruction(16, 50, "", "逆光").unwrap();
        assert!(p.contains("白月光") && p.contains("逆光"));
    }
    #[test]
    fn precise_strength_and_direct_text_edits() {
        for t in [Tool::Similar, Tool::Redraw] {
            let p = t.instruction(0, 37, "", "").unwrap();
            assert!(p.contains("37%") && p.contains("63%"));
        }
        assert!(Tool::LocalReplace.instruction(0, 0, "", " ").is_err());
        let p = Tool::TextReplace
            .instruction(0, 0, "before", "after")
            .unwrap();
        assert!(p.contains("before") && p.contains("after"));
    }
}
