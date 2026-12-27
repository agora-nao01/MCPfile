mod codespaces;
mod explorer;
#[cfg(feature = "gui")]
mod gui;
mod mcp;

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
  --host <endereço>  Endereço do modo HTTP. Padrão: 127.0.0.1 (0.0.0.0 dentro do GitHub Codespaces).
  --token <token>    Token exigido no cabeçalho \"Authorization: Bearer <token>\" do modo HTTP.
                      Padrão: variável MCP_FILE_TOKEN ou um token gerado automaticamente (impresso no console).
  --help, -h         Mostra esta ajuda.
  --version, -v      Mostra a versão.

No GitHub Codespaces (CODESPACE_NAME definido), o modo HTTP mostra a URL pública
https://NOME-DO-CODESPACE-PORTA.app.github.dev/mcp. O devcontainer do projeto já inicia o servidor.

Exemplos:
  mcpfile
  mcpfile --stdio --root /home/usuario/Documentos
  mcpfile --http 8080 --root /home/usuario/Documentos --token minha-chave-secreta
";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut root: Option<String> = None;
    let mut stdio = false;
    let mut http = false;
    let mut port: u16 = 8080;
    let mut host = codespaces::default_host().to_string();
    let mut token: Option<String> = None;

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
        let token_val = token
            .clone()
            .or_else(|| std::env::var("MCP_FILE_TOKEN").ok())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| {
                let t = generate_token();
                eprintln!("[mcpfile] Nenhum --token/MCP_FILE_TOKEN informado. Token gerado para esta sessão:");
                eprintln!("[mcpfile]   {}", t);
                t
            });
        let token_for_log = token_val.clone();
        match mcp::start_http(shared, &host, port, token_val) {
            Ok(handle) => {
                let url = handle.url.clone();
                eprintln!("[mcpfile] Servidor HTTP em {}", url);
                eprintln!(
                    "[mcpfile] Raiz: {}. Ferramentas: {}.",
                    root_text,
                    TOOL_NAMES.len()
                );
                if let Some(public_base) = codespaces::public_base_url(handle.port) {
                    let public_mcp = format!("{}/mcp", public_base.trim_end_matches('/'));
                    eprintln!("[mcpfile] URL pública do Codespaces: {}", public_mcp);
                    eprintln!(
                        "[mcpfile] Cabeçalho: Authorization: Bearer {}",
                        token_for_log
                    );
                    eprintln!(
                        "[mcpfile] Se a porta não estiver pública, abra a aba PORTS do Codespaces e mude a porta {} para Public.",
                        handle.port
                    );
                }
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

    #[cfg(feature = "gui")]
    {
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

    #[cfg(not(feature = "gui"))]
    {
        let _ = root_arg;
        eprintln!("[mcpfile] Este binário foi compilado sem interface gráfica. Use --stdio ou --http [porta].");
        std::process::exit(2);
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
