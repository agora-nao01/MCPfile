# main - arquivos globais

Esta pasta tem o código Rust do MCPfile, o build e o site publicado no GitHub Pages.

| Arquivo | Função |
| --- | --- |
| `Cargo.toml` | Dependências: `eframe`/`egui` (janela) e `serde_json`. |
| `src/main.rs` | Modos: interface gráfica (padrão), `--stdio` e `--http [porta]`. |
| `src/explorer.rs` | As 10 ferramentas do explorador e a trava da pasta raiz. |
| `src/mcp.rs` | Protocolo MCP: JSON-RPC, stdio e Streamable HTTP (`POST /mcp`). |
| `src/gui.rs` | Janela do explorador de arquivos e aba "MCP". |
| `build.sh` | Compila em modo release e copia o binário para `dist/mcpfile`. |
| `mcp-config.json` | Modelo de configuração para clientes MCP. |
| `site/` | Site publicado no GitHub Pages. |

## Compilar

```bash
bash main/build.sh
```

O binário fica em `main/dist/mcpfile` (no Windows, `main\dist\mcpfile.exe`).

## Uso

```bash
./main/dist/mcpfile                          # interface gráfica
./main/dist/mcpfile --stdio --root PASTA     # servidor MCP por stdio
./main/dist/mcpfile --http 8080 --root PASTA # servidor MCP por HTTP
./main/dist/mcpfile --help
```

Opções:

- `--root <pasta>`: pasta que a IA pode acessar. Padrão: variável `MCP_FILE_ROOT` ou a pasta atual.
- `--stdio`: transporte stdio (JSON por linha na entrada e na saída).
- `--http [porta]`: transporte Streamable HTTP em `POST /mcp`. Padrão: porta 8080.
- `--host <endereço>`: endereço do modo HTTP. Padrão: `127.0.0.1`.

## Aba MCP da interface

- Mostra e troca a pasta raiz (a IA só acessa essa pasta).
- Liga e desliga o servidor HTTP em `http://127.0.0.1:PORTA/mcp`.
- Gera o JSON de configuração (formato `mcpServers` ou `servers` do VS Code) e o comando do Claude Code.
- A configuração aponta para o próprio executável com `--stdio --root <raiz>`.

## Protocolo

- Transporte: stdio (JSON por linha) e Streamable HTTP (JSON por requisição em `POST /mcp`).
- Versões aceitas: `2025-06-18`, `2025-03-26`, `2024-11-05`.
- Capacidade: `tools` (lista fixa, sem notificações).
- Sem sessão e sem SSE: cada requisição HTTP é independente.
