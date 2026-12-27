#!/usr/bin/env node
'use strict';

// Servidor MCP (Model Context Protocol) do MCPfile.
// Transportes: stdio (padrão) e Streamable HTTP (--http).

const http = require('node:http');
const readline = require('node:readline');
const { createFileExplorer, TOOL_DEFINITIONS } = require('./file-explorer');
const pkg = require('./package.json');

const SERVER_NAME = 'mcpfile';
const SERVER_VERSION = pkg.version;
const SUPPORTED_PROTOCOLS = ['2025-06-18', '2025-03-26', '2024-11-05'];
const LATEST_PROTOCOL = SUPPORTED_PROTOCOLS[0];
const MAX_BODY_BYTES = 20 * 1024 * 1024;

const INSTRUCTIONS =
  'Explorador de arquivos genérico (MCPfile). Todos os caminhos são relativos à raiz configurada; ' +
  'caminhos absolutos dentro da raiz também funcionam. Use list_directory, directory_tree e search_files ' +
  'para explorar; read_file e write_file para ler e gravar; file_info para detalhes; create_directory, ' +
  'move_path, copy_path e delete_path para organizar.';

const USAGE = `MCPfile ${SERVER_VERSION} - explorador de arquivos MCP

Uso:
  node main/server.js [opções]

Opções:
  --root <pasta>     Pasta raiz acessível pelas ferramentas. Padrão: env MCP_FILE_ROOT ou pasta atual.
  --http [porta]     Inicia o transporte Streamable HTTP em POST /mcp. Padrão da porta: 8080.
  --port <porta>     Atalho que liga o modo HTTP com a porta informada.
  --host <endereço>  Endereço do modo HTTP. Padrão: 127.0.0.1.
  --help, -h         Mostra esta ajuda.
  --version, -v      Mostra a versão.

Exemplos:
  node main/server.js --root /home/usuario/Documentos
  node main/server.js --root /home/usuario/Documentos --http 8080
`;

function parseArgs(argv) {
  const args = { root: null, http: false, port: 8080, host: '127.0.0.1', help: false, version: false };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--root') {
      args.root = argv[++i];
    } else if (a === '--http') {
      args.http = true;
      if (argv[i + 1] && /^\d+$/.test(argv[i + 1])) args.port = Number(argv[++i]);
    } else if (a === '--port') {
      args.port = Number(argv[++i]);
      args.http = true;
    } else if (a === '--host') {
      args.host = argv[++i];
    } else if (a === '--help' || a === '-h') {
      args.help = true;
    } else if (a === '--version' || a === '-v') {
      args.version = true;
    }
  }
  return args;
}

function rpcResult(id, result) {
  return { jsonrpc: '2.0', id, result };
}

function rpcError(id, code, message) {
  return { jsonrpc: '2.0', id: id === undefined ? null : id, error: { code, message } };
}

async function handleRequest(msg, explorer) {
  if (!msg || typeof msg !== 'object' || Array.isArray(msg)) {
    return rpcError(null, -32600, 'Requisição inválida.');
  }
  const hasId = msg.id !== undefined && msg.id !== null;
  if (msg.jsonrpc !== '2.0' || typeof msg.method !== 'string') {
    return hasId ? rpcError(msg.id, -32600, 'Requisição inválida.') : null;
  }
  const isNotification = !hasId;
  const params = msg.params && typeof msg.params === 'object' ? msg.params : {};

  try {
    switch (msg.method) {
      case 'initialize': {
        const asked = typeof params.protocolVersion === 'string' ? params.protocolVersion : '';
        const negotiated = SUPPORTED_PROTOCOLS.includes(asked) ? asked : LATEST_PROTOCOL;
        return rpcResult(msg.id, {
          protocolVersion: negotiated,
          capabilities: { tools: { listChanged: false } },
          serverInfo: { name: SERVER_NAME, version: SERVER_VERSION },
          instructions: INSTRUCTIONS,
        });
      }
      case 'notifications/initialized':
      case 'notifications/cancelled':
        return null;
      case 'ping':
        return rpcResult(msg.id, {});
      case 'tools/list':
        return rpcResult(msg.id, { tools: TOOL_DEFINITIONS });
      case 'tools/call': {
        const toolName = params.name;
        if (typeof toolName !== 'string' || !explorer.hasTool(toolName)) {
          return isNotification ? null : rpcError(msg.id, -32602, `Ferramenta desconhecida: ${String(toolName)}`);
        }
        const toolArgs =
          params.arguments && typeof params.arguments === 'object' && !Array.isArray(params.arguments)
            ? params.arguments
            : {};
        try {
          const result = await explorer.callTool(toolName, toolArgs);
          return rpcResult(msg.id, result);
        } catch (err) {
          const message = err && err.message ? err.message : String(err);
          return rpcResult(msg.id, {
            content: [{ type: 'text', text: `Erro: ${message}` }],
            isError: true,
          });
        }
      }
      default:
        return isNotification ? null : rpcError(msg.id, -32601, `Método não encontrado: ${msg.method}`);
    }
  } catch (err) {
    const message = err && err.message ? err.message : String(err);
    return isNotification ? null : rpcError(msg.id, -32603, `Erro interno: ${message}`);
  }
}

function startStdio(explorer) {
  console.error(`[mcpfile] stdio pronto. Raiz: ${explorer.root}. Ferramentas: ${explorer.toolNames.length}.`);
  const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
  rl.on('line', async (line) => {
    const text = line.trim();
    if (!text) return;
    let msg;
    try {
      msg = JSON.parse(text);
    } catch {
      process.stdout.write(JSON.stringify(rpcError(null, -32700, 'JSON inválido.')) + '\n');
      return;
    }
    const response = await handleRequest(msg, explorer);
    if (response) process.stdout.write(JSON.stringify(response) + '\n');
  });
  rl.on('close', () => process.exit(0));
}

function readBody(req) {
  return new Promise((resolve) => {
    const chunks = [];
    let size = 0;
    let done = false;
    req.on('data', (chunk) => {
      if (done) return;
      size += chunk.length;
      if (size > MAX_BODY_BYTES) {
        done = true;
        resolve({ status: 413, error: 'Corpo da requisição muito grande.' });
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => {
      if (done) return;
      done = true;
      resolve({ text: Buffer.concat(chunks).toString('utf8') });
    });
    req.on('error', (err) => {
      if (done) return;
      done = true;
      resolve({ status: 400, error: `Falha ao ler a requisição: ${err.message}` });
    });
  });
}

function sendJson(res, status, payload, headers = {}) {
  const body = payload === undefined ? '' : JSON.stringify(payload);
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Access-Control-Allow-Origin': '*',
    ...headers,
  });
  res.end(body);
}

function startHttp(explorer, host, port) {
  const cors = {
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Methods': 'POST, GET, OPTIONS, DELETE',
    'Access-Control-Allow-Headers':
      'Content-Type, Accept, Authorization, Mcp-Session-Id, Mcp-Protocol-Version, Last-Event-ID',
  };

  const server = http.createServer(async (req, res) => {
    try {
      const url = new URL(req.url || '/', 'http://localhost');

      if (req.method === 'OPTIONS') {
        res.writeHead(204, { ...cors, 'Access-Control-Max-Age': '86400' });
        res.end();
        return;
      }

      if (url.pathname === '/' || url.pathname === '/health') {
        if (req.method !== 'GET') {
          sendJson(res, 405, { error: 'Use GET.' }, { ...cors, Allow: 'GET, OPTIONS' });
          return;
        }
        sendJson(
          res,
          200,
          {
            name: SERVER_NAME,
            version: SERVER_VERSION,
            transport: 'streamable-http',
            endpoint: '/mcp',
            protocol: LATEST_PROTOCOL,
            root: explorer.root,
            tools: explorer.toolNames,
          },
          cors
        );
        return;
      }

      if (url.pathname !== '/mcp' && url.pathname !== '/mcp/') {
        sendJson(res, 404, { error: 'Rota não encontrada. Use POST /mcp.' }, cors);
        return;
      }

      if (req.method === 'GET' || req.method === 'DELETE') {
        sendJson(
          res,
          405,
          { error: 'Servidor sem sessão e sem fluxo SSE. Use POST /mcp.' },
          { ...cors, Allow: 'POST, OPTIONS' }
        );
        return;
      }

      if (req.method !== 'POST') {
        sendJson(res, 405, { error: 'Método não permitido.' }, { ...cors, Allow: 'POST, OPTIONS' });
        return;
      }

      const body = await readBody(req);
      if (body.error) {
        sendJson(res, body.status || 400, rpcError(null, -32700, body.error), cors);
        return;
      }

      let parsed;
      try {
        parsed = JSON.parse(body.text);
      } catch {
        sendJson(res, 400, rpcError(null, -32700, 'JSON inválido.'), cors);
        return;
      }

      const batch = Array.isArray(parsed);
      const messages = batch ? parsed : [parsed];
      if (messages.length === 0) {
        sendJson(res, 400, rpcError(null, -32600, 'Requisição inválida.'), cors);
        return;
      }

      const responses = [];
      for (const message of messages) {
        const response = await handleRequest(message, explorer);
        if (response) responses.push(response);
      }

      if (responses.length === 0) {
        res.writeHead(202, cors);
        res.end();
        return;
      }

      sendJson(res, 200, batch ? responses : responses[0], cors);
    } catch (err) {
      console.error('[mcpfile] Erro HTTP:', err);
      if (!res.headersSent) sendJson(res, 500, rpcError(null, -32603, 'Erro interno.'));
      else res.end();
    }
  });

  server.on('error', (err) => {
    console.error(`[mcpfile] Não foi possível iniciar o servidor HTTP: ${err.message}`);
    process.exit(1);
  });

  server.listen(port, host, () => {
    const address = server.address();
    const actualPort = address && typeof address === 'object' ? address.port : port;
    console.error(`[mcpfile] Servidor HTTP em http://${host}:${actualPort}/mcp`);
    console.error(`[mcpfile] Raiz: ${explorer.root}. Ferramentas: ${explorer.toolNames.length}.`);
  });

  return server;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    process.stdout.write(USAGE);
    return;
  }
  if (args.version) {
    process.stdout.write(SERVER_VERSION + '\n');
    return;
  }

  const rootInput = args.root || process.env.MCP_FILE_ROOT || process.cwd();
  let explorer;
  try {
    explorer = createFileExplorer(rootInput);
  } catch (err) {
    console.error(`[mcpfile] ${err.message}`);
    process.exit(1);
  }

  if (args.http) {
    startHttp(explorer, args.host, args.port);
  } else {
    startStdio(explorer);
  }
}

main();
