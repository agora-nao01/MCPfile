# MCPfile - Windows

## Requisitos

- Node.js 18 ou mais novo (`node -v`).

## Testar

```bat
windows\start.cmd --root C:\Users\SEU_USUARIO
```

O servidor fala MCP por stdio. Ele fica em espera até o cliente MCP enviar mensagens.

## Modo HTTP (rede local)

```bat
windows\start.cmd --root C:\Users\SEU_USUARIO --http 8080
```

O ponto de entrada fica em `http://127.0.0.1:8080/mcp`.

## Ligar em uma IA (stdio)

Use o arquivo `windows/mcp-config.json` como modelo. Troque `C:\caminho\para\MCPfile` e `C:\Users\SEU_USUARIO`.

- Claude Desktop: `%APPDATA%\Claude\claude_desktop_config.json`
- Cursor: `%USERPROFILE%\.cursor\mcp.json`
- Windsurf: `%USERPROFILE%\.codeium\windsurf\mcp_config.json`
- Cline: opção "MCP Servers" nas configurações da extensão
- Gemini CLI: `%USERPROFILE%\.gemini\settings.json`

No Claude Desktop e em outros clientes com `"command": "node"`, também funciona:

```json
{
  "mcpServers": {
    "mcpfile": {
      "command": "node",
      "args": ["C:\\caminho\\para\\MCPfile\\main\\server.js", "--root", "C:\\Users\\SEU_USUARIO"]
    }
  }
}
```

Depois de salvar, reinicie o cliente.
