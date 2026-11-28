//! 版本目录：三条渠道的"可下载版本"清单。
//!
//! | 渠道 | 来源 | 形态 |
//! |---|---|---|
//! | `next` | GitHub `anywhere-labs/dsh-desktop`，`prerelease=false` | 便携 zip |
//! | `next-preview` | 同仓库，`prerelease=true` | 便携 zip（前缀是 `DSH-Desktop-Beta-`） |
//! | `native` | 官网固定直链 | 安装器 exe，**只有 latest** |
//!
//! 只做清单与链接，真正的下载由前端触发（浏览器或下载器）。

use serde::Serialize;
use serde_json::Value;
use std::error::Error;
use std::time::Duration;

/// DSH-NEXT 仓库。
pub const NEXT_REPO: &str = "anywhere-labs/dsh-desktop";
/// 原生 DSH 桌面端固定直链（官网只提供 latest，无历史版本、无公开哈希）。
pub const NATIVE_WIN_URL: &str = "https://download.deepseek.com/desktop/dsh-latest-windows-x64.exe";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    /// `next` / `next-preview` / `native`
    pub channel: String,
    pub tag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    /// 文件大小（字节）；拿不到就是 0
    pub size: u64,
    pub asset_name: String,
    /// 资产形态：`installer`（安装包）/ `portable`（便携包）。
    /// 同一 release 同时挂多个资产时按下面的 `pick_asset` 优先级挑选。
    pub kind: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    pub prerelease: bool,
    /// 该版本对应的内核（`@deepseek-ai/dsh`）版本，从 release 正文的
    /// `上游版本：DeepSeek Harness vX` 实时解析；解析不到就是 `None`，不猜。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernel_version: Option<String>,
    /// 仅「latest」条目有：它此刻指向的真实应用版本（如 `v2.0.21-next`）。
    /// `latest` 本身不是固定地址，是每次加载**实时**取最新 release 得到的。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
}

/// 两条 DSH-NEXT 渠道的清单（同一次请求的结果）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPair {
    pub next: Vec<CatalogEntry>,
    pub preview: Vec<CatalogEntry>,
}

/// 资产的形态标签，前端据此显示「安装包 / 便携版」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Installer,
    Portable,
}

impl AssetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AssetKind::Installer => "installer",
            AssetKind::Portable => "portable",
        }
    }
}

/// 在一条 release 的资产名里挑「用户该下载的那个」。
///
/// 优先级（先命中先返回）：
/// 1. 非便携的 `.exe` 且名字含 setup / installer / 安装 → 安装包
/// 2. 任意非便携 `.exe`（electron-builder 默认产物名不带 setup）→ 安装包
/// 3. `.zip` → 便携包（历史资产形态）
/// 4. 便携 `.exe`（`*Portable.exe`）→ 便携包
///
/// `.blockmap` / `latest.yml` / `.dmg` 之类不会被选中。
pub fn pick_asset<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<(&'a str, AssetKind)> {
    let names: Vec<&str> = names.into_iter().collect();
    let is_exe = |n: &str| n.to_ascii_lowercase().ends_with(".exe");
    let is_portable = |n: &str| n.to_ascii_lowercase().contains("portable");
    let is_setup = |n: &str| {
        let lower = n.to_ascii_lowercase();
        lower.contains("setup") || lower.contains("installer") || n.contains("安装")
    };

    // 1) 明确的安装包
    if let Some(name) = names
        .iter()
        .copied()
        .find(|n| is_exe(n) && !is_portable(n) && is_setup(n))
    {
        return Some((name, AssetKind::Installer));
    }
    // 2) 其它非便携 exe
    if let Some(name) = names.iter().copied().find(|n| is_exe(n) && !is_portable(n)) {
        return Some((name, AssetKind::Installer));
    }
    // 3) zip（历史上只有便携包）
    if let Some(name) = names
        .iter()
        .copied()
        .find(|n| n.to_ascii_lowercase().ends_with(".zip"))
    {
        return Some((name, AssetKind::Portable));
    }
    // 4) 兜底：便携 exe
    names
        .iter()
        .copied()
        .find(|n| is_exe(n))
        .map(|name| (name, AssetKind::Portable))
}

/// 查某个渠道的可用版本。
///
/// `mirror` 是用户在设置里填的加速前缀（空串 = 直连）。API 请求与安装包地址共用它：
/// 实测 `gh-proxy.com` 能代理 `api.github.com`，因此「版本查询」也能走同一条路。
pub fn list(channel: &str, mirror: &str) -> Result<Vec<CatalogEntry>, String> {
    match channel {
        "native" => Ok(native_entry()),
        "next" => Ok(entries_from(&fetch_releases(mirror)?, false)),
        "next-preview" => Ok(entries_from(&fetch_releases(mirror)?, true)),
        other => Err(format!("未知渠道：{other}")),
    }
}

/**
 * 两条 DSH-NEXT 渠道共用**一次**请求。
 *
 * 正式与预览是同一份 `/releases?per_page=30` 的不同视图，只是按 `prerelease` 分流。
 * 各发一次等于把同一份约 600 KB 拉两遍：既费未登录配额，也会让"一条连接被截断"
 * 看起来像"某个渠道坏了"——2026-11-28 现场就是这么误判的。
 */
pub fn list_pair(mirror: &str) -> Result<(Vec<CatalogEntry>, Vec<CatalogEntry>), String> {
    let releases = fetch_releases(mirror)?;
    Ok((
        entries_from(&releases, false),
        entries_from(&releases, true),
    ))
}

/// 原生 DSH：只有一条 latest，且无法校验（官网不提供哈希）。
fn native_entry() -> Vec<CatalogEntry> {
    vec![CatalogEntry {
        channel: "native".into(),
        tag: "latest".into(),
        published_at: None,
        size: 0,
        asset_name: "dsh-latest-windows-x64.exe".into(),
        kind: AssetKind::Installer.as_str().to_string(),
        url: NATIVE_WIN_URL.into(),
        digest: None,
        prerelease: false,
        kernel_version: None,
        app_version: None,
    }]
}

/// 从 release 正文里解析内核版本：`上游版本：DeepSeek Harness v0.2.1-rc.4`。
///
/// 这是**实时**取的信息（正文随 release 变），不写死；解析不到返回 `None`。
fn kernel_from_body(body: &str) -> Option<String> {
    const MARKER: &str = "DeepSeek Harness v";
    let idx = body.find(MARKER)?;
    let rest = &body[idx + MARKER.len()..];
    let ver: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        .collect();
    let ver = ver.trim_end_matches(['.', '-', '+']).to_string();
    if ver.is_empty() || !ver.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        None
    } else {
        Some(ver)
    }
}

/// 把 GitHub 的状态码翻成人话。
///
/// 403/429 几乎总是**未登录限流**（60 次/小时/IP）——用户看到的应该是
/// “几点恢复 / 换个办法”，而不是一个裸数字。
pub(crate) fn github_error(code: u16, reset_at: Option<i64>) -> String {
    match code {
        403 | 429 => {
            let when = reset_at
                .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                .map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string());
            match when {
                Some(t) => format!(
                    "GitHub 限流（{code}）：未登录每小时 60 次，{t} 后恢复；也可点「打开 Releases」在浏览器下载"
                ),
                None => format!(
                    "GitHub 限流（{code}）：未登录每小时 60 次，请稍后重试，或点「打开 Releases」在浏览器下载"
                ),
            }
        }
        404 => "上游仓库或发布不存在（404）".to_string(),
        other => format!("GitHub 返回 {other}"),
    }
}

/// 默认加速前缀：第三方代理随时可能失效，所以取清单时**不经前缀再试一次**（见 `fetch_releases`）。
pub const DEFAULT_MIRROR: &str = "https://gh-proxy.com/";

const RELEASES_API: &str =
    "https://api.github.com/repos/anywhere-labs/dsh-desktop/releases?per_page=30";

/// 拼接 API 地址：`mirror` 为空 = 不经加速前缀（仍会走系统代理）。
fn api_url(mirror: &str) -> String {
    let prefix = mirror.trim().trim_end_matches('/');
    if prefix.is_empty() {
        RELEASES_API.to_string()
    } else {
        format!("{prefix}/{RELEASES_API}")
    }
}

/// 把错误链摊平。外层往往只有一句 `error decoding response body`，
/// 真正原因（读到一半断、返回的是 HTML、证书问题）藏在 source 里。
fn error_chain(err: &dyn Error) -> String {
    let mut parts = vec![err.to_string()];
    let mut src = err.source();
    while let Some(s) = src {
        parts.push(s.to_string());
        src = s.source();
    }
    parts.join(" ← ")
}

/// 统一的网络客户端：连接 5 s、整体 20 s。
///
/// 分开设的理由：经系统代理建立隧道可能慢（连接超时该早点斩），
/// 而整段响应体约 680 KB，读完需要余量——只给一个 10 s 总超时，
/// 就会在"头回来了、body 读到一半"时失败（2026-11-28 现场）。
pub(crate) fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!(
            "dsh-next-multi-launcher/",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("初始化网络客户端失败：{e}"))
}

/// 一次尝试的结果：`Err((retryable, 文案))`。
///
/// `retryable` 只对**传输层/解码**问题为真（连接断、读到一半断、响应不是 JSON）；
/// HTTP 4xx/5xx 不重试——限流与 404 重试只会更快耗尽配额。
type Attempt = Result<Vec<Value>, (bool, String)>;

fn fetch_once(client: &reqwest::blocking::Client, url: &str, via: &str) -> Attempt {
    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|err| (true, format!("{via}请求失败：{}", error_chain(&err))))?;
    let status = resp.status();
    if !status.is_success() {
        // `X-RateLimit-Reset`（Unix 秒）能直接告诉用户几点恢复
        let reset = resp
            .headers()
            .get("x-ratelimit-reset")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<i64>().ok());
        return Err((
            false,
            format!("{via}{}", github_error(status.as_u16(), reset)),
        ));
    }
    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("?")
        .to_string();
    let bytes = resp.bytes().map_err(|err| {
        (
            true,
            format!(
                "{via}读取响应失败（Content-Type {ctype}）：{}",
                error_chain(&err)
            ),
        )
    })?;
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Array(list)) => Ok(list),
        Ok(_) => Err((
            true,
            format!(
                "{via}响应不是数组（{} B，Content-Type {ctype}）",
                bytes.len()
            ),
        )),
        Err(err) => Err((
            true,
            format!(
                "{via}响应不是 JSON（{} B，Content-Type {ctype}）：{err}",
                bytes.len()
            ),
        )),
    }
}

/// 取一份 release 清单：先按设置的加速前缀，失败再**不经前缀**兜底；每条路最多试两次。
///
/// 兜底是必须的：默认带加速前缀，代理挂了不能等于"上不了网"。
fn fetch_releases(mirror: &str) -> Result<Vec<Value>, String> {
    let client = http_client()?;
    let prefix = mirror.trim().trim_end_matches('/');
    let mut hops: Vec<&str> = Vec::new();
    if !prefix.is_empty() {
        hops.push(prefix);
    }
    hops.push("");

    let mut failures: Vec<String> = Vec::new();
    for hop in hops {
        let url = api_url(hop);
        let via = if hop.is_empty() {
            "不经加速前缀 ".to_string()
        } else {
            format!("经 {hop} ")
        };
        let mut last: Option<String> = None;
        for attempt in 0..2 {
            if attempt == 1 {
                // 瞬时抖动给一次几乎不花时间的重试
                std::thread::sleep(Duration::from_millis(300));
            }
            match fetch_once(&client, &url, &via) {
                Ok(list) => return Ok(list),
                Err((retryable, msg)) => {
                    last = Some(msg);
                    if !retryable {
                        break;
                    }
                }
            }
        }
        if let Some(msg) = last {
            failures.push(msg);
        }
    }
    Err(failures.join("；"))
}

/// 一份 release 清单 → 某个渠道的条目（含 `latest`）。纯函数，好测。
fn entries_from(list: &[Value], want_prerelease: bool) -> Vec<CatalogEntry> {
    let mut out = Vec::new();
    for rel in list {
        let prerelease = rel
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if prerelease != want_prerelease {
            continue;
        }
        // 正式渠道里混着旧的 `v2.0.x`（无 -next 后缀），NEXT 已取代稳定通道，只取 -next
        let tag = rel
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if !want_prerelease && !tag.ends_with("-next") {
            continue;
        }

        let assets = rel.get("assets").and_then(|v| v.as_array());
        let Some(assets) = assets else { continue };
        // 一个 release 常同时挂安装包与便携包：挑“用户该下载的那个”（安装包优先）。
        let named: Vec<(&str, &serde_json::Value)> = assets
            .iter()
            .filter_map(|a| a.get("name").and_then(|v| v.as_str()).map(|name| (name, a)))
            .collect();
        let Some((chosen, kind)) = pick_asset(named.iter().map(|(name, _)| *name)) else {
            continue;
        };
        let Some(asset) = named
            .iter()
            .find(|(name, _)| *name == chosen)
            .map(|(_, a)| *a)
        else {
            continue;
        };

        out.push(CatalogEntry {
            channel: if want_prerelease {
                "next-preview".into()
            } else {
                "next".into()
            },
            tag: tag.to_string(),
            published_at: rel
                .get("published_at")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            size: asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
            asset_name: chosen.to_string(),
            kind: kind.as_str().to_string(),
            url: asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            digest: asset
                .get("digest")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            prerelease,
            kernel_version: rel
                .get("body")
                .and_then(|v| v.as_str())
                .and_then(kernel_from_body),
            app_version: None,
        });
    }

    // 「latest」不是写死的地址：每次加载都用上面这次实时请求的结果现算——
    // 取当前最新 release 的版本号、安装包地址与内核版本，复制出一条 tag=latest 的条目。
    if let Some(newest) = out.first().cloned() {
        let mut latest = newest;
        latest.app_version = Some(latest.tag.clone());
        latest.tag = "latest".to_string();
        out.insert(0, latest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_channel_has_single_latest() {
        let list = list("native", "").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].tag, "latest");
        assert!(list[0].url.starts_with("https://download.deepseek.com/"));
    }

    #[test]
    fn kernel_parsed_from_release_body() {
        // 取自真实 release 正文
        let stable = "**上游版本：** [DeepSeek Harness v0.2.1-rc.4](https://github.com/deepseek-ai/deepseek-harness/releases/tag/dsh-v0.2.1-rc.4)。";
        assert_eq!(kernel_from_body(stable).as_deref(), Some("0.2.1-rc.4"));

        let beta = "本次 Beta 更新将上游升级至预发布版 DeepSeek Harness v0.2.2-alpha.2，新增…";
        assert_eq!(kernel_from_body(beta).as_deref(), Some("0.2.2-alpha.2"));

        // 解析不到就返回 None，不猜
        assert_eq!(kernel_from_body("本次更新修复若干问题"), None);
        assert_eq!(kernel_from_body("DeepSeek Harness v"), None);
    }

    #[test]
    fn unknown_channel_is_an_error() {
        assert!(list("bogus", "").is_err());
    }

    fn sample_release(tag: &str, prerelease: bool, asset: &str, size: u64) -> Value {
        serde_json::json!({
            "tag_name": tag,
            "prerelease": prerelease,
            "published_at": "2026-11-28T00:00:00Z",
            "body": "上游版本：DeepSeek Harness v0.2.2-rc.5",
            "assets": [{
                "name": asset,
                "size": size,
                "browser_download_url": format!("https://example.com/{asset}"),
                "digest": null
            }]
        })
    }

    #[test]
    fn api_url_composes_mirror_prefix() {
        assert_eq!(api_url(""), RELEASES_API);
        assert_eq!(api_url("   "), RELEASES_API);
        let via_mirror = format!("https://gh-proxy.com/{RELEASES_API}");
        assert_eq!(api_url("https://gh-proxy.com/"), via_mirror);
        assert_eq!(api_url("https://gh-proxy.com"), via_mirror);
        assert_eq!(api_url("  https://gh-proxy.com/  "), via_mirror);
    }

    /// 一次请求的载荷要能同时切出两条渠道（2026-11-28 那次误判的根源就是各拉一遍）。
    #[test]
    fn entries_from_splits_one_payload_into_two_channels() {
        let payload = vec![
            sample_release(
                "v2.0.24-next",
                false,
                "DSH-Desktop-Setup-2.0.24-next-x64.exe",
                100,
            ),
            sample_release(
                "v2.0.24-beta.2",
                true,
                "DSH-Desktop-Beta-2.0.24-beta.2-x64.exe",
                200,
            ),
            // 旧的稳定通道（无 -next 后缀）已经不被 NEXT 使用，应被丢掉
            sample_release("v2.0.20", false, "DSH-Desktop-Setup-2.0.20-x64.exe", 300),
            // 没有任何可用资产
            sample_release("v2.0.19-next", false, "notes.txt", 1),
        ];

        let next = entries_from(&payload, false);
        assert_eq!(next.len(), 2, "1 条正式 + latest");
        assert_eq!(next[0].tag, "latest");
        assert_eq!(next[0].app_version.as_deref(), Some("v2.0.24-next"));
        assert_eq!(next[1].tag, "v2.0.24-next");
        assert_eq!(next[1].kernel_version.as_deref(), Some("0.2.2-rc.5"));

        let preview = entries_from(&payload, true);
        assert_eq!(preview.len(), 2, "1 条预览 + latest");
        assert_eq!(preview[1].tag, "v2.0.24-beta.2");
        assert!(preview[1].prerelease);
        assert_eq!(preview[0].tag, "latest");
    }

    #[test]
    fn native_is_an_installer() {
        let list = list("native", "").unwrap();
        assert_eq!(list[0].kind, "installer");
    }

    #[test]
    fn prefers_installer_over_portable_zip() {
        let names = [
            "DSH-Desktop-2.0.21-next-x64-Portable.zip",
            "DSH-Desktop-Setup-2.0.21-next-x64.exe",
        ];
        assert_eq!(
            pick_asset(names),
            Some((
                "DSH-Desktop-Setup-2.0.21-next-x64.exe",
                AssetKind::Installer
            ))
        );
    }

    #[test]
    fn bare_exe_counts_as_installer() {
        // electron-builder 的默认产物名不含 setup
        let names = [
            "latest.yml",
            "DSH-Desktop-2.0.21-next-x64.exe",
            "DSH-Desktop-2.0.21-next-x64.exe.blockmap",
        ];
        assert_eq!(
            pick_asset(names),
            Some(("DSH-Desktop-2.0.21-next-x64.exe", AssetKind::Installer))
        );
    }

    #[test]
    fn falls_back_to_portable_zip() {
        let names = ["DSH-Desktop-Beta-2.1.0-x64-Portable.zip", "latest.yml"];
        assert_eq!(
            pick_asset(names),
            Some((
                "DSH-Desktop-Beta-2.1.0-x64-Portable.zip",
                AssetKind::Portable
            ))
        );
    }

    #[test]
    fn portable_exe_is_last_resort() {
        let names = ["DSH-Desktop-2.0.21-next-x64-Portable.exe"];
        assert_eq!(
            pick_asset(names),
            Some((
                "DSH-Desktop-2.0.21-next-x64-Portable.exe",
                AssetKind::Portable
            ))
        );
    }

    #[test]
    fn skips_releases_without_usable_asset() {
        let names = [
            "latest.yml",
            "DSH-Desktop-2.0.21-next-x64.dmg",
            "checksums.txt",
        ];
        assert_eq!(pick_asset(names), None);
    }
}
