//! Update checks against the published GitHub releases of timeroar/dan-qing.
//!
//! The check is read-only and anonymous: no credentials, provider settings or
//! request headers are logged. A downloaded package is only handed to the user
//! (installer) or kept in the downloads folder (portable) after its SHA-256
//! matches the release's SHA256SUMS.txt. Nothing replaces the running program.
use anyhow::{Context as _, Result, anyhow, bail, ensure};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_URL: &str =
    "https://github.com/timeroar/dan-qing/releases/latest/download/latest.json";
const LEGACY_SUMS: &str =
    "https://github.com/timeroar/dan-qing/releases/latest/download/SHA256SUMS.txt";
const RELEASES_PAGE: &str = "https://github.com/timeroar/dan-qing/releases";
const DOWNLOAD_PREFIX: &str = "https://github.com/timeroar/dan-qing/releases/download/";
const SUMS: &str = "SHA256SUMS.txt";
const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;
const MAX_METADATA: u64 = 4 * 1024 * 1024;

/// Test hook: point the checker at a loopback mock server. Ignored unless the
/// URL is plain HTTP on 127.0.0.1 or localhost, so it cannot redirect users.
pub const TEST_BASE_ENV: &str = "DANQING_UPDATE_TEST_BASE";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub page: String,
    pub notes: String,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    MacOs,
    Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X64,
    Arm64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    /// Installed by the platform installer: NSIS setup, macOS .app from the
    /// DMG, or the Debian package under /opt/danqing.
    Installed,
    Portable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    pub os: Os,
    pub arch: Arch,
    pub install: Install,
}

/// How a verified download is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyMode {
    /// Windows setup.exe or macOS dmg: open it after the user confirms.
    LaunchInstaller,
    /// Linux .deb: show it in the file manager; installing needs root.
    OpenDebFolder,
    /// Portable archive: leave it in Downloads for the user to unpack.
    SavePortable,
}

impl Platform {
    pub fn detect() -> Self {
        let os = if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        };
        let arch = if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::X64
        };
        let exe = std::env::current_exe().unwrap_or_default();
        let exe = fs::canonicalize(&exe).unwrap_or(exe);
        Self {
            os,
            arch,
            install: detect_install(os, &exe),
        }
    }

    pub fn apply_mode(self) -> ApplyMode {
        match (self.os, self.install) {
            (_, Install::Portable) => ApplyMode::SavePortable,
            (Os::Linux, Install::Installed) => ApplyMode::OpenDebFolder,
            _ => ApplyMode::LaunchInstaller,
        }
    }
}

pub fn detect_install(os: Os, exe: &Path) -> Install {
    let dir = exe.parent();
    match os {
        Os::Linux => {
            if exe.starts_with("/opt/danqing/") {
                Install::Installed
            } else {
                Install::Portable
            }
        }
        Os::MacOs => {
            let in_bundle = exe.components().any(|c| {
                Path::new(c.as_os_str())
                    .extension()
                    .is_some_and(|e| e == "app")
            }) && dir.and_then(Path::file_name).is_some_and(|n| n == "MacOS");
            if in_bundle {
                Install::Installed
            } else {
                Install::Portable
            }
        }
        Os::Windows => {
            if dir.is_some_and(|d| d.join("uninstall.exe").is_file()) {
                Install::Installed
            } else {
                Install::Portable
            }
        }
    }
}

/// Parse "v1.2.3" or "1.2.3".
pub fn parse_version(text: &str) -> Option<Version> {
    let text = text.trim();
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    Version::parse(text).ok()
}

/// True when `latest` is a strictly newer stable release than `current`.
/// A pre-release `latest` never counts as an update.
pub fn is_newer(current: &str, latest: &Version) -> bool {
    let Some(current) = parse_version(current) else {
        return false;
    };
    latest.pre.is_empty() && *latest > current
}

#[derive(serde::Deserialize)]
struct Manifest {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ManifestAsset>,
}

#[derive(serde::Deserialize)]
struct ManifestAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn test_base() -> Option<String> {
    let base = std::env::var(TEST_BASE_ENV).ok()?;
    let base = base.trim_end_matches('/').to_owned();
    let rest = base.strip_prefix("http://")?;
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    (host == "127.0.0.1" || host == "localhost").then_some(base)
}

fn allowed_download(url: &str) -> bool {
    if url.starts_with(DOWNLOAD_PREFIX) && !url.contains("..") {
        return true;
    }
    test_base().is_some_and(|base| url.starts_with(&format!("{base}/")) && !url.contains(".."))
}

/// Parse the latest-release JSON. Drafts, pre-releases and pre-release tags
/// yield `Ok(None)`.
pub fn parse_release(body: &[u8]) -> Result<Option<Release>> {
    let api: Manifest = serde_json::from_slice(body).context("更新信息格式无效")?;
    if api.draft || api.prerelease {
        return Ok(None);
    }
    let version = parse_version(&api.tag_name).context("更新信息格式无效")?;
    if !version.pre.is_empty() {
        return Ok(None);
    }
    let assets = api
        .assets
        .into_iter()
        .filter(|a| {
            !a.name.is_empty()
                && !a.name.contains(['/', '\\'])
                && allowed_download(&a.browser_download_url)
        })
        .map(|a| Asset {
            name: a.name,
            url: a.browser_download_url,
            size: a.size,
        })
        .collect();
    let page = api
        .html_url
        .filter(|u| u.starts_with(RELEASES_PAGE))
        .unwrap_or_else(|| RELEASES_PAGE.to_owned());
    Ok(Some(Release {
        version,
        page,
        notes: api.body.unwrap_or_default().trim().to_owned(),
        assets,
    }))
}

/// Expected asset file name for this platform and release version.
pub fn asset_name(platform: Platform, version: &Version) -> String {
    let arch = match platform.arch {
        Arch::X64 => "x64",
        Arch::Arm64 => "arm64",
    };
    match (platform.os, platform.install) {
        (Os::Linux, Install::Installed) => {
            let deb = match platform.arch {
                Arch::X64 => "amd64",
                Arch::Arm64 => "arm64",
            };
            format!("danqing_{version}_{deb}.deb")
        }
        (Os::Windows, Install::Installed) => format!("DanQing-{version}-windows-{arch}-setup.exe"),
        (Os::MacOs, Install::Installed) => format!("DanQing-{version}-macos-{arch}.dmg"),
        (Os::Windows, Install::Portable) => {
            format!("DanQing-{version}-windows-{arch}-portable.zip")
        }
        (Os::MacOs, Install::Portable) => format!("DanQing-{version}-macos-{arch}-portable.tar.gz"),
        (Os::Linux, Install::Portable) => format!("DanQing-{version}-linux-{arch}-portable.tar.gz"),
    }
}

pub fn select_asset(release: &Release, platform: Platform) -> Option<&Asset> {
    let name = asset_name(platform, &release.version);
    release.assets.iter().find(|a| a.name == name)
}

/// Expected lowercase hex digest for `name` from a SHA256SUMS.txt body.
pub fn expected_sha256(sums: &str, name: &str) -> Option<String> {
    for line in sums.lines() {
        let line = line.trim_end_matches('\r');
        let Some((hash, file)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        if file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Verify `path` against the digest listed for `name`. Any problem is an error.
pub fn verify_file(path: &Path, sums: &str, name: &str) -> Result<()> {
    let expected = expected_sha256(sums, name)
        .ok_or_else(|| anyhow!("SHA256SUMS.txt 中没有该文件的校验值"))?;
    let actual = sha256_file(path).context("无法读取已下载的更新文件")?;
    ensure!(actual == expected, "更新文件校验失败，已删除下载的文件");
    Ok(())
}

fn client(timeout: Duration) -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(format!("DanQing/{CURRENT_VERSION} update-check"))
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()?)
}

async fn get_bytes(url: &str, limit: u64, timeout: Duration) -> Result<Option<Vec<u8>>> {
    ensure!(
        allowed_download(url) || matches!(url, LATEST_URL | LEGACY_SUMS),
        "更新地址无效"
    );
    let mut response = client(timeout)?.get(url).send().await.map_err(|err| {
        if err.is_timeout() {
            anyhow!("连接更新服务器超时")
        } else {
            anyhow!("无法连接更新服务器")
        }
    })?;
    match response.status().as_u16() {
        200 => {}
        404 => return Ok(None),
        403 => bail!("更新服务器拒绝访问"),
        429 => bail!("更新请求过于频繁，请稍后重试"),
        _ => bail!("更新服务器返回错误状态"),
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow!("读取更新信息失败"))?
    {
        ensure!(
            body.len() as u64 + chunk.len() as u64 <= limit,
            "更新信息过大"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

const CACHE_TTL: Duration = Duration::from_secs(3600);

fn parse_manifest(body: &[u8]) -> Result<Release> {
    let release = parse_release(body)?.context("更新信息格式无效")?;
    ensure!(
        release.assets.iter().any(|a| a.name == SUMS)
            && release.assets.iter().any(|a| a.name != SUMS),
        "更新信息格式无效"
    );
    Ok(release)
}

/// Releases before latest.json list the version in each package filename.
fn legacy_manifest(body: &[u8]) -> Result<Vec<u8>> {
    let invalid = "SHA256SUMS.txt 格式无效";
    let sums = std::str::from_utf8(body).context(invalid)?;
    let mut names = vec![SUMS];
    let mut version = None;
    for line in sums.lines().filter(|line| !line.trim().is_empty()) {
        let (hash, name) = line.split_once("  ").context(invalid)?;
        ensure!(
            hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
            invalid
        );
        let raw = name
            .strip_prefix("DanQing-")
            .and_then(|n| n.split_once('-'))
            .or_else(|| {
                name.strip_prefix("danqing_")
                    .and_then(|n| n.split_once('_'))
            })
            .context(invalid)?
            .0;
        let parsed = Version::parse(raw).context(invalid)?;
        ensure!(version.get_or_insert(parsed).to_string() == raw, invalid);
        names.push(name);
    }
    let tag = format!("v{}", version.context(invalid)?);
    let assets: Vec<_> = names
        .into_iter()
        .map(|name| {
            serde_json::json!({
                "name": name, "browser_download_url": format!("{DOWNLOAD_PREFIX}{tag}/{name}")
            })
        })
        .collect();
    Ok(serde_json::to_vec(&serde_json::json!({
        "tag_name": tag, "html_url": format!("{RELEASES_PAGE}/tag/{tag}"), "assets": assets
    }))?)
}

fn cached_release(path: &Path) -> Option<Release> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() > MAX_METADATA || metadata.modified().ok()?.elapsed().ok()? >= CACHE_TTL {
        return None;
    }
    parse_manifest(&fs::read(path).ok()?).ok()
}

fn save_cache(path: &Path, body: &[u8]) -> Result<()> {
    let dir = path.parent().context("更新缓存目录无效")?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(body)?;
    temp.persist(path)?;
    Ok(())
}

/// Manual checks always refresh. Never mix loopback fixtures with real releases.
pub async fn fetch_latest(manual: bool) -> Result<Release> {
    let base = test_base();
    let cache = dirs::cache_dir()
        .filter(|_| base.is_none())
        .map(|d| d.join("danqing/latest.json"));
    let url = base
        .map(|base| format!("{base}/timeroar/dan-qing/releases/latest/download/latest.json"))
        .unwrap_or_else(|| LATEST_URL.to_owned());
    check_manifest(&url, cache.as_deref(), manual).await
}

async fn check_manifest(url: &str, cache: Option<&Path>, manual: bool) -> Result<Release> {
    if !manual && let Some(release) = cache.and_then(cached_release) {
        return Ok(release);
    }
    let timeout = Duration::from_secs(15);
    let body = match get_bytes(url, MAX_METADATA, timeout).await? {
        Some(body) => body,
        None => {
            let sums_url = url.replace("/latest.json", "/SHA256SUMS.txt");
            let sums = get_bytes(&sums_url, MAX_METADATA, timeout)
                .await?
                .context("当前发布版本缺少更新清单")?;
            legacy_manifest(&sums)?
        }
    };
    let release = parse_manifest(&body)?;
    if let Some(path) = cache {
        let _ = save_cache(path, &body);
    }
    Ok(release)
}

#[derive(Clone, Debug)]
pub struct Downloaded {
    pub path: PathBuf,
    pub mode: ApplyMode,
}

fn download_dir() -> PathBuf {
    dirs::download_dir()
        .filter(|d| d.is_dir())
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = if let Some(stem) = name.strip_suffix(".tar.gz") {
        (stem, ".tar.gz")
    } else {
        match name.rfind('.') {
            Some(i) if i > 0 => (&name[..i], &name[i..]),
            _ => (name, ""),
        }
    };
    (1..1000)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(candidate)
}

/// Download the matching asset and SHA256SUMS.txt, verify, then place the
/// verified file in the user's downloads folder. On any failure the partial
/// or unverified file is removed.
pub async fn download_verified(release: &Release, platform: Platform) -> Result<Downloaded> {
    let asset = select_asset(release, platform)
        .ok_or_else(|| anyhow!("新版本没有适用于当前系统的安装包"))?;
    let sums_asset = release
        .assets
        .iter()
        .find(|a| a.name == SUMS)
        .ok_or_else(|| anyhow!("新版本没有提供 SHA256SUMS.txt，无法校验"))?;
    let sums = get_bytes(&sums_asset.url, MAX_METADATA, Duration::from_secs(30))
        .await?
        .context("新版本没有提供 SHA256SUMS.txt，无法校验")?;
    let sums = String::from_utf8(sums).context("SHA256SUMS.txt 格式无效")?;
    // Refuse early when the release does not list a checksum for this file.
    ensure!(
        expected_sha256(&sums, &asset.name).is_some(),
        "SHA256SUMS.txt 中没有该文件的校验值"
    );

    let dir = download_dir();
    fs::create_dir_all(&dir).context("无法写入下载目录")?;
    let part = dir.join(format!(
        ".{}.{}.part",
        asset.name,
        uuid::Uuid::new_v4().simple()
    ));
    if let Err(e) = download_to(&asset.url, &part, asset.size).await {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    if let Err(e) = verify_file(&part, &sums, &asset.name) {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    let target = unique_path(&dir, &asset.name);
    if fs::rename(&part, &target).is_err() {
        let copied = fs::copy(&part, &target);
        let _ = fs::remove_file(&part);
        copied.context("无法保存已校验的更新文件")?;
    }
    Ok(Downloaded {
        path: target,
        mode: platform.apply_mode(),
    })
}

async fn download_to(url: &str, part: &Path, expected_size: u64) -> Result<()> {
    ensure!(allowed_download(url), "更新地址无效");
    let mut response = client(Duration::from_secs(30 * 60))?
        .get(url)
        .send()
        .await
        .map_err(|_| anyhow!("下载更新失败，请检查网络"))?;
    if !response.status().is_success() {
        bail!("下载更新失败，服务器返回错误状态");
    }
    let mut file = fs::File::create(part).context("无法写入下载目录")?;
    let mut total = 0u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow!("下载更新中断，请检查网络"))?
    {
        total += chunk.len() as u64;
        ensure!(total <= MAX_DOWNLOAD, "更新文件过大");
        file.write_all(&chunk).context("无法写入下载目录")?;
    }
    file.flush()?;
    if expected_size > 0 {
        ensure!(total == expected_size, "更新文件不完整，请重试");
    }
    Ok(())
}

fn spawn_detached(program: &str, args: &[&std::ffi::OsStr]) -> Result<()> {
    std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| anyhow!("无法打开文件或文件夹"))
}

/// Open a verified installer with the system handler. Call only after the
/// user confirms.
pub fn open_installer(path: &Path) -> Result<()> {
    let p = path.as_os_str();
    if cfg!(windows) {
        spawn_detached("explorer", &[p])
    } else if cfg!(target_os = "macos") {
        spawn_detached("open", &[p])
    } else {
        spawn_detached("xdg-open", &[p])
    }
}

/// Show a verified file in the file manager.
pub fn reveal(path: &Path) -> Result<()> {
    if cfg!(windows) {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path.as_os_str());
        spawn_detached("explorer", &[&arg])
    } else if cfg!(target_os = "macos") {
        spawn_detached("open", &[std::ffi::OsStr::new("-R"), path.as_os_str()])
    } else {
        let dir = path.parent().unwrap_or(path);
        spawn_detached("xdg-open", &[dir.as_os_str()])
    }
}

pub const REPOSITORY_PAGE: &str = "https://github.com/timeroar/dan-qing";

/// Open the public source repository in the system browser.
pub fn open_repository() -> Result<()> {
    let page = std::ffi::OsStr::new(REPOSITORY_PAGE);
    if cfg!(windows) {
        spawn_detached("explorer", &[page])
    } else if cfg!(target_os = "macos") {
        spawn_detached("open", &[page])
    } else {
        spawn_detached("xdg-open", &[page])
    }
}

pub fn open_release_page(page: &str) -> Result<()> {
    let page = if page.starts_with(RELEASES_PAGE) {
        page
    } else {
        RELEASES_PAGE
    };
    let page = std::ffi::OsStr::new(page);
    if cfg!(windows) {
        spawn_detached("explorer", &[page])
    } else if cfg!(target_os = "macos") {
        spawn_detached("open", &[page])
    } else {
        spawn_detached("xdg-open", &[page])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn version_comparison_follows_semver() {
        assert!(is_newer("0.1.0", &v("0.1.1")));
        assert!(is_newer("0.1.0", &v("0.2.0")));
        assert!(is_newer("0.9.9", &v("1.0.0")));
        assert!(is_newer("v0.1.0", &v("0.1.1")));
        assert!(is_newer("0.1.9", &v("0.1.10")));
        assert!(!is_newer("0.1.0", &v("0.1.0")));
        assert!(!is_newer("0.2.0", &v("0.1.9")));
        assert!(!is_newer("1.0.0", &v("0.99.0")));
        // Pre-releases are never offered.
        assert!(!is_newer("0.1.0", &v("0.2.0-beta.1")));
        // A running pre-release is older than the same stable version.
        assert!(is_newer("0.2.0-beta.1", &v("0.2.0")));
        // Unparsable current version: do not claim an update.
        assert!(!is_newer("dev", &v("9.9.9")));
        assert_eq!(parse_version("v1.2.3"), Some(v("1.2.3")));
        assert_eq!(parse_version(" 1.2.3 "), Some(v("1.2.3")));
        assert_eq!(parse_version("1.2"), None);
    }

    #[test]
    fn manifest_requires_stable_version_packages_and_checksums() {
        for body in [
            stable(""),
            stable(&asset(SUMS)),
            stable(&asset("package.zip")),
            br#"{"tag_name":"invalid"}"#.to_vec(),
            b"not json".to_vec(),
        ] {
            assert!(parse_manifest(&body).is_err());
        }
    }

    #[test]
    fn startup_cache_expires_and_manual_checks_bypass_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache/latest.json");
        let body = stable(&format!("{},{}", asset(SUMS), asset("package.zip")));
        save_cache(&path, &body).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let check = |manual| runtime.block_on(check_manifest("invalid", Some(&path), manual));
        assert_eq!(check(false).unwrap().version, v("0.2.0"));
        assert!(check(true).is_err());
        assert!(cached_release(&path).is_some());
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - CACHE_TTL)
            .unwrap();
        assert!(check(false).is_err());
        save_cache(&path, b"corrupt").unwrap();
        assert!(cached_release(&path).is_none());
    }

    #[test]
    fn legacy_sums_pin_downloads_to_one_version() {
        let hash = "a".repeat(64);
        let sums =
            format!("{hash}  DanQing-0.2.1-windows-x64-setup.exe\n{hash}  danqing_0.2.1_arm64.deb");
        let release = parse_manifest(&legacy_manifest(sums.as_bytes()).unwrap()).unwrap();
        assert_eq!(release.version, v("0.2.1"));
        assert_eq!(
            release.assets[0].url,
            format!("{DOWNLOAD_PREFIX}v0.2.1/{SUMS}")
        );
        assert!(legacy_manifest(sums.replacen("0.2.1", "0.2.2", 1).as_bytes()).is_err());
        assert!(legacy_manifest(b"not a checksum").is_err());
    }

    #[test]
    #[ignore = "requires access to GitHub Releases or a loopback fixture"]
    fn published_manifest_has_all_packages() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let release = runtime.block_on(fetch_latest(true)).unwrap();
        println!(
            "version {} assets {}",
            release.version,
            release.assets.len()
        );
        assert_eq!(release.assets.len(), 13);
        for os in [Os::Windows, Os::MacOs, Os::Linux] {
            for arch in [Arch::X64, Arch::Arm64] {
                for install in [Install::Installed, Install::Portable] {
                    assert!(select_asset(&release, Platform { os, arch, install }).is_some());
                }
            }
        }
    }

    fn release_json(flags: &str, assets: &str) -> Vec<u8> {
        format!(
            r#"{{"tag_name":"v0.2.0",{flags}"html_url":"https://github.com/timeroar/dan-qing/releases/tag/v0.2.0","assets":[{assets}]}}"#
        )
        .into_bytes()
    }

    fn stable(assets: &str) -> Vec<u8> {
        release_json(r#""draft":false,"prerelease":false,"#, assets)
    }

    fn asset(name: &str) -> String {
        format!(
            r#"{{"name":"{name}","browser_download_url":"https://github.com/timeroar/dan-qing/releases/download/v0.2.0/{name}","size":10}}"#
        )
    }

    #[test]
    fn release_notes_come_from_the_release_body() {
        let body = b"{\"tag_name\":\"v0.2.0\",\"draft\":false,\"prerelease\":false,\"body\":\"## Changes\\n- Faster export\",\"assets\":[]}";
        let release = parse_release(body).unwrap().unwrap();
        assert_eq!(release.notes, "## Changes\n- Faster export");
        let empty = parse_release(&stable("")).unwrap().unwrap();
        assert!(empty.notes.is_empty());
    }

    #[test]
    fn drafts_and_prereleases_are_ignored() {
        let draft = release_json(r#""draft":true,"prerelease":false,"#, "");
        assert_eq!(parse_release(&draft).unwrap(), None);
        let pre = release_json(r#""draft":false,"prerelease":true,"#, "");
        assert_eq!(parse_release(&pre).unwrap(), None);
        let pre_tag = br#"{"tag_name":"v0.2.0-rc.1","draft":false,"prerelease":false,"assets":[]}"#;
        assert_eq!(parse_release(pre_tag).unwrap(), None);
        let ok = parse_release(&stable("")).unwrap().unwrap();
        assert_eq!(ok.version, v("0.2.0"));
        assert!(parse_release(b"not json").is_err());
    }

    #[test]
    fn foreign_download_urls_are_dropped() {
        let foreign = r#"{"name":"DanQing-0.2.0-linux-x64-portable.tar.gz","browser_download_url":"https://evil.example/x.tar.gz","size":1}"#;
        let traversal = r#"{"name":"../x","browser_download_url":"https://github.com/timeroar/dan-qing/releases/download/v0.2.0/x","size":1}"#;
        let body = stable(&format!("{foreign},{traversal},{}", asset(SUMS)));
        let release = parse_release(&body).unwrap().unwrap();
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.assets[0].name, SUMS);
    }

    #[test]
    fn asset_selection_matches_os_arch_and_install_kind() {
        let names = [
            "DanQing-0.2.0-linux-arm64-portable.tar.gz",
            "DanQing-0.2.0-linux-x64-portable.tar.gz",
            "DanQing-0.2.0-macos-arm64-portable.tar.gz",
            "DanQing-0.2.0-macos-arm64.dmg",
            "DanQing-0.2.0-macos-x64-portable.tar.gz",
            "DanQing-0.2.0-macos-x64.dmg",
            "DanQing-0.2.0-windows-arm64-portable.zip",
            "DanQing-0.2.0-windows-arm64-setup.exe",
            "DanQing-0.2.0-windows-x64-portable.zip",
            "DanQing-0.2.0-windows-x64-setup.exe",
            "danqing_0.2.0_amd64.deb",
            "danqing_0.2.0_arm64.deb",
            SUMS,
        ];
        let list = names.iter().map(|n| asset(n)).collect::<Vec<_>>().join(",");
        let release = parse_release(&stable(&list)).unwrap().unwrap();
        use Arch::*;
        use Install::*;
        use Os::*;
        let cases = [
            (Linux, X64, Portable, names[1]),
            (Linux, Arm64, Portable, names[0]),
            (Linux, X64, Installed, "danqing_0.2.0_amd64.deb"),
            (Linux, Arm64, Installed, "danqing_0.2.0_arm64.deb"),
            (MacOs, Arm64, Installed, names[3]),
            (MacOs, X64, Installed, names[5]),
            (MacOs, Arm64, Portable, names[2]),
            (MacOs, X64, Portable, names[4]),
            (Windows, X64, Installed, names[9]),
            (Windows, Arm64, Installed, names[7]),
            (Windows, X64, Portable, names[8]),
            (Windows, Arm64, Portable, names[6]),
        ];
        for (os, arch, install, expected) in cases {
            let platform = Platform { os, arch, install };
            assert_eq!(
                select_asset(&release, platform).map(|a| a.name.as_str()),
                Some(expected),
                "{platform:?}"
            );
        }
        // Missing asset: no fallback to another platform's file.
        let only_linux = parse_release(&stable(&asset(names[1]))).unwrap().unwrap();
        assert!(
            select_asset(
                &only_linux,
                Platform {
                    os: Windows,
                    arch: X64,
                    install: Installed
                }
            )
            .is_none()
        );
    }

    #[test]
    fn install_kind_detection() {
        assert_eq!(
            detect_install(Os::Linux, Path::new("/opt/danqing/danqing")),
            Install::Installed
        );
        assert_eq!(
            detect_install(
                Os::Linux,
                Path::new("/home/u/DanQing-0.1.0-linux-x64-portable/danqing")
            ),
            Install::Portable
        );
        assert_eq!(
            detect_install(
                Os::MacOs,
                Path::new("/Applications/DanQing.app/Contents/MacOS/danqing")
            ),
            Install::Installed
        );
        assert_eq!(
            detect_install(
                Os::MacOs,
                Path::new("/Users/u/DanQing-0.1.0-macos-arm64-portable/danqing")
            ),
            Install::Portable
        );
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("danqing.exe");
        fs::write(&exe, b"x").unwrap();
        assert_eq!(detect_install(Os::Windows, &exe), Install::Portable);
        fs::write(dir.path().join("uninstall.exe"), b"x").unwrap();
        assert_eq!(detect_install(Os::Windows, &exe), Install::Installed);

        let deb = Platform {
            os: Os::Linux,
            arch: Arch::X64,
            install: Install::Installed,
        };
        assert_eq!(deb.apply_mode(), ApplyMode::OpenDebFolder);
        assert_eq!(
            Platform {
                os: Os::Windows,
                ..deb
            }
            .apply_mode(),
            ApplyMode::LaunchInstaller
        );
        assert_eq!(
            Platform {
                install: Install::Portable,
                ..deb
            }
            .apply_mode(),
            ApplyMode::SavePortable
        );
    }

    #[test]
    fn checksum_verification() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pkg");
        fs::write(&file, b"abc").unwrap();
        // SHA-256("abc")
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_file(&file).unwrap(), abc);
        let sums = format!(
            "{}  other.zip\r\n{} *pkg.zip\n",
            "0".repeat(64),
            abc.to_uppercase()
        );
        assert_eq!(expected_sha256(&sums, "pkg.zip"), Some(abc.to_owned()));
        assert_eq!(expected_sha256(&sums, "pkg"), None);
        verify_file(&file, &sums, "pkg.zip").unwrap();

        // Tampered content fails.
        fs::write(&file, b"abd").unwrap();
        assert!(verify_file(&file, &sums, "pkg.zip").is_err());
        // Missing entry fails instead of passing silently.
        fs::write(&file, b"abc").unwrap();
        assert!(verify_file(&file, &sums, "setup.exe").is_err());
        // Malformed digest is not accepted.
        assert_eq!(expected_sha256("xyz  pkg.zip\n", "pkg.zip"), None);
        assert_eq!(
            expected_sha256(&format!("{}  pkg.zip", &abc[..63]), "pkg.zip"),
            None
        );
    }

    #[test]
    fn unique_download_names_do_not_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let name = "DanQing-0.2.0-linux-x64-portable.tar.gz";
        assert_eq!(unique_path(dir.path(), name), dir.path().join(name));
        fs::write(dir.path().join(name), b"x").unwrap();
        assert_eq!(
            unique_path(dir.path(), name),
            dir.path()
                .join("DanQing-0.2.0-linux-x64-portable (1).tar.gz")
        );
        fs::write(dir.path().join("a-setup.exe"), b"x").unwrap();
        assert_eq!(
            unique_path(dir.path(), "a-setup.exe"),
            dir.path().join("a-setup (1).exe")
        );
    }
}
