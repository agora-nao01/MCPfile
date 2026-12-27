# MCPfile - Linux

## Requisitos

- Rust (https://rustup.rs) para compilar, ou o binário já compilado `main/dist/mcpfile`.
- Bibliotecas gráficas do sistema (X11 ou Wayland) para abrir a janela.

## Compilar e abrir a interface

```bash
bash main/build.sh
bash linux/start.sh
```

A janela abre com o explorador de arquivos. A aba **MCP** configura a raiz, o servidor HTTP e o JSON para as IAs.

## Servidor MCP (sem interface)

```bash
bash linux/start.sh --stdio --root "$HOME"
bash linux/start.sh --http 8080 --root "$HOME"
```

O modo HTTP atende em `http://127.0.0.1:8080/mcp`.

## Ligar em uma IA (stdio)

Use `linux/mcp-config.json` como modelo e troque os caminhos.

- Claude Desktop: `~/.config/Claude/claude_desktop_config.json`
- Cursor: `~/.cursor/mcp.json`
- Windsurf: `~/.codeium/windsurf/mcp_config.json`
- Cline: opção "MCP Servers" nas configurações da extensão
- Gemini CLI: `~/.gemini/settings.json`

Na interface, a aba MCP gera esse JSON com o caminho do executável já preenchido. Depois de salvar, reinicie o cliente.
