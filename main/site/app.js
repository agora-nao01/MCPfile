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
const authModeSelect = document.getElementById('auth-mode');
const tokenField = document.getElementById('token-field');
const loginFields = document.getElementById('login-fields');
const tokenInput = document.getElementById('token');
const userInput = document.getElementById('user');
const passwordInput = document.getElementById('password');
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
    return 'https://SEU-ENDERECO.trycloudflare.com/mcp';
  }
  return base.endsWith('/mcp') ? base : `${base}/mcp`;
}

function base64Utf8(text) {
  const bytes = new TextEncoder().encode(text);
  let binary = '';
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary);
}

function authHeader(authMode, rawToken, rawUser, rawPassword) {
  if (authMode === 'none') {
    return '';
  }
  if (authMode === 'login') {
    const user = rawUser.trim();
    const password = rawPassword;
    if (user === '' && password === '') {
      return '';
    }
    return `Basic ${base64Utf8(`${user}:${password}`)}`;
  }
  const token = rawToken.trim();
  return token === '' ? '' : `Bearer ${token}`;
}

function buildConfig(osKey, format, rootPath, rawUrl, rawToken, authMode, rawUser, rawPassword) {
  const info = OS_INFO[osKey];
  const vscode = isVscode(format);
  if (isHttp(format)) {
    const entry = {
      type: 'http',
      url: endpointFromUrl(rawUrl),
    };
    const header = authHeader(authMode, rawToken, rawUser, rawPassword);
    if (header !== '') {
      entry.headers = { Authorization: header };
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
  const authMode = authModeSelect ? authModeSelect.value : 'token';
  const rawUser = userInput ? userInput.value.trim() : '';
  const rawPassword = passwordInput ? passwordInput.value : '';

  if (rootField) rootField.style.display = http ? 'none' : '';
  if (httpFields) httpFields.classList.toggle('visible', http);
  if (tokenField) tokenField.style.display = authMode === 'token' ? '' : 'none';
  if (loginFields) loginFields.style.display = authMode === 'login' ? '' : 'none';

  output.textContent = JSON.stringify(
    buildConfig(osKey, format, root, rawUrl, rawToken, authMode, rawUser, rawPassword),
    null,
    2,
  );
  const authNote = authMode === 'none'
    ? ' Sem autenticação: qualquer pessoa com a URL pode usar o servidor, inclusive run_command.'
    : authMode === 'login'
      ? ' O JSON inclui o cabeçalho Authorization: Basic com o usuário e a senha.'
      : ' O JSON inclui o cabeçalho Authorization: Bearer com o token.';
  where.textContent = http
    ? `Para clientes que aceitam MCP por HTTP (ChatGPT, Claude e outros). O servidor precisa estar ligado; o cabeçalho Authorization vai junto no JSON.${authNote} A IA só acessa a pasta raiz do app.`
    : info.where;

  if (http) {
    const endpoint = endpointFromUrl(rawUrl);
    const header = authHeader(authMode, rawToken, rawUser, rawPassword);
    const headerPart = header === '' ? '' : ` --header "Authorization: ${header}"`;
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
  const mode = params.get('mode');
  if (authModeSelect) {
    authModeSelect.value = mode === 'login' || mode === 'none' ? mode : 'token';
  }
  tokenInput.value = params.get('token') || '';
  if (userInput) userInput.value = params.get('user') || '';
  if (passwordInput) passwordInput.value = params.get('password') || '';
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
if (authModeSelect) authModeSelect.addEventListener('change', update);
if (userInput) userInput.addEventListener('input', update);
if (passwordInput) passwordInput.addEventListener('input', update);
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
