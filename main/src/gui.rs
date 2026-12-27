use crate::explorer::{iso_time, FileExplorer, TOOL_NAMES};
use crate::mcp::{self, HttpHandle, SharedExplorer};
use crate::tunnel::TunnelHandle;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Explorer,
    Mcp,
}

#[derive(Clone, Copy, PartialEq)]
enum AuthMode {
    Token,
    Login,
    None,
}

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    kind: &'static str,
    size: Option<u64>,
    modified: Option<String>,
}

#[derive(Clone)]
struct Hit {
    path: PathBuf,
    display: String,
    is_dir: bool,
}

enum Dialog {
    NewFolder { name: String },
    Rename { name: String, target: PathBuf },
    Delete { target: PathBuf, name: String, is_dir: bool },
    Info { title: String, text: String },
}

pub struct App {
    explorer: SharedExplorer,
    cwd: PathBuf,
    history: Vec<PathBuf>,
    path_input: String,
    entries: Vec<Entry>,
    selected: Option<usize>,
    hits: Option<Vec<Hit>>,
    search_input: String,
    status: String,
    error: Option<String>,
    tab: Tab,
    dialog: Option<Dialog>,
    http: Option<HttpHandle>,
    tunnel: Option<TunnelHandle>,
    http_port: String,
    http_auth_mode: AuthMode,
    http_token_input: String,
    http_user_input: String,
    http_password_input: String,
    active_auth: Option<mcp::Auth>,
    root_input: String,
    format_vscode: bool,
}

impl App {
    pub fn new(_cc: &eframe::CreationContext<'_>, explorer: SharedExplorer) -> Self {
        let root = explorer
            .read()
            .map(|e| e.root().to_path_buf())
            .unwrap_or_else(|_| PathBuf::from("."));
        let mut app = Self {
            explorer,
            cwd: root.clone(),
            history: Vec::new(),
            path_input: root.display().to_string(),
            entries: Vec::new(),
            selected: None,
            hits: None,
            search_input: String::new(),
            status: String::new(),
            error: None,
            tab: Tab::Explorer,
            dialog: None,
            http: None,
            tunnel: None,
            http_port: "8080".to_string(),
            http_auth_mode: AuthMode::Token,
            http_token_input: String::new(),
            http_user_input: String::new(),
            http_password_input: String::new(),
            active_auth: None,
            root_input: root.display().to_string(),
            format_vscode: false,
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.entries.clear();
        match fs::read_dir(&self.cwd) {
            Ok(rd) => {
                for item in rd.flatten() {
                    let name = item.file_name().to_string_lossy().into_owned();
                    let path = item.path();
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    let ft = meta.file_type();
                    let is_dir = ft.is_dir();
                    let kind = if ft.is_symlink() {
                        "Link"
                    } else if is_dir {
                        "Pasta"
                    } else if ft.is_file() {
                        "Arquivo"
                    } else {
                        "Outro"
                    };
                    let size = if ft.is_file() { Some(meta.len()) } else { None };
                    let modified = meta.modified().ok().map(iso_time);
                    self.entries.push(Entry {
                        name,
                        path,
                        is_dir,
                        kind,
                        size,
                        modified,
                    });
                }
                self.entries.sort_by(|a, b| {
                    let da = (!a.is_dir) as u8;
                    let db = (!b.is_dir) as u8;
                    da.cmp(&db).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                self.status = format!("{} item(ns) em {}", self.entries.len(), self.cwd.display());
            }
            Err(e) => {
                self.error = Some(format!("Não foi possível listar {}: {}", self.cwd.display(), e));
            }
        }
    }

    fn navigate(&mut self, path: PathBuf) {
        let real = match fs::canonicalize(&path) {
            Ok(p) if p.is_dir() => p,
            _ => {
                self.error = Some(format!("Pasta não encontrada: {}", path.display()));
                return;
            }
        };
        if real != self.cwd {
            self.history.push(self.cwd.clone());
        }
        self.cwd = real;
        self.path_input = self.cwd.display().to_string();
        self.selected = None;
        self.hits = None;
        self.search_input.clear();
        self.error = None;
        self.refresh();
    }

    fn up(&mut self) {
        if let Some(parent) = self.cwd.parent() {
            self.navigate(parent.to_path_buf());
        }
    }

    fn go_back(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.cwd = prev;
            self.path_input = self.cwd.display().to_string();
            self.selected = None;
            self.hits = None;
            self.search_input.clear();
            self.error = None;
            self.refresh();
        }
    }

    fn selected_entry(&self) -> Option<Entry> {
        self.selected.and_then(|i| self.entries.get(i)).cloned()
    }

    fn activate(&mut self, idx: usize) {
        if let Some(e) = self.entries.get(idx).cloned() {
            if e.is_dir {
                self.navigate(e.path);
            } else {
                self.open_file(&e.path);
            }
        }
    }

    fn open_file(&mut self, path: &Path) {
        let result = if cfg!(target_os = "windows") {
            Command::new("cmd")
                .args(["/C", "start", "", &path.to_string_lossy()])
                .spawn()
        } else if cfg!(target_os = "macos") {
            Command::new("open").arg(path).spawn()
        } else {
            Command::new("xdg-open").arg(path).spawn()
        };
        match result {
            Ok(_) => self.status = format!("Abrindo {}", path.display()),
            Err(e) => self.error = Some(format!("Não foi possível abrir {}: {}", path.display(), e)),
        }
    }

    fn run_search(&mut self) {
        let needle = self.search_input.trim().to_lowercase();
        if needle.is_empty() {
            self.hits = None;
            return;
        }
        let mut out = Vec::new();
        search_dir(&self.cwd, &needle, &self.cwd, 200, &mut out);
        self.selected = None;
        self.status = format!("{} resultado(s) para \"{}\"", out.len(), self.search_input.trim());
        self.hits = Some(out);
    }

    fn set_root(&mut self, path: PathBuf) {
        match FileExplorer::new(&path.display().to_string()) {
            Ok(exp) => {
                let root = exp.root().to_path_buf();
                match self.explorer.write() {
                    Ok(mut guard) => *guard = exp,
                    Err(_) => {
                        self.error = Some("Não foi possível trocar a raiz.".to_string());
                        return;
                    }
                }
                self.root_input = root.display().to_string();
                self.error = None;
                self.status = format!("Raiz MCP: {}{}", root.display(), if self.http.as_ref().map(|h| h.is_running()).unwrap_or(false) { " (servidor HTTP ativo)" } else { "" });
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn show_properties(&mut self, e: &Entry) {
        let text = match fs::symlink_metadata(&e.path) {
            Ok(m) => {
                let size = if m.is_file() {
                    format!("{} bytes", m.len())
                } else {
                    "-".to_string()
                };
                let modified = m.modified().ok().map(iso_time).unwrap_or_else(|| "-".to_string());
                #[cfg(unix)]
                let perms = {
                    use std::os::unix::fs::PermissionsExt;
                    format!("0{:o}", m.permissions().mode() & 0o777)
                };
                #[cfg(not(unix))]
                let perms = "-".to_string();
                format!(
                    "Caminho: {}\nTipo: {}\nTamanho: {}\nModificado: {}\nPermissões: {}",
                    e.path.display(),
                    e.kind,
                    size,
                    modified,
                    perms
                )
            }
            Err(err) => format!("Não foi possível ler os detalhes: {}", err),
        };
        self.dialog = Some(Dialog::Info {
            title: format!("Propriedades - {}", e.name),
            text,
        });
    }

    fn build_config(&self) -> String {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "mcpfile".to_string());
        let root = self
            .explorer
            .read()
            .map(|e| e.root().display().to_string())
            .unwrap_or_default();
        let config = if self.format_vscode {
            json!({
                "servers": {
                    "mcpfile": {
                        "type": "stdio",
                        "command": exe,
                        "args": ["--stdio", "--root", root]
                    }
                }
            })
        } else {
            json!({
                "mcpServers": {
                    "mcpfile": {
                        "command": exe,
                        "args": ["--stdio", "--root", root]
                    }
                }
            })
        };
        serde_json::to_string_pretty(&config).unwrap_or_default()
    }

    fn build_claude_command(&self) -> String {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "mcpfile".to_string());
        let root = self
            .explorer
            .read()
            .map(|e| e.root().display().to_string())
            .unwrap_or_default();
        format!("claude mcp add mcpfile -- \"{}\" --stdio --root \"{}\"", exe, root)
    }

    fn build_http_config(&self, public_base: Option<&str>) -> String {
        let base = public_base
            .map(|s| s.to_string())
            .or_else(|| self.http.as_ref().map(|h| h.url.clone()))
            .unwrap_or_else(|| {
                format!(
                    "http://127.0.0.1:{}/mcp",
                    self.http_port.trim()
                )
            });
        let endpoint = if base.ends_with("/mcp") {
            base
        } else {
            format!("{}/mcp", base.trim_end_matches('/'))
        };
        let header = if let Some(auth) = &self.active_auth {
            auth.header_value()
        } else {
            match self.http_auth_mode {
                AuthMode::Token if !self.http_token_input.trim().is_empty() => {
                    format!("Bearer {}", self.http_token_input.trim())
                }
                AuthMode::Login
                    if !self.http_user_input.trim().is_empty()
                        && !self.http_password_input.is_empty() =>
                {
                    let raw = format!(
                        "{}:{}",
                        self.http_user_input.trim(),
                        self.http_password_input
                    );
                    format!("Basic {}", mcp::base64_encode(raw.as_bytes()))
                }
                _ => String::new(),
            }
        };
        let mut server = serde_json::Map::new();
        server.insert("type".to_string(), json!("http"));
        server.insert("url".to_string(), json!(endpoint));
        if !header.is_empty() {
            server.insert(
                "headers".to_string(),
                json!({ "Authorization": header }),
            );
        }
        let config = if self.format_vscode {
            json!({ "servers": { "mcpfile": server } })
        } else {
            json!({ "mcpServers": { "mcpfile": server } })
        };
        serde_json::to_string_pretty(&config).unwrap_or_default()
    }

    fn build_site_link(&self, public_base: &str) -> String {
        let format = if self.format_vscode { "http-vscode" } else { "http" };
        match &self.active_auth {
            Some(mcp::Auth::Basic { user, password }) => format!(
                "https://agora-nao01.github.io/MCPfile/#url={}&mode=login&user={}&password={}&format={}",
                url_encode(public_base),
                url_encode(user),
                url_encode(password),
                format
            ),
            Some(mcp::Auth::None) => format!(
                "https://agora-nao01.github.io/MCPfile/#url={}&mode=none&format={}",
                url_encode(public_base),
                format
            ),
            Some(mcp::Auth::Bearer(token)) => format!(
                "https://agora-nao01.github.io/MCPfile/#url={}&token={}&format={}",
                url_encode(public_base),
                url_encode(token),
                format
            ),
            None => format!(
                "https://agora-nao01.github.io/MCPfile/#url={}&format={}",
                url_encode(public_base),
                format
            ),
        }
    }

    fn start_server(&mut self) -> bool {
        if self.http.as_ref().map(|h| h.is_running()).unwrap_or(false) {
            return true;
        }
        match self.http_port.trim().parse::<u16>() {
            Ok(port) if port > 0 => {
                let auth = match self.http_auth_mode {
                    AuthMode::Token => {
                        if self.http_token_input.trim().is_empty() {
                            self.http_token_input = crate::generate_token();
                        }
                        mcp::Auth::Bearer(self.http_token_input.trim().to_string())
                    }
                    AuthMode::Login => {
                        let user = self.http_user_input.trim().to_string();
                        let password = self.http_password_input.clone();
                        if user.is_empty() || password.is_empty() {
                            self.error = Some("Preencha usuário e senha para usar o login.".to_string());
                            return false;
                        }
                        mcp::Auth::Basic { user, password }
                    }
                    AuthMode::None => mcp::Auth::None,
                };
                match mcp::start_http(self.explorer.clone(), "127.0.0.1", port, auth.clone()) {
                    Ok(h) => {
                        self.status = format!("Servidor HTTP em {}", h.url);
                        self.error = None;
                        self.active_auth = Some(auth);
                        self.http = Some(h);
                        true
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.status.clear();
                        false
                    }
                }
            }
            _ => {
                self.error = Some("Porta inválida.".to_string());
                false
            }
        }
    }

    fn start_tunnel(&mut self) {
        if self.tunnel.is_some() {
            return;
        }
        let port = match &self.http {
            Some(h) if h.is_running() => h.port,
            _ => {
                self.error = Some("Inicie o servidor HTTP antes de abrir o túnel.".to_string());
                return;
            }
        };
        match TunnelHandle::start(port) {
            Ok(t) => {
                self.tunnel = Some(t);
                self.error = None;
                self.status = "Abrindo túnel Cloudflare...".to_string();
            }
            Err(e) => {
                self.error = Some(e);
                self.status.clear();
            }
        }
    }

    fn stop_tunnel(&mut self) {
        if let Some(mut t) = self.tunnel.take() {
            t.stop();
        }
        self.status = "Túnel público parado.".to_string();
    }

    fn stop_server(&mut self) {
        if let Some(mut t) = self.tunnel.take() {
            t.stop();
        }
        if let Some(mut h) = self.http.take() {
            h.stop();
        }
        self.active_auth = None;
        self.error = None;
        self.status = "Servidor HTTP parado.".to_string();
    }

    fn poll_tunnel(&mut self, ctx: &egui::Context) {
        let mut failure: Option<String> = None;
        let mut ready_now: Option<String> = None;
        let mut waiting = false;
        if let Some(t) = &self.tunnel {
            if let Some(url) = t.current_url() {
                if self.status.starts_with("Abrindo túnel") {
                    ready_now = Some(url);
                }
            } else if t.is_alive() {
                waiting = true;
            } else {
                let tail = t.logs_tail();
                failure = Some(format!(
                    "O túnel Cloudflare encerrou antes de ficar pronto.{}",
                    if tail.is_empty() { String::new() } else { format!(" Log: {}", tail) }
                ));
            }
        }
        if waiting {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if let Some(url) = ready_now {
            self.status = format!("Túnel público ativo: {}", url);
            self.error = None;
        }
        if failure.is_some() {
            self.tunnel = None;
            self.error = failure;
        }
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("MCPfile");
                ui.separator();
                if ui.selectable_label(self.tab == Tab::Explorer, "Explorador").clicked() {
                    self.tab = Tab::Explorer;
                }
                if ui.selectable_label(self.tab == Tab::Mcp, "MCP").clicked() {
                    self.tab = Tab::Mcp;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let running = self.http.as_ref().map(|h| h.is_running()).unwrap_or(false);
                    if running {
                        ui.colored_label(egui::Color32::from_rgb(70, 170, 90), "Servidor MCP ativo");
                    } else {
                        ui.label("Servidor MCP parado");
                    }
                });
            });
            ui.add_space(4.0);
        });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if let Some(err) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(220, 90, 90), err);
                } else {
                    ui.label(&self.status);
                }
            });
            ui.add_space(2.0);
        });
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let mut go: Option<PathBuf> = None;
        let mut set_root_to: Option<PathBuf> = None;
        egui::SidePanel::left("side")
            .resizable(false)
            .default_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Locais").strong());
                let root = self
                    .explorer
                    .read()
                    .map(|e| e.root().to_path_buf())
                    .unwrap_or_default();
                if ui.selectable_label(self.cwd == root, "Pasta raiz (MCP)").clicked() {
                    go = Some(root);
                }
                if let Some(home) = dirs::home_dir() {
                    if ui.selectable_label(self.cwd == home, "Início").clicked() {
                        go = Some(home);
                    }
                    let places = [
                        ("Área de Trabalho", dirs::desktop_dir()),
                        ("Documentos", dirs::document_dir()),
                        ("Downloads", dirs::download_dir()),
                        ("Imagens", dirs::picture_dir()),
                    ];
                    for (label, dir) in places {
                        if let Some(d) = dir {
                            if ui.selectable_label(self.cwd == d, label).clicked() {
                                go = Some(d);
                            }
                        }
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new("Pasta atual").strong());
                ui.label(egui::RichText::new(self.cwd.display().to_string()).small());
                ui.add_space(4.0);
                if ui.button("Usar como raiz MCP").clicked() {
                    set_root_to = Some(self.cwd.clone());
                }
                ui.separator();
                ui.label(egui::RichText::new("Dica").strong());
                ui.label(
                    egui::RichText::new(
                        "Clique duas vezes para abrir uma pasta ou um arquivo. A IA só acessa a raiz MCP.",
                    )
                    .small(),
                );
            });
        if let Some(p) = go {
            self.navigate(p);
        }
        if let Some(p) = set_root_to {
            self.set_root(p);
        }
    }

    fn explorer_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Subir").clicked() {
                    self.up();
                }
                if ui.button("Voltar").clicked() {
                    self.go_back();
                }
                if ui.button("Atualizar").clicked() {
                    self.refresh();
                }
                ui.separator();
                if ui.button("Nova pasta").clicked() {
                    self.dialog = Some(Dialog::NewFolder { name: String::new() });
                }
                let has_sel = self.selected_entry().is_some();
                if ui.add_enabled(has_sel, egui::Button::new("Renomear")).clicked() {
                    if let Some(e) = self.selected_entry() {
                        self.dialog = Some(Dialog::Rename {
                            name: e.name.clone(),
                            target: e.path.clone(),
                        });
                    }
                }
                if ui.add_enabled(has_sel, egui::Button::new("Excluir")).clicked() {
                    if let Some(e) = self.selected_entry() {
                        self.dialog = Some(Dialog::Delete {
                            target: e.path.clone(),
                            name: e.name.clone(),
                            is_dir: e.is_dir,
                        });
                    }
                }
                if ui.add_enabled(has_sel, egui::Button::new("Propriedades")).clicked() {
                    if let Some(e) = self.selected_entry() {
                        self.show_properties(&e);
                    }
                }
                if ui.add_enabled(has_sel, egui::Button::new("Abrir")).clicked() {
                    if let Some(i) = self.selected {
                        self.activate(i);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Caminho:");
                if ui.button("Ir").clicked() {
                    let p = PathBuf::from(self.path_input.trim());
                    self.navigate(p);
                }
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.path_input)
                        .desired_width(f32::INFINITY)
                        .hint_text("Caminho da pasta"),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let p = PathBuf::from(self.path_input.trim());
                    self.navigate(p);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Buscar:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.search_input)
                        .desired_width(280.0)
                        .hint_text("nome ou parte do nome"),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.run_search();
                }
                if ui.button("Buscar").clicked() {
                    self.run_search();
                }
                if self.hits.is_some() && ui.button("Limpar busca").clicked() {
                    self.hits = None;
                    self.search_input.clear();
                    self.refresh();
                }
            });
            ui.separator();

            let mut clicked: Option<usize> = None;
            let mut double: Option<usize> = None;
            let mut open_hit: Option<usize> = None;

            if let Some(hits) = self.hits.clone() {
                if hits.is_empty() {
                    ui.label("Nenhum item encontrado.");
                }
                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(true)
                    .column(Column::initial(90.0))
                    .column(Column::remainder())
                    .header(22.0, |mut header| {
                        header.col(|ui| {
                            ui.strong("Tipo");
                        });
                        header.col(|ui| {
                            ui.strong("Caminho");
                        });
                    })
                    .body(|body| {
                        body.rows(22.0, hits.len(), |mut row| {
                            let i = row.index();
                            let h = &hits[i];
                            row.col(|ui| {
                                ui.label(if h.is_dir { "Pasta" } else { "Arquivo" });
                            });
                            row.col(|ui| {
                                if ui.selectable_label(false, &h.display).clicked() {
                                    open_hit = Some(i);
                                }
                            });
                        });
                    });
            } else {
                let entries = self.entries.clone();
                let selected = self.selected;
                if entries.is_empty() {
                    ui.label("Pasta vazia.");
                }
                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(true)
                    .column(Column::initial(360.0).at_least(160.0))
                    .column(Column::initial(80.0))
                    .column(Column::initial(100.0))
                    .column(Column::remainder())
                    .header(24.0, |mut header| {
                        header.col(|ui| {
                            ui.strong("Nome");
                        });
                        header.col(|ui| {
                            ui.strong("Tipo");
                        });
                        header.col(|ui| {
                            ui.strong("Tamanho");
                        });
                        header.col(|ui| {
                            ui.strong("Modificado");
                        });
                    })
                    .body(|body| {
                        body.rows(24.0, entries.len(), |mut row| {
                            let i = row.index();
                            let e = &entries[i];
                            row.col(|ui| {
                                let r = ui.selectable_label(selected == Some(i), &e.name);
                                if r.clicked() {
                                    clicked = Some(i);
                                }
                                if r.double_clicked() {
                                    double = Some(i);
                                }
                            });
                            row.col(|ui| {
                                ui.label(e.kind);
                            });
                            row.col(|ui| {
                                ui.label(format_size(e.size));
                            });
                            row.col(|ui| {
                                ui.label(format_mtime(e.modified.as_deref()));
                            });
                        });
                    });
            }

            if let Some(i) = clicked {
                self.selected = Some(i);
            }
            if let Some(i) = double {
                self.selected = Some(i);
                self.activate(i);
            }
            if let Some(i) = open_hit {
                if let Some(h) = self.hits.as_ref().and_then(|v| v.get(i)).cloned() {
                    if h.is_dir {
                        self.navigate(h.path);
                    } else {
                        let parent = h.path.parent().map(|p| p.to_path_buf());
                        self.hits = None;
                        self.search_input.clear();
                        if let Some(p) = parent {
                            self.navigate(p);
                        }
                        self.open_file(&h.path);
                    }
                }
            }
        });
    }

    fn mcp_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(6.0);
                ui.heading("Servidor MCP");
                ui.label(
                    "Configure aqui o acesso das IAs. A IA só pode ler e alterar arquivos dentro da pasta raiz.",
                );
                let tool_list = TOOL_NAMES.join(", ");
                ui.label(egui::RichText::new(format!("Ferramentas ({}): {}", TOOL_NAMES.len(), tool_list)).small());
                ui.separator();

                ui.label(egui::RichText::new("Pasta raiz").strong());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.root_input).desired_width(420.0));
                    if ui.button("Aplicar raiz").clicked() {
                        let p = PathBuf::from(self.root_input.trim());
                        self.set_root(p);
                    }
                    if ui.button("Usar pasta atual do explorador").clicked() {
                        self.root_input = self.cwd.display().to_string();
                    }
                });
                let current_root = self
                    .explorer
                    .read()
                    .map(|e| e.root().display().to_string())
                    .unwrap_or_default();
                ui.label(format!("Raiz ativa: {}", current_root));
                ui.separator();

                ui.label(egui::RichText::new("Servidor HTTP (Streamable HTTP)").strong());
                ui.label("Para clientes que conectam por URL (ChatGPT, clientes remotos). Endereço: POST /mcp. Escolha como proteger o acesso: token, login ou sem autenticação.");
                let running = self.http.as_ref().map(|h| h.is_running()).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label("Porta:");
                    ui.add_enabled(
                        !running,
                        egui::TextEdit::singleline(&mut self.http_port).desired_width(70.0),
                    );
                    if running {
                        if ui.button("Parar servidor").clicked() {
                            self.stop_server();
                        }
                    } else {
                        if ui.button("Iniciar servidor").clicked() {
                            self.start_server();
                        }
                        if ui.button("Iniciar servidor + túnel").clicked() {
                            if self.start_server() {
                                self.start_tunnel();
                            }
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Autenticação:");
                    ui.add_enabled_ui(!running, |ui| {
                        ui.selectable_value(&mut self.http_auth_mode, AuthMode::Token, "Token");
                        ui.selectable_value(&mut self.http_auth_mode, AuthMode::Login, "Login (usuário e senha)");
                        ui.selectable_value(&mut self.http_auth_mode, AuthMode::None, "Sem token");
                    });
                });
                match self.http_auth_mode {
                    AuthMode::Token => {
                        ui.horizontal(|ui| {
                            ui.label("Token (Authorization: Bearer):");
                            ui.add_enabled(
                                !running,
                                egui::TextEdit::singleline(&mut self.http_token_input)
                                    .desired_width(320.0)
                                    .hint_text("deixe em branco para gerar automaticamente ao iniciar"),
                            );
                            if ui.add_enabled(!running, egui::Button::new("Gerar")).clicked() {
                                self.http_token_input = crate::generate_token();
                            }
                        });
                    }
                    AuthMode::Login => {
                        ui.horizontal(|ui| {
                            ui.label("Usuário:");
                            ui.add_enabled(
                                !running,
                                egui::TextEdit::singleline(&mut self.http_user_input)
                                    .desired_width(160.0)
                                    .hint_text("ex.: admin"),
                            );
                            ui.label("Senha:");
                            ui.add_enabled(
                                !running,
                                egui::TextEdit::singleline(&mut self.http_password_input)
                                    .password(true)
                                    .desired_width(160.0),
                            );
                        });
                        ui.label(egui::RichText::new("O cliente envia Authorization: Basic (usuário e senha em Base64). O navegador também mostra uma caixa de login.").small());
                    }
                    AuthMode::None => {
                        ui.colored_label(
                            egui::Color32::from_rgb(210, 140, 40),
                            "Sem token: qualquer pessoa com a URL usa o servidor, inclusive run_command. Use só em rede confiável.",
                        );
                    }
                }
                if running {
                    let local_url = self.http.as_ref().map(|h| h.url.clone()).unwrap_or_default();
                    ui.label(format!("Ativo em: {}", local_url));
                    match self.active_auth.clone() {
                        Some(mcp::Auth::Bearer(tok)) => {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("Token em uso: {}", tok)).monospace());
                                if ui.button("Copiar token").clicked() {
                                    ctx.copy_text(tok.clone());
                                    self.status = "Token copiado.".to_string();
                                }
                            });
                        }
                        Some(mcp::Auth::Basic { user, .. }) => {
                            ui.label(format!("Login em uso: {} (HTTP Basic)", user));
                        }
                        Some(mcp::Auth::None) => {
                            ui.colored_label(egui::Color32::from_rgb(210, 140, 40), "Sem autenticação: servidor aberto.");
                        }
                        None => {}
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Túnel público automático (Cloudflare)").strong());
                    ui.label("O app inicia o cloudflared sozinho e mostra o endereço HTTPS público. Não precisa rodar comando no terminal.");
                    let tunnel_url = self.tunnel.as_ref().and_then(|t| t.current_url());
                    let tunnel_alive = self.tunnel.as_ref().map(|t| t.is_alive()).unwrap_or(false);
                    if self.tunnel.is_some() {
                        if let Some(url) = &tunnel_url {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(format!("URL pública: {}", url)).monospace());
                                if ui.button("Copiar URL").clicked() {
                                    ctx.copy_text(url.clone());
                                    self.status = "URL pública copiada.".to_string();
                                }
                                if ui.button("Parar túnel").clicked() {
                                    self.stop_tunnel();
                                }
                            });
                            let public_mcp = format!("{}/mcp", url.trim_end_matches('/'));
                            ui.label(egui::RichText::new(format!("Endereço para o conector: {}", public_mcp)).monospace());
                            match &self.active_auth {
                                Some(mcp::Auth::None) => {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(210, 140, 40),
                                        "No ChatGPT: use essa URL. ATENÇÃO: sem autenticação, quem tiver a URL pode usar o servidor.",
                                    );
                                }
                                Some(mcp::Auth::Basic { .. }) => {
                                    ui.label("No ChatGPT: crie um conector com essa URL e use o login (usuário e senha) configurado acima (HTTP Basic).");
                                }
                                _ => {
                                    ui.label("No ChatGPT: crie um conector com essa URL e configure o cabeçalho Authorization com o token acima.");
                                }
                            }
                        } else if tunnel_alive {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Abrindo túnel Cloudflare... aguarde a URL aparecer.");
                            });
                        }
                    } else if ui.button("Abrir túnel público (Cloudflare)").clicked() {
                        self.start_tunnel();
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Configuração HTTP (URL + autenticação)").strong());
                    ui.label("Para clientes que aceitam servidor HTTP. Use a URL pública quando o túnel estiver ativo.");
                    let http_cfg = self.build_http_config(tunnel_url.as_deref());
                    let mut http_shown = http_cfg.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut http_shown)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(7),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copiar configuração HTTP").clicked() {
                            ctx.copy_text(http_cfg.clone());
                            self.status = "Configuração HTTP copiada.".to_string();
                        }
                        if let Some(url) = &tunnel_url {
                            let site_link = self.build_site_link(url);
                            if ui.button("Abrir no site com URL e token").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(site_link.clone()));
                                self.status = "Abrindo o site do MCPfile...".to_string();
                            }
                            if ui.button("Copiar link do site").clicked() {
                                ctx.copy_text(site_link);
                                self.status = "Link do site copiado.".to_string();
                            }
                        }
                    });
                }
                ui.separator();

                ui.label(egui::RichText::new("Configuração para clientes MCP (stdio)").strong());
                ui.label("O cliente inicia o MCPfile como processo. Copie o JSON e cole no arquivo de configuração do cliente.");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.format_vscode, false, "Padrão (mcpServers)");
                    ui.selectable_value(&mut self.format_vscode, true, "VS Code (servers)");
                });
                let config = self.build_config();
                ui.horizontal(|ui| {
                    if ui.button("Copiar configuração").clicked() {
                        ctx.copy_text(config.clone());
                        self.status = "Configuração copiada.".to_string();
                        self.error = None;
                    }
                });
                let mut shown = config.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut shown)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(12),
                );
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Comando para Claude Code / Gemini CLI").strong());
                let cmd = self.build_claude_command();
                let mut cmd_shown = cmd.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut cmd_shown)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                );
                if ui.button("Copiar comando").clicked() {
                    ctx.copy_text(cmd.clone());
                    self.status = "Comando copiado.".to_string();
                    self.error = None;
                }
                ui.separator();

                ui.label(egui::RichText::new("Onde colar cada JSON").strong());
                let rows = [
                    ("Claude Desktop", "claude_desktop_config.json: ~/.config/Claude (Linux), ~/Library/Application Support/Claude (macOS) ou %APPDATA%\\Claude (Windows)."),
                    ("Cursor", "~/.cursor/mcp.json (global) ou .cursor/mcp.json na pasta do projeto."),
                    ("VS Code (GitHub Copilot)", ".vscode/mcp.json na pasta do projeto. Use o formato \"VS Code (servers)\"."),
                    ("Windsurf", "~/.codeium/windsurf/mcp_config.json."),
                    ("Cline (VS Code)", "Configurações da extensão > MCP Servers > Configure MCP Servers."),
                    ("Gemini CLI", "~/.gemini/settings.json ou o comando acima."),
                    ("ChatGPT", "Conector com URL HTTPS pública. Na aba MCP use \"Iniciar servidor + túnel\" e cole a configuração HTTP (URL + autenticação) no conector."),
                    ("Terminal / compilar", "A ferramenta run_command executa comandos bash (Linux/Ubuntu) pela IA, com o diretório inicial dentro da raiz. Use para compilar, dar chmod e rodar scripts."),
                ];
                for (name, where_to) in rows {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(name);
                        ui.label(format!("- {}", where_to));
                    });
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Segurança: o servidor HTTP aceita três modos: token (Authorization: Bearer <token>), login (Authorization: Basic com usuário e senha) ou sem autenticação. Token e login valem para toda requisição (menos o preflight OPTIONS) e para o túnel público. Sem autenticação, qualquer pessoa com a URL pode usar o servidor. A ferramenta run_command executa comandos com as permissões do seu usuário (pode acessar arquivos fora da raiz): use só com clientes MCP de confiança e com uma raiz que contenha apenas o que a IA pode ver.")
                        .small(),
                );
                ui.add_space(12.0);
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.dialog.take() else {
            return;
        };
        let title = match &dlg {
            Dialog::NewFolder { .. } => "Nova pasta".to_string(),
            Dialog::Rename { .. } => "Renomear".to_string(),
            Dialog::Delete { .. } => "Excluir".to_string(),
            Dialog::Info { title, .. } => title.clone(),
        };
        let mut done = false;
        egui::Window::new(title)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| match &mut dlg {
                Dialog::NewFolder { name } => {
                    ui.label("Nome da nova pasta:");
                    let resp = ui.add(egui::TextEdit::singleline(name).desired_width(320.0));
                    resp.request_focus();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if ui.button("Criar").clicked() || enter {
                            let clean = name.trim().to_string();
                            if clean.is_empty() {
                                self.error = Some("Informe um nome.".to_string());
                            } else {
                                match fs::create_dir(self.cwd.join(&clean)) {
                                    Ok(_) => {
                                        self.error = None;
                                        self.status = format!("Pasta criada: {}", clean);
                                        self.refresh();
                                        done = true;
                                    }
                                    Err(e) => self.error = Some(format!("Falha ao criar pasta: {}", e)),
                                }
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            done = true;
                        }
                    });
                }
                Dialog::Rename { name, target } => {
                    ui.label(format!("Novo nome para {}:", target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    let resp = ui.add(egui::TextEdit::singleline(name).desired_width(320.0));
                    resp.request_focus();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if ui.button("Renomear").clicked() || enter {
                            let clean = name.trim().to_string();
                            if clean.is_empty() {
                                self.error = Some("Informe um nome.".to_string());
                            } else if clean.contains('/') || clean.contains('\\') {
                                self.error = Some("O nome não pode ter / ou \\.".to_string());
                            } else {
                                let dest = self.cwd.join(&clean);
                                if dest == *target {
                                    done = true;
                                } else if dest.exists() {
                                    self.error = Some(format!("Já existe um item com o nome: {}", clean));
                                } else {
                                    match fs::rename(&*target, &dest) {
                                        Ok(_) => {
                                            self.error = None;
                                            self.selected = None;
                                            self.status = format!("Renomeado para: {}", clean);
                                            self.refresh();
                                            done = true;
                                        }
                                        Err(e) => self.error = Some(format!("Falha ao renomear: {}", e)),
                                    }
                                }
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            done = true;
                        }
                    });
                }
                Dialog::Delete { target, name, is_dir } => {
                    ui.label(format!("Excluir \"{}\"?", name));
                    if *is_dir {
                        ui.label("A pasta e todo o conteúdo serão apagados. Não há como desfazer.");
                    } else {
                        ui.label("Não há como desfazer.");
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Excluir").clicked() {
                            let result = if *is_dir {
                                fs::remove_dir_all(&*target)
                            } else {
                                fs::remove_file(&*target)
                            };
                            match result {
                                Ok(_) => {
                                    self.error = None;
                                    self.selected = None;
                                    self.status = format!("Excluído: {}", name);
                                    self.refresh();
                                    done = true;
                                }
                                Err(e) => self.error = Some(format!("Falha ao excluir: {}", e)),
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            done = true;
                        }
                    });
                }
                Dialog::Info { text, .. } => {
                    ui.label(egui::RichText::new(text.as_str()).monospace());
                    if ui.button("Fechar").clicked() {
                        done = true;
                    }
                }
            });
        if !done {
            self.dialog = Some(dlg);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_tunnel(ctx);
        self.top_bar(ctx);
        self.status_bar(ctx);
        match self.tab {
            Tab::Explorer => {
                self.sidebar(ctx);
                self.explorer_panel(ctx);
            }
            Tab::Mcp => self.mcp_panel(ctx),
        }
        self.dialogs(ctx);
    }
}

fn search_dir(dir: &Path, needle: &str, base: &Path, max: usize, out: &mut Vec<Hit>) {
    if out.len() >= max {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<fs::DirEntry> = rd.flatten().collect();
    items.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for e in items {
        if out.len() >= max {
            return;
        }
        let Ok(ft) = e.file_type() else {
            continue;
        };
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        if name.to_lowercase().contains(needle) {
            let display = path
                .strip_prefix(base)
                .map(|r| r.display().to_string())
                .unwrap_or_else(|_| path.display().to_string());
            out.push(Hit {
                path: path.clone(),
                display,
                is_dir: ft.is_dir(),
            });
        }
        if ft.is_dir() && !ft.is_symlink() {
            search_dir(&path, needle, base, max, out);
        }
    }
}

fn format_size(size: Option<u64>) -> String {
    match size {
        None => "-".to_string(),
        Some(b) if b < 1024 => format!("{} B", b),
        Some(b) if b < 1024 * 1024 => format!("{:.1} KB", b as f64 / 1024.0),
        Some(b) if b < 1024 * 1024 * 1024 => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
        Some(b) => format!("{:.1} GB", b as f64 / (1024.0 * 1024.0 * 1024.0)),
    }
}

fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn format_mtime(iso: Option<&str>) -> String {
    let Some(s) = iso else {
        return "-".to_string();
    };
    if s.len() >= 16 {
        format!("{}/{}/{} {}", &s[8..10], &s[5..7], &s[0..4], &s[11..16])
    } else {
        s.to_string()
    }
}
