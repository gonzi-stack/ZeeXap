use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::error::{Result, ZeexapError};

use super::state::{Bridge, McpConfig};
use super::tools;

type TextResult = std::result::Result<String, String>;

const MAX_BODY: usize = 1_048_576;
const PROTOCOL_VERSION: &str = "2024-11-05";
const READ_TIMEOUT_MS: u64 = 10_000;

pub struct Server {
    shutdown: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    port: u16,
    token: String,
}

impl Server {
    pub fn start(config: McpConfig, bridge: Bridge, data_dir: PathBuf) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", config.port)).map_err(|error| {
            ZeexapError::Network(format!(
                "no pude abrir el puerto {} ({}): {error}",
                config.port,
                error.kind()
            ))
        })?;

        listener
            .set_nonblocking(true)
            .map_err(|error| ZeexapError::Network(error.to_string()))?;

        let port = listener
            .local_addr()
            .map(|addr| addr.port())
            .unwrap_or(config.port);

        let shutdown = Arc::new(AtomicBool::new(false));
        let flag = shutdown.clone();
        let token = config.token.clone();

        let thread = std::thread::Builder::new()
            .name(String::from("zeexap-mcp"))
            .spawn({
                let token = token.clone();
                move || accept_loop(listener, flag, bridge, data_dir, token)
            })
            .map_err(|error| ZeexapError::Network(error.to_string()))?;

        Ok(Self {
            shutdown,
            thread: Some(thread),
            port,
            token,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn requires_token(&self) -> bool {
        !self.token.is_empty()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn accept_loop(
    listener: TcpListener,
    shutdown: Arc<AtomicBool>,
    bridge: Bridge,
    data_dir: PathBuf,
    token: String,
) {
    while !shutdown.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let bridge = bridge.clone();
                let data_dir = data_dir.clone();
                let token = token.clone();
                std::thread::spawn(move || handle(stream, &bridge, &data_dir, &token));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(200)),
        }
    }
}

fn handle(mut stream: TcpStream, bridge: &Bridge, data_dir: &std::path::Path, token: &str) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(READ_TIMEOUT_MS)));
    let _ = stream.set_nodelay(true);

    let request = match read_request(&mut stream) {
        Some(request) => request,
        None => return,
    };

    if !token.is_empty() && !authorized(&request, token) {
        let body = json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": { "code": -32001, "message": "falta el token de zeexap" }
        });

        let _ = respond(&mut stream, 401, &body.to_string());
        return;
    }

    if request.method != "POST" {
        let _ = respond_text(
            &mut stream,
            200,
            "zeexap MCP listo. Usa POST a esta misma direccion con JSON-RPC 2.0.",
        );
        return;
    }

    let payload: Value = match serde_json::from_str(&request.body) {
        Ok(value) => value,
        Err(error) => {
            let body = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("JSON invalido: {error}") }
            });
            let _ = respond(&mut stream, 200, &body.to_string());
            return;
        }
    };

    match dispatch(bridge, data_dir, &payload) {
        Some(response) => {
            let _ = respond(&mut stream, 200, &response.to_string());
        }
        None => {
            let _ = respond(&mut stream, 202, "");
        }
    }
}

fn dispatch(bridge: &Bridge, data_dir: &std::path::Path, payload: &Value) -> Option<Value> {
    let id = payload.get("id").cloned().unwrap_or(Value::Null);
    let method = payload.get("method").and_then(Value::as_str).unwrap_or("");
    let params = payload.get("params").cloned().unwrap_or_else(|| json!({}));

    if id.is_null() && method.starts_with("notifications/") {
        return None;
    }

    let result = match method {
        "initialize" => json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "zeexap", "version": crate::APP_VERSION },
            "instructions": "zeexap controla Apache, MySQL, respaldos, SQL y el VPS. Usa estado y consola para mirar antes de tocar."
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools::definitions() }),
        "tools/call" => match tool_call(bridge, data_dir, &params) {
            Ok(text) => json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            }),
            Err(error) => json!({
                "content": [{ "type": "text", "text": error }],
                "isError": true
            }),
        },
        other => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("metodo no soportado: {other}") }
            }));
        }
    };

    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tool_call(bridge: &Bridge, data_dir: &std::path::Path, params: &Value) -> TextResult {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| String::from("falta el nombre de la herramienta"))?;

    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    tools::call(bridge, data_dir, name, &args)
}

struct Request {
    method: String,
    headers: Vec<(String, String)>,
    body: String,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];

    loop {
        let read = read_some(stream, &mut chunk)?;
        if read == 0 {
            break;
        }

        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > MAX_BODY + 8192 {
            return None;
        }

        if let Some(position) = find_header_end(&buffer) {
            let head = String::from_utf8_lossy(&buffer[..position]).to_string();
            let mut lines = head.lines();
            let method = lines.next()?.split_whitespace().next()?.to_string();
            let mut headers = Vec::new();
            let mut content_length = 0;

            for line in lines {
                let (key, value) = line.split_once(':')?;
                let key = key.trim().to_lowercase();
                let value = value.trim().to_string();

                if key == "content-length" {
                    content_length = value.parse().unwrap_or(0);
                }

                headers.push((key, value));
            }

            let body_start = position + 4;
            let mut body = buffer[body_start..].to_vec();

            while body.len() < content_length {
                let read = read_some(stream, &mut chunk)?;
                if read == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..read]);
            }

            let text = String::from_utf8_lossy(&body[..body.len().min(MAX_BODY)]).to_string();
            return Some(Request {
                method,
                headers,
                body: text,
            });
        }
    }

    None
}

fn read_some(stream: &mut TcpStream, chunk: &mut [u8]) -> Option<usize> {
    match stream.read(chunk) {
        Ok(read) => Some(read),
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
            std::thread::sleep(std::time::Duration::from_millis(5));
            stream.read(chunk).ok()
        }
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
            std::thread::sleep(std::time::Duration::from_millis(5));
            stream.read(chunk).ok()
        }
        Err(_) => None,
    }
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn authorized(request: &Request, token: &str) -> bool {
    request
        .headers
        .iter()
        .find(|(key, _)| key == "authorization")
        .map(|(_, value)| {
            let value = value.trim();
            let candidate = match value.len() > 7 && value[..7].eq_ignore_ascii_case("bearer ") {
                true => &value[7..],
                false => value,
            };

            candidate.trim() == token
        })
        .unwrap_or(false)
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    write_response(stream, status, "application/json", body)
}

fn respond_text(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    write_response(stream, status, "text/plain; charset=utf-8", body)
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "OK",
    };

    let response = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Headers: content-type, authorization, mcp-session-id\r\n\
         Access-Control-Allow-Methods: POST, GET, OPTIONS\r\n\
         \r\n{body}",
        body.len()
    );

    stream.write_all(response.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, body: &str, token: Option<&str>) -> Request {
        let mut headers = vec![(String::from("host"), String::from("localhost"))];
        if let Some(token) = token {
            headers.push((String::from("authorization"), format!("Bearer {token}")));
        }

        Request {
            method: method.to_string(),
            headers,
            body: body.to_string(),
        }
    }

    #[test]
    fn detects_header_end() {
        assert_eq!(find_header_end(b"GET / HTTP/1.1\r\n\r\nbody"), Some(14));
        assert!(find_header_end(b"sin fin").is_none());
    }

    #[test]
    fn checks_bearer_token() {
        assert!(authorized(&request("POST", "", Some("abc")), "abc"));
        assert!(!authorized(&request("POST", "", Some("otro")), "abc"));
        assert!(!authorized(&request("POST", "", None), "abc"));
    }

    #[test]
    fn initialize_reports_tools_capability() {
        let (sender, _receiver) = std::sync::mpsc::channel();
        let bridge = super::super::state::bridge(sender, "0.1.0");
        let payload = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" });
        let response = dispatch(&bridge, std::path::Path::new("."), &payload).expect("respuesta");

        assert_eq!(response["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert!(response["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn notifications_have_no_response() {
        let (sender, _receiver) = std::sync::mpsc::channel();
        let bridge = super::super::state::bridge(sender, "0.1.0");
        let payload = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert!(dispatch(&bridge, std::path::Path::new("."), &payload).is_none());
    }

    #[test]
    fn tools_list_returns_tools() {
        let (sender, _receiver) = std::sync::mpsc::channel();
        let bridge = super::super::state::bridge(sender, "0.1.0");
        let payload = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
        let response = dispatch(&bridge, std::path::Path::new("."), &payload).expect("respuesta");
        let tools = response["result"]["tools"].as_array().expect("lista");

        assert!(tools.len() >= 10);
    }

    #[test]
    fn unknown_method_returns_error() {
        let (sender, _receiver) = std::sync::mpsc::channel();
        let bridge = super::super::state::bridge(sender, "0.1.0");
        let payload = json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list" });
        let response = dispatch(&bridge, std::path::Path::new("."), &payload).expect("respuesta");

        assert_eq!(response["error"]["code"], -32601);
    }

    #[test]
    fn serves_json_rpc_over_http() {
        use std::io::Write;
        use std::net::TcpStream;

        let (sender, _receiver) = std::sync::mpsc::channel();
        let bridge = super::super::state::bridge(sender, "0.1.0");
        let config = McpConfig {
            enabled: true,
            port: 0,
            token: String::new(),
        };

        let server =
            Server::start(config, bridge, std::path::PathBuf::from(".")).expect("servidor");
        let port = server.port();

        let body = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/list" }).to_string();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("conexion");
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).expect("envio");

        let mut response = String::new();
        stream.read_to_string(&mut response).expect("lectura");

        assert!(response.contains("HTTP/1.1 200"));
        assert!(response.contains("vps_comparar"));
    }

    #[test]
    fn accepts_body_sent_after_headers() {
        use std::io::Write;
        use std::net::TcpStream;

        let (sender, _receiver) = std::sync::mpsc::channel();
        let bridge = super::super::state::bridge(sender, "0.1.0");
        let config = McpConfig {
            enabled: true,
            port: 0,
            token: String::new(),
        };

        let server =
            Server::start(config, bridge, std::path::PathBuf::from(".")).expect("servidor");
        let port = server.port();

        let body = json!({ "jsonrpc": "2.0", "id": 9, "method": "initialize" }).to_string();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("conexion");
        let headers = format!(
            "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );

        stream.write_all(headers.as_bytes()).expect("cabeceras");
        stream.flush().expect("flush");
        std::thread::sleep(std::time::Duration::from_millis(250));
        stream.write_all(body.as_bytes()).expect("cuerpo");

        let mut response = String::new();
        stream.read_to_string(&mut response).expect("lectura");

        assert!(response.contains("HTTP/1.1 200"));
        assert!(response.contains("protocolVersion"));
    }
}
