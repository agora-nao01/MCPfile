# main - arquivos globais

Esta pasta tem o servidor MCP e os arquivos usados por todas as versões.

| Arquivo | Função |
| --- | --- |
| `server.js` | Servidor MCP. Fala stdio por padrão e Streamable HTTP com `--http`. |
| `file-explorer.js` | As 10 ferramentas do explorador e a trava da pasta raiz. |
| `package.json` | Nome, versão e versão mínima do Node.js (18). |
| `mcp-config.json` | Modelo de configuração para clientes MCP. |
| `site/` | Site publicado no GitHub Pages. |

## Uso

```bash
node main/server.js --root /caminho/da/pasta
node main/server.js --root /caminho/da/pasta --http 8080
node main/server.js --help
```

Opções:

- `--root <pasta>`: pasta que a IA pode acessar. Padrão: variável `MCP_FILE_ROOT` ou a pasta atual.
- `--http [porta]`: liga o modo HTTP em `POST /mcp`. Padrão: porta 8080.
- `--host <endereço>`: endereço do modo HTTP. Padrão: `127.0.0.1`.

## Protocolo

- Transporte: stdio (JSON por linha) e Streamable HTTP (JSON por requisição em `POST /mcp`).
- Versões aceitas: `2025-06-18`, `2025-03-26`, `2024-11-05`.
- Capacidade: `tools` (lista fixa, sem notificações).
- Sem sessão e sem SSE: cada requisição HTTP é independente.
