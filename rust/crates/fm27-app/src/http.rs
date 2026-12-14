//! 本地 HTTP 服务：页面、快照和配置更新。
//!
//! 只用 `std::net`，每个连接一个线程，响应后关闭连接。默认只监听
//! `127.0.0.1:8765`，不对外网开放；端口不允许复用，第二个实例会绑定失败。

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use fm27_core::Config;
use serde_json::{Value, json};

use crate::state::State;

/// 默认监听地址。
pub const HOST: &str = "127.0.0.1";
/// 默认端口。
pub const PORT: u16 = 8765;

/// 请求体上限，防止异常客户端占用内存。
const BODY_LIMIT: usize = 1_048_576;

/// 接受连接，每个连接交给一个线程处理。
///
/// 这个函数在服务运行期间不会返回；监听失败时返回错误。
pub fn serve(listener: TcpListener, state: Arc<RwLock<State>>) -> io::Result<()> {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    if let Err(error) = handle(stream, &state) {
                        eprintln!("http: {error}");
                    }
                });
            }
            Err(error) => eprintln!("http: {error}"),
        }
    }
    Ok(())
}

/// 读取一个请求并返回响应。
fn handle(mut stream: TcpStream, state: &Arc<RwLock<State>>) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(error) => {
            return respond(
                &mut stream,
                400,
                "Bad Request",
                "text/plain; charset=utf-8",
                error.to_string().as_bytes(),
            );
        }
    };

    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") => {
            let body = state
                .read()
                .map_err(|_| io::Error::other("state lock poisoned"))?
                .render();
            respond(
                &mut stream,
                200,
                "OK",
                "text/html; charset=utf-8",
                body.as_bytes(),
            )
        }
        ("GET", "/api/state") => {
            let body = state
                .read()
                .map_err(|_| io::Error::other("state lock poisoned"))?
                .snapshot_json();
            respond(
                &mut stream,
                200,
                "OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )
        }
        ("POST", "/api/config") => save_config(&mut stream, state, &request.body),
        _ => respond(
            &mut stream,
            404,
            "Not Found",
            "text/plain; charset=utf-8",
            b"not found",
        ),
    }
}

/// 校验并保存配置，然后让下一轮监视使用新参数。
fn save_config(stream: &mut TcpStream, state: &Arc<RwLock<State>>, body: &[u8]) -> io::Result<()> {
    let config = serde_json::from_slice::<Value>(body)
        .map_err(|error| error.to_string())
        .and_then(|value| Config::from_json(&value).map_err(|error| error.to_string()));
    let config = match config {
        Ok(config) => config,
        Err(error) => {
            let body = json!({ "error": error }).to_string();
            return respond(
                stream,
                400,
                "Bad Request",
                "application/json; charset=utf-8",
                body.as_bytes(),
            );
        }
    };

    let path = state
        .read()
        .map_err(|_| io::Error::other("state lock poisoned"))?
        .config_path()
        .clone();
    if let Err(error) = config.save(&path) {
        let body = json!({ "error": error.to_string() }).to_string();
        return respond(
            stream,
            500,
            "Internal Server Error",
            "application/json; charset=utf-8",
            body.as_bytes(),
        );
    }
    state
        .write()
        .map_err(|_| io::Error::other("state lock poisoned"))?
        .set_config(config);
    respond(
        stream,
        200,
        "OK",
        "application/json; charset=utf-8",
        br#"{"ok": true}"#,
    )
}

/// 一段请求：方法、路径和请求体。
struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

/// 读取请求行、必需的 `Content-Length` 和请求体。
fn read_request(stream: &mut TcpStream) -> io::Result<Request> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "empty request",
        ));
    }
    let mut parts = line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing method"))?
        .to_owned();
    let path = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing path"))?
        .to_owned();

    let mut length = 0usize;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid content length")
            })?;
        }
    }
    if length > BODY_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "request body is too large",
        ));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Request { method, path, body })
}

/// 发送一个带 `Content-Length` 的完整响应，然后关闭连接。
fn respond(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {code} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}
