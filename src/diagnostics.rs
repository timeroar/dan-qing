//! Log a fixed description and safe error classes only. Paths, prompts, provider
//! responses, panic payloads and arbitrary error chains may contain private data.
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};
use time::OffsetDateTime;

fn append(dir: &Path, message: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let file = dir.join("errors.log");
    if fs::metadata(&file).is_ok_and(|m| m.len() >= 512 * 1024) {
        let old = dir.join("errors.previous.log");
        if old.exists() {
            fs::remove_file(&old)?;
        }
        fs::rename(&file, old)?;
    }
    let mut out = OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(out, "[{}] {message}", OffsetDateTime::now_utc())
}

fn write(message: &str) {
    if let Some(root) = dirs::data_local_dir()
        && append(&root.join("shadewisp/logs"), message).is_ok()
    {
        return;
    }
    // An unwritable data directory can itself be the startup failure.
    if let Some(home) = dirs::home_dir() {
        let _ = append(&home.join(".shadewisp/logs"), message);
    }
}

pub fn event(message: &'static str) {
    write(message)
}

fn describe(stage: &'static str, error: &anyhow::Error) -> String {
    if let Some(e) = error.downcast_ref::<std::io::Error>() {
        return format!("{stage} ({:?})", e.kind());
    }
    if let Some(e) = error.downcast_ref::<reqwest::Error>()
        && let Some(code) = e.status()
    {
        return format!("{stage} (HTTP {})", code.as_u16());
    }
    // Transport errors intentionally discard the upstream body. Only keep
    // a numeric status from our own "HTTP nnn" message, never the following text.
    let message = error.to_string();
    if let Some(number) = message
        .strip_prefix("HTTP ")
        .and_then(|s| s.split_whitespace().next())
        && let Ok(code @ 100..=599) = number.parse::<u16>()
    {
        return format!("{stage} (HTTP {code})");
    }
    match message.as_str() {
        "生成超时" | "响应读取超时" => format!("{stage} (超时)"),
        "连接失败，请检查网络和供应商设置" => format!("{stage} (连接失败)"),
        _ => stage.into(),
    }
}

pub fn report(stage: &'static str, error: &anyhow::Error) {
    write(&describe(stage, error))
}

pub fn init() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(location) = info.location() {
            let file = Path::new(location.file()).file_name().unwrap_or_default();
            write(&format!(
                "程序异常 · {} 第 {} 行",
                file.to_string_lossy(),
                location.line()
            ));
        } else {
            event("程序异常");
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_output_excludes_arbitrary_error_details() {
        let error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "private path");
        let description = describe(
            "读取失败",
            &anyhow::Error::new(error).context("private data"),
        );
        assert_eq!(description, "读取失败 (PermissionDenied)");
        assert_eq!(
            describe("请求失败", &anyhow::anyhow!("HTTP 429 private data")),
            "请求失败 (HTTP 429)"
        );
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), &description).unwrap();
        append(dir.path(), "导入失败").unwrap();
        let log = fs::read_to_string(dir.path().join("errors.log")).unwrap();
        assert_eq!(log.lines().count(), 2);
        assert!(!log.contains("private"));
    }
}
