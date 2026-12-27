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

Também dá para usar login (usuário e senha, HTTP Basic) ou desligar a autenticação:

```bash
bash linux/start.sh --http 8080 --root "$HOME" --login usuario:senha
bash linux/start.sh --http 8080 --root "$HOME" --no-auth
```

Sem autenticação, qualquer pessoa com a URL usa o servidor, inclusive `run_command`. Use só em rede confiável.

## Ligar em uma IA (stdio)

Use `linux/mcp-config.json` como modelo e troque os caminhos.

- Claude Desktop: `~/.config/Claude/claude_desktop_config.json`
- Cursor: `~/.cursor/mcp.json`
- Windsurf: `~/.codeium/windsurf/mcp_config.json`
- Cline: opção "MCP Servers" nas configurações da extensão
- Gemini CLI: `~/.gemini/settings.json`

Na interface, a aba MCP gera esse JSON com o caminho do executável já preenchido. Depois de salvar, reinicie o cliente.

O modo stdio não precisa de token: o próprio cliente inicia o processo e fala com ele por stdin/stdout.

## Túnel público automático (Cloudflare)

Com o `cloudflared` instalado, um comando sobe o servidor HTTP e o túnel juntos e mostra a URL pública:

```bash
bash linux/start.sh --http 8080 --root "$HOME" --tunnel
```

Na interface, o botão "Iniciar servidor + túnel" da aba MCP faz o mesmo. O túnel também exige o token ou o login escolhido; sem autenticação, ele fica aberto.

## Terminal para a IA

O MCP tem a ferramenta `run_command`, que executa comandos bash (Linux/Ubuntu) com o diretório inicial dentro da raiz. Use para compilar, dar `chmod` ou rodar scripts diretamente pelo HTTP.
