mod explorer;
mod gui;
mod mcp;

use explorer::{FileExplorer, TOOL_NAMES};
use std::sync::{Arc, RwLock};
use std::time::Duration;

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
  --help, -h         Mostra esta ajuda.
  --version, -v      Mostra a versão.

Exemplos:
  mcpfile
  mcpfile --stdio --root /home/usuario/Documentos
  mcpfile --http 8080 --root /home/usuario/Documentos
";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut root: Option<String> = None;
    let mut stdio = false;
    let mut http = false;
    let mut port: u16 = 8080;
    let mut host = "127.0.0.1".to_string();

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
        match mcp::start_http(shared, &host, port) {
            Ok(handle) => {
                let url = handle.url.clone();
                eprintln!("[mcpfile] Servidor HTTP em {}", url);
                eprintln!(
                    "[mcpfile] Raiz: {}. Ferramentas: {}.",
                    root_text,
                    TOOL_NAMES.len()
                );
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
