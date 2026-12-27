# MCPfile - Linux

## Requisitos

- Node.js 18 ou mais novo (`node -v`).
- `bash`.

## Testar

```bash
chmod +x linux/start.sh
bash linux/start.sh --root "$HOME"
```

O servidor fala MCP por stdio. Ele fica em espera até o cliente MCP enviar mensagens.

## Modo HTTP (rede local)

```bash
bash linux/start.sh --root "$HOME" --http 8080
```

O ponto de entrada fica em `http://127.0.0.1:8080/mcp`.

## Ligar em uma IA (stdio)

Use o arquivo `linux/mcp-config.json` como modelo. Troque `/caminho/para/MCPfile` e `/home/SEU_USUARIO`.

- Claude Desktop: `~/.config/Claude/claude_desktop_config.json`
- Cursor: `~/.cursor/mcp.json`
- Windsurf: `~/.codeium/windsurf/mcp_config.json`
- Cline: opção "MCP Servers" nas configurações da extensão
- Gemini CLI: `~/.gemini/settings.json`

Depois de salvar, reinicie o cliente.
