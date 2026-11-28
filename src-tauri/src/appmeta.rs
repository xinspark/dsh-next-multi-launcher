//! 安装树里「app 入口」的解析（设计说明 §4.3 / §5.5）。
//!
//! Electron 在 `resources\` 下按顺序找应用入口：`app.asar` → `app\`（解包目录）→
//! `default_app.asar`，先命中即用。原版安装是 `app.asar`；换包类工具（例如 Purge）
//! 会把它移走、改成解包的 `app\` 目录，因此"这棵树有没有 app"这件事必须按同一顺序判断，
//! 否则一棵完全正常的安装树会被判成「缺少 resources\app.asar」。
//!
//! 实证（2026-11-28，本机 2.0.24-next）：换包后运行中的渲染进程命令行是
//! `--app-path=...\resources\app`，且 `app\package.json` 与 asar 内的清单
//! `version` / `dependencies["@deepseek-ai/dsh"]` 完全一致。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::asar::{self, AppPackage};

/// 原版入口文件名。
pub const ASAR_NAME: &str = "app.asar";
/// 解包 / 换包后的入口目录名。
pub const APP_DIR_NAME: &str = "app";
/// `package.json` 读取上限：与 asar 分支同量级，防止损坏的文件把内存吃穿。
const MAX_PACKAGE: u64 = 4 * 1024 * 1024;

/// 安装树里实际存在的 app 入口。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEntry {
    /// `resources\app.asar`
    Asar(PathBuf),
    /// `resources\app\`（解包目录，换包工具留下的形态）
    Dir(PathBuf),
}

impl AppEntry {
    pub fn path(&self) -> &Path {
        match self {
            AppEntry::Asar(p) | AppEntry::Dir(p) => p,
        }
    }

    /// 诊断字段值：`"asar"` / `"dir"`。
    pub fn kind(&self) -> &'static str {
        match self {
            AppEntry::Asar(_) => "asar",
            AppEntry::Dir(_) => "dir",
        }
    }
}

/// 按 Electron 的顺序确定入口；两处都不可用时返回 `None`。
///
/// 名字精确匹配，不做通配：换包工具会在同一层留下
/// `app.asar.purge-<token>.bak`、`app.dshpurge-prev` 这类旁证，通配会把它们误认成入口。
pub fn resolve(install_dir: &Path) -> Option<AppEntry> {
    let resources = install_dir.join("resources");
    let asar = resources.join(ASAR_NAME);
    if asar.is_file() {
        return Some(AppEntry::Asar(asar));
    }
    let dir = resources.join(APP_DIR_NAME);
    if dir.join("package.json").is_file() {
        return Some(AppEntry::Dir(dir));
    }
    None
}

/// 读入口里的 `package.json`（两种入口共用同一套字段提取）。
pub fn read_package(entry: &AppEntry) -> Result<AppPackage, String> {
    match entry {
        AppEntry::Asar(path) => asar::read_package(path),
        AppEntry::Dir(dir) => {
            let path = dir.join("package.json");
            let mut file = File::open(&path).map_err(|e| format!("打开失败：{e}"))?;
            let mut buf = Vec::new();
            file.by_ref()
                .take(MAX_PACKAGE)
                .read_to_end(&mut buf)
                .map_err(|e| format!("读取 package.json 失败：{e}"))?;
            let pkg: Value =
                serde_json::from_slice(&buf).map_err(|e| format!("package.json 不是 JSON：{e}"))?;
            Ok(asar::from_json(&pkg))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(tag: &str) -> PathBuf {
        crate::testutil::root(tag)
    }

    fn write(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, body).unwrap();
    }

    #[test]
    fn resolves_asar_first() {
        let dir = install("appmeta-asar");
        write(&dir.join("resources").join(ASAR_NAME), "not a real asar");
        // asar 存在时即使旁边也有解包目录，也按 Electron 的顺序取 asar
        write(
            &dir.join("resources")
                .join(APP_DIR_NAME)
                .join("package.json"),
            r#"{"version":"9.9.9"}"#,
        );
        let entry = resolve(&dir).expect("应能解析出入口");
        assert_eq!(entry.kind(), "asar");
        assert!(entry.path().ends_with(ASAR_NAME));
    }

    #[test]
    fn resolves_unpacked_dir_when_asar_is_gone() {
        let dir = install("appmeta-dir");
        write(
            &dir.join("resources")
                .join(APP_DIR_NAME)
                .join("package.json"),
            r#"{"version":"2.0.24-next","dependencies":{"@deepseek-ai/dsh":"0.2.2-rc.5"}}"#,
        );
        // 换包留下的旁证文件不能被当成入口
        write(&dir.join("resources").join("app.asar.purge-abc.bak"), "x");
        let entry = resolve(&dir).expect("解包目录应被认作入口");
        assert_eq!(entry.kind(), "dir");
        let pkg = read_package(&entry).unwrap();
        assert_eq!(pkg.shell_version, "2.0.24-next");
        assert_eq!(pkg.kernel_version, "0.2.2-rc.5");
    }

    #[test]
    fn dir_without_package_json_is_not_an_entry() {
        let dir = install("appmeta-empty-dir");
        std::fs::create_dir_all(dir.join("resources").join(APP_DIR_NAME)).unwrap();
        assert!(resolve(&dir).is_none());
    }

    #[test]
    fn nothing_installed_yields_none() {
        let dir = install("appmeta-none");
        assert!(resolve(&dir).is_none());
    }
}
