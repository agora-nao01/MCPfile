mod explorer;
mod gui;
mod mcp;
mod tunnel;

use explorer::{FileExplorer, TOOL_NAMES};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const USAGE: &str = "MCPfile - explorador de arquivos com MCP (Model Context Protocol)

Uso:
  mcpfile [opções]

Sem opções de modo, abre a interface gráfica (explorador de arquivos + aba MCP).

Modos:
  --stdio            Roda como servidor MCP por stdio (o cliente inicia o processo).
  --http [porta]     Roda como servidor MCP por Streamable HTTP em POST /mcp. Porta padrão: 8080.
  --port <porta>     Atalho que liga o modo HTTP com a porta informada.

Opções:
  --root <pasta>     Pasta raiz acessível pelas ferramentas. Padrão: variável MCP_FILE_ROOT ou a pasta atual.
  --host <endereço>  Endereço do modo HTTP. Padrão: 127.0.0.1.
  --token <token>    Token exigido no cabeçalho \"Authorization: Bearer <token>\" do modo HTTP.
                      Padrão: variável MCP_FILE_TOKEN ou um token gerado automaticamente (impresso no console).
  --login <u:s>      Usa login HTTP Basic com usuário e senha no formato usuario:senha.
  --no-auth          Desliga a autenticação do modo HTTP (qualquer um com a URL acessa).
  --tunnel           Com --http, inicia o cloudflared automaticamente e mostra a URL pública HTTPS.
  --help, -h         Mostra esta ajuda.
  --version, -v      Mostra a versão.

Exemplos:
  mcpfile
  mcpfile --stdio --root /home/usuario/Documentos
  mcpfile --http 8080 --root /home/usuario/Documentos --token minha-chave-secreta
  mcpfile --http 8080 --root /home/usuario/Documentos --tunnel
  mcpfile --http 8080 --root /home/usuario/Documentos --login usuario:senha
  mcpfile --http 8080 --root /home/usuario/Documentos --no-auth
";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut root: Option<String> = None;
    let mut stdio = false;
    let mut http = false;
    let mut port: u16 = 8080;
    let mut host = "127.0.0.1".to_string();
    let mut token: Option<String> = None;
    let mut login: Option<String> = None;
    let mut no_auth = false;
    let mut tunnel = false;

    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                root = argv.get(i).cloned();
            }
            "--stdio" => stdio = true,
            "--http" => {
                http = true;
                if let Some(n) = argv.get(i + 1).and_then(|s| s.parse::<u16>().ok()) {
                    port = n;
                    i += 1;
                }
            }
            "--port" => {
                i += 1;
                if let Some(n) = argv.get(i).and_then(|s| s.parse::<u16>().ok()) {
                    port = n;
                    http = true;
                }
            }
            "--host" => {
                i += 1;
                if let Some(h) = argv.get(i) {
                    host = h.clone();
                }
            }
            "--token" => {
                i += 1;
                token = argv.get(i).cloned();
            }
            "--login" => {
                i += 1;
                login = argv.get(i).cloned();
            }
            "--no-auth" => no_auth = true,
            "--tunnel" => tunnel = true,
            "--help" | "-h" => {
                print!("{}", USAGE);
                return;
            }
            "--version" | "-v" => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return;
            }
            _ => {}
        }
        i += 1;
    }

    let root_arg = root
        .clone()
        .or_else(|| std::env::var("MCP_FILE_ROOT").ok())
        .unwrap_or_else(|| {
            std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| ".".to_string())
        });

    if stdio || http {
        let exp = match FileExplorer::new(&root_arg) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("[mcpfile] {}", e);
                std::process::exit(1);
            }
        };
        let root_text = exp.root().display().to_string();
        let shared = Arc::new(RwLock::new(exp));
        if stdio {
            mcp::run_stdio(shared);
        }
        let auth = if no_auth {
            eprintln!("[mcpfile] AVISO: servidor HTTP sem autenticação. Qualquer pessoa com a URL pode usar as ferramentas, inclusive run_command.");
            mcp::Auth::None
        } else if let Some(spec) = login.clone() {
            match spec.split_once(':') {
                Some((user, password)) if !user.trim().is_empty() && !password.is_empty() => {
                    mcp::Auth::Basic { user: user.trim().to_string(), password: password.to_string() }
                }
                _ => {
                    eprintln!("[mcpfile] --login precisa ser usuario:senha (os dois não vazios).");
                    std::process::exit(1);
                }
            }
        } else {
            let t = token
                .clone()
                .or_else(|| std::env::var("MCP_FILE_TOKEN").ok())
                .unwrap_or_else(|| {
                    let t = generate_token();
                    eprintln!("[mcpfile] Nenhum --token/MCP_FILE_TOKEN informado. Token gerado para esta sessão:");
                    eprintln!("[mcpfile]   {}", t);
                    t
                });
            mcp::Auth::Bearer(t)
        };
        match &auth {
            mcp::Auth::Bearer(t) => eprintln!("[mcpfile] Autenticação: token. Cabeçalho: Authorization: Bearer {}", t),
            mcp::Auth::Basic { user, .. } => eprintln!("[mcpfile] Autenticação: login HTTP Basic (usuário \"{}\").", user),
            mcp::Auth::None => {}
        }
        let auth_header_for_log = auth.header_value();
        match mcp::start_http(shared, &host, port, auth) {
            Ok(handle) => {
                let url = handle.url.clone();
                eprintln!("[mcpfile] Servidor HTTP em {}", url);
                eprintln!(
                    "[mcpfile] Raiz: {}. Ferramentas: {}.",
                    root_text,
                    TOOL_NAMES.len()
                );
                let _tunnel = if tunnel {
                    let t = match tunnel::TunnelHandle::start(handle.port) {
                        Ok(t) => t,
                        Err(e) => {
                            eprintln!("[mcpfile] {}", e);
                            std::process::exit(1);
                        }
                    };
                    match t.wait_ready(Duration::from_secs(40)) {
                        Ok(public_base) => {
                            let public_mcp = format!("{}/mcp", public_base.trim_end_matches('/'));
                            eprintln!("[mcpfile] Túnel público pronto: {}", public_mcp);
                            if !auth_header_for_log.is_empty() {
                                eprintln!("[mcpfile] Cabeçalho: Authorization: {}", auth_header_for_log);
                            } else {
                                eprintln!("[mcpfile] Sem autenticação: o endereço público está aberto.");
                            }
                        }
                        Err(e) => {
                            eprintln!("[mcpfile] {}", e);
                            std::process::exit(1);
                        }
                    }
                    Some(t)
                } else {
                    None
                };
                loop {
                    std::thread::sleep(Duration::from_secs(3600));
                }
            }
            Err(e) => {
                eprintln!("[mcpfile] {}", e);
                std::process::exit(1);
            }
        }
    }

    let exp = match FileExplorer::new(&root_arg) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[mcpfile] {}", e);
            std::process::exit(1);
        }
    };
    let shared = Arc::new(RwLock::new(exp));
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("MCPfile")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "MCPfile",
        options,
        Box::new(move |cc| Ok(Box::new(gui::App::new(cc, shared)))),
    );
    if let Err(e) = result {
        eprintln!("[mcpfile] Falha ao abrir a interface: {}", e);
        std::process::exit(1);
    }
}

/// Gera um token aleatório de 64 caracteres hexadecimais sem depender de
/// nenhuma crate externa, misturando tempo de alta resolução, PID e o
/// endereço de uma variável local (ambos variam a cada execução).
/// `pub(crate)` porque a aba MCP da interface gráfica (gui.rs) também
/// precisa gerar um token ao ligar o servidor HTTP por lá.
pub(crate) fn generate_token() -> String {
    let mut state: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E3779B97F4A7C15);
    state ^= (std::process::id() as u64).wrapping_mul(0x2545F4914F6CDD1D);
    let stack_marker = &state as *const u64 as u64;
    state ^= stack_marker.rotate_left(17);

    let mut out = String::with_capacity(64);
    for _ in 0..4 {
        // xorshift64*
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let word = state.wrapping_mul(0x2545F4914F6CDD1D);
        out.push_str(&format!("{:016x}", word));
    }
    out
}
