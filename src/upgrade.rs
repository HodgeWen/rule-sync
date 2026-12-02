//! `upgrade` 命令：从 GitHub Release 下载并替换可执行文件。
//!
//! 下载走 [`crate::net`]（系统 `curl` + 加速前缀回退）；本模块只负责版本号、资产名与替换。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::Upgrade;
use crate::error::{Error, Result};
use crate::net::{self, MirrorPolicy};

/// 发布仓库，`{owner}/{name}` 形式。
const REPO: &str = "HodgeWen/rule-sync";

/// 当前平台对应的发布资产后缀（Rust target triple）。
pub fn platform_suffix() -> Result<&'static str> {
    platform_suffix_of(env::consts::OS, env::consts::ARCH)
}

/// [`platform_suffix`] 的实现，平台由调用方注入，便于单测。
fn platform_suffix_of(os: &str, arch: &str) -> Result<&'static str> {
    Ok(match (os, arch) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        _ => {
            return Err(Error::UnsupportedPlatform {
                os: os.to_owned(),
                arch: arch.to_owned(),
            });
        }
    })
}

/// 去掉版本号可能带的 `v` 前缀。
pub fn normalize(version: &str) -> &str {
    version.strip_prefix('v').unwrap_or(version)
}

/// 发布资产文件名：`rule-sync-<版本>-<平台后缀>`，Windows 带 `.exe`。
pub fn asset_name(version: &str, suffix: &str) -> String {
    let base = format!("rule-sync-{}-{suffix}", normalize(version));
    if suffix.ends_with("windows-msvc") {
        format!("{base}.exe")
    } else {
        base
    }
}

/// 资产下载地址。
pub fn download_url(version: &str, asset: &str) -> String {
    format!(
        "https://github.com/{REPO}/releases/download/v{}/{asset}",
        normalize(version)
    )
}

/// 查询最新版本号的地址：跟随重定向后从末段取 tag。
fn latest_url() -> String {
    format!("https://github.com/{REPO}/releases/latest")
}

/// 从 `.../releases/tag/v0.1.0` 这样的最终地址里取出 `0.1.0`。
pub fn version_from_effective_url(url: &str) -> Option<&str> {
    let tail = url.trim().rsplit('/').next()?;
    let version = normalize(tail);
    if version.is_empty() {
        return None;
    }
    let is_version =
        version.chars().all(|ch| ch.is_ascii_digit() || ch == '.') && version.contains('.');
    is_version.then_some(version)
}

/// 查询最新版本号。
///
/// 逐个源尝试：直连拿到的最终地址可能不含版本 tag（比如仓库还没有 Release），
/// 这时继续试下一个源，而不是直接失败。
pub fn fetch_latest_version(policy: &MirrorPolicy) -> Result<String> {
    let url = latest_url();
    let mut last: Option<Error> = None;
    for candidate in policy.source_urls(&url) {
        match net::latest_redirect(&candidate) {
            Ok(effective) => {
                if let Some(version) = version_from_effective_url(&effective) {
                    return Ok(version.to_owned());
                }
                // 该源没给出可解析的 tag，换下一个。
                last = Some(Error::VersionUnknown);
            }
            Err(error @ Error::CurlMissing) => return Err(error),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or(Error::VersionUnknown))
}

/// 下载过程中的临时文件，与目标同目录以保证 `rename` 不跨文件系统。
fn temp_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "rule-sync".to_owned());
    dest.with_file_name(format!(".{name}.{}.download", std::process::id()))
}

/// 用下载好的文件替换 `dest`：Unix 上先补可执行位再原子 `rename`。
pub fn install(downloaded: &Path, dest: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(downloaded, fs::Permissions::from_mode(0o755)).map_err(|source| {
            Error::ReplaceFailed {
                path: dest.to_path_buf(),
                source,
            }
        })?;
    }
    fs::rename(downloaded, dest).map_err(|source| Error::ReplaceFailed {
        path: dest.to_path_buf(),
        source,
    })
}

/// `upgrade` 命令入口。
pub fn run(args: Upgrade) -> Result<()> {
    let policy = MirrorPolicy::from_current_env();
    let suffix = platform_suffix()?;
    let current = env!("CARGO_PKG_VERSION");

    let version = match args.version.as_deref() {
        Some(version) => normalize(version).to_owned(),
        None => fetch_latest_version(&policy)?,
    };
    let newest = version == current;

    if args.check {
        if newest {
            println!("已是最新版本 v{current}");
        } else {
            println!("当前 v{current}，最新 v{version}；执行 rule-sync upgrade 更新");
        }
        return Ok(());
    }
    if newest && !args.force {
        println!("已是最新版本 v{current}");
        return Ok(());
    }

    let dest = match args.to {
        Some(path) => path,
        None => env::current_exe().map_err(|source| Error::ReplaceFailed {
            path: PathBuf::from("当前可执行文件"),
            source,
        })?,
    };
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|source| Error::ReplaceFailed {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    let asset = asset_name(&version, suffix);
    let url = download_url(&version, &asset);
    let temp = temp_path(&dest);
    net::download(&url, &temp, &policy)?;
    install(&temp, &dest)?;
    println!("已更新到 v{version}：{}", dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 五个平台映射到对应 target triple，其它平台报错。
    #[test]
    fn platform_suffix_covers_five_targets() {
        let cases = [
            ("macos", "aarch64", "aarch64-apple-darwin"),
            ("macos", "x86_64", "x86_64-apple-darwin"),
            ("linux", "x86_64", "x86_64-unknown-linux-gnu"),
            ("linux", "aarch64", "aarch64-unknown-linux-gnu"),
            ("windows", "x86_64", "x86_64-pc-windows-msvc"),
        ];
        for (os, arch, expected) in cases {
            assert_eq!(platform_suffix_of(os, arch).ok(), Some(expected));
        }
        assert!(platform_suffix_of("freebsd", "x86_64").is_err());
    }

    /// 资产名带版本与平台后缀，Windows 追加 `.exe`，版本前的 `v` 被去掉。
    #[test]
    fn asset_name_includes_version_and_suffix() {
        assert_eq!(
            asset_name("v0.1.0", "aarch64-apple-darwin"),
            "rule-sync-0.1.0-aarch64-apple-darwin"
        );
        assert_eq!(
            asset_name("0.1.0", "x86_64-pc-windows-msvc"),
            "rule-sync-0.1.0-x86_64-pc-windows-msvc.exe"
        );
    }

    /// 下载地址指向带 `v` 前缀的 tag。
    #[test]
    fn download_url_uses_v_prefixed_tag() {
        assert_eq!(
            download_url("0.1.0", "asset"),
            "https://github.com/HodgeWen/rule-sync/releases/download/v0.1.0/asset"
        );
        assert_eq!(
            download_url("v0.1.0", "asset"),
            "https://github.com/HodgeWen/rule-sync/releases/download/v0.1.0/asset",
            "重复的 v 不应叠加"
        );
    }

    /// 从重定向后的最终地址里取版本号，非版本形态返回 `None`。
    #[test]
    fn version_from_effective_url_parses_tag() {
        assert_eq!(
            version_from_effective_url("https://github.com/o/r/releases/tag/v0.1.0"),
            Some("0.1.0")
        );
        assert_eq!(
            version_from_effective_url("https://github.com/o/r/releases/latest"),
            None
        );
        assert_eq!(version_from_effective_url(""), None);
    }

    /// 没有 Release 时 GitHub 把 /latest 落到 /releases，解析必须失败而不是给出假版本。
    #[test]
    fn version_from_effective_url_rejects_bare_releases_page() {
        assert_eq!(
            version_from_effective_url("https://github.com/o/r/releases"),
            None
        );
        assert_eq!(
            version_from_effective_url("https://github.com/o/r/releases/tag/"),
            None
        );
    }

    /// 临时文件与目标同目录，替换后不残留下载文件。
    #[test]
    fn temp_path_shares_directory_with_target() {
        let dest = Path::new("/tmp/bin/rule-sync");
        let temp = temp_path(dest);
        assert_eq!(temp.parent(), dest.parent());
        assert_ne!(temp, dest);
    }
}
