//! HTTP 路由测试：页面、快照和配置保存。

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::thread;

use fm27_app::http::serve;
use fm27_app::state::State;
use fm27_core::Config;
use serde_json::Value;

/// 启动一个只服务测试请求的服务器，返回地址和共享状态。
fn start(path: PathBuf) -> (SocketAddr, Arc<RwLock<State>>) {
    let state = Arc::new(RwLock::new(State::new(Config::default(), path)));
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind test port");
    let address = listener.local_addr().expect("local address");
    let shared = Arc::clone(&state);
    thread::spawn(move || serve(listener, shared));
    (address, state)
}

/// 发送原始请求并读取完整响应。
fn request(address: SocketAddr, text: &str) -> String {
    let mut stream = TcpStream::connect(address).expect("connect to server");
    stream.write_all(text.as_bytes()).expect("write request");
    stream.flush().expect("flush request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read response");
    response
}

/// 取响应体。
fn body(response: &str) -> &str {
    response.split_once("\r\n\r\n").expect("response body").1
}

#[test]
fn serves_the_page_and_state() {
    let (address, state) = start(PathBuf::from("fm27-test.json"));

    let page = request(
        address,
        "GET / HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
    );
    assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
    assert!(body(&page).contains("<!doctype html>"));
    assert!(body(&page).contains("<title>FM27</title>"));

    let response = request(
        address,
        "GET /api/state HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
    );
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    let actual: Value = serde_json::from_str(body(&response)).expect("state JSON");
    let expected = serde_json::to_value(state.read().expect("state").snapshot()).expect("value");
    assert_eq!(actual, expected);
}

#[test]
fn saves_a_valid_config() {
    let path = std::env::temp_dir().join(format!("fm27-http-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let (address, state) = start(path.clone());

    let payload = r#"{"delta":2,"growth_age":23,"ninety_age":21,"eighty_age":19,"seventy_age":17}"#;
    let request_text = format!(
        "POST /api/config HTTP/1.1\r\nHost: test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let response = request(address, &request_text);

    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert_eq!(body(&response), r#"{"ok": true}"#);
    let state_guard = state.read().expect("state");
    let config = state_guard.config();
    assert_eq!(config.delta(), 2);
    assert_eq!(config.ages(), (23, 21, 19, 17));
    assert_eq!(Config::load(&path), *config);
    drop(state_guard);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn rejects_an_invalid_config() {
    let (address, _state) = start(PathBuf::from("fm27-test.json"));
    let payload = r#"{"delta":0,"growth_age":23,"ninety_age":21,"eighty_age":19,"seventy_age":17}"#;
    let request_text = format!(
        "POST /api/config HTTP/1.1\r\nHost: test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let response = request(address, &request_text);

    assert!(
        response.starts_with("HTTP/1.1 400 Bad Request"),
        "{response}"
    );
    assert!(body(&response).contains("outside"));
}

#[test]
fn returns_not_found_for_unknown_paths() {
    let (address, _state) = start(PathBuf::from("fm27-test.json"));
    let response = request(
        address,
        "GET /nope HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
    );

    assert!(response.starts_with("HTTP/1.1 404 Not Found"), "{response}");
}
