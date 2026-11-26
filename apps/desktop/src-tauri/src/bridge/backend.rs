//! 后台账号命令：会话由宿主持有，只有壳层网页可调用（内嵌 Harness 网页不在放行名单）。

use serde_json::Value;

use crate::config::BACKEND_URL;
use crate::service::backend::{self, SESSION};

#[tauri::command]
pub async fn backend_login(email: String, password: String) -> Result<Value, String> {
    let email = email.trim().to_lowercase();
    if email.is_empty() || password.is_empty() {
        return Err("BACKEND_INPUT_REQUIRED: 请输入邮箱和密码".to_string());
    }
    backend::login(BACKEND_URL, &SESSION, &email, &password).await
}

#[tauri::command]
pub async fn backend_me() -> Result<Option<Value>, String> {
    backend::me(BACKEND_URL, &SESSION).await
}

#[tauri::command]
pub async fn backend_logout() -> Result<(), String> {
    backend::logout(BACKEND_URL, &SESSION).await
}
