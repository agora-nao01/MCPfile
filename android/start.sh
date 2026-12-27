#!/usr/bin/env bash
# MCPfile - iniciador para Android (Termux)
# Uso: ./android/start.sh [--root /storage/emulated/0] [--http 8080]
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ -z "${MCP_FILE_ROOT:-}" ]; then
  export MCP_FILE_ROOT="${HOME}"
fi
exec node "$DIR/../main/server.js" "$@"
