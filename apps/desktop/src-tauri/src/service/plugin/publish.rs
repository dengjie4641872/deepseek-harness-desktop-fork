use std::ffi::OsString;
use std::path::PathBuf;

use serde::Serialize;

use super::install::{build_plugin_envs, new_process_owner, run_plugin_process};
use super::verify::pnpm_direct;
use crate::{AppHandle, config};

const OUTPUT_LIMIT: usize = 4000;

#[derive(Debug, Serialize)]
pub struct PublishPackage {
    pub name: String,
    pub version: String,
    pub private: bool,
}

#[derive(Serialize)]
pub struct PublishReport {
    pub name: String,
    pub version: String,
    pub registry: Option<String>,
}

fn read_package(dir: &str) -> Result<(PathBuf, PublishPackage), String> {
    let path = PathBuf::from(dir.trim());
    let manifest = path.join("package.json");
    let text = std::fs::read_to_string(&manifest)
        .map_err(|error| format!("PLUGIN_PACKAGE_NOT_FOUND: {}: {error}", manifest.display()))?;
    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("PLUGIN_PACKAGE_INVALID: package.json 解析失败: {error}"))?;
    let name = json
        .get("name")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if name.is_empty() {
        return Err("PLUGIN_PACKAGE_INVALID: package.json 缺少 name".to_string());
    }
    let version = json
        .get("version")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if version.is_empty() {
        return Err("PLUGIN_PACKAGE_INVALID: package.json 缺少 version".to_string());
    }
    let private = json
        .get("private")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    Ok((path, PublishPackage { name, version, private }))
}

pub(crate) fn inspect_package(dir: &str) -> Result<PublishPackage, String> {
    read_package(dir).map(|(_, package)| package)
}

pub(crate) async fn publish(
    app_handle: &AppHandle,
    dir: &str,
    registry: Option<String>,
) -> Result<PublishReport, String> {
    let (path, package) = read_package(dir)?;
    if package.private {
        return Err("PLUGIN_PACKAGE_PRIVATE: package.json 标记为 private，无法发布".to_string());
    }
    let registry = registry
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if let Some(value) = &registry {
        if !(value.starts_with("http://") || value.starts_with("https://")) {
            return Err(
                "PLUGIN_REGISTRY_INVALID: registry 必须以 http:// 或 https:// 开头".to_string(),
            );
        }
    }

    let (program, mut args) = pnpm_direct(app_handle)
        .await?
        .ok_or_else(|| "PNPM_NOT_FOUND: 未找到可用的 pnpm".to_string())?;
    let bundled = config::get_pnpm_binary_path(app_handle);
    let prefer_bundled = args.iter().any(|arg| arg.as_os_str() == bundled.as_os_str());
    args.push(OsString::from("publish"));
    args.push(OsString::from("--no-git-checks"));
    if package.name.starts_with('@') {
        args.push(OsString::from("--access"));
        args.push(OsString::from("public"));
    }
    if let Some(value) = &registry {
        args.push(OsString::from("--registry"));
        args.push(OsString::from(value));
    }

    let envs = build_plugin_envs(app_handle, prefer_bundled)?;
    let window = crate::utils::operation_window(app_handle)
        .ok_or("WINDOW_NOT_FOUND: 当前档案窗口不存在")?;
    let (exit_code, output) =
        run_plugin_process(&program, &args, &path, &envs, &window, new_process_owner()).await?;
    if exit_code != 0 {
        let tail: String = output
            .chars()
            .rev()
            .take(OUTPUT_LIMIT)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return Err(format!("PNPM_PUBLISH_FAILED: exit code {exit_code}: {tail}"));
    }

    Ok(PublishReport {
        name: package.name,
        version: package.version,
        registry,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_package(content: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("package.json"), content).unwrap();
        dir
    }

    #[test]
    fn reads_name_version_and_private_flag() {
        let dir = write_package(r#"{"name":"dsh-demo","version":"1.2.3","private":true}"#);
        let (_, package) = read_package(dir.path().to_str().unwrap()).unwrap();
        assert_eq!(package.name, "dsh-demo");
        assert_eq!(package.version, "1.2.3");
        assert!(package.private);
    }

    #[test]
    fn rejects_missing_manifest() {
        let error = read_package("Z:/definitely/not/here").unwrap_err();
        assert!(error.starts_with("PLUGIN_PACKAGE_NOT_FOUND"));
    }

    #[test]
    fn rejects_missing_name_or_version() {
        let no_name = write_package(r#"{"version":"1.0.0"}"#);
        assert_eq!(
            read_package(no_name.path().to_str().unwrap()).unwrap_err(),
            "PLUGIN_PACKAGE_INVALID: package.json 缺少 name"
        );
        let no_version = write_package(r#"{"name":"dsh-demo"}"#);
        assert_eq!(
            read_package(no_version.path().to_str().unwrap()).unwrap_err(),
            "PLUGIN_PACKAGE_INVALID: package.json 缺少 version"
        );
    }

    #[test]
    fn rejects_invalid_json() {
        let dir = write_package("{");
        let error = read_package(dir.path().to_str().unwrap()).unwrap_err();
        assert!(error.starts_with("PLUGIN_PACKAGE_INVALID: package.json 解析失败"));
    }
}
