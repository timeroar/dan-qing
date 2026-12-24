//! Browser deep-link import for relay / provider settings.
//!
//! URL format:
//! trdanqing://import?base_url=<urlencoded>&api_key=<urlencoded>&name=<urlencoded>&model=<urlencoded>&kind=<openai|grok|compatible>
//!
//! base_url and api_key are required. kind defaults to compatible.
//! name defaults from the kind. model is optional; when omitted a kind
//! preset (or "default" for Compatible) is used so existing validation can run.
//!
//! Nothing is written until the UI confirms. See docs/protocol.md.

use crate::provider::{Kind, Provider, Providers};
use anyhow::{Result, bail, ensure};
use reqwest::Url;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const SCHEME: &str = "trdanqing";
pub const IMPORT_HOST: &str = "import";

const LOCK_FILE: &str = "instance.lock";
const PENDING_FILE: &str = "pending-protocol-url";

/// Parsed import request. Deliberately not Debug — it carries an API key.
#[derive(Clone)]
pub struct ImportRequest {
    pub kind: Kind,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

impl ImportRequest {
    pub fn into_provider(self) -> Provider {
        let model = self.model;
        Provider {
            id: Uuid::new_v4(),
            kind: self.kind,
            name: self.name,
            base_url: self.base_url,
            api_key: self.api_key,
            models: if model.is_empty() {
                Vec::new()
            } else {
                vec![model.clone()]
            },
            model,
        }
    }
}

/// Mask an API key for UI display. Never returns the full secret.
pub fn mask_api_key(key: &str) -> String {
    let key = key.trim();
    if key.is_empty() {
        return "••••••••".into();
    }
    let chars: Vec<char> = key.chars().collect();
    let n = chars.len();
    if n <= 4 {
        return "•".repeat(n.max(4));
    }
    if n <= 8 {
        let head: String = chars.iter().take(1).collect();
        let tail: String = chars.iter().skip(n - 1).collect();
        return format!("{head}{}{tail}", "•".repeat(n - 2));
    }
    let head: String = chars.iter().take(2).collect();
    let tail: String = chars.iter().skip(n - 2).collect();
    format!("{head}{}{tail}", "•".repeat((n - 4).clamp(4, 16)))
}

fn parse_kind(raw: &str) -> Result<Kind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "compatible" | "openai-compatible" | "openai_compatible" => Ok(Kind::Compatible),
        "openai" => Ok(Kind::OpenAI),
        "grok" | "xai" => Ok(Kind::Grok),
        other => bail!("不支持的接口类型: {other}"),
    }
}

fn default_name(kind: Kind) -> String {
    match kind {
        Kind::OpenAI => "OpenAI".into(),
        Kind::Grok => "Grok (xAI)".into(),
        Kind::Compatible => "Relay".into(),
    }
}

fn default_model(kind: Kind) -> String {
    let preset = kind.preset().model;
    if preset.is_empty() {
        "default".into()
    } else {
        preset
    }
}

/// Parse a trdanqing:// import URL. Does not write configuration.
pub fn parse_import_url(raw: &str) -> Result<ImportRequest> {
    let raw = raw.trim();
    ensure!(!raw.is_empty(), "协议地址为空");
    let url = Url::parse(raw).map_err(|_| anyhow::anyhow!("无法解析协议地址"))?;
    ensure!(
        url.scheme().eq_ignore_ascii_case(SCHEME),
        "协议方案必须是 {SCHEME}://"
    );
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let path = url.path().trim_matches('/').to_ascii_lowercase();
    ensure!(
        host == IMPORT_HOST || path == IMPORT_HOST,
        "仅支持 {SCHEME}://{IMPORT_HOST}?…"
    );

    let mut base_url = None;
    let mut api_key = None;
    let mut name = None;
    let mut model = None;
    let mut kind_raw = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "base_url" => base_url = Some(value.into_owned()),
            "api_key" => api_key = Some(value.into_owned()),
            "name" => name = Some(value.into_owned()),
            "model" => model = Some(value.into_owned()),
            "kind" => kind_raw = Some(value.into_owned()),
            _ => {}
        }
    }

    let base_url = base_url.unwrap_or_default();
    let api_key = api_key.unwrap_or_default();
    ensure!(!base_url.trim().is_empty(), "缺少 base_url");
    ensure!(!api_key.trim().is_empty(), "缺少 api_key");

    let kind = parse_kind(kind_raw.as_deref().unwrap_or(""))?;
    let name = name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_name(kind));
    let model = model
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_model(kind));

    Ok(ImportRequest {
        kind,
        name,
        base_url,
        api_key,
        model,
    })
}

/// Find the first trdanqing:// argument in process args (skipping argv0).
pub fn url_from_args<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let prefix = format!("{SCHEME}://");
    args.into_iter()
        .skip(1)
        .map(|s| s.as_ref().trim().to_owned())
        .find(|s| s.to_ascii_lowercase().starts_with(&prefix))
}

/// Apply an import only after an explicit accept. Cancel leaves providers unchanged.
pub fn apply_import(
    providers: &mut Providers,
    request: ImportRequest,
    accept: bool,
) -> Result<bool> {
    if !accept {
        return Ok(false);
    }
    let make_default = providers.items.is_empty();
    providers.save(request.into_provider(), make_default)?;
    Ok(true)
}

/// Holds the primary-instance lock file so a second process can hand off URLs.
pub struct InstanceLock {
    path: PathBuf,
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        let output = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output();
        match output {
            Ok(out) => String::from_utf8_lossy(&out.stdout).contains(&pid.to_string()),
            Err(_) => true,
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        false
    }
}

fn read_lock_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Try to become the primary instance.
///
/// If another live primary holds the lock and url is present, forward the URL
/// and return Ok(None) (caller should exit). If another primary holds the lock
/// and there is no URL, return Ok(None) without forwarding — caller may still
/// start a secondary window.
pub fn claim_primary(config_dir: &Path, url: Option<&str>) -> Result<Option<InstanceLock>> {
    fs::create_dir_all(config_dir)?;
    let lock_path = config_dir.join(LOCK_FILE);
    if lock_path.exists() {
        if let Some(pid) = read_lock_pid(&lock_path)
            && pid != std::process::id()
            && pid_alive(pid)
        {
            if let Some(url) = url {
                write_pending_url(config_dir, url)?;
            }
            return Ok(None);
        }
        let _ = fs::remove_file(&lock_path);
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)?;
    writeln!(file, "{}", std::process::id())?;
    let _ = file.sync_all();
    drop(file);
    Ok(Some(InstanceLock { path: lock_path }))
}

pub fn write_pending_url(config_dir: &Path, url: &str) -> Result<()> {
    fs::create_dir_all(config_dir)?;
    let path = config_dir.join(PENDING_FILE);
    let tmp = config_dir.join(format!("{PENDING_FILE}.tmp"));
    // The pending URL contains the API key. Keep it owner-only, like providers.json.
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        file.write_all(url.trim().as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Take a pending URL left by a secondary process, if any.
pub fn take_pending_url(config_dir: &Path) -> Option<String> {
    let path = config_dir.join(PENDING_FILE);
    let raw = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    let raw = raw.trim().to_owned();
    if raw.is_empty() { None } else { Some(raw) }
}

/// Redact secrets from a URL for logs / error messages.
pub fn redact_url(raw: &str) -> String {
    let Ok(mut url) = Url::parse(raw.trim()) else {
        return format!("{SCHEME}://…");
    };
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| {
            let value = if k == "api_key" {
                mask_api_key(&v)
            } else {
                v.into_owned()
            };
            (k.into_owned(), value)
        })
        .collect();
    url.set_query(None);
    if pairs.is_empty() {
        return url.to_string();
    }
    let q = pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={}", encode_query_component(&v)))
        .collect::<Vec<_>>()
        .join("&");
    let base = url.as_str().trim_end_matches('?');
    format!("{base}?{q}")
}

fn encode_query_component(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' | '•' => c.to_string(),
            _ => {
                let mut buf = [0u8; 4];
                let encoded = c.encode_utf8(&mut buf);
                encoded
                    .bytes()
                    .map(|b| format!("%{b:02X}"))
                    .collect::<String>()
            }
        })
        .collect()
}

/// Register trdanqing:// for the current user when running a portable build.
/// Installers register the scheme themselves; this is best-effort and needs no admin.
pub fn ensure_user_protocol_handler() {
    let _ = register_user_protocol_handler();
}

fn protocol_executable(exe: PathBuf) -> PathBuf {
    // Windows canonicalize adds a verbatim prefix that ShellExecute rejects.
    #[cfg(not(windows))]
    let exe = exe.canonicalize().unwrap_or(exe);
    exe
}

fn register_user_protocol_handler() -> Result<()> {
    let exe = protocol_executable(std::env::current_exe()?);
    let exe = exe.to_string_lossy().into_owned();

    #[cfg(target_os = "windows")]
    {
        register_windows_hkcu(&exe)?;
    }
    #[cfg(target_os = "linux")]
    {
        register_linux_xdg(&exe)?;
    }
    #[cfg(target_os = "macos")]
    {
        // .app bundles declare CFBundleURLTypes. A raw portable binary without a
        // bundle cannot reliably claim the scheme for the current user.
        let _ = exe;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn register_windows_hkcu(exe: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let command = format!("\"{exe}\" \"%1\"");
    Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Classes\trdanqing",
            "/ve",
            "/d",
            "URL:DanQing Protocol",
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()?;
    Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Classes\trdanqing",
            "/v",
            "URL Protocol",
            "/d",
            "",
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()?;
    Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Classes\trdanqing\shell\open\command",
            "/ve",
            "/d",
            &command,
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn register_linux_xdg(exe: &str) -> Result<()> {
    let apps = dirs::data_local_dir()
        .map(|p| p.join("applications"))
        .ok_or_else(|| anyhow::anyhow!("无法定位用户数据目录"))?;
    fs::create_dir_all(&apps)?;
    let desktop = apps.join("danqing-trdanqing.desktop");
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=DanQing\nName[zh]=丹青\nExec=\"{exe}\" %u\nIcon=danqing-final\nTerminal=false\nNoDisplay=true\nCategories=Graphics;\nMimeType=x-scheme-handler/trdanqing;\n"
    );
    fs::write(&desktop, body)?;
    let _ = std::process::Command::new("xdg-mime")
        .args([
            "default",
            "danqing-trdanqing.desktop",
            "x-scheme-handler/trdanqing",
        ])
        .status();
    let _ = std::process::Command::new("update-desktop-database")
        .arg(&apps)
        .status();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());

    #[cfg(windows)]
    #[test]
    fn shell_registration_preserves_normal_windows_path() {
        let exe = std::env::current_exe().unwrap();
        let registered = protocol_executable(exe.clone());
        assert_eq!(registered.as_os_str(), exe.as_os_str());
        assert!(!registered.to_string_lossy().starts_with(r"\\?\"));
    }

    #[test]
    fn parses_full_url() {
        let req = parse_import_url(
            "trdanqing://import?base_url=https%3A%2F%2Frelay.example%2Fv1&api_key=sk-secret-value&name=My%20Relay&model=flux&kind=compatible",
        )
        .unwrap();
        assert_eq!(req.base_url, "https://relay.example/v1");
        assert_eq!(req.api_key, "sk-secret-value");
        assert_eq!(req.name, "My Relay");
        assert_eq!(req.model, "flux");
        assert_eq!(req.kind, Kind::Compatible);
    }

    #[test]
    fn defaults_kind_name_and_model() {
        let req = parse_import_url(
            "trdanqing://import?base_url=https://relay.example/v1&api_key=secret-key-1234",
        )
        .unwrap();
        assert_eq!(req.kind, Kind::Compatible);
        assert_eq!(req.name, "Relay");
        assert_eq!(req.model, "default");
    }

    #[test]
    fn openai_kind_default_model() {
        let req = parse_import_url(
            "trdanqing://import?base_url=https://api.openai.com/v1&api_key=sk-test-key&kind=openai",
        )
        .unwrap();
        assert_eq!(req.kind, Kind::OpenAI);
        assert_eq!(req.model, "gpt-image-1");
        assert_eq!(req.name, "OpenAI");
    }

    #[test]
    fn rejects_wrong_scheme_and_missing_fields() {
        assert!(parse_import_url("https://example.com").is_err());
        assert!(parse_import_url("trdanqing://other?base_url=https://x&api_key=y").is_err());
        assert!(parse_import_url("trdanqing://import?api_key=y").is_err());
        assert!(parse_import_url("trdanqing://import?base_url=https://x").is_err());
        assert!(
            parse_import_url("trdanqing://import?base_url=https://x&api_key=y&kind=nope").is_err()
        );
    }

    #[test]
    fn masks_key_and_never_equals_secret() {
        let secret = "sk-abcdefghijklmnopqrstuvwxyz";
        let masked = mask_api_key(secret);
        assert!(!masked.contains("abcdefghijklmn"));
        assert!(masked.starts_with("sk"));
        assert!(masked.ends_with("yz"));
        assert!(masked.contains('•'));
        assert_ne!(masked, secret);
        assert!(
            !redact_url(&format!(
                "trdanqing://import?base_url=https://x&api_key={secret}"
            ))
            .contains(secret)
        );
    }

    #[test]
    fn cancel_does_not_save() {
        let mut providers = Providers::default();
        let req = parse_import_url(
            "trdanqing://import?base_url=https://relay.example/v1&api_key=secret-key-1234&model=m1",
        )
        .unwrap();
        assert!(!apply_import(&mut providers, req, false).unwrap());
        assert!(providers.items.is_empty());
    }

    #[test]
    fn accept_saves_provider() {
        let mut providers = Providers::default();
        let req = parse_import_url(
            "trdanqing://import?base_url=https://relay.example/v1&api_key=secret-key-1234&model=m1&name=N",
        )
        .unwrap();
        assert!(apply_import(&mut providers, req, true).unwrap());
        assert_eq!(providers.items.len(), 1);
        assert_eq!(providers.items[0].name, "N");
        assert_eq!(providers.items[0].model, "m1");
        assert_eq!(providers.items[0].api_key, "secret-key-1234");
        assert_eq!(providers.default, Some(providers.items[0].id));
    }

    #[test]
    fn accept_rejects_invalid_base_without_writing() {
        let mut providers = Providers::default();
        let req = ImportRequest {
            kind: Kind::Compatible,
            name: "Bad".into(),
            base_url: "http://evil.example/v1".into(),
            api_key: "secret-key-1234".into(),
            model: "m".into(),
        };
        assert!(apply_import(&mut providers, req, true).is_err());
        assert!(providers.items.is_empty());
    }

    #[test]
    fn url_from_args_picks_protocol() {
        let url = url_from_args([
            "danqing".to_string(),
            "--flag".to_string(),
            "trdanqing://import?base_url=https://x&api_key=y".to_string(),
        ]);
        assert!(url.unwrap().starts_with("trdanqing://"));
    }

    #[test]
    fn pending_url_roundtrip() {
        let _g = LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        write_pending_url(
            dir.path(),
            "trdanqing://import?base_url=https://x&api_key=y",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.path().join(PENDING_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        let got = take_pending_url(dir.path()).unwrap();
        assert!(got.starts_with("trdanqing://"));
        assert!(take_pending_url(dir.path()).is_none());
    }
}
