//! 统一的成功和失败响应。

use serde_json::{Value, json};

pub(crate) fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

pub(crate) fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

pub(crate) fn not_connected() -> Value {
    failure(r#"not connected; send {"cmd":"connect"} first"#)
}
