// Explorador de arquivos genérico.
// Todas as operações ficam restritas a uma pasta raiz (root).

use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
const DEFAULT_READ_LINES: i64 = 2000;
const MAX_LIST_ENTRIES: usize = 1000;
const MAX_TREE_ENTRIES: usize = 200;

pub const TOOL_NAMES: [&str; 11] = [
    "list_directory",
    "read_file",
    "write_file",
    "create_directory",
    "delete_path",
    "move_path",
    "copy_path",
    "search_files",
    "file_info",
    "directory_tree",
    "run_command",
];

pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_directory",
            "description": "Lista arquivos e pastas de um diretório com tipo, tamanho e data de modificação.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Diretório relativo à raiz. Padrão: \".\" (a própria raiz)." }
                }
            }
        },
        {
            "name": "read_file",
            "description": "Lê um arquivo de texto. Pode ler um intervalo de linhas.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Caminho do arquivo, relativo à raiz." },
                    "offset": { "type": "integer", "description": "Linha inicial (1 = primeira linha). Padrão: 1." },
                    "limit": { "type": "integer", "description": "Máximo de linhas a retornar. Padrão: 2000." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "write_file",
            "description": "Cria um arquivo de texto ou substitui o conteúdo de um arquivo existente. Cria pastas intermediárias por padrão.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Caminho do arquivo, relativo à raiz." },
                    "content": { "type": "string", "description": "Texto a gravar." },
                    "append": { "type": "boolean", "description": "Se true, adiciona o texto no fim do arquivo. Padrão: false." },
                    "create_parents": { "type": "boolean", "description": "Se true, cria as pastas que faltam. Padrão: true." }
                },
                "required": ["path", "content"]
            }
        },
        {
            "name": "create_directory",
            "description": "Cria uma pasta, incluindo pastas intermediárias.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Caminho da pasta, relativo à raiz." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "delete_path",
            "description": "Exclui um arquivo, um link ou uma pasta. Para pasta não vazia, use recursive=true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Caminho do item, relativo à raiz." },
                    "recursive": { "type": "boolean", "description": "Se true, exclui pastas com conteúdo. Padrão: false." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "move_path",
            "description": "Move ou renomeia um arquivo ou pasta.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "Caminho de origem, relativo à raiz." },
                    "destination": { "type": "string", "description": "Caminho de destino, relativo à raiz." },
                    "overwrite": { "type": "boolean", "description": "Se true, substitui o destino quando ele já existe. Padrão: false." }
                },
                "required": ["source", "destination"]
            }
        },
        {
            "name": "copy_path",
            "description": "Copia um arquivo ou pasta (recursivo para pastas).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "Caminho de origem, relativo à raiz." },
                    "destination": { "type": "string", "description": "Caminho de destino, relativo à raiz." },
                    "overwrite": { "type": "boolean", "description": "Se true, substitui o destino quando ele já existe. Padrão: false." }
                },
                "required": ["source", "destination"]
            }
        },
        {
            "name": "search_files",
            "description": "Procura arquivos e pastas pelo nome, de forma recursiva. Aceita texto ou curingas * e ?.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Pasta onde a busca começa. Padrão: \".\" (a raiz)." },
                    "pattern": { "type": "string", "description": "Texto ou padrão. Exemplos: \"relatorio\", \"*.md\", \"foto-?.png\"." },
                    "case_sensitive": { "type": "boolean", "description": "Se true, diferencia maiúsculas de minúsculas. Padrão: false." },
                    "max_results": { "type": "integer", "description": "Máximo de resultados. Padrão: 50. Limite: 500." }
                },
                "required": ["pattern"]
            }
        },
        {
            "name": "file_info",
            "description": "Mostra detalhes de um arquivo, pasta ou link: tipo, tamanho, datas e permissões.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Caminho do item, relativo à raiz." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "directory_tree",
            "description": "Mostra a árvore de pastas e arquivos de um diretório até uma profundidade máxima.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Pasta inicial. Padrão: \".\" (a raiz)." },
                    "max_depth": { "type": "integer", "description": "Profundidade máxima. Padrão: 3. Limite: 10." }
                }
            }
        },
        {
            "name": "run_command",
            "description": "Executa um comando de terminal Linux/Ubuntu (via bash) e retorna código de saída, saída padrão e erros. Use para compilar, dar chmod, rodar scripts e instalar dependências. O comando roda com as permissões do usuário do app.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "Comando a executar no bash, por exemplo: cargo build --release." },
                    "cwd": { "type": "string", "description": "Diretório de trabalho inicial, relativo à raiz. Padrão: \".\" (a raiz)." },
                    "timeout_seconds": { "type": "integer", "description": "Tempo máximo em segundos. Padrão: 60. Limite: 300." }
                },
                "required": ["command"]
            }
        }
    ])
}

pub struct FileExplorer {
    root: PathBuf,
}

impl FileExplorer {
    pub fn new(root_dir: &str) -> Result<Self, String> {
        if root_dir.trim().is_empty() {
            return Err("Informe a pasta raiz com --root <caminho>.".to_string());
        }
        let raw = Path::new(root_dir);
        let requested = if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            std::env::current_dir().map_err(|e| e.to_string())?.join(raw)
        };
        let real = fs::canonicalize(&requested)
            .map_err(|e| format!("Raiz inválida ou inexistente: {} ({}).", requested.display(), e))?;
        if !real.is_dir() {
            return Err(format!("Raiz inválida: {} (o caminho não é uma pasta).", requested.display()));
        }
        Ok(Self { root: real })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn has_tool(name: &str) -> bool {
        TOOL_NAMES.contains(&name)
    }

    pub fn call_tool(&self, name: &str, args: &Value) -> Result<Value, String> {
        let data = match name {
            "list_directory" => self.list_directory(args)?,
            "read_file" => self.read_file(args)?,
            "write_file" => self.write_file(args)?,
            "create_directory" => self.create_directory(args)?,
            "delete_path" => self.delete_path(args)?,
            "move_path" => self.move_path(args)?,
            "copy_path" => self.copy_path(args)?,
            "search_files" => self.search_files(args)?,
            "file_info" => self.file_info(args)?,
            "directory_tree" => self.directory_tree(args)?,
            "run_command" => self.run_command(args)?,
            _ => return Err(format!("Ferramenta desconhecida: {}", name)),
        };
        let text = match data {
            Value::String(s) => s,
            other => serde_json::to_string_pretty(&other).unwrap_or_default(),
        };
        Ok(json!({ "content": [{ "type": "text", "text": text }] }))
    }

    fn rel(&self, target: &Path) -> String {
        match target.strip_prefix(&self.root) {
            Ok(r) if r.as_os_str().is_empty() => ".".to_string(),
            Ok(r) => r
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/"),
            Err(_) => target.display().to_string(),
        }
    }

    fn resolve_path(&self, input: Option<&str>, follow: bool, label: &str) -> Result<PathBuf, String> {
        let input = match input {
            Some(s) if !s.trim().is_empty() => s,
            _ => return Err(format!("O parâmetro \"{}\" é obrigatório e deve ser texto.", label)),
        };
        let raw = Path::new(input);
        let candidate = if raw.is_absolute() {
            normalize(raw)
        } else {
            normalize(&self.root.join(raw))
        };
        if !candidate.starts_with(&self.root) {
            return Err(format!(
                "Acesso negado: \"{}\" está fora da raiz ({}).",
                input,
                self.root.display()
            ));
        }
        if candidate == self.root {
            return Ok(self.root.clone());
        }
        let real = if follow {
            real_resolve(&candidate)?
        } else {
            let parent = candidate.parent().unwrap_or(&self.root);
            let parent_real = real_resolve(parent)?;
            match candidate.file_name() {
                Some(name) => parent_real.join(name),
                None => parent_real,
            }
        };
        if !real.starts_with(&self.root) {
            return Err(format!(
                "Acesso negado: \"{}\" aponta para fora da raiz ({}).",
                input,
                self.root.display()
            ));
        }
        Ok(real)
    }

    fn list_directory(&self, args: &Value) -> Result<Value, String> {
        let input = arg_str(args, "path").unwrap_or(".");
        let target = self.resolve_path(Some(input), true, "path")?;
        let meta = fs::metadata(&target).map_err(|e| format!("Caminho não encontrado: {} ({})", input, e))?;
        if !meta.is_dir() {
            return Err(format!("Não é uma pasta: {}", input));
        }
        let rd = fs::read_dir(&target).map_err(|e| format!("Falha ao listar {}: {}", input, e))?;
        let mut total = 0usize;
        let mut entries: Vec<(String, &'static str, Option<u64>, Option<String>)> = Vec::new();
        for item in rd {
            let Ok(d) = item else { continue };
            total += 1;
            if entries.len() >= MAX_LIST_ENTRIES {
                continue;
            }
            let name = d.file_name().to_string_lossy().into_owned();
            let path = d.path();
            match fs::symlink_metadata(&path) {
                Ok(m) => {
                    let ft = m.file_type();
                    let kind = file_kind(&ft);
                    let size = if ft.is_file() { Some(m.len()) } else { None };
                    entries.push((name, kind, size, m.modified().ok().map(iso_time)));
                }
                Err(_) => entries.push((name, "other", None, None)),
            }
        }
        entries.sort_by(|a, b| {
            let da = (a.1 != "directory") as u8;
            let db = (b.1 != "directory") as u8;
            da.cmp(&db).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        let json_entries: Vec<Value> = entries
            .into_iter()
            .map(|e| json!({ "name": e.0, "type": e.1, "size_bytes": e.2, "modified": e.3 }))
            .collect();
        Ok(json!({
            "path": self.rel(&target),
            "total_entries": total,
            "truncated": total > MAX_LIST_ENTRIES,
            "entries": json_entries
        }))
    }

    fn read_file(&self, args: &Value) -> Result<Value, String> {
        let p = arg_str(args, "path").ok_or("O parâmetro \"path\" é obrigatório e deve ser texto.")?;
        let target = self.resolve_path(Some(p), true, "path")?;
        let meta = fs::metadata(&target).map_err(|e| format!("Caminho não encontrado: {} ({})", p, e))?;
        if !meta.is_file() {
            return Err(format!("Não é um arquivo: {}", p));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(format!(
                "Arquivo muito grande ({} bytes). Limite: {} bytes.",
                meta.len(),
                MAX_FILE_BYTES
            ));
        }
        let bytes = fs::read(&target).map_err(|e| format!("Falha ao ler {}: {}", p, e))?;
        if bytes.contains(&0) {
            return Err(format!("Arquivo binário não pode ser lido como texto: {}", p));
        }
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
        let total_lines = lines.len();
        let start = arg_i64(args, "offset", 1).max(1) as usize;
        let count = arg_i64(args, "limit", DEFAULT_READ_LINES).max(1) as usize;
        let slice: Vec<&str> = if start - 1 >= total_lines {
            Vec::new()
        } else {
            lines[start - 1..(start - 1 + count).min(total_lines)].to_vec()
        };
        let truncated = start - 1 + slice.len() < total_lines;
        Ok(json!({
            "path": self.rel(&target),
            "total_lines": total_lines,
            "start_line": start,
            "lines_returned": slice.len(),
            "truncated": truncated,
            "content": slice.join("\n")
        }))
    }

    fn write_file(&self, args: &Value) -> Result<Value, String> {
        let p = arg_str(args, "path").ok_or("O parâmetro \"path\" é obrigatório e deve ser texto.")?;
        let content = arg_str(args, "content").ok_or("O parâmetro \"content\" (texto) é obrigatório.")?;
        let append = arg_bool(args, "append", false);
        let create_parents = arg_bool(args, "create_parents", true);
        let target = self.resolve_path(Some(p), true, "path")?;
        let existing = fs::metadata(&target).ok();
        if let Some(m) = &existing {
            if m.is_dir() {
                return Err(format!("O caminho é uma pasta: {}", p));
            }
        }
        if existing.is_none() && !create_parents {
            return Err(format!("A pasta de destino não existe: {}", p));
        }
        if create_parents {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {}", e))?;
            }
        }
        let mut opts = fs::OpenOptions::new();
        opts.create(true).write(true);
        if append {
            opts.append(true);
        } else {
            opts.truncate(true);
        }
        let mut file = opts.open(&target).map_err(|e| format!("Falha ao gravar {}: {}", p, e))?;
        file.write_all(content.as_bytes())
            .map_err(|e| format!("Falha ao gravar {}: {}", p, e))?;
        Ok(json!({
            "path": self.rel(&target),
            "mode": if append { "append" } else { "overwrite" },
            "created": existing.is_none(),
            "bytes_written": content.len()
        }))
    }

    fn create_directory(&self, args: &Value) -> Result<Value, String> {
        let p = arg_str(args, "path").ok_or("O parâmetro \"path\" é obrigatório e deve ser texto.")?;
        let target = self.resolve_path(Some(p), false, "path")?;
        let existed = target.exists();
        fs::create_dir_all(&target).map_err(|e| format!("Falha ao criar pasta: {}", e))?;
        Ok(json!({ "path": self.rel(&target), "created": !existed }))
    }

    fn delete_path(&self, args: &Value) -> Result<Value, String> {
        let p = arg_str(args, "path").ok_or("O parâmetro \"path\" é obrigatório e deve ser texto.")?;
        let recursive = arg_bool(args, "recursive", false);
        let target = self.resolve_path(Some(p), false, "path")?;
        if target == self.root {
            return Err("Não é permitido excluir a raiz.".to_string());
        }
        let meta = fs::symlink_metadata(&target).map_err(|_| format!("Caminho não encontrado: {}", p))?;
        let ft = meta.file_type();
        let kind = file_kind(&ft);
        if ft.is_dir() {
            if recursive {
                fs::remove_dir_all(&target).map_err(|e| format!("Falha ao excluir {}: {}", p, e))?;
            } else {
                fs::remove_dir(&target).map_err(|e| {
                    format!(
                        "Falha ao excluir {}: {}. Use recursive=true para pastas com conteúdo.",
                        p, e
                    )
                })?;
            }
        } else {
            fs::remove_file(&target).map_err(|e| format!("Falha ao excluir {}: {}", p, e))?;
        }
        Ok(json!({ "deleted": self.rel(&target), "type": kind }))
    }

    fn move_path(&self, args: &Value) -> Result<Value, String> {
        let source = arg_str(args, "source").ok_or("O parâmetro \"source\" é obrigatório e deve ser texto.")?;
        let destination =
            arg_str(args, "destination").ok_or("O parâmetro \"destination\" é obrigatório e deve ser texto.")?;
        let overwrite = arg_bool(args, "overwrite", false);
        let src = self.resolve_path(Some(source), false, "source")?;
        let dest = self.resolve_path(Some(destination), false, "destination")?;
        if src == self.root {
            return Err("Não é permitido mover a raiz.".to_string());
        }
        if src == dest {
            return Err("Origem e destino são iguais.".to_string());
        }
        let meta = fs::symlink_metadata(&src).map_err(|_| format!("Caminho não encontrado: {}", source))?;
        if meta.is_dir() && dest.starts_with(&src) {
            return Err("Não é possível mover uma pasta para dentro dela mesma.".to_string());
        }
        let dest_meta = fs::symlink_metadata(&dest).ok();
        if dest_meta.is_some() && !overwrite {
            return Err(format!(
                "Destino já existe: {}. Use overwrite=true para substituir.",
                destination
            ));
        }
        if dest_meta.is_some() {
            remove_any(&dest)?;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {}", e))?;
        }
        if fs::rename(&src, &dest).is_err() {
            copy_any(&src, &dest)?;
            remove_any(&src)?;
        }
        Ok(json!({
            "from": self.rel(&src),
            "to": self.rel(&dest),
            "type": if meta.is_dir() { "directory" } else { "file" }
        }))
    }

    fn copy_path(&self, args: &Value) -> Result<Value, String> {
        let source = arg_str(args, "source").ok_or("O parâmetro \"source\" é obrigatório e deve ser texto.")?;
        let destination =
            arg_str(args, "destination").ok_or("O parâmetro \"destination\" é obrigatório e deve ser texto.")?;
        let overwrite = arg_bool(args, "overwrite", false);
        let src = self.resolve_path(Some(source), true, "source")?;
        let dest = self.resolve_path(Some(destination), false, "destination")?;
        if src == dest {
            return Err("Origem e destino são iguais.".to_string());
        }
        let meta = fs::metadata(&src).map_err(|_| format!("Caminho não encontrado: {}", source))?;
        if meta.is_dir() && dest.starts_with(&src) {
            return Err("Não é possível copiar uma pasta para dentro dela mesma.".to_string());
        }
        let dest_meta = fs::symlink_metadata(&dest).ok();
        if dest_meta.is_some() && !overwrite {
            return Err(format!(
                "Destino já existe: {}. Use overwrite=true para substituir.",
                destination
            ));
        }
        if dest_meta.is_some() {
            remove_any(&dest)?;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {}", e))?;
        }
        copy_any(&src, &dest)?;
        Ok(json!({
            "from": self.rel(&src),
            "to": self.rel(&dest),
            "type": if meta.is_dir() { "directory" } else { "file" }
        }))
    }

    fn search_files(&self, args: &Value) -> Result<Value, String> {
        let pattern = match arg_str(args, "pattern") {
            Some(s) if !s.is_empty() => s,
            _ => return Err("O parâmetro \"pattern\" é obrigatório.".to_string()),
        };
        let base_input = arg_str(args, "path").unwrap_or(".");
        let base = self.resolve_path(Some(base_input), true, "path")?;
        let meta = fs::metadata(&base).map_err(|e| format!("Caminho não encontrado: {} ({})", base_input, e))?;
        if !meta.is_dir() {
            return Err(format!("Não é uma pasta: {}", base_input));
        }
        let case_sensitive = arg_bool(args, "case_sensitive", false);
        let max = arg_i64(args, "max_results", 50).clamp(1, 500) as usize;
        let has_wildcard = pattern.contains('*') || pattern.contains('?');
        let needle = if case_sensitive {
            pattern.to_string()
        } else {
            pattern.to_lowercase()
        };
        let mut found: Vec<(String, &'static str)> = Vec::new();
        self.search_walk(&base, pattern, case_sensitive, has_wildcard, &needle, max, &mut found);
        let matches: Vec<Value> = found
            .iter()
            .map(|(path, kind)| json!({ "path": path, "type": kind }))
            .collect();
        let count = matches.len();
        Ok(json!({
            "path": self.rel(&base),
            "pattern": pattern,
            "count": count,
            "truncated": count >= max,
            "matches": matches
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn search_walk(
        &self,
        dir: &Path,
        pattern: &str,
        case_sensitive: bool,
        has_wildcard: bool,
        needle: &str,
        max: usize,
        out: &mut Vec<(String, &'static str)>,
    ) {
        if out.len() >= max {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut items: Vec<fs::DirEntry> = rd.filter_map(|e| e.ok()).collect();
        items.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for e in items {
            if out.len() >= max {
                return;
            }
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = ft.is_dir();
            let matched = if has_wildcard {
                glob_match(pattern, &name, case_sensitive)
            } else if case_sensitive {
                name.contains(needle)
            } else {
                name.to_lowercase().contains(needle)
            };
            if matched {
                let kind = if is_dir {
                    "directory"
                } else if ft.is_symlink() {
                    "symlink"
                } else {
                    "file"
                };
                out.push((self.rel(&e.path()), kind));
            }
            if is_dir && !ft.is_symlink() {
                self.search_walk(&e.path(), pattern, case_sensitive, has_wildcard, needle, max, out);
            }
        }
    }

    fn file_info(&self, args: &Value) -> Result<Value, String> {
        let p = arg_str(args, "path").ok_or("O parâmetro \"path\" é obrigatório e deve ser texto.")?;
        let target = self.resolve_path(Some(p), false, "path")?;
        let meta = fs::symlink_metadata(&target).map_err(|_| format!("Caminho não encontrado: {}", p))?;
        let ft = meta.file_type();
        let mut obj = json!({
            "path": self.rel(&target),
            "absolute_path": target.display().to_string(),
            "type": file_kind(&ft),
            "size_bytes": meta.len(),
            "modified": meta.modified().ok().map(iso_time),
            "created": meta.created().ok().or_else(|| meta.modified().ok()).map(iso_time),
            "accessed": meta.accessed().ok().map(iso_time),
            "permissions": permissions_string(&meta)
        });
        if ft.is_symlink() {
            let link = fs::read_link(&target).ok().map(|l| l.display().to_string());
            if let Some(o) = obj.as_object_mut() {
                o.insert("link_target".to_string(), json!(link));
            }
        }
        Ok(obj)
    }

    fn run_command(&self, args: &Value) -> Result<Value, String> {
        let command = arg_str(args, "command")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .ok_or("O parâmetro \"command\" é obrigatório e deve ser texto.")?;
        let cwd_input = arg_str(args, "cwd").unwrap_or(".");
        let cwd = self.resolve_path(Some(cwd_input), true, "cwd")?;
        let meta = fs::metadata(&cwd).map_err(|e| format!("Caminho não encontrado: {} ({})", cwd_input, e))?;
        if !meta.is_dir() {
            return Err(format!("Não é uma pasta: {}", cwd_input));
        }
        let timeout_secs = arg_i64(args, "timeout_seconds", 60).clamp(1, 300) as u64;

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!("mcpfile-cmd-{}-{}", std::process::id(), stamp));
        let out_path = base.with_extension("out");
        let err_path = base.with_extension("err");
        let out_file = fs::File::create(&out_path).map_err(|e| format!("Falha ao criar saída temporária: {}", e))?;
        let err_file = fs::File::create(&err_path).map_err(|e| format!("Falha ao criar saída temporária: {}", e))?;

        let spawn_cmd = |program: &str, flag: &str| -> std::io::Result<std::process::Child> {
            Command::new(program)
                .arg(flag)
                .arg(command)
                .current_dir(&cwd)
                .stdin(Stdio::null())
                .stdout(Stdio::from(out_file.try_clone()?))
                .stderr(Stdio::from(err_file.try_clone()?))
                .spawn()
        };
        #[cfg(windows)]
        let mut child = match spawn_cmd("cmd", "/C") {
            Ok(c) => c,
            Err(e) => {
                let _ = fs::remove_file(&out_path);
                let _ = fs::remove_file(&err_path);
                return Err(format!("Falha ao executar comando: {}", e));
            }
        };
        #[cfg(not(windows))]
        let mut child = match spawn_cmd("bash", "-lc") {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => match spawn_cmd("sh", "-lc") {
                Ok(c) => c,
                Err(e2) => {
                    let _ = fs::remove_file(&out_path);
                    let _ = fs::remove_file(&err_path);
                    return Err(format!("Falha ao executar comando: {}", e2));
                }
            },
            Err(e) => {
                let _ = fs::remove_file(&out_path);
                let _ = fs::remove_file(&err_path);
                return Err(format!("Falha ao executar comando: {}", e));
            }
        };

        let start = Instant::now();
        let mut timed_out = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {
                    if start.elapsed() >= Duration::from_secs(timeout_secs) {
                        let _ = child.kill();
                        timed_out = true;
                        break child.wait().ok();
                    }
                    std::thread::sleep(Duration::from_millis(40));
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };

        let stdout = read_limited(&out_path, 256 * 1024);
        let stderr = read_limited(&err_path, 256 * 1024);
        let _ = fs::remove_file(&out_path);
        let _ = fs::remove_file(&err_path);
        Ok(json!({
            "command": command,
            "cwd": self.rel(&cwd),
            "exit_code": status.and_then(|s| s.code()),
            "timed_out": timed_out,
            "timeout_seconds": timeout_secs,
            "stdout": stdout,
            "stderr": stderr
        }))
    }

    fn directory_tree(&self, args: &Value) -> Result<Value, String> {
        let input = arg_str(args, "path").unwrap_or(".");
        let base = self.resolve_path(Some(input), true, "path")?;
        let meta = fs::metadata(&base).map_err(|e| format!("Caminho não encontrado: {} ({})", input, e))?;
        if !meta.is_dir() {
            return Err(format!("Não é uma pasta: {}", input));
        }
        let depth_limit = arg_i64(args, "max_depth", 3).clamp(0, 10) as usize;
        let mut lines = vec![format!("{}/", self.rel(&base))];
        let mut truncated = false;
        if depth_limit >= 1 {
            self.tree_walk(&base, 1, depth_limit, "", &mut lines, &mut truncated);
        }
        Ok(json!({
            "path": self.rel(&base),
            "max_depth": depth_limit,
            "truncated": truncated,
            "tree": lines.join("\n")
        }))
    }

    fn tree_walk(
        &self,
        dir: &Path,
        depth: usize,
        depth_limit: usize,
        prefix: &str,
        lines: &mut Vec<String>,
        truncated: &mut bool,
    ) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut items: Vec<(String, fs::FileType)> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let ft = e.file_type().ok()?;
                Some((e.file_name().to_string_lossy().into_owned(), ft))
            })
            .collect();
        items.sort_by(|a, b| {
            let da = (a.1.is_dir() && !a.1.is_symlink()) as u8;
            let db = (b.1.is_dir() && !b.1.is_symlink()) as u8;
            da.cmp(&db).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        if items.len() > MAX_TREE_ENTRIES {
            items.truncate(MAX_TREE_ENTRIES);
            *truncated = true;
        }
        for (i, (name, ft)) in items.iter().enumerate() {
            let last = i == items.len() - 1;
            let is_dir = ft.is_dir() && !ft.is_symlink();
            let branch = if last { "└── " } else { "├── " };
            let child_prefix = format!("{}{}", prefix, if last { "    " } else { "│   " });
            let suffix = if is_dir {
                "/"
            } else if ft.is_symlink() {
                " ->"
            } else {
                ""
            };
            lines.push(format!("{}{}{}{}", prefix, branch, name, suffix));
            if is_dir {
                if depth >= depth_limit {
                    *truncated = true;
                } else {
                    self.tree_walk(&dir.join(name), depth + 1, depth_limit, &child_prefix, lines, truncated);
                }
            }
        }
    }
}

fn read_limited(path: &Path, max: usize) -> String {
    match fs::read(path) {
        Ok(bytes) => {
            let truncated = bytes.len() > max;
            let slice = if truncated { &bytes[..max] } else { &bytes[..] };
            let mut text = String::from_utf8_lossy(slice).into_owned();
            if truncated {
                text.push_str("\n[saída truncada]");
            }
            text
        }
        Err(_) => String::new(),
    }
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    match args.get(key) {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn arg_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn arg_i64(args: &Value, key: &str, default: i64) -> i64 {
    match args.get(key) {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f.floor() as i64))
            .unwrap_or(default),
        _ => default,
    }
}

fn file_kind(ft: &fs::FileType) -> &'static str {
    if ft.is_symlink() {
        "symlink"
    } else if ft.is_dir() {
        "directory"
    } else if ft.is_file() {
        "file"
    } else {
        "other"
    }
}

fn normalize(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir) | Some(Component::Prefix(_)) => {}
                _ => out.push(c),
            },
            other => out.push(other),
        }
    }
    out.iter().collect()
}

// Resolve o caminho real, mesmo quando os últimos componentes ainda não existem.
fn real_resolve(target: &Path) -> Result<PathBuf, String> {
    let mut current = target.to_path_buf();
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    loop {
        match fs::canonicalize(&current) {
            Ok(real) => {
                let mut result = real;
                for name in missing.iter().rev() {
                    result.push(name);
                }
                return Ok(result);
            }
            Err(e) => {
                let parent = match current.parent() {
                    Some(p) if p != current => p.to_path_buf(),
                    _ => return Err(format!("Falha ao resolver caminho: {}", e)),
                };
                if let Some(name) = current.file_name() {
                    missing.push(name.to_os_string());
                }
                current = parent;
            }
        }
    }
}

fn remove_any(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("Falha ao acessar {}: {}", path.display(), e))?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
    .map_err(|e| format!("Falha ao excluir {}: {}", path.display(), e))
}

fn copy_any(src: &Path, dest: &Path) -> Result<(), String> {
    let meta = fs::metadata(src).map_err(|e| format!("Falha ao acessar {}: {}", src.display(), e))?;
    if meta.is_dir() {
        fs::create_dir_all(dest).map_err(|e| format!("Falha ao criar {}: {}", dest.display(), e))?;
        let rd = fs::read_dir(src).map_err(|e| format!("Falha ao listar {}: {}", src.display(), e))?;
        for item in rd {
            let entry = item.map_err(|e| format!("Falha ao listar {}: {}", src.display(), e))?;
            copy_any(&entry.path(), &dest.join(entry.file_name()))?;
        }
        Ok(())
    } else if meta.is_file() {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar {}: {}", parent.display(), e))?;
        }
        fs::copy(src, dest).map_err(|e| format!("Falha ao copiar {}: {}", src.display(), e))?;
        Ok(())
    } else {
        Ok(())
    }
}

fn glob_match(pattern: &str, text: &str, case_sensitive: bool) -> bool {
    let p: Vec<char> = if case_sensitive {
        pattern.chars().collect()
    } else {
        pattern.to_lowercase().chars().collect()
    };
    let t: Vec<char> = if case_sensitive {
        text.chars().collect()
    } else {
        text.to_lowercase().chars().collect()
    };
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub(crate) fn iso_time(t: SystemTime) -> String {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, da) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y,
        m,
        da,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
        d.subsec_millis()
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(unix)]
fn permissions_string(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::PermissionsExt;
    format!("0{:o}", meta.permissions().mode() & 0o777)
}

#[cfg(not(unix))]
fn permissions_string(_meta: &fs::Metadata) -> String {
    "0644".to_string()
}
