// Servidor MCP (Model Context Protocol) do MCPfile.
// Transportes: stdio e Streamable HTTP (POST /mcp).

use crate::explorer::{tool_definitions, FileExplorer, TOOL_NAMES};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const SERVER_NAME: &str = "mcpfile";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SUPPORTED_PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
pub const LATEST_PROTOCOL: &str = SUPPORTED_PROTOCOLS[0];
const MAX_BODY_BYTES: usize = 20 * 1024 * 1024;

pub const INSTRUCTIONS: &str = "Explorador de arquivos genérico (MCPfile). Todos os caminhos são relativos à raiz configurada; caminhos absolutos dentro da raiz também funcionam. Use list_directory, directory_tree e search_files para explorar; read_file e write_file para ler e gravar; file_info para detalhes; create_directory, move_path, copy_path e delete_path para organizar; run_command para compilar, dar chmod ou rodar comandos de terminal (bash/Linux) com o diretório de trabalho dentro da raiz.";

pub type SharedExplorer = Arc<RwLock<FileExplorer>>;

fn rpc_result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

pub fn handle_request(msg: &Value, explorer: &SharedExplorer) -> Option<Value> {
    let Some(obj) = msg.as_object() else {
        return Some(rpc_error(Value::Null, -32600, "Requisição inválida."));
    };
    let id = obj.get("id").cloned();
    let has_id = match &id {
        Some(v) => !v.is_null(),
        None => false,
    };
    let id_value = id.clone().unwrap_or(Value::Null);
    let method = obj.get("method").and_then(|v| v.as_str());
    let jsonrpc_ok = obj.get("jsonrpc").and_then(|v| v.as_str()) == Some("2.0");
    let Some(method) = method else {
        return if has_id {
            Some(rpc_error(id_value, -32600, "Requisição inválida."))
        } else {
            None
        };
    };
    if !jsonrpc_ok {
        return if has_id {
            Some(rpc_error(id_value, -32600, "Requisição inválida."))
        } else {
            None
        };
    }
    let params = match obj.get("params") {
        Some(v) if v.is_object() => v.clone(),
        _ => json!({}),
    };
    let is_notification = !has_id;

    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or("");
            let negotiated = if SUPPORTED_PROTOCOLS.contains(&asked) {
                asked
            } else {
                LATEST_PROTOCOL
            };
            Some(rpc_result(
                id_value,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION },
                    "instructions": INSTRUCTIONS
                }),
            ))
        }
        "notifications/initialized" | "notifications/cancelled" => None,
        "ping" => Some(rpc_result(id_value, json!({}))),
        "tools/list" => Some(rpc_result(id_value, json!({ "tools": tool_definitions() }))),
        "tools/call" => {
            let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if !FileExplorer::has_tool(tool_name) {
                return if is_notification {
                    None
                } else {
                    Some(rpc_error(id_value, -32602, &format!("Ferramenta desconhecida: {}", tool_name)))
                };
            }
            let args = match params.get("arguments") {
                Some(v) if v.is_object() => v.clone(),
                _ => json!({}),
            };
            let outcome = match explorer.read() {
                Ok(guard) => guard.call_tool(tool_name, &args),
                Err(_) => Err("Explorador indisponível.".to_string()),
            };
            match outcome {
                Ok(result) => Some(rpc_result(id_value, result)),
                Err(e) => Some(rpc_result(
                    id_value,
                    json!({
                        "content": [{ "type": "text", "text": format!("Erro: {}", e) }],
                        "isError": true
                    }),
                )),
            }
        }
        other => {
            if is_notification {
                None
            } else {
                Some(rpc_error(id_value, -32601, &format!("Método não encontrado: {}", other)))
            }
        }
    }
}

pub fn run_stdio(explorer: SharedExplorer) -> ! {
    let root = explorer
        .read()
        .map(|e| e.root().display().to_string())
        .unwrap_or_default();
    eprintln!(
        "[mcpfile] stdio pronto. Raiz: {}. Ferramentas: {}.",
        root,
        TOOL_NAMES.len()
    );
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(_) => {
                let _ = writeln!(stdout, "{}", rpc_error(Value::Null, -32700, "JSON inválido."));
                let _ = stdout.flush();
                continue;
            }
        };
        if let Some(resp) = handle_request(&msg, &explorer) {
            let _ = writeln!(stdout, "{}", resp);
            let _ = stdout.flush();
        }
    }
    std::process::exit(0);
}

pub struct HttpHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    pub url: String,
    pub port: u16,
}

impl HttpHandle {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }

    #[cfg(feature = "gui")]
    pub fn is_running(&self) -> bool {
        self.join.as_ref().map(|j| !j.is_finished()).unwrap_or(false)
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Inicia o servidor HTTP. `token` é exigido em toda requisição (exceto o
/// preflight OPTIONS) através do cabeçalho `Authorization: Bearer <token>`,
/// para impedir que qualquer página aberta no navegador do usuário (ou outro
/// processo local) chame as ferramentas de arquivo sem autorização.
pub fn start_http(explorer: SharedExplorer, host: &str, port: u16, token: String) -> Result<HttpHandle, String> {
    let listener = TcpListener::bind((host, port))
        .map_err(|e| format!("Não foi possível abrir {}:{}: {}", host, port, e))?;
    let local = listener
        .local_addr()
        .map_err(|e| format!("Falha ao ler endereço local: {}", e))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Falha ao configurar o servidor: {}", e))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    let token = Arc::new(token);
    let join = thread::spawn(move || loop {
        if stop_flag.load(Ordering::SeqCst) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let exp = explorer.clone();
                let tok = token.clone();
                thread::spawn(move || {
                    let _ = handle_connection(stream, exp, tok);
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(40));
            }
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    });
    Ok(HttpHandle {
        stop,
        join: Some(join),
        url: format!("http://{}:{}/mcp", host, local.port()),
        port: local.port(),
    })
}

fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    }
}

fn respond(stream: &mut TcpStream, status: u16, body: &str, extra: &[(&str, &str)]) {
    let mut headers = String::new();
    headers.push_str(&format!("HTTP/1.1 {} {}\r\n", status, status_text(status)));
    headers.push_str("Content-Type: application/json; charset=utf-8\r\n");
    headers.push_str("Access-Control-Allow-Origin: *\r\n");
    headers.push_str(&format!("Content-Length: {}\r\n", body.len()));
    headers.push_str("Connection: close\r\n");
    for (k, v) in extra {
        headers.push_str(&format!("{}: {}\r\n", k, v));
    }
    headers.push_str("\r\n");
    let _ = stream.write_all(headers.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn handle_connection(mut stream: TcpStream, explorer: SharedExplorer, token: Arc<String>) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut raw: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find_header_end(&raw) {
            break pos;
        }
        if raw.len() > 64 * 1024 {
            return Ok(());
        }
        match stream.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(_) => return Ok(()),
        }
    };
    let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let mut content_length: usize = 0;
    let mut authorization: Option<String> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse::<usize>().unwrap_or(0);
            }
            if k.trim().eq_ignore_ascii_case("authorization") {
                authorization = Some(v.trim().to_string());
            }
        }
    }
    if content_length > MAX_BODY_BYTES {
        respond(&mut stream, 413, &rpc_error(Value::Null, -32700, "Corpo da requisição muito grande.").to_string(), &[]);
        return Ok(());
    }
    let mut body: Vec<u8> = raw[header_end + 4..].to_vec();
    while body.len() < content_length {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&buf[..n]),
            Err(_) => break,
        }
    }
    body.truncate(content_length);
    let body_text = String::from_utf8_lossy(&body).to_string();
    let path = target.split('?').next().unwrap_or("/").to_string();

    if method == "OPTIONS" {
        respond(
            &mut stream,
            204,
            "",
            &[
                ("Access-Control-Allow-Methods", "POST, GET, OPTIONS, DELETE"),
                (
                    "Access-Control-Allow-Headers",
                    "Content-Type, Accept, Authorization, Mcp-Session-Id, Mcp-Protocol-Version, Last-Event-ID",
                ),
                ("Access-Control-Max-Age", "86400"),
            ],
        );
        return Ok(());
    }

    // Toda requisição real (fora o preflight acima) precisa do token.
    // Isso impede que qualquer página aberta no navegador, ou outro processo
    // local sem o segredo, chame as ferramentas de arquivo por este servidor.
    let expected = format!("Bearer {}", token.as_str());
    let authorized = authorization
        .as_deref()
        .map(|h| constant_time_eq(h.as_bytes(), expected.as_bytes()))
        .unwrap_or(false);
    if !authorized {
        respond(
            &mut stream,
            401,
            &json!({ "error": "Não autorizado. Envie o cabeçalho \"Authorization: Bearer <token>\"." }).to_string(),
            &[("WWW-Authenticate", "Bearer")],
        );
        return Ok(());
    }

    if path == "/" || path == "/health" {
        if method != "GET" {
            respond(
                &mut stream,
                405,
                &json!({ "error": "Use GET." }).to_string(),
                &[("Allow", "GET, OPTIONS")],
            );
            return Ok(());
        }
        let root = explorer
            .read()
            .map(|e| e.root().display().to_string())
            .unwrap_or_default();
        let info = json!({
            "name": SERVER_NAME,
            "version": SERVER_VERSION,
            "transport": "streamable-http",
            "endpoint": "/mcp",
            "protocol": LATEST_PROTOCOL,
            "root": root,
            "tools": TOOL_NAMES
        });
        respond(&mut stream, 200, &info.to_string(), &[]);
        return Ok(());
    }

    if path != "/mcp" && path != "/mcp/" {
        respond(
            &mut stream,
            404,
            &json!({ "error": "Rota não encontrada. Use POST /mcp." }).to_string(),
            &[],
        );
        return Ok(());
    }

    if method == "GET" || method == "DELETE" {
        respond(
            &mut stream,
            405,
            &json!({ "error": "Servidor sem sessão e sem fluxo SSE. Use POST /mcp." }).to_string(),
            &[("Allow", "POST, OPTIONS")],
        );
        return Ok(());
    }

    if method != "POST" {
        respond(
            &mut stream,
            405,
            &json!({ "error": "Método não permitido." }).to_string(),
            &[("Allow", "POST, OPTIONS")],
        );
        return Ok(());
    }

    let parsed: Value = match serde_json::from_str(&body_text) {
        Ok(v) => v,
        Err(_) => {
            respond(&mut stream, 400, &rpc_error(Value::Null, -32700, "JSON inválido.").to_string(), &[]);
            return Ok(());
        }
    };

    let (batch, messages) = if let Some(arr) = parsed.as_array() {
        (true, arr.clone())
    } else {
        (false, vec![parsed])
    };
    if messages.is_empty() {
        respond(
            &mut stream,
            400,
            &rpc_error(Value::Null, -32600, "Requisição inválida.").to_string(),
            &[],
        );
        return Ok(());
    }

    let mut responses: Vec<Value> = Vec::new();
    for message in &messages {
        if let Some(resp) = handle_request(message, &explorer) {
            responses.push(resp);
        }
    }

    if responses.is_empty() {
        respond(&mut stream, 202, "", &[]);
        return Ok(());
    }
    let payload = if batch {
        Value::Array(responses)
    } else {
        responses.remove(0)
    };
    respond(&mut stream, 200, &payload.to_string(), &[]);
    Ok(())
}

fn find_header_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n")
}

/// Compara dois buffers em tempo constante (independente do conteúdo), para
/// não vazar o token aos poucos por diferença de tempo de resposta.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
