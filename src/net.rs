//! 网络层：按加速策略经系统 `curl` 下载。
//!
//! 下载全部交给 `curl` 子进程（macOS、Linux、Windows 10+ 均自带），不引入 TLS 依赖，
//! 保持单二进制分发。加速镜像只是 URL 前缀：默认先直连 GitHub，失败再按 [`MIRRORS`] 顺序重试。
//! `upgrade` 与 `init` 共用这一层。

use std::process::Command;

use crate::error::{Error, Result};

/// 直连失败后依次尝试的加速前缀。
const MIRRORS: [&str; 2] = ["https://ghfast.top/", "https://ghproxy.net/"];
/// 覆盖加速策略的环境变量：`off` 只走直连，其它非空值为唯一前缀。
const MIRROR_ENV: &str = "RULE_SYNC_MIRROR";

/// 连接超时（秒）：直连不通时尽快失败，交给下一个源。
const CONNECT_TIMEOUT: &str = "8";

/// 单次下载总超时（秒）。
const MAX_TIME: &str = "300";

/// 加速策略。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MirrorPolicy {
    /// 只走直连，不尝试镜像。
    Direct,
    /// 先走给定前缀，失败回落直连。
    Custom(String),
    /// 先直连，失败后依次尝试 [`MIRRORS`]。
    Default,
}

impl MirrorPolicy {
    /// 按 [`MIRROR_ENV`] 的环境变量值构造策略。
    pub fn from_current_env() -> Self {
        Self::from_env(std::env::var(MIRROR_ENV).ok())
    }

    /// 按给定值决定策略；未设置或空串走默认。
    pub fn from_env(value: Option<String>) -> Self {
        let Some(value) = value.map(|value| value.trim().to_owned()) else {
            return Self::Default;
        };
        if value.is_empty() {
            return Self::Default;
        }
        if matches!(
            value.to_ascii_lowercase().as_str(),
            "off" | "none" | "direct"
        ) {
            return Self::Direct;
        }
        if value.ends_with('/') {
            Self::Custom(value)
        } else {
            Self::Custom(format!("{value}/"))
        }
    }

    /// 按尝试顺序展开的候选 URL。
    pub fn source_urls(&self, url: &str) -> Vec<String> {
        match self {
            Self::Direct => vec![url.to_owned()],
            Self::Custom(prefix) => vec![format!("{prefix}{url}"), url.to_owned()],
            Self::Default => {
                let mut urls = vec![url.to_owned()];
                urls.extend(MIRRORS.iter().map(|prefix| format!("{prefix}{url}")));
                urls
            }
        }
    }
}

/// `curl` 丢弃响应用的设备文件。
fn dev_null() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

/// 读取一个 URL 的响应体。
pub fn fetch(url: &str, policy: &MirrorPolicy) -> Result<String> {
    try_sources(url, policy, |candidate| {
        let output = run_curl(
            &[
                "-fsSL",
                "--connect-timeout",
                CONNECT_TIMEOUT,
                "--max-time",
                MAX_TIME,
            ],
            candidate,
        )?;
        Ok(String::from_utf8_lossy(&output).into_owned())
    })
}

/// 把 URL 下载到 `dest` 文件。
pub fn download(url: &str, dest: &std::path::Path, policy: &MirrorPolicy) -> Result<()> {
    try_sources(url, policy, |candidate| download_once(candidate, dest))
}

/// 单次下载；`-o` 与目标路径分两个参数传，避免路径含空格时被拆开。
fn download_once(url: &str, dest: &std::path::Path) -> Result<()> {
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            CONNECT_TIMEOUT,
            "--max-time",
            MAX_TIME,
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .status()
        .map_err(|error| curl_error(error, url))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::DownloadFailed {
            url: url.to_owned(),
            reason: format!("curl 退出码 {}", status.code().unwrap_or(-1)),
        })
    }
}

/// 调 curl，把失败统一包成 [`Error::DownloadFailed`]。
fn run_curl(args: &[&str], url: &str) -> Result<Vec<u8>> {
    let output = Command::new("curl")
        .args(args)
        .arg(url)
        .output()
        .map_err(|error| curl_error(error, url))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr
            .lines()
            .next()
            .unwrap_or("curl 退出码非零")
            .to_owned();
        return Err(Error::DownloadFailed {
            url: url.to_owned(),
            reason,
        });
    }
    Ok(output.stdout)
}

/// 起 `curl` 进程本身失败：找不到就报 [`Error::CurlMissing`]，其余归入下载失败。
fn curl_error(error: std::io::Error, url: &str) -> Error {
    if error.kind() == std::io::ErrorKind::NotFound {
        Error::CurlMissing
    } else {
        Error::DownloadFailed {
            url: url.to_owned(),
            reason: error.to_string(),
        }
    }
}

/// 按策略依次尝试各源，任一成功即返回；全部失败时上报最后一个错误。
fn try_sources<T>(
    url: &str,
    policy: &MirrorPolicy,
    mut attempt: impl FnMut(&str) -> Result<T>,
) -> Result<T> {
    let mut last: Option<Error> = None;
    for candidate in policy.source_urls(url) {
        match attempt(&candidate) {
            Ok(value) => return Ok(value),
            // curl 本身不存在，换源也没用，立即上报。
            Err(error @ Error::CurlMissing) => return Err(error),
            Err(error) => last = Some(error),
        }
    }
    Err(match last {
        // 报原始地址，不暴露内部拼接的镜像 URL，便于用户复制。
        Some(Error::DownloadFailed { reason, .. }) => Error::DownloadFailed {
            url: url.to_owned(),
            reason,
        },
        Some(error) => error,
        None => Error::DownloadFailed {
            url: url.to_owned(),
            reason: "没有可用的下载源".to_owned(),
        },
    })
}

/// 读取 `url` 跟随重定向后的最终地址，用于从 `/releases/latest` 取版本 tag。
pub fn latest_redirect(url: &str) -> Result<String> {
    let output = run_curl(
        &[
            "-fsSL",
            "-o",
            dev_null(),
            "-w",
            "%{url_effective}",
            "--connect-timeout",
            CONNECT_TIMEOUT,
            "--max-time",
            MAX_TIME,
        ],
        url,
    )?;
    Ok(String::from_utf8_lossy(&output).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 未设置或空串走默认策略，`off` 系列只走直连，其它值当前缀。
    #[test]
    fn mirror_policy_from_env() {
        assert_eq!(MirrorPolicy::from_env(None), MirrorPolicy::Default);
        assert_eq!(
            MirrorPolicy::from_env(Some("  ".to_owned())),
            MirrorPolicy::Default
        );
        for value in ["off", "NONE", "Direct"] {
            assert_eq!(
                MirrorPolicy::from_env(Some(value.to_owned())),
                MirrorPolicy::Direct
            );
        }
        assert_eq!(
            MirrorPolicy::from_env(Some("https://example.com/".to_owned())),
            MirrorPolicy::Custom("https://example.com/".to_owned())
        );
        assert_eq!(
            MirrorPolicy::from_env(Some("https://example.com".to_owned())),
            MirrorPolicy::Custom("https://example.com/".to_owned()),
            "缺尾斜杠时补上"
        );
    }

    /// 默认策略直连优先，其后是按序的镜像；自定义前缀失败回落直连。
    #[test]
    fn source_urls_follow_policy() {
        let url = "https://github.com/o/r/releases/download/v1.0.0/a";
        let default = MirrorPolicy::Default.source_urls(url);
        assert_eq!(default.len(), MIRRORS.len() + 1, "直连后接全部镜像");
        assert_eq!(default[0], url, "直连优先");
        assert!(default[1].starts_with(MIRRORS[0]));

        assert_eq!(MirrorPolicy::Direct.source_urls(url), [url]);

        let custom = MirrorPolicy::Custom("https://m/".to_owned()).source_urls(url);
        assert_eq!(custom, [format!("https://m/{url}"), url.to_owned()]);
    }
}
