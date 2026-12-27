#!/usr/bin/env bash
# Inicia o servidor MCP no GitHub Codespaces e mostra URL pública + token.
# Uso: bash .devcontainer/start.sh
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$DIR"

PORT="${MCP_FILE_PORT:-8080}"
ROOT="${MCP_FILE_ROOT:-$DIR}"
BIN="$DIR/main/dist/mcpfile"
TOKEN_FILE="$HOME/.mcpfile-token"
PID_FILE="/tmp/mcpfile-codespaces.pid"
LOG_FILE="/tmp/mcpfile-codespaces.log"

if [ ! -x "$BIN" ]; then
  bash "$DIR/.devcontainer/setup.sh"
fi

if [ -n "${MCP_FILE_TOKEN:-}" ]; then
  TOKEN="$MCP_FILE_TOKEN"
else
  if [ ! -s "$TOKEN_FILE" ]; then
    if command -v openssl >/dev/null 2>&1; then
      openssl rand -hex 32 > "$TOKEN_FILE"
    else
      head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n' > "$TOKEN_FILE"
    fi
    chmod 600 "$TOKEN_FILE"
  fi
  TOKEN="$(tr -d '\r\n' < "$TOKEN_FILE")"
fi

if [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
  echo "MCPfile já está em execução (PID $(cat "$PID_FILE"))."
else
  nohup "$BIN" --http "$PORT" --host 0.0.0.0 --root "$ROOT" --token "$TOKEN" </dev/null >"$LOG_FILE" 2>&1 &
  echo $! > "$PID_FILE"
  sleep 1
fi

# Tenta deixar a porta pública automaticamente. Se o token do Codespace não tiver
# permissão, o usuário troca em PORTS > porta 8080 > Port Visibility > Public.
PUBLIC_OK=0
if command -v gh >/dev/null 2>&1 && [ -n "${CODESPACE_NAME:-}" ]; then
  if gh codespace ports visibility "${PORT}:public" -c "$CODESPACE_NAME" >/dev/null 2>&1; then
    PUBLIC_OK=1
  fi
fi

DOMAIN="${GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN:-app.github.dev}"
DOMAIN="${DOMAIN#.}"
if [ -n "${CODESPACE_NAME:-}" ]; then
  BASE="https://${CODESPACE_NAME}-${PORT}.${DOMAIN}"
else
  BASE="http://127.0.0.1:${PORT}"
fi
ENDPOINT="${BASE}/mcp"

if [ -n "${CODESPACE_NAME:-}" ]; then
  READY_FILE="$HOME/mcpfile-codespaces.json"
  cat > "$READY_FILE" <<JSON
{
  "mcpServers": {
    "mcpfile": {
      "type": "http",
      "url": "${ENDPOINT}",
      "headers": {
        "Authorization": "Bearer ${TOKEN}"
      }
    }
  }
}
JSON
  chmod 600 "$READY_FILE"
fi

echo
echo "MCPfile em execução."
echo "URL MCP:    ${ENDPOINT}"
echo "Token:      ${TOKEN}"
echo "Cabeçalho:  Authorization: Bearer ${TOKEN}"
echo "Raiz:       ${ROOT}"
echo "Config JSON pronta: ${HOME}/mcpfile-codespaces.json"

if [ -n "${CODESPACE_NAME:-}" ]; then
  if [ "$PUBLIC_OK" = "1" ]; then
    echo "Porta ${PORT} marcada como Public automaticamente."
  else
    echo
    echo "AÇÃO NECESSÁRIA: deixe a porta ${PORT} pública para o ChatGPT e outros clientes acessarem."
    echo "Abra a aba PORTS (ao lado do terminal), clique com o botão direito na porta ${PORT},"
    echo "escolha Port Visibility > Public. Ao reiniciar o Codespace, confira essa visibilidade de novo."
  fi
else
  echo "Fora do Codespaces: esta URL funciona só na própria máquina."
fi
echo
