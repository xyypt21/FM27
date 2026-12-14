//! 页面渲染测试：占位符、转义和离线样式。

use std::path::PathBuf;

use fm27_app::state::State;
use fm27_core::Config;

#[test]
fn renders_every_placeholder() {
    let state = State::new(Config::default(), PathBuf::from("fm27.json"));
    let html = state.render();

    assert!(html.contains("<title>FM27</title>"));
    assert!(html.contains("name=\"delta\""));
    assert!(html.contains("value=\"24\""));
    assert!(html.contains("value=\"18\""));
    assert!(html.contains("<h2>Settings</h2>"));
    assert!(!html.contains('$'), "unsubstituted placeholder in the page");
}

#[test]
fn escapes_logs() {
    let mut state = State::new(Config::default(), PathBuf::from("fm27.json"));
    state.log("<script>alert('x')</script>");
    let html = state.render();

    assert!(html.contains("&lt;script&gt;alert(&#x27;x&#x27;)&lt;/script&gt;"));
    assert!(!html.contains("<script>alert"));
}

#[test]
fn renders_unknown_without_a_snapshot() {
    let state = State::new(Config::default(), PathBuf::from("fm27.json"));
    let html = state.render();

    assert!(html.contains("Game date"));
    assert!(html.contains("unknown"));
}
