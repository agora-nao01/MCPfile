# MCPfile - Windows

## Requisitos

- Rust (https://rustup.rs) para compilar.

## Compilar e abrir a interface

```bat
cd main
cargo build --release
mkdir dist
copy target\release\mcpfile.exe dist\mcpfile.exe
cd ..
windows\start.cmd
```

A janela abre com o explorador de arquivos. A aba **MCP** configura a raiz, o servidor HTTP e o JSON para as IAs.

## Servidor MCP (sem interface)

```bat
windows\start.cmd --stdio --root C:\Users\SeuUsuario
windows\start.cmd --http 8080 --root C:\Users\SeuUsuario
```

O modo HTTP atende em `http://127.0.0.1:8080/mcp`.

## Ligar em uma IA (stdio)

Use `windows/mcp-config.json` como modelo e troque os caminhos. O modelo chama `cmd /c ...\windows\start.cmd`.

- Claude Desktop: `%APPDATA%\Claude\claude_desktop_config.json`
- Cursor: `%USERPROFILE%\.cursor\mcp.json`
- Windsurf: `%USERPROFILE%\.codeium\windsurf\mcp_config.json`
- Cline: opção "MCP Servers" nas configurações da extensão
- Gemini CLI: `%USERPROFILE%\.gemini\settings.json`

Na interface, a aba MCP gera esse JSON com o caminho do executável já preenchido. Depois de salvar, reinicie o cliente.
