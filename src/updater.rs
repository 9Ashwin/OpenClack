//! Native auto-update checker and 1-click self-replacing updater for macOS & Windows.
//! Queries GitHub Releases API using `crate::network::download_https`, verifies downloaded
//! packages, atomically replaces the installed app/exe, and relaunches cleanly.

use crate::network::{download_https, download_https_with_headers};
use serde::Deserialize;

const LATEST_RELEASE_WEB: &str = "https://github.com/9Ashwin/OpenClack/releases/latest";
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/9Ashwin/OpenClack/releases/latest";
const MAX_RELEASE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub asset_name: String,
    pub asset_url: String,
    pub html_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading(String),
    Installing(String),
    Error(String),
}

impl UpdateStatus {
    pub fn available_release(&self) -> Option<&ReleaseInfo> {
        match self {
            Self::Available(info) => Some(info),
            _ => None,
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading(_) | Self::Installing(_)
        )
    }

    pub fn summary_text(&self, en: bool) -> String {
        let cur = env!("CARGO_PKG_VERSION");
        match self {
            Self::Idle => {
                if en {
                    format!("Current version: v{cur}")
                } else {
                    format!("当前版本：v{cur}")
                }
            }
            Self::Checking => {
                if en {
                    "Checking GitHub Releases for updates…".into()
                } else {
                    "正在检查 GitHub 最新版本…".into()
                }
            }
            Self::UpToDate => {
                if en {
                    format!("You're up to date (v{cur})")
                } else {
                    format!("已是最新版本（v{cur}）")
                }
            }
            Self::Available(info) => {
                if en {
                    format!("New version v{} available (current v{cur})", info.version)
                } else {
                    format!("发现新版本 v{}（当前 v{cur}）", info.version)
                }
            }
            Self::Downloading(ver) => {
                if en {
                    format!("Downloading OpenClack v{ver}…")
                } else {
                    format!("正在下载 OpenClack v{ver}…")
                }
            }
            Self::Installing(ver) => {
                if en {
                    format!("Installing v{ver} and restarting…")
                } else {
                    format!("正在安装 v{ver} 并自动重启…")
                }
            }
            Self::Error(err) => {
                if en {
                    format!("Update failed: {err}")
                } else {
                    format!("更新失败：{err}")
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct GithubWebRelease {
    tag_name: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

fn default_platform_asset_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "OpenClack-macOS-Universal.dmg"
    }
    #[cfg(target_os = "windows")]
    {
        "OpenClack-Windows-x64.exe"
    }
}

pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch: u32 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn pick_platform_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    #[cfg(target_os = "macos")]
    {
        assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("OpenClack-macOS-Universal.dmg"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".dmg"))
            })
    }
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("OpenClack-Windows-x64.exe"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            })
    }
}

fn is_trusted_release_url(url: &str) -> bool {
    url.starts_with("https://github.com/9Ashwin/OpenClack/releases/")
        || url.starts_with("https://objects.githubusercontent.com/")
}

fn check_via_web_json() -> Result<Option<ReleaseInfo>, String> {
    let raw = download_https_with_headers(
        LATEST_RELEASE_WEB,
        256 * 1024,
        &[("Accept", "application/json")],
    )?;
    let release: GithubWebRelease =
        serde_json::from_slice(&raw).map_err(|e| format!("解析版本信息失败：{e}"))?;
    let current = env!("CARGO_PKG_VERSION");
    if !is_newer_version(&release.tag_name, current) {
        return Ok(None);
    }
    let tag = release.tag_name.trim().to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let asset_name = default_platform_asset_name().to_string();
    let asset_url =
        format!("https://github.com/9Ashwin/OpenClack/releases/download/{tag}/{asset_name}");
    if !is_trusted_release_url(&asset_url) {
        return Err("更新下载地址未通过安全校验".into());
    }
    let html_url = format!("https://github.com/9Ashwin/OpenClack/releases/tag/{tag}");
    Ok(Some(ReleaseInfo {
        version,
        tag,
        asset_name,
        asset_url,
        html_url,
    }))
}

fn check_via_api_json() -> Result<Option<ReleaseInfo>, String> {
    let raw = download_https_with_headers(
        LATEST_RELEASE_API,
        512 * 1024,
        &[("Accept", "application/vnd.github+json")],
    )?;
    let release: GithubRelease =
        serde_json::from_slice(&raw).map_err(|e| format!("解析版本信息失败：{e}"))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let current = env!("CARGO_PKG_VERSION");
    if !is_newer_version(&release.tag_name, current) {
        return Ok(None);
    }
    let asset = pick_platform_asset(&release.assets)
        .ok_or_else(|| "最新版本暂未包含当前系统的安装包".to_string())?;
    if !is_trusted_release_url(&asset.browser_download_url) {
        return Err("更新下载地址未通过安全校验".into());
    }
    let version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    Ok(Some(ReleaseInfo {
        version,
        tag: release.tag_name,
        asset_name: asset.name.clone(),
        asset_url: asset.browser_download_url.clone(),
        html_url: release.html_url,
    }))
}

/// Query GitHub Releases for the latest stable version.
/// Prefers `github.com/.../releases/latest` with `Accept: application/json` (immune to the 60 req/hr
/// unauthenticated REST API rate limit on shared proxy IPs) and falls back to `api.github.com`.
pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    match check_via_web_json() {
        Ok(res) => Ok(res),
        Err(web_err) => check_via_api_json().or(Err(web_err)),
    }
}

/// Download the platform installer, verify its integrity, and spawn a detached self-replace +
/// relaunch helper. After this returns `Ok(())`, the caller should exit the current process!
pub fn download_and_install_update(info: &ReleaseInfo) -> Result<(), String> {
    if !is_trusted_release_url(&info.asset_url) {
        return Err("更新下载地址未通过安全校验".into());
    }
    let bytes = download_https(&info.asset_url, MAX_RELEASE_BYTES)?;
    if bytes.len() < 512 * 1024 {
        return Err("下载的安装包异常偏小，已中止更新".into());
    }

    #[cfg(target_os = "macos")]
    {
        install_macos_dmg(&bytes, &info.version)
    }
    #[cfg(target_os = "windows")]
    {
        install_windows_exe(&bytes, &info.version)
    }
}

#[cfg(target_os = "macos")]
fn detect_macos_app_bundle() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors() {
            if anc.extension().is_some_and(|e| e == "app") {
                return anc.to_path_buf();
            }
        }
    }
    std::path::PathBuf::from("/Applications/OpenClack.app")
}

#[cfg(target_os = "macos")]
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(target_os = "macos")]
fn install_macos_dmg(bytes: &[u8], version: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let pid = std::process::id();
    let dmg_path = std::env::temp_dir().join(format!("openclack-update-{version}-{pid}.dmg"));
    let mount_dir = std::env::temp_dir().join(format!("openclack-mnt-{pid}"));
    let script_path = std::env::temp_dir().join(format!("openclack-apply-{pid}.sh"));

    std::fs::write(&dmg_path, bytes).map_err(|e| format!("写入更新镜像失败：{e}"))?;
    let _ = std::fs::create_dir_all(&mount_dir);

    let attach = Command::new("/usr/bin/hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-readonly",
            "-mountpoint",
            &mount_dir.to_string_lossy(),
            &dmg_path.to_string_lossy(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("挂载 DMG 失败：{e}"))?;
    if !attach.status.success() {
        let _ = std::fs::remove_file(&dmg_path);
        return Err("挂载更新镜像失败，文件可能不完整".into());
    }

    let staged_app = mount_dir.join("OpenClack.app");
    if !staged_app.join("Contents/MacOS/OpenClack").is_file() {
        let _ = Command::new("/usr/bin/hdiutil")
            .args(["detach", "-quiet", &mount_dir.to_string_lossy()])
            .status();
        let _ = std::fs::remove_file(&dmg_path);
        return Err("更新镜像中未找到有效的 OpenClack.app".into());
    }

    let target_app = detect_macos_app_bundle();
    let script = format!(
        r#"#!/bin/sh
PID={pid}
TARGET={target}
MNT={mnt}
DMG={dmg}
SELF={self_sh}

# Wait up to 15s for the current process to exit cleanly
i=0
while kill -0 "$PID" 2>/dev/null && [ "$i" -lt 75 ]; do
  sleep 0.2
  i=$((i + 1))
done

BACKUP="${{TARGET}}.update-bak"
rm -rf "$BACKUP"
if [ -d "$TARGET" ]; then
  mv "$TARGET" "$BACKUP" || exit 1
fi
if /usr/bin/ditto "$MNT/OpenClack.app" "$TARGET"; then
  rm -rf "$BACKUP"
  /usr/bin/xattr -dr com.apple.quarantine "$TARGET" 2>/dev/null || true
else
  rm -rf "$TARGET"
  [ -d "$BACKUP" ] && mv "$BACKUP" "$TARGET"
  /usr/bin/hdiutil detach -quiet "$MNT" 2>/dev/null || true
  rm -rf "$MNT" "$DMG" "$SELF"
  exit 1
fi

/usr/bin/hdiutil detach -quiet "$MNT" 2>/dev/null || true
rm -rf "$MNT" "$DMG"
/usr/bin/open -n "$TARGET"
rm -f "$SELF"
"#,
        pid = pid,
        target = sh_quote(&target_app.to_string_lossy()),
        mnt = sh_quote(&mount_dir.to_string_lossy()),
        dmg = sh_quote(&dmg_path.to_string_lossy()),
        self_sh = sh_quote(&script_path.to_string_lossy()),
    );

    std::fs::write(&script_path, script).map_err(|e| format!("写入更新脚本失败：{e}"))?;
    Command::new("/bin/sh")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("启动更新助手失败：{e}"))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn install_windows_exe(bytes: &[u8], version: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    // Validate Windows PE ("MZ") magic header before replacing the running binary
    if bytes.len() < 2 || &bytes[..2] != b"MZ" {
        return Err("下载文件不是有效的 Windows 可执行程序".into());
    }

    let current_exe = std::env::current_exe().map_err(|e| format!("定位当前程序失败：{e}"))?;
    let parent = current_exe
        .parent()
        .ok_or_else(|| "无法定位当前程序目录".to_string())?;
    let pid = std::process::id();
    let staged_exe = parent.join(format!("OpenClack-update-{version}-{pid}.exe.new"));
    std::fs::write(&staged_exe, bytes)
        .map_err(|e| format!("写入新版本失败（请检查目录写权限）：{e}"))?;

    let bat_path = std::env::temp_dir().join(format!("openclack-apply-{pid}.cmd"));
    let target_escaped = current_exe.to_string_lossy().replace('%', "%%");
    let staged_escaped = staged_exe.to_string_lossy().replace('%', "%%");
    let script = format!(
        "@echo off\r\n\
chcp 65001 >nul\r\n\
set \"TARGET={target}\"\r\n\
set \"NEWEXE={staged}\"\r\n\
for /L %%i in (1,1,40) do (\r\n\
  move /Y \"%NEWEXE%\" \"%TARGET%\" >nul 2>&1\r\n\
  if not exist \"%NEWEXE%\" goto launch\r\n\
  ping -n 2 127.0.0.1 >nul\r\n\
)\r\n\
:launch\r\n\
start \"\" \"%TARGET%\"\r\n\
del /F /Q \"%~f0\" >nul 2>&1\r\n",
        target = target_escaped,
        staged = staged_escaped,
    );
    std::fs::write(&bat_path, script).map_err(|e| format!("写入更新脚本失败：{e}"))?;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("cmd.exe")
        .args(["/C", &bat_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("启动更新助手失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_ordering() {
        assert_eq!(parse_semver("v0.2.2"), Some((0, 2, 2)));
        assert_eq!(parse_semver("0.10.0"), Some((0, 10, 0)));
        assert!(is_newer_version("v0.2.2", "0.2.1"));
        assert!(is_newer_version("v0.10.0", "0.2.9"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.2.1", "0.2.1"));
        assert!(!is_newer_version("v0.2.0", "0.2.1"));
    }

    #[test]
    fn trusted_url_check_restricts_to_github_releases() {
        assert!(is_trusted_release_url(
            "https://github.com/9Ashwin/OpenClack/releases/download/v0.2.2/OpenClack-Windows-x64.exe"
        ));
        assert!(is_trusted_release_url(
            "https://objects.githubusercontent.com/github-production-release-asset-123/file"
        ));
        assert!(!is_trusted_release_url("https://evil.example.com/fake.exe"));
        assert!(!is_trusted_release_url(
            "http://github.com/9Ashwin/OpenClack/releases/x"
        ));
    }
}
