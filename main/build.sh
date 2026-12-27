#!/usr/bin/env bash
# MCPfile - compila o aplicativo e copia o binário para main/dist/
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$DIR"

if cargo build --release --offline >/dev/null 2>&1; then
  :
else
  cargo build --release
fi

mkdir -p dist
cp target/release/mcpfile dist/mcpfile
chmod +x dist/mcpfile
echo "Pronto: $DIR/dist/mcpfile"
