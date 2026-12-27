// Túnel público automático via cloudflared (Cloudflare Quick Tunnel).
// O app inicia o cloudflared, lê a URL trycloudflare.com do log e a expõe.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_LOG_LINES: usize = 40;

pub struct TunnelHandle {
    child: Arc<Mutex<Child>>,
    url: Arc<Mutex<Option<String>>>,
    logs: Arc<Mutex<VecDeque<String>>>,
    reader: Option<JoinHandle<()>>,
}

impl TunnelHandle {
    pub fn start(port: u16) -> Result<Self, String> {
        let target = format!("http://127.0.0.1:{}", port);
        let mut cmd = Command::new("cloudflared");
        cmd.args(["tunnel", "--no-autoupdate", "--url", &target])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "cloudflared não encontrado no PATH. Instale o cloudflared ou use o servidor só local.".to_string()
            } else {
                format!("Falha ao iniciar o cloudflared: {}", e)
            }
        })?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "cloudflared sem saída de log.".to_string())?;
        let url: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let logs: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(VecDeque::new()));
        let url_reader = url.clone();
        let logs_reader = logs.clone();
        let reader = thread::spawn(move || {
            let buf = BufReader::new(stderr);
            for line in buf.lines().map_while(Result::ok) {
                let clean = strip_ansi(&line);
                if let Some(found) = extract_tunnel_url(&clean) {
                    if let Ok(mut slot) = url_reader.lock() {
                        if slot.is_none() {
                            *slot = Some(found);
                        }
                    }
                }
                if let Ok(mut tail) = logs_reader.lock() {
                    if tail.len() >= MAX_LOG_LINES {
                        tail.pop_front();
                    }
                    tail.push_back(clean);
                }
            }
        });
        Ok(Self {
            child: Arc::new(Mutex::new(child)),
            url,
            logs,
            reader: Some(reader),
        })
    }

    /// URL pública já descoberta, se o túnel já estiver pronto.
    pub fn current_url(&self) -> Option<String> {
        self.url.lock().ok().and_then(|u| u.clone())
    }

    pub fn is_alive(&self) -> bool {
        match self.child.lock() {
            Ok(mut child) => matches!(child.try_wait(), Ok(None)),
            Err(_) => false,
        }
    }

    pub fn logs_tail(&self) -> String {
        match self.logs.lock() {
            Ok(tail) => tail
                .iter()
                .rev()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n"),
            Err(_) => String::new(),
        }
    }

    /// Espera a URL aparecer (usado no modo CLI).
    pub fn wait_ready(&self, timeout: Duration) -> Result<String, String> {
        let start = Instant::now();
        loop {
            if let Some(u) = self.current_url() {
                return Ok(u);
            }
            if !self.is_alive() {
                let tail = self.logs_tail();
                return Err(format!(
                    "O cloudflared encerrou antes de abrir o túnel.{}",
                    if tail.is_empty() { String::new() } else { format!(" Log:\n{}", tail) }
                ));
            }
            if start.elapsed() >= timeout {
                return Err("Tempo esgotado ao esperar a URL do cloudflared.".to_string());
            }
            thread::sleep(Duration::from_millis(120));
        }
    }

    pub fn stop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for TunnelHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(n) = chars.next() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn extract_tunnel_url(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some(pos) = rest.find("https://") {
        let candidate = &rest[pos..];
        let end = candidate
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | ',' | '|'))
            .unwrap_or(candidate.len());
        let raw = candidate[..end].trim_end_matches(['.', ',', ';', '|']);
        if let Some(host) = raw.strip_prefix("https://") {
            let host = host.split('/').next().unwrap_or("");
            if host.ends_with(".trycloudflare.com") && !host.starts_with('.') {
                return Some(format!("https://{}", host));
            }
        }
        rest = &candidate[end..];
        if rest.is_empty() {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_url_with_ansi_and_box() {
        let line = "\u{1b}[32mINF\u{1b}[0m |  https://foo-bar-baz.trycloudflare.com  |";
        assert_eq!(
            extract_tunnel_url(&strip_ansi(line)).as_deref(),
            Some("https://foo-bar-baz.trycloudflare.com")
        );
        assert_eq!(extract_tunnel_url("https://example.com"), None);
    }
}
