//! These exact strings are also found in older workspace.json files.
//! Translate only app-generated status/error slots. Never display arbitrary
//! transport payloads, system error chains or paths from an unknown error.
use super::{Language, Text};

macro_rules! messages {
    ($($zh:literal => $en:literal,)*) => {
        fn known(message: &str, language: Language) -> Option<&'static str> {
            match message {
                $($zh => Some(match language { Language::Zh => $zh, Language::En => $en }),)*
                _ => None,
            }
        }
        #[cfg(test)]
        #[test]
        fn messages_are_localized() {
            for (zh, en) in [$(($zh, $en),)*] {
                assert!(!en.is_empty() && !super::has_han(en), "{zh}");
                assert_eq!(Language::Zh.text().message(zh), zh);
                assert_eq!(Language::En.text().message(zh), en);
            }
        }
    }
}

messages! {
    "请填写完整的 Base URL" => "Enter a complete base URL.",
    "请使用 HTTPS，本机回环地址可用 HTTP" => "Use HTTPS. HTTP is only available on loopback.",
    "Base URL 不能包含凭据、查询参数或片段" => "Remove credentials, query parameters and fragments from the base URL.",
    "请先添加该模型" => "Add this model first.",
    "请填写供应商名称" => "Enter a provider name.",
    "请至少添加一个图像模型" => "Add at least one image model.",
    "请先填写 API Key" => "Enter your API key first.",
    "已更换服务地址，请重新输入 API Key" => "The base URL changed. Enter your API key again.",
    "请填写有效的 API Key" => "Enter a valid API key.",
    "尺寸示例 1280x768" => "Enter a size such as 1280x768.",
    "宽高须为 16 至 8192 的整数" => "Width and height must be integers from 16 to 8192.",
    "请先输入提示词" => "Enter a prompt first.",
    "数量须为 1 至 4" => "Choose 1 to 4 images.",
    "请添加源图或参考图" => "Add a source or reference image.",
    "参考图过多，请减少输入图片" => "Too many references. Remove some images.",
    "拼图仅允许本地合成" => "Collages can only be created locally.",
    "请先标记选区" => "Mark a selection first.",
    "当前 Grok 接口不支持选区蒙版，请更换支持蒙版的供应商" => "This Grok API does not support masks. Switch to a provider that does.",
    "尺寸无效" => "Invalid size.",
    "尺寸超出当前模型范围，请用 16 的倍数，最长边 3840，比例不超过 3:1，总像素 655360 至 8294400" => "Use multiples of 16, a longest side up to 3840, a ratio up to 3:1 and 655,360 to 8,294,400 pixels.",
    "源文件不存在，请重新导入" => "Source file missing. Import it again.",
    "单张图片不能超过 40 MiB" => "Each image must be 40 MiB or smaller.",
    "输入图片总大小超过 80 MiB" => "Input images exceed 80 MiB in total.",
    "转换后的图片总大小超过 80 MiB" => "Converted images exceed 80 MiB in total.",
    "参数无效" => "Invalid parameters.",
    "请检查密钥和模型权限" => "Check the API key and model permissions.",
    "请检查 Base URL 和模型" => "Check the base URL and model.",
    "供应商限流或余额不足" => "Rate limit reached or insufficient balance.",
    "请检查尺寸、输入图片、模型与可选参数" => "Check the size, input images, model and options.",
    "请使用直达地址，不支持跳转" => "Use a direct URL. Redirects are unsupported.",
    "请检查供应商状态" => "Check the provider’s status.",
    "供应商返回的内容过大" => "The provider’s response is too large.",
    "响应读取超时" => "Timed out reading the response.",
    "响应读取中断" => "Response interrupted.",
    "图片地址无效" => "Invalid image URL.",
    "禁止下载本地网络资源" => "Local network downloads are blocked.",
    "图片端口无效" => "Invalid image URL port.",
    "图片地址解析超时" => "Timed out resolving the image address.",
    "图片地址解析失败" => "Could not resolve the image address.",
    "无法初始化图片下载" => "Could not start the image download.",
    "返回图片过大" => "The returned image is too large.",
    "无法解析图片编码" => "Could not decode the image data.",
    "请使用安全的返回图片地址" => "The returned image URL must be secure.",
    "下载图片失败" => "Image download failed.",
    "结果缺少 b64_json 或 url" => "Result is missing b64_json or url.",
    "图片处理已中断" => "Image processing interrupted.",
    "供应商未返回标准的 data 列表" => "The provider did not return a valid data array.",
    "供应商未返回图片" => "The provider returned no images.",
    "无法初始化网络" => "Network initialization failed.",
    "服务地址无效" => "Invalid service URL.",
    "获取模型列表超时" => "Timed out fetching models.",
    "连接失败，请检查网络和供应商设置" => "Connection failed. Check your network and provider settings.",
    "密钥无效或没有获取模型列表的权限" => "Invalid key or no permission to list models.",
    "该地址不支持 /models，请检查 Base URL 或手动添加模型" => "This endpoint does not support /models. Check the base URL or add models manually.",
    "模型列表返回格式不正确" => "Invalid model list format.",
    "请求准备中断" => "Request preparation interrupted.",
    "生成超时" => "Generation timed out.",
    "响应处理中断" => "Response processing interrupted.",

    "请在图片内选择" => "Select a point inside the image.",
    "无法识别边缘" => "Could not detect edges.",
    "选区过于复杂，请调整容差" => "Selection too complex. Adjust the tolerance.",
    "选区与源图尺寸不匹配" => "The selection and source image sizes differ.",
    "选区越界" => "Selection out of bounds.",
    "笔刷数据无效" => "Invalid brush data.",
    "选区为空，请先标记要处理的区域" => "Empty selection. Mark the area to edit.",
    "扩图比例无效" => "Invalid outpaint ratio.",
    "比例与原图相同，请选择四向扩图或其他比例" => "The ratio matches the source. Choose all sides or a different ratio.",
    "比例与扩展方向不符" => "Ratio does not match the expansion direction.",
    "没有可排版的图片" => "No images to arrange.",
    "间距过大，请减小间距" => "Gap too large. Reduce the spacing.",
    "请先添加拼图图片" => "Add images to the collage first.",
    "图层位置或缩放无效" => "Invalid layer position or scale.",
    "图片均在画布外，请重新排版" => "All images are outside the canvas. Rearrange them.",
    "图像过大或无效，最长边 8192 px，最多 2400 万像素" => "Invalid or oversized image. Maximum 8192 px per side and 24 megapixels.",
    "无法识别图片格式" => "Unknown image format.",
    "请使用 PNG、JPEG 或 WebP" => "Use PNG, JPEG or WebP.",
    "图片尺寸无效" => "Invalid image dimensions.",
    "图片内容无效" => "Invalid image content.",
    "转换后的 PNG 超过 40 MiB" => "Converted PNG exceeds 40 MiB.",
    "无法访问图片" => "Could not access the image.",
    "请选择 40 MiB 以内的图片文件" => "Choose an image up to 40 MiB.",
    "请使用 .png、.jpg、.jpeg 或 .webp 后缀" => "Use .png, .jpg, .jpeg or .webp.",
    "导出目录无效" => "Invalid export folder.",
    "无法保存图片" => "Could not save the image.",
    "请填写替换内容" => "Enter the replacement.",
    "请填写原文字和替换文字" => "Enter the original and replacement text.",
    "风格无效" => "Invalid style.",
    "拼图仅在本地合成" => "Collages are created locally.",

    "请先结束当前任务" => "Finish the current task first.",
    "拼图仅支持本地合成" => "Collages are created locally.",
    "请先选择可见图片" => "Select a visible image first.",
    "最多同时运行 5 个任务" => "Up to 5 tasks can run at once.",
    "请先结束当前任务或拼图" => "Finish the current task or collage first.",
    "无法读取本地数据，请检查访问权限" => "Cannot read local data. Check access permissions.",
    "目录不存在" => "Folder does not exist.",
    "损坏文件备份失败，原文件已保留" => "Backup failed. The damaged file has been kept.",
    "发现损坏的本地数据，原文件已备份为 .corrupt 文件，已恢复默认值。" => "Damaged local data was backed up as a .corrupt file. Defaults restored.",
    "无法定位用户配置目录" => "Could not locate the configuration folder.",
    "无法定位用户数据目录" => "Could not locate the data folder.",
    "请先配置供应商" => "Set up a provider first.",
    "请选择供应商" => "Choose a provider.",
    "无法写入用户配置目录" => "Could not write to the configuration folder.",
    "上次运行已中断，请重新提交" => "The last request was interrupted. Submit it again.",
    "上次删除的图片仍有文件待清理，请检查目录权限。" => "Some deleted images still need cleanup. Check folder permissions.",
    "没有可保存的图片" => "No images to save.",
    "图像尺寸无效" => "Invalid image dimensions.",
    "拼图仅在本地完成" => "Collages are created locally.",
    "当前 Grok 接口不支持选区蒙版，请更换供应商" => "This Grok API does not support masks. Switch providers.",
    "请先选择需要处理的区域" => "Select the area to edit first.",
    "目标图层已删除或版本已更改，结果已丢弃" => "The target layer changed or was removed. Result discarded.",
    "保存图片失败，请检查本地空间" => "Could not save images. Check available disk space.",
    "请先进入拼图" => "Open the collage tool first.",
    "排版已更改，请重新完成拼图" => "The layout changed. Finish the collage again.",
    "素材已不存在" => "This image no longer exists.",
    "其他会话、拼图或正在运行的任务仍在使用此素材" => "Another session, collage or running task still uses this image.",
    "部分图片删除失败，将在下次启动重试" => "Some images could not be deleted. Cleanup will retry on startup.",

    "无法打开文件选择器，请检查桌面门户，或拖放图片到画布" => "Cannot open the file picker. Check the desktop portal or drop images on the canvas.",
    "一次最多导入 16 张图片" => "Import up to 16 images at once.",
    "本次导入过大，请分批选择" => "Import too large. Choose smaller batches.",
    "正在导入图片…" => "Importing images…",
    "导入中断" => "Import interrupted.",
    "导出路径无效" => "Invalid export path.",
    "本地目录无效" => "Invalid local folder.",
    "请选择图片库以外的目录" => "Choose a folder outside the library.",
    "已导出图片" => "Image exported.",
    "图片已复制" => "Image copied.",
    "无法复制图片到剪贴板" => "Could not copy the image to the clipboard.",
    "导出任务中断" => "Export interrupted.",
    "无法打开保存对话框，请检查桌面门户" => "Cannot open the save dialog. Check the desktop portal.",
    "生成任务中断" => "Generation interrupted.",
    "无法更新本地记录，请检查存储空间" => "Cannot update local records. Check disk space.",
    "图片不存在" => "Image not found.",
    "拼图中断" => "Collage interrupted.",
    "请先选择图片" => "Select an image first.",
    "选区为空" => "Empty selection.",
    "识别已中断" => "Detection interrupted.",
    "选区损坏，请清空后重试" => "Damaged selection. Clear it and try again.",
    "请先完成或取消拼图" => "Finish or cancel the collage first.",
    "请先结束当前会话的生成任务" => "Wait for this session’s request to finish or cancel it.",
    "图片加载失败" => "Image failed to load.",
    "正在载入图片，请稍后再旋转" => "Wait for the image to load before rotating.",
    "无法旋转预览" => "Could not rotate the preview.",
    "名称不能为空" => "Enter a name.",
    "本机保存失败，请检查可用空间和目录权限" => "Local save failed. Check disk space and folder permissions.",
    "没有符合此方向的比例，请尝试四向扩图" => "No ratio fits this direction. Try all sides.",
    "获取模型列表已中断" => "Model list request interrupted.",
    "请先输入模型名" => "Enter a model name first.",
    "语言设置保存失败，请检查配置目录权限" => "Could not save the language. Check configuration folder permissions.",
    "更新检查中断" => "The update check was interrupted.",
    "连接更新服务器超时" => "The connection to the update server timed out.",
    "当前发布版本缺少更新清单" => "The latest release has no update manifest.",
    "更新服务器拒绝访问" => "The update server denied access.",
    "更新请求过于频繁，请稍后重试" => "Too many update requests. Try again later.",
    "更新信息格式无效" => "The update information is invalid.",
    "无法连接更新服务器" => "Could not reach the update server.",
    "更新服务器返回错误状态" => "The update server returned an error.",
    "读取更新信息失败" => "Could not read the update information.",
    "更新信息过大" => "The update information is too large.",
    "更新地址无效" => "Invalid update address.",
    "新版本没有适用于当前系统的安装包" => "The new version has no package for this system.",
    "新版本没有提供 SHA256SUMS.txt，无法校验" => "The new version has no SHA256SUMS.txt, so it cannot be verified.",
    "SHA256SUMS.txt 中没有该文件的校验值" => "SHA256SUMS.txt has no checksum for this file.",
    "SHA256SUMS.txt 格式无效" => "SHA256SUMS.txt is invalid.",
    "无法写入下载目录" => "Cannot write to the downloads folder.",
    "无法保存已校验的更新文件" => "Could not save the verified update file.",
    "无法读取已下载的更新文件" => "Could not read the downloaded update file.",
    "下载更新失败，请检查网络" => "Update download failed. Check the network.",
    "下载更新失败，服务器返回错误状态" => "Update download failed. The server returned an error.",
    "下载更新中断，请检查网络" => "Update download was interrupted. Check the network.",
    "更新文件过大" => "The update file is too large.",
    "更新文件不完整，请重试" => "The update file is incomplete. Try again.",
    "更新文件校验失败，已删除下载的文件" => "Update checksum mismatch. The downloaded file was deleted.",
    "无法打开文件或文件夹" => "Could not open the file or folder.",
}

impl Text {
    pub fn message(&self, raw: &str) -> String {
        if raw.is_empty() {
            return String::new();
        }
        if let Some(text) = known(raw, self.language) {
            return text.into();
        }
        if let Some(rest) = raw.strip_prefix("HTTP ")
            && let Some(token) = rest.split_whitespace().next()
            && let Ok(status @ 100..=599) = token.parse::<u16>()
        {
            let hint = rest
                .split_once(" · ")
                .map(|(_, msg)| msg)
                .unwrap_or_default();
            // A message the provider returned itself is shown as returned.
            // Unknown stored text without the marker still falls back below.
            if let Some(provider) = hint.strip_prefix(crate::provider::PROVIDER_MARK) {
                let provider = provider.trim();
                if !provider.is_empty() {
                    return format!("HTTP {status} · {provider}");
                }
            }
            let text = known(hint, self.language).unwrap_or_else(|| {
                let fallback = match status {
                    401 | 403 => "请检查密钥和模型权限",
                    404 => "请检查 Base URL 和模型",
                    429 => "供应商限流或余额不足",
                    400 | 422 => "请检查尺寸、输入图片、模型与可选参数",
                    300..=399 => "请使用直达地址，不支持跳转",
                    _ => "请检查供应商状态",
                };
                known(fallback, self.language).unwrap_or(self.unknown_error)
            });
            return format!("HTTP {status} · {text}");
        }
        self.unknown_error.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historical_errors_are_safe_in_both_languages() {
        let en = Language::En.text();
        assert_eq!(
            en.message("HTTP 403 · 密钥无效或没有获取模型列表的权限"),
            "HTTP 403 · Invalid key or no permission to list models."
        );
        assert_eq!(
            en.message("HTTP 429 · 旧的错误"),
            "HTTP 429 · Rate limit reached or insufficient balance."
        );
        assert_eq!(
            en.message("旧错误 · private details"),
            "Unexpected error. Please try again."
        );
        assert_eq!(
            Language::Zh.text().message("unknown error"),
            "发生未知错误，请重试"
        );
    }

    #[test]
    fn provider_messages_are_shown_instead_of_generic_hints() {
        let policy =
            "非常抱歉，该提示可能违反了我们的内容政策。如果你认为此判断有误，请重试或修改提示词。";
        let stored = format!("HTTP 400 · {}{policy}", crate::provider::PROVIDER_MARK);
        for language in [Language::Zh, Language::En] {
            assert_eq!(
                language.text().message(&stored),
                format!("HTTP 400 · {policy}")
            );
        }
        // Without the marker, unknown text still falls back to the generic hint.
        assert_eq!(
            Language::Zh.text().message(&format!("HTTP 400 · {policy}")),
            "HTTP 400 · 请检查尺寸、输入图片、模型与可选参数"
        );
        // Known fixed hints still translate.
        assert_eq!(
            Language::En
                .text()
                .message("HTTP 400 · 请检查尺寸、输入图片、模型与可选参数"),
            "HTTP 400 · Check the size, input images, model and options."
        );
    }
}
