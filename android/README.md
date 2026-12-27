# MCPfile - Android

Use o Termux (F-Droid ou Play Store). No Termux não há janela gráfica: use os modos `--stdio` ou `--http`.

## Preparar o Termux

```bash
pkg update
pkg install rust clang git
termux-setup-storage
```

Aceite o pedido de acesso ao armazenamento. Depois copie a pasta `MCPfile` para o Termux.

## Compilar

```bash
bash main/build.sh
```

O binário fica em `main/dist/mcpfile`.

## Testar

```bash
bash android/start.sh --stdio --root /storage/emulated/0
```

Sem uma IA local no Termux, use o modo HTTP (para uma IA no mesmo celular ou na rede local):

```bash
bash android/start.sh --http 8080 --root /storage/emulated/0
```

O ponto de entrada fica em `http://127.0.0.1:8080/mcp`.

Para outra máquina na mesma rede Wi-Fi, use o IP do celular:

```bash
bash android/start.sh --http 8080 --root /storage/emulated/0 --host 0.0.0.0
```

Atenção: com `--host 0.0.0.0`, qualquer aparelho da rede pode ler e gravar na raiz escolhida. Use só em rede confiável.

## Ligar em uma IA (stdio)

Use `android/mcp-config.json` como modelo. Troque o caminho se a pasta estiver em outro lugar. Depois de salvar, reinicie o cliente.
