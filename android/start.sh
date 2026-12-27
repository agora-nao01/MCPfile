#!/usr/bin/env bash
# MCPfile - iniciador para Android (Termux)
# Uso: ./android/start.sh --stdio --root /storage/emulated/0
#      ./android/start.sh --http 8080 --root /storage/emulated/0
# No Termux nao ha interface grafica: use --stdio ou --http.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MAIN="$DIR/../main"
BIN="$MAIN/dist/mcpfile"

if [ ! -x "$BIN" ] && command -v cargo >/dev/null 2>&1; then
  echo "Compilando MCPfile (primeira vez)..." >&2
  bash "$MAIN/build.sh" >&2
fi

if [ ! -x "$BIN" ]; then
  echo "Binário não encontrado: $BIN" >&2
  echo "No Termux: pkg install rust clang && bash \"$MAIN/build.sh\"" >&2
  exit 1
fi

if [ -z "${MCP_FILE_ROOT:-}" ]; then
  export MCP_FILE_ROOT="${HOME}"
fi
exec "$BIN" "$@"
