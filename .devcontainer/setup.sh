#!/usr/bin/env bash
# Prepara o MCPfile no GitHub Codespaces: compila o servidor MCP sem interface gráfica.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$DIR"

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo não encontrado. Use a imagem Rust do devcontainer." >&2
  exit 1
fi

echo "Compilando o MCPfile (modo servidor, sem interface)..."
cargo build --manifest-path main/Cargo.toml --release --no-default-features
mkdir -p main/dist
cp main/target/release/mcpfile main/dist/mcpfile
chmod +x main/dist/mcpfile
echo "Pronto: $DIR/main/dist/mcpfile"
