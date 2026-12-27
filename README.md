# MCPfile

Explorador de arquivos genérico com MCP (Model Context Protocol). Funciona em Linux, Windows, Android e macOS.
Usa só Node.js 18 ou mais novo, sem dependências.

Site: https://agora-nao01.github.io/MCPfile/

## Pastas

| Pasta | Conteúdo |
| --- | --- |
| `main/` | Servidor MCP, ferramentas do explorador, site do Pages e arquivos globais. |
| `linux/` | Iniciador `start.sh`, configuração e passo a passo. |
| `windows/` | Iniciador `start.cmd`, configuração e passo a passo. |
| `android/` | Iniciador para Termux, configuração e passo a passo. |
| `macOS/` | Iniciador `start.command`, configuração e passo a passo. |

## Começo rápido

```bash
node main/server.js --root /caminho/da/pasta
```

Ou use o iniciador do seu sistema:

```bash
bash linux/start.sh --root "$HOME"
```

Modo HTTP (para clientes remotos, como o ChatGPT, ou para apps no mesmo aparelho):

```bash
node main/server.js --root /caminho/da/pasta --http 8080
```

O ponto de entrada fica em `http://127.0.0.1:8080/mcp`.

## Ferramentas

`list_directory`, `directory_tree`, `search_files`, `file_info`, `read_file`, `write_file`,
`create_directory`, `move_path`, `copy_path`, `delete_path`.

Todas ficam presas à pasta raiz definida em `--root`.

## IAs compatíveis

Claude Desktop, Claude Code, Cursor, VS Code (GitHub Copilot), Windsurf, Cline, Gemini CLI e ChatGPT.
Os passos e o gerador de configuração estão no site: https://agora-nao01.github.io/MCPfile/#config
