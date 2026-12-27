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

O modo HTTP atende em `http://127.0.0.1:8080/mcp`. Toda requisição nesse modo (exceto o preflight
`OPTIONS`) precisa do cabeçalho `Authorization: Bearer <token>`. Se você não passar `--token` nem
definir `MCP_FILE_TOKEN`, um token é gerado a cada execução e impresso no console — copie-o de lá.
Para um token fixo:

```bash
bash linux/start.sh --http 8080 --root "$HOME" --token "minha-chave-secreta"
```

## Ligar em uma IA (stdio)

Use `linux/mcp-config.json` como modelo e troque os caminhos.

- Claude Desktop: `~/.config/Claude/claude_desktop_config.json`
- Cursor: `~/.cursor/mcp.json`
- Windsurf: `~/.codeium/windsurf/mcp_config.json`
- Cline: opção "MCP Servers" nas configurações da extensão
- Gemini CLI: `~/.gemini/settings.json`

Na interface, a aba MCP gera esse JSON com o caminho do executável já preenchido. Depois de salvar, reinicie o cliente.

O modo stdio não precisa de token: o próprio cliente inicia o processo e fala com ele por stdin/stdout.

## URL pública pelo GitHub Codespaces

O GitHub Pages não roda o servidor MCP (ele só entrega arquivos estáticos). Para ter uma URL pública
HTTPS de verdade, sem Cloudflare Tunnel, abra o projeto no GitHub Codespaces:

https://codespaces.new/agora-nao01/MCPfile

O devcontainer compila e inicia o servidor na porta 8080. No terminal do Codespace, rode
`bash .devcontainer/start.sh` para ver a URL e o token, e deixe a porta `8080` como **Public** na aba
**PORTS**. A URL fica `https://NOME-DO-CODESPACE-8080.app.github.dev/mcp` e também exige o token.

Para o modo local (sem URL pública), continue usando `bash linux/start.sh --http 8080 --root "$HOME"`.

## Terminal para a IA

O MCP tem a ferramenta `run_command`, que executa comandos bash (Linux/Ubuntu) com o diretório inicial dentro da raiz. Use para compilar, dar `chmod` ou rodar scripts diretamente pelo HTTP.
