'use strict';

const OS_INFO = {
  linux: {
    label: 'Linux',
    command: 'bash',
    launcher: '/caminho/para/MCPfile/linux/start.sh',
    root: '/home/usuario',
    claudeCode: 'claude mcp add mcpfile -- bash /caminho/para/MCPfile/linux/start.sh --root /home/usuario',
    where: 'Cole em ~/.config/Claude/claude_desktop_config.json, ~/.cursor/mcp.json, ~/.codeium/windsurf/mcp_config.json ou ~/.gemini/settings.json.',
  },
  windows: {
    label: 'Windows',
    command: 'cmd',
    launcher: 'C:\\caminho\\para\\MCPfile\\windows\\start.cmd',
    root: 'C:\\Users\\SeuUsuario',
    claudeCode: 'claude mcp add mcpfile -- cmd /c C:\\caminho\\para\\MCPfile\\windows\\start.cmd --root C:\\Users\\SeuUsuario',
    where: 'Cole em %APPDATA%\\Claude\\claude_desktop_config.json, %USERPROFILE%\\.cursor\\mcp.json, %USERPROFILE%\\.codeium\\windsurf\\mcp_config.json ou %USERPROFILE%\\.gemini\\settings.json.',
  },
  macos: {
    label: 'macOS',
    command: 'bash',
    launcher: '/caminho/para/MCPfile/macOS/start.command',
    root: '/Users/usuario',
    claudeCode: 'claude mcp add mcpfile -- bash /caminho/para/MCPfile/macOS/start.command --root /Users/usuario',
    where: 'Cole em ~/Library/Application Support/Claude/claude_desktop_config.json, ~/.cursor/mcp.json, ~/.codeium/windsurf/mcp_config.json ou ~/.gemini/settings.json.',
  },
  android: {
    label: 'Android (Termux)',
    command: 'bash',
    launcher: '/data/data/com.termux/files/home/MCPfile/android/start.sh',
    root: '/storage/emulated/0',
    claudeCode: 'claude mcp add mcpfile -- bash /data/data/com.termux/files/home/MCPfile/android/start.sh --root /storage/emulated/0',
    where: 'Cole no arquivo de configuração MCP do seu cliente. No Termux, o caminho do projeto costuma ser /data/data/com.termux/files/home/MCPfile.',
  },
};

const osSelect = document.getElementById('os');
const formatSelect = document.getElementById('format');
const rootInput = document.getElementById('root');
const output = document.getElementById('output');
const where = document.getElementById('where');
const claudeCode = document.getElementById('claude-code');
const copyButton = document.getElementById('copy');

function buildArgs(osKey, rootPath) {
  const info = OS_INFO[osKey];
  const root = rootPath.trim() === '' ? info.root : rootPath.trim();
  if (osKey === 'windows') return ['/c', info.launcher, '--root', root];
  return [info.launcher, '--root', root];
}

function buildConfig(osKey, format, rootPath) {
  const info = OS_INFO[osKey];
  const args = buildArgs(osKey, rootPath);
  if (format === 'vscode') {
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

  if (rootInput.value.trim() === '') {
    rootInput.value = info.root;
  }

  const config = buildConfig(osKey, format, rootInput.value);
  output.textContent = JSON.stringify(config, null, 2);
  where.textContent = info.where;
  claudeCode.textContent = info.claudeCode;
}

osSelect.addEventListener('change', () => {
  rootInput.value = OS_INFO[osSelect.value].root;
  update();
});
formatSelect.addEventListener('change', update);
rootInput.addEventListener('input', update);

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

update();
