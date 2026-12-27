#!/usr/bin/env bash
# MCPfile - iniciador para macOS
# Uso: ./macOS/start.command [--root /Users/voce] [--stdio | --http 8080]
# Sem --stdio/--http, abre a interface gráfica.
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
  echo "Instale o Rust (https://rustup.rs) e rode: bash \"$MAIN/build.sh\"" >&2
  exit 1
fi

exec "$BIN" "$@"
