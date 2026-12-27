# main - arquivos globais

Esta pasta tem o código Rust do MCPfile, o build e o site publicado no GitHub Pages.

| Arquivo | Função |
| --- | --- |
| `Cargo.toml` | Dependências: `eframe`/`egui` (janela) e `serde_json`. |
| `src/main.rs` | Modos: interface gráfica (padrão), `--stdio` e `--http [porta]`. |
| `src/explorer.rs` | As 11 ferramentas (arquivos + `run_command` bash) e a trava da pasta raiz. |
| `src/mcp.rs` | Protocolo MCP: JSON-RPC, stdio e Streamable HTTP (`POST /mcp` com token). |
| `src/tunnel.rs` | Inicia o `cloudflared` sozinho e descobre a URL pública `trycloudflare.com`. |
| `src/gui.rs` | Janela do explorador de arquivos e aba "MCP". |
| `build.sh` | Compila em modo release e copia o binário para `dist/mcpfile`. |
| `mcp-config.json` | Modelo de configuração para clientes MCP. |
| `site/` | Site publicado no GitHub Pages. |

## Compilar

```bash
bash main/build.sh
```

O binário fica em `main/dist/mcpfile` (no Windows, `main\dist\mcpfile.exe`).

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
- `--host <endereço>`: endereço do modo HTTP. Padrão: `127.0.0.1`.
- `--token <token>`: token exigido em toda requisição do modo HTTP (ver abaixo). Padrão: variável `MCP_FILE_TOKEN` ou um token gerado automaticamente a cada execução (impresso no console).
- `--login <usuario:senha>`: usa login HTTP Basic no modo HTTP em vez de token.
- `--no-auth`: desliga a autenticação do modo HTTP (qualquer pessoa com a URL acessa; use só em rede confiável).
- `--tunnel`: com `--http`, inicia o `cloudflared` automaticamente, imprime a URL pública `https://...trycloudflare.com/mcp` e o cabeçalho do token. Precisa do `cloudflared` instalado no PATH.

## Aba MCP da interface

- Mostra e troca a pasta raiz (a IA só acessa essa pasta).
- Gera e mostra o token (ou permite digitar/gerar outro), oferece também login (usuário e senha) ou "Sem token", e liga e desliga o servidor HTTP em `http://127.0.0.1:PORTA/mcp`.
- Tem o botão "Iniciar servidor + túnel": sobe o HTTP, inicia o `cloudflared`, lê a URL pública e mostra o endereço `https://...trycloudflare.com/mcp` e "Parar túnel".
- Gera o JSON de configuração stdio (formato `mcpServers` ou `servers` do VS Code) e o comando do Claude Code.
- Gera também o JSON HTTP (URL pública + autenticação escolhida: Bearer, Basic ou nenhuma) e um link para abrir o site já preenchido com essa URL e a autenticação.
- A configuração stdio aponta para o próprio executável com `--stdio --root <raiz>`.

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
ou apagar arquivos dentro da raiz configurada. O modo HTTP aceita três formas de proteção (todas
valem para toda requisição, exceto o preflight `OPTIONS`, e também para o túnel público):

- **Token (padrão)**: cabeçalho `Authorization: Bearer <token>`. O token vem de `--token`, da variável `MCP_FILE_TOKEN` ou de um valor gerado automaticamente e impresso no console.
- **Login**: `--login usuario:senha` ou a opção "Login" na janela. O cliente envia `Authorization: Basic <base64(usuario:senha)>`. No navegador aparece uma caixa de login.
- **Sem autenticação**: `--no-auth` ou a opção "Sem token" na janela. Qualquer pessoa com a URL usa o servidor, inclusive `run_command`; use só em rede confiável e nunca com o túnel público aberto.

Guarde o token ou a senha com o mesmo cuidado de uma senha e configure no cliente MCP.

## Ferramenta de terminal (`run_command`)

Além das 10 ferramentas de arquivo, o MCP expõe `run_command`:

- `command` (obrigatório): comando passado ao `bash -lc` (no Windows, `cmd /C`).
- `cwd` (opcional): diretório inicial, relativo à raiz (padrão `.`).
- `timeout_seconds` (opcional): padrão 60, máximo 300; ao estourar, o processo é encerrado e a resposta traz `timed_out: true`.
- Resposta: `exit_code`, `timed_out`, `stdout` e `stderr` (até 256 KB cada).

Serve para a IA compilar, dar `chmod`, rodar scripts e instalar dependências pelo HTTP ou stdio. O diretório inicial fica preso à raiz, mas o comando roda com as permissões do seu usuário e pode acessar arquivos fora dela. Use só com clientes MCP de confiança.
