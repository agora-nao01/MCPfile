# main - arquivos globais

Esta pasta tem o código Rust do MCPfile, o build e o site publicado no GitHub Pages.

| Arquivo | Função |
| --- | --- |
| `Cargo.toml` | Dependências: `eframe`/`egui` (janela) e `serde_json`. |
| `src/main.rs` | Modos: interface gráfica (padrão), `--stdio` e `--http [porta]`. |
| `src/explorer.rs` | As 11 ferramentas (arquivos + `run_command` bash) e a trava da pasta raiz. |
| `src/mcp.rs` | Protocolo MCP: JSON-RPC, stdio e Streamable HTTP (`POST /mcp` com token). |
| `src/codespaces.rs` | Detecta o GitHub Codespaces e monta a URL pública `https://NOME-PORTA.app.github.dev`. |
| `src/gui.rs` | Janela do explorador de arquivos e aba "MCP". |
| `build.sh` | Compila em modo release e copia o binário para `dist/mcpfile`. |
| `mcp-config.json` | Modelo de configuração para clientes MCP. |
| `site/` | Site publicado no GitHub Pages. |

## Compilar

```bash
bash main/build.sh
```

O binário fica em `main/dist/mcpfile` (no Windows, `main\dist\mcpfile.exe`).

O binário também pode ser compilado sem a interface gráfica (usado no Codespaces):

```bash
cargo build --manifest-path main/Cargo.toml --release --no-default-features
```

## Uso

```bash
./main/dist/mcpfile                          # interface gráfica
./main/dist/mcpfile --stdio --root PASTA     # servidor MCP por stdio
./main/dist/mcpfile --http 8080 --root PASTA # servidor MCP por HTTP
./main/dist/mcpfile --help
```

Opções:

- `--root <pasta>`: pasta que a IA pode acessar. Padrão: variável `MCP_FILE_ROOT` ou a pasta atual.
- `--stdio`: transporte stdio (JSON por linha na entrada e na saída).
- `--http [porta]`: transporte Streamable HTTP em `POST /mcp`. Padrão: porta 8080.
- `--host <endereço>`: endereço do modo HTTP. Padrão: `127.0.0.1` (ou `0.0.0.0` dentro do GitHub Codespaces).
- `--token <token>`: token exigido em toda requisição do modo HTTP (ver abaixo). Padrão: variável `MCP_FILE_TOKEN` ou um token gerado automaticamente a cada execução (impresso no console).

## Aba MCP da interface

- Mostra e troca a pasta raiz (a IA só acessa essa pasta).
- Gera e mostra o token (ou permite digitar/gerar outro) e liga e desliga o servidor HTTP em `http://127.0.0.1:PORTA/mcp`.
- Dentro do GitHub Codespaces, mostra a URL pública `https://NOME-8080.app.github.dev/mcp`; fora dele, mostra o botão "Abrir no GitHub Codespaces".
- Gera o JSON de configuração stdio (formato `mcpServers` ou `servers` do VS Code) e o comando do Claude Code.
- Gera também o JSON HTTP (URL pública + `Authorization: Bearer <token>`) e um link para abrir o site já preenchido com essa URL e o token.
- A configuração stdio aponta para o próprio executável com `--stdio --root <raiz>`.

## GitHub Codespaces (URL pública)

O projeto tem `.devcontainer/devcontainer.json`, `.devcontainer/setup.sh` e `.devcontainer/start.sh`.
Ao abrir o repositório em https://codespaces.new/agora-nao01/MCPfile:

1. `postCreateCommand` compila o servidor sem interface (`--no-default-features`) e copia para `main/dist/mcpfile`.
2. `postStartCommand` inicia `--http 8080 --host 0.0.0.0` com um token salvo em `~/.mcpfile-token` e grava a configuração pronta em `~/mcpfile-codespaces.json`.
3. O GitHub encaminha a porta 8080. Deixe-a como **Public** na aba **PORTS** (o script tenta com `gh codespace ports visibility`, mas o token de dentro do Codespace muitas vezes não tem essa permissão).
4. A URL pública fica `https://NOME-DO-CODESPACE-8080.app.github.dev/mcp`. O app detecta `CODESPACE_NAME` e `GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN` e mostra essa URL sozinho.

Para iniciar manualmente no terminal do Codespace: `bash .devcontainer/start.sh`.
A porta pública volta a ser privada quando o Codespace reinicia; confira a visibilidade depois de cada reinício.

## Protocolo

- Transporte: stdio (JSON por linha) e Streamable HTTP (JSON por requisição em `POST /mcp`).
- Versões aceitas: `2025-06-18`, `2025-03-26`, `2024-11-05`.
- Capacidade: `tools` (lista fixa, sem notificações).
- Sem sessão e sem SSE: cada requisição HTTP é independente.

## Segurança do modo HTTP

O transporte `--stdio` não precisa de token: o próprio cliente MCP inicia o processo e fala com ele
por stdin/stdout, então só quem já pode rodar o binário tem acesso.

Já o transporte `--http` abre uma porta TCP. Sem autenticação, qualquer processo local — inclusive
uma aba do navegador rodando JavaScript contra `http://127.0.0.1:PORTA/mcp` — poderia ler, escrever
ou apagar arquivos dentro da raiz configurada. Por isso toda requisição HTTP (exceto o preflight
`OPTIONS`) agora exige o cabeçalho:

```
Authorization: Bearer <token>
```

O token vem de `--token`, da variável `MCP_FILE_TOKEN` ou, se nenhum dos dois for informado, de um
valor gerado automaticamente e impresso no console a cada vez que o servidor HTTP sobe. Guarde esse
token com o mesmo cuidado de uma senha e configure-o no cliente MCP (ou gere um fixo com `--token`
se precisar que ele não mude a cada reinício).

## Ferramenta de terminal (`run_command`)

Além das 10 ferramentas de arquivo, o MCP expõe `run_command`:

- `command` (obrigatório): comando passado ao `bash -lc` (no Windows, `cmd /C`).
- `cwd` (opcional): diretório inicial, relativo à raiz (padrão `.`).
- `timeout_seconds` (opcional): padrão 60, máximo 300; ao estourar, o processo é encerrado e a resposta traz `timed_out: true`.
- Resposta: `exit_code`, `timed_out`, `stdout` e `stderr` (até 256 KB cada).

Serve para a IA compilar, dar `chmod`, rodar scripts e instalar dependências pelo HTTP ou stdio. O diretório inicial fica preso à raiz, mas o comando roda com as permissões do seu usuário e pode acessar arquivos fora dela. Use só com clientes MCP de confiança.
