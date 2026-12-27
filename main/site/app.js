'use strict';

const OS_INFO = {
  linux: {
    label: 'Linux',
    command: '/caminho/para/MCPfile/main/dist/mcpfile',
    root: '/home/usuario',
    where: 'Cole em ~/.config/Claude/claude_desktop_config.json, ~/.cursor/mcp.json, ~/.codeium/windsurf/mcp_config.json ou ~/.gemini/settings.json.',
  },
  windows: {
    label: 'Windows',
    command: 'C:\\caminho\\para\\MCPfile\\main\\dist\\mcpfile.exe',
    root: 'C:\\Users\\SeuUsuario',
    where: 'Cole em %APPDATA%\\Claude\\claude_desktop_config.json, %USERPROFILE%\\.cursor\\mcp.json, %USERPROFILE%\\.codeium\\windsurf\\mcp_config.json ou %USERPROFILE%\\.gemini\\settings.json.',
  },
  macos: {
    label: 'macOS',
    command: '/caminho/para/MCPfile/main/dist/mcpfile',
    root: '/Users/usuario',
    where: 'Cole em ~/Library/Application Support/Claude/claude_desktop_config.json, ~/.cursor/mcp.json, ~/.codeium/windsurf/mcp_config.json ou ~/.gemini/settings.json.',
  },
  android: {
    label: 'Android (Termux)',
    command: '/data/data/com.termux/files/home/MCPfile/main/dist/mcpfile',
    root: '/storage/emulated/0',
    where: 'Cole no arquivo de configuração MCP do seu cliente. No Termux, o caminho do projeto costuma ser /data/data/com.termux/files/home/MCPfile.',
  },
};

const osSelect = document.getElementById('os');
const formatSelect = document.getElementById('format');
const rootInput = document.getElementById('root');
const urlInput = document.getElementById('url');
const tokenInput = document.getElementById('token');
const output = document.getElementById('output');
const where = document.getElementById('where');
const claudeCode = document.getElementById('claude-code');
const copyButton = document.getElementById('copy');
const rootField = document.getElementById('root-field');
const httpFields = document.getElementById('http-fields');

function isHttp(format) {
  return format === 'http' || format === 'http-vscode';
}

function isVscode(format) {
  return format === 'vscode' || format === 'http-vscode';
}

function endpointFromUrl(rawUrl) {
  const base = rawUrl.trim().replace(/\/+$/, '');
  if (base === '') {
    return 'https://NOME-DO-CODESPACE-8080.app.github.dev/mcp';
  }
  return base.endsWith('/mcp') ? base : `${base}/mcp`;
}

function buildConfig(osKey, format, rootPath, rawUrl, rawToken) {
  const info = OS_INFO[osKey];
  const vscode = isVscode(format);
  if (isHttp(format)) {
    const entry = {
      type: 'http',
      url: endpointFromUrl(rawUrl),
    };
    const token = rawToken.trim();
    if (token !== '') {
      entry.headers = { Authorization: `Bearer ${token}` };
    }
    return vscode
      ? { servers: { mcpfile: entry } }
      : { mcpServers: { mcpfile: entry } };
  }
  const root = rootPath.trim() === '' ? info.root : rootPath.trim();
  const args = ['--stdio', '--root', root];
  if (vscode) {
    return {
      servers: {
        mcpfile: {
          type: 'stdio',
          command: info.command,
          args,
        },
      },
    };
  }
  return {
    mcpServers: {
      mcpfile: {
        command: info.command,
        args,
      },
    },
  };
}

function update() {
  const osKey = osSelect.value;
  const format = formatSelect.value;
  const info = OS_INFO[osKey];
  const http = isHttp(format);
  const root = rootInput.value.trim() === '' ? info.root : rootInput.value.trim();
  const rawUrl = urlInput.value.trim();
  const rawToken = tokenInput.value.trim();

  if (rootField) rootField.style.display = http ? 'none' : '';
  if (httpFields) httpFields.classList.toggle('visible', http);

  output.textContent = JSON.stringify(
    buildConfig(osKey, format, root, rawUrl, rawToken),
    null,
    2,
  );
  where.textContent = http
    ? 'Para clientes que aceitam MCP por HTTP (ChatGPT, Claude e outros). O servidor precisa estar ligado no GitHub Codespaces, com a porta 8080 em Public; o cabeçalho Authorization vai junto no JSON. A IA acessa os arquivos do Codespace dentro da pasta raiz.'
    : info.where;

  if (http) {
    const endpoint = endpointFromUrl(rawUrl);
    const headerPart = rawToken === '' ? '' : ` --header "Authorization: Bearer ${rawToken}"`;
    claudeCode.textContent = `claude mcp add --transport http mcpfile "${endpoint}"${headerPart}`;
  } else {
    claudeCode.textContent = `claude mcp add mcpfile -- "${info.command}" --stdio --root "${root}"`;
  }
}

function applyPrefillFromHash() {
  const params = new URLSearchParams(window.location.hash.replace(/^#/, ''));
  if (!params.has('url')) {
    return;
  }
  urlInput.value = params.get('url') || '';
  tokenInput.value = params.get('token') || '';
  const fmt = params.get('format');
  formatSelect.value = fmt === 'http-vscode' ? 'http-vscode' : 'http';
  if (params.get('os') && OS_INFO[params.get('os')]) {
    osSelect.value = params.get('os');
  }
  update();
}

osSelect.addEventListener('change', () => {
  if (!isHttp(formatSelect.value)) {
    rootInput.value = OS_INFO[osSelect.value].root;
  }
  update();
});
formatSelect.addEventListener('change', update);
rootInput.addEventListener('input', update);
urlInput.addEventListener('input', update);
tokenInput.addEventListener('input', update);
window.addEventListener('hashchange', applyPrefillFromHash);

copyButton.addEventListener('click', async () => {
  const text = output.textContent;
  try {
    await navigator.clipboard.writeText(text);
    copyButton.textContent = 'Copiado!';
  } catch {
    const range = document.createRange();
    range.selectNodeContents(output);
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    copyButton.textContent = 'Selecione e copie';
  }
  setTimeout(() => {
    copyButton.textContent = 'Copiar';
  }, 1800);
});

applyPrefillFromHash();
update();
