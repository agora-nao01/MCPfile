#!/usr/bin/env bash
# MCPfile - iniciador para macOS
# Uso: ./macOS/start.command [--root /Users/voce] [--http 8080]
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec node "$DIR/../main/server.js" "$@"
