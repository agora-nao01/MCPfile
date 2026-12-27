#!/usr/bin/env bash
# MCPfile - iniciador para Linux
# Uso: ./linux/start.sh [--root /caminho] [--http 8080]
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec node "$DIR/../main/server.js" "$@"
