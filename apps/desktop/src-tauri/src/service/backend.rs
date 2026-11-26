//! 后台账号：桌面端登录 Java 后台的唯一出口。
//!
//! 后台不发 CORS、会话 Cookie 是 `HttpOnly`，壳层网页拿不到；请求一律由宿主发起，
//! 会话只存宿主内存、不落盘，应用重启即失效。

use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

/// 后台单个请求的截止时间。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// 后台会话 Cookie 名，与后台 `Identity.SESSION_COOKIE` 保持一致。
const SESSION_COOKIE: &str = "dsh_admin_session";

pub static SESSION: Mutex<Option<String>> = Mutex::new(None);

fn current(cell: &Mutex<Option<String>>) -> Option<String> {
    cell.lock().ok().and_then(|slot| slot.clone())
}

fn replace(cell: &Mutex<Option<String>>, value: Option<String>) {
    if let Ok(mut slot) = cell.lock() {
        *slot = value;
    }
}

async fn send(
    base: &str,
    method: reqwest::Method,
    path: &str,
    payload: Option<&Value>,
    cookie: Option<&str>,
) -> Result<reqwest::Response, String> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| format!("BACKEND_REQUEST_FAILED: {error}"))?;
    let prefix = format!("{SESSION_COOKIE}=");
    let mut request = client
        .request(method, format!("{base}{path}"))
        .header(reqwest::header::ACCEPT, "application/json");
    if let Some(cookie) = cookie {
        request = request.header(reqwest::header::COOKIE, format!("{prefix}{cookie}"));
    }
    if let Some(payload) = payload {
        request = request.json(payload);
    }
    request
        .send()
        .await
        .map_err(|error| format!("BACKEND_REQUEST_FAILED: {error}"))
}

/// 后台错误体统一为 `{"error":{"code","message"}}`，映射成 `BACKEND_<CODE>: <message>`。
fn failure(status: u16, body: &[u8]) -> String {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let error = value.get("error");
    match (error.and_then(|it| it.get("code")), error.and_then(|it| it.get("message"))) {
        (Some(Value::String(code)), Some(Value::String(message))) => {
            format!("BACKEND_{}: {message}", code.to_ascii_uppercase())
        }
        _ => format!("BACKEND_HTTP_{status}"),
    }
}

async fn checked(response: reqwest::Response) -> Result<Value, String> {
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(|error| format!("BACKEND_REQUEST_FAILED: {error}"))?;
    if !status.is_success() {
        return Err(failure(status.as_u16(), &body));
    }
    Ok(serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn session_cookie(headers: &reqwest::header::HeaderMap) -> Option<String> {
    for header in headers.get_all(reqwest::header::SET_COOKIE) {
        let Ok(text) = header.to_str() else {
            continue;
        };
        let pair = text.split(';').next().unwrap_or_default();
        if let Some(value) = pair
            .strip_prefix(SESSION_COOKIE)
            .and_then(|rest| rest.strip_prefix('='))
        {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// 登录：成功后把会话记入内存，返回后台给的用户信息。
pub async fn login(
    base: &str,
    cell: &Mutex<Option<String>>,
    email: &str,
    password: &str,
) -> Result<Value, String> {
    let payload = json!({ "email": email, "password": password });
    let response = send(base, reqwest::Method::POST, "/api/auth/v1/login", Some(&payload), None).await?;
    let cookie = session_cookie(response.headers());
    let user = checked(response).await?;
    let cookie = cookie.ok_or("BACKEND_SESSION_MISSING")?;
    replace(cell, Some(cookie));
    Ok(user)
}

/// 当前登录用户；无会话或会话已失效返回 `None`。
pub async fn me(base: &str, cell: &Mutex<Option<String>>) -> Result<Option<Value>, String> {
    let Some(cookie) = current(cell) else {
        return Ok(None);
    };
    let response = send(base, reqwest::Method::GET, "/api/auth/v1/me", None, Some(&cookie)).await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        replace(cell, None);
        return Ok(None);
    }
    checked(response).await.map(Some)
}

/// 退出登录：无论后台是否可达都清空本地会话。
pub async fn logout(base: &str, cell: &Mutex<Option<String>>) -> Result<(), String> {
    let cookie = current(cell);
    replace(cell, None);
    let Some(cookie) = cookie else {
        return Ok(());
    };
    let response = send(base, reqwest::Method::POST, "/api/auth/v1/logout", None, Some(&cookie)).await?;
    checked(response).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{json, Value};
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

    use super::*;

    async fn response_server(
        status: &'static str,
        headers: &'static str,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<(String, Vec<u8>)>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(3), async move {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut head = String::new();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    assert_ne!(socket.read_line(&mut line).await.unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    head.push_str(&line);
                }
                let mut body = vec![0; length];
                socket.read_exact(&mut body).await.unwrap();
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
                    body.len()
                );
                socket.get_mut().write_all(response.as_bytes()).await.unwrap();
                (head, body)
            })
            .await
            .expect("isolated loopback server must finish within three seconds")
        });
        (format!("http://127.0.0.1:{port}"), server)
    }

    const USER: &str = r#"{"id":"u1","name":"管理员","email":"admin@localhost","role":"admin","group_ids":[]}"#;
    const COOKIE: &str = "Set-Cookie: dsh_admin_session=dshk_abc; HttpOnly; Path=/; SameSite=Lax\r\n";

    #[tokio::test]
    async fn login_sends_credentials_and_keeps_the_session_cookie() {
        let (base, server) = response_server("200 OK", COOKIE, USER).await;
        let cell = Mutex::new(None);
        let user = login(&base, &cell, "admin@localhost", "correct horse battery").await;
        let (head, body) = server.await.unwrap();
        assert_eq!(user.unwrap(), serde_json::from_str::<Value>(USER).unwrap());
        assert_eq!(current(&cell).as_deref(), Some("dshk_abc"));
        assert_eq!(head.lines().next().unwrap(), "POST /api/auth/v1/login HTTP/1.1");
        assert!(head.to_ascii_lowercase().contains("content-type: application/json\r\n"));
        assert!(!head.to_ascii_lowercase().contains("\r\ncookie:"));
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({ "email": "admin@localhost", "password": "correct horse battery" })
        );
    }

    #[tokio::test]
    async fn login_rejections_carry_the_backend_error_and_keep_no_session() {
        let cases = [
            ("401 Unauthorized", r#"{"error":{"code":"invalid_credentials","message":"邮箱或密码错误"}}"#, "BACKEND_INVALID_CREDENTIALS: 邮箱或密码错误"),
            ("429 Too Many Requests", r#"{"error":{"code":"too_many_attempts","message":"尝试次数过多，请稍后再试"}}"#, "BACKEND_TOO_MANY_ATTEMPTS: 尝试次数过多，请稍后再试"),
            ("400 Bad Request", r#"{"error":{"code":"invalid_request","message":"email: 邮箱格式无效"}}"#, "BACKEND_INVALID_REQUEST: email: 邮箱格式无效"),
            ("502 Bad Gateway", "<html>bad gateway</html>", "BACKEND_HTTP_502"),
        ];
        for (status, body, expected) in cases {
            let (base, server) = response_server(status, "", body).await;
            let cell = Mutex::new(None);
            let error = login(&base, &cell, "admin@localhost", "wrong-password").await;
            server.await.unwrap();
            assert_eq!(error.unwrap_err(), expected);
            assert_eq!(current(&cell), None);
        }
    }

    #[tokio::test]
    async fn login_without_session_cookie_is_reported_and_keeps_no_session() {
        let (base, server) = response_server("200 OK", "", USER).await;
        let cell = Mutex::new(None);
        let error = login(&base, &cell, "admin@localhost", "correct horse battery").await;
        server.await.unwrap();
        assert_eq!(error.unwrap_err(), "BACKEND_SESSION_MISSING");
        assert_eq!(current(&cell), None);
    }

    #[tokio::test]
    async fn me_without_session_skips_the_network() {
        let cell = Mutex::new(None);
        assert_eq!(me("http://127.0.0.1:9", &cell).await.unwrap(), None);
    }

    #[tokio::test]
    async fn me_sends_the_session_cookie() {
        let (base, server) = response_server("200 OK", "", USER).await;
        let cell = Mutex::new(None);
        replace(&cell, Some("dshk_abc".to_string()));
        let user = me(&base, &cell).await;
        let (head, body) = server.await.unwrap();
        assert_eq!(user.unwrap(), Some(serde_json::from_str::<Value>(USER).unwrap()));
        assert_eq!(head.lines().next().unwrap(), "GET /api/auth/v1/me HTTP/1.1");
        assert!(head.to_ascii_lowercase().contains("\r\ncookie: dsh_admin_session=dshk_abc\r\n"));
        assert!(body.is_empty());
        assert_eq!(current(&cell).as_deref(), Some("dshk_abc"));
    }

    #[tokio::test]
    async fn me_with_expired_session_clears_it() {
        let (base, server) = response_server("401 Unauthorized", "", r#"{"error":{"code":"unauthorized","message":"请先登录"}}"#).await;
        let cell = Mutex::new(None);
        replace(&cell, Some("dshk_stale".to_string()));
        let user = me(&base, &cell).await;
        server.await.unwrap();
        assert_eq!(user.unwrap(), None);
        assert_eq!(current(&cell), None);
    }

    #[tokio::test]
    async fn logout_clears_the_session_even_when_the_backend_is_unreachable() {
        let cell = Mutex::new(None);
        replace(&cell, Some("dshk_abc".to_string()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let error = logout(&format!("http://127.0.0.1:{port}"), &cell).await;
        assert!(error.unwrap_err().starts_with("BACKEND_REQUEST_FAILED: "));
        assert_eq!(current(&cell), None);
    }

    #[tokio::test]
    async fn logout_tells_the_backend_and_clears_the_session() {
        let (base, server) = response_server("200 OK", "", "{}").await;
        let cell = Mutex::new(None);
        replace(&cell, Some("dshk_abc".to_string()));
        logout(&base, &cell).await.unwrap();
        let (head, body) = server.await.unwrap();
        assert_eq!(head.lines().next().unwrap(), "POST /api/auth/v1/logout HTTP/1.1");
        assert!(head.to_ascii_lowercase().contains("\r\ncookie: dsh_admin_session=dshk_abc\r\n"));
        assert!(body.is_empty());
        assert_eq!(current(&cell), None);
    }
}
