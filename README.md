# MCPfile

Explorador de arquivos de desktop com MCP (Model Context Protocol) dentro.
Feito em Rust: uma janela com interface normal e uma aba "MCP" para configurar tudo.

Site: https://agora-nao01.github.io/MCPfile/

## O que o app faz

- **Explorador**: navega por pastas, abre arquivos, cria pasta, renomeia, exclui, busca por nome e mostra propriedades.
- **Aba MCP**: escolhe a pasta raiz, gera um token automaticamente, liga e desliga o servidor HTTP, abre e para o túnel Cloudflare sem sair do app e gera os JSONs de configuração (stdio e HTTP com URL + token, login ou sem autenticação) para as IAs (Claude Desktop, Claude Code, Cursor, VS Code Copilot, Windsurf, Cline, Gemini CLI e ChatGPT). Também abre o site já preenchido com a URL pública e a autenticação.
- **Servidor MCP**: o mesmo binário também roda sem interface com `--stdio` (padrão dos clientes MCP) ou `--http 8080` (Streamable HTTP em `POST /mcp`, com token `Authorization: Bearer`, login `--login usuario:senha` ou sem autenticação `--no-auth`). Com `--tunnel`, ele inicia o `cloudflared` sozinho e mostra a URL pública.
- **Terminal para a IA**: a ferramenta `run_command` executa comandos bash (Linux/Ubuntu) com o diretório inicial dentro da raiz, para compilar, dar `chmod` e rodar scripts pelo MCP/HTTP.

As ferramentas de arquivo ficam presas à pasta raiz: caminhos que tentam sair dela, inclusive por links simbólicos, são recusados. A ferramenta `run_command` executa comandos com as permissões do seu usuário e pode acessar arquivos fora da raiz; use só com clientes MCP de confiança.

## Pastas

| Pasta | Conteúdo |
| --- | --- |
| `main/` | Código Rust, build, site do Pages e arquivos globais. |
| `linux/` | Iniciador `start.sh`, configuração e passo a passo. |
| `windows/` | Iniciador `start.cmd`, configuração e passo a passo. |
| `macOS/` | Iniciador `start.command`, configuração e passo a passo. |
| `android/` | Iniciador para Termux (modo sem interface), configuração e passo a passo. |

## Começo rápido

Precisa do Rust (https://rustup.rs) para compilar.

```bash
bash main/build.sh          # compila e gera main/dist/mcpfile
./main/dist/mcpfile         # abre a interface
```

Ou use o iniciador do seu sistema:

```bash
bash linux/start.sh         # abre a interface
bash linux/start.sh --stdio --root "$HOME"   # só servidor MCP (stdio)
bash linux/start.sh --http 8080 --root "$HOME"  # só servidor MCP (HTTP, gera um token)
bash linux/start.sh --http 8080 --root "$HOME" --login usuario:senha  # HTTP com login
bash linux/start.sh --http 8080 --root "$HOME" --no-auth  # HTTP sem autenticação
bash linux/start.sh --http 8080 --root "$HOME" --tunnel  # HTTP + túnel Cloudflare automático
```

## Ferramentas MCP

`list_directory`, `directory_tree`, `search_files`, `file_info`, `read_file`, `write_file`,
`create_directory`, `move_path`, `copy_path`, `delete_path`, `run_command`.

## IAs compatíveis

Claude Desktop, Claude Code, Cursor, VS Code (GitHub Copilot), Windsurf, Cline, Gemini CLI e ChatGPT.
A aba MCP do app gera a configuração pronta. Os passos também estão no site: https://agora-nao01.github.io/MCPfile/#config
