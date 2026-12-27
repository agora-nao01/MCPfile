// Integração com GitHub Codespaces.
// Dentro de um Codespace, o GitHub expõe a porta em
// https://<CODESPACE_NAME>-<porta>.<GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN>.

#[cfg(feature = "gui")]
pub const OPEN_URL: &str = "https://codespaces.new/agora-nao01/MCPfile";

pub fn is_codespaces() -> bool {
    let flag = std::env::var("CODESPACES")
        .map(|v| v == "true")
        .unwrap_or(false);
    let name = std::env::var("CODESPACE_NAME")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    flag || name
}

pub fn default_host() -> &'static str {
    if is_codespaces() {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    }
}

pub fn public_base_url(port: u16) -> Option<String> {
    let name = std::env::var("CODESPACE_NAME").ok()?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let domain = std::env::var("GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN")
        .ok()
        .map(|d| d.trim().trim_start_matches('.').to_string())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "app.github.dev".to_string());
    Some(format!("https://{}-{}.{}", name, port, domain))
}
