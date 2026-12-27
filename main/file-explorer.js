'use strict';

// Explorador de arquivos genérico.
// Todas as operações ficam restritas a uma pasta raiz (root).

const fs = require('node:fs');
const fsp = fs.promises;
const path = require('node:path');

const MAX_FILE_BYTES = 5 * 1024 * 1024;
const DEFAULT_READ_LINES = 2000;
const MAX_LIST_ENTRIES = 1000;
const MAX_TREE_ENTRIES = 200;

const TOOL_DEFINITIONS = [
  {
    name: 'list_directory',
    description: 'Lista arquivos e pastas de um diretório com tipo, tamanho e data de modificação.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Diretório relativo à raiz. Padrão: "." (a própria raiz).' },
      },
    },
  },
  {
    name: 'read_file',
    description: 'Lê um arquivo de texto. Pode ler um intervalo de linhas.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Caminho do arquivo, relativo à raiz.' },
        offset: { type: 'integer', description: 'Linha inicial (1 = primeira linha). Padrão: 1.' },
        limit: { type: 'integer', description: 'Máximo de linhas a retornar. Padrão: 2000.' },
      },
      required: ['path'],
    },
  },
  {
    name: 'write_file',
    description: 'Cria um arquivo de texto ou substitui o conteúdo de um arquivo existente. Cria pastas intermediárias por padrão.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Caminho do arquivo, relativo à raiz.' },
        content: { type: 'string', description: 'Texto a gravar.' },
        append: { type: 'boolean', description: 'Se true, adiciona o texto no fim do arquivo. Padrão: false.' },
        create_parents: { type: 'boolean', description: 'Se true, cria as pastas que faltam. Padrão: true.' },
      },
      required: ['path', 'content'],
    },
  },
  {
    name: 'create_directory',
    description: 'Cria uma pasta, incluindo pastas intermediárias.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Caminho da pasta, relativo à raiz.' },
      },
      required: ['path'],
    },
  },
  {
    name: 'delete_path',
    description: 'Exclui um arquivo, um link ou uma pasta. Para pasta não vazia, use recursive=true.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Caminho do item, relativo à raiz.' },
        recursive: { type: 'boolean', description: 'Se true, exclui pastas com conteúdo. Padrão: false.' },
      },
      required: ['path'],
    },
  },
  {
    name: 'move_path',
    description: 'Move ou renomeia um arquivo ou pasta.',
    inputSchema: {
      type: 'object',
      properties: {
        source: { type: 'string', description: 'Caminho de origem, relativo à raiz.' },
        destination: { type: 'string', description: 'Caminho de destino, relativo à raiz.' },
        overwrite: { type: 'boolean', description: 'Se true, substitui o destino quando ele já existe. Padrão: false.' },
      },
      required: ['source', 'destination'],
    },
  },
  {
    name: 'copy_path',
    description: 'Copia um arquivo ou pasta (recursivo para pastas).',
    inputSchema: {
      type: 'object',
      properties: {
        source: { type: 'string', description: 'Caminho de origem, relativo à raiz.' },
        destination: { type: 'string', description: 'Caminho de destino, relativo à raiz.' },
        overwrite: { type: 'boolean', description: 'Se true, substitui o destino quando ele já existe. Padrão: false.' },
      },
      required: ['source', 'destination'],
    },
  },
  {
    name: 'search_files',
    description: 'Procura arquivos e pastas pelo nome, de forma recursiva. Aceita texto ou curingas * e ?.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Pasta onde a busca começa. Padrão: "." (a raiz).' },
        pattern: { type: 'string', description: 'Texto ou padrão. Exemplos: "relatorio", "*.md", "foto-?.png".' },
        case_sensitive: { type: 'boolean', description: 'Se true, diferencia maiúsculas de minúsculas. Padrão: false.' },
        max_results: { type: 'integer', description: 'Máximo de resultados. Padrão: 50. Limite: 500.' },
      },
      required: ['pattern'],
    },
  },
  {
    name: 'file_info',
    description: 'Mostra detalhes de um arquivo, pasta ou link: tipo, tamanho, datas e permissões.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Caminho do item, relativo à raiz.' },
      },
      required: ['path'],
    },
  },
  {
    name: 'directory_tree',
    description: 'Mostra a árvore de pastas e arquivos de um diretório até uma profundidade máxima.',
    inputSchema: {
      type: 'object',
      properties: {
        path: { type: 'string', description: 'Pasta inicial. Padrão: "." (a raiz).' },
        max_depth: { type: 'integer', description: 'Profundidade máxima. Padrão: 3. Limite: 10.' },
      },
    },
  },
];

function isInside(base, target) {
  const rel = path.relative(base, target);
  return rel === '' || (rel !== '..' && !rel.startsWith('..' + path.sep) && !path.isAbsolute(rel));
}

function globToRegExp(pattern, caseSensitive) {
  let source = '';
  for (let i = 0; i < pattern.length; i++) {
    const ch = pattern[i];
    if (ch === '*') {
      if (pattern[i + 1] === '*') {
        source += '.*';
        i++;
      } else {
        source += '[^/\\\\]*';
      }
    } else if (ch === '?') {
      source += '.';
    } else {
      source += ch.replace(/[.+^${}()|[\]\\]/g, '\\$&');
    }
  }
  return new RegExp('^' + source + '$', caseSensitive ? '' : 'i');
}

async function statOrNull(target) {
  try {
    return await fsp.stat(target);
  } catch (err) {
    if (err.code === 'ENOENT' || err.code === 'ENOTDIR') return null;
    throw err;
  }
}

async function lstatOrNull(target) {
  try {
    return await fsp.lstat(target);
  } catch (err) {
    if (err.code === 'ENOENT' || err.code === 'ENOTDIR') return null;
    throw err;
  }
}

// Resolve o caminho real, mesmo quando os últimos componentes ainda não existem.
async function realResolve(target) {
  let current = target;
  const missing = [];
  for (;;) {
    try {
      const real = await fsp.realpath(current);
      return missing.length ? path.join(real, ...missing.reverse()) : real;
    } catch (err) {
      if (err.code !== 'ENOENT' && err.code !== 'ENOTDIR') throw err;
      const parent = path.dirname(current);
      if (parent === current) throw err;
      missing.push(path.basename(current));
      current = parent;
    }
  }
}

function createFileExplorer(rootDir) {
  if (typeof rootDir !== 'string' || rootDir.trim() === '') {
    throw new Error('Informe a pasta raiz com --root <caminho>.');
  }
  const requested = path.resolve(rootDir);
  let root;
  try {
    root = fs.realpathSync(requested);
    if (!fs.statSync(root).isDirectory()) throw new Error('o caminho não é uma pasta');
  } catch (err) {
    throw new Error(`Raiz inválida ou inexistente: ${requested} (${err.message}).`);
  }

  function rel(target) {
    const r = path.relative(root, target);
    return r === '' ? '.' : r.split(path.sep).join('/');
  }

  async function resolvePath(input, options = {}) {
    const { follow = true, label = 'path' } = options;
    if (typeof input !== 'string' || input.trim() === '') {
      throw new Error(`O parâmetro "${label}" é obrigatório e deve ser texto.`);
    }
    const candidate = path.resolve(root, input);
    if (!isInside(root, candidate)) {
      throw new Error(`Acesso negado: "${input}" está fora da raiz (${root}).`);
    }
    if (candidate === root) return root;
    let real;
    if (follow) {
      real = await realResolve(candidate);
    } else {
      const parentReal = await realResolve(path.dirname(candidate));
      real = path.join(parentReal, path.basename(candidate));
    }
    if (!isInside(root, real)) {
      throw new Error(`Acesso negado: "${input}" aponta para fora da raiz (${root}).`);
    }
    return real;
  }

  async function listDirectory({ path: p = '.' } = {}) {
    const target = await resolvePath(p ?? '.');
    const st = await fsp.stat(target);
    if (!st.isDirectory()) throw new Error(`Não é uma pasta: ${p}`);
    const dirents = await fsp.readdir(target, { withFileTypes: true });
    const entries = [];
    for (const d of dirents.slice(0, MAX_LIST_ENTRIES)) {
      const full = path.join(target, d.name);
      let info = null;
      try {
        info = await fsp.lstat(full);
      } catch {
        info = null;
      }
      entries.push({
        name: d.name,
        type: d.isDirectory() ? 'directory' : d.isSymbolicLink() ? 'symlink' : d.isFile() ? 'file' : 'other',
        size_bytes: info && info.isFile() ? info.size : null,
        modified: info ? info.mtime.toISOString() : null,
      });
    }
    entries.sort((a, b) => {
      const da = a.type === 'directory' ? 0 : 1;
      const db = b.type === 'directory' ? 0 : 1;
      return da - db || a.name.localeCompare(b.name);
    });
    return {
      path: rel(target),
      total_entries: dirents.length,
      truncated: dirents.length > MAX_LIST_ENTRIES,
      entries,
    };
  }

  async function readFile({ path: p, offset = 1, limit = DEFAULT_READ_LINES } = {}) {
    const target = await resolvePath(p, { label: 'path' });
    const st = await fsp.stat(target);
    if (!st.isFile()) throw new Error(`Não é um arquivo: ${p}`);
    if (st.size > MAX_FILE_BYTES) {
      throw new Error(`Arquivo muito grande (${st.size} bytes). Limite: ${MAX_FILE_BYTES} bytes.`);
    }
    const buf = await fsp.readFile(target);
    if (buf.includes(0)) throw new Error(`Arquivo binário não pode ser lido como texto: ${p}`);
    const lines = buf.toString('utf8').split(/\r?\n/);
    const start = Math.max(1, Number.isFinite(Number(offset)) ? Math.floor(Number(offset)) : 1);
    const count = Math.max(1, Number.isFinite(Number(limit)) ? Math.floor(Number(limit)) : DEFAULT_READ_LINES);
    const slice = lines.slice(start - 1, start - 1 + count);
    return {
      path: rel(target),
      total_lines: lines.length,
      start_line: start,
      lines_returned: slice.length,
      truncated: start - 1 + slice.length < lines.length,
      content: slice.join('\n'),
    };
  }

  async function writeFile({ path: p, content, append = false, create_parents = true } = {}) {
    if (typeof content !== 'string') throw new Error('O parâmetro "content" (texto) é obrigatório.');
    const target = await resolvePath(p, { label: 'path' });
    const st = await statOrNull(target);
    if (st && st.isDirectory()) throw new Error(`O caminho é uma pasta: ${p}`);
    if (!st && !create_parents) throw new Error(`A pasta de destino não existe: ${path.dirname(p || '.')}`);
    if (create_parents) await fsp.mkdir(path.dirname(target), { recursive: true });
    if (append) await fsp.appendFile(target, content, 'utf8');
    else await fsp.writeFile(target, content, 'utf8');
    return {
      path: rel(target),
      mode: append ? 'append' : 'overwrite',
      created: !st,
      bytes_written: Buffer.byteLength(content, 'utf8'),
    };
  }

  async function createDirectory({ path: p } = {}) {
    const target = await resolvePath(p, { follow: false, label: 'path' });
    const existed = (await statOrNull(target)) !== null;
    await fsp.mkdir(target, { recursive: true });
    return { path: rel(target), created: !existed };
  }

  async function deletePath({ path: p, recursive = false } = {}) {
    const target = await resolvePath(p, { follow: false, label: 'path' });
    if (target === root) throw new Error('Não é permitido excluir a raiz.');
    const st = await lstatOrNull(target);
    if (!st) throw new Error(`Caminho não encontrado: ${p}`);
    const isDir = st.isDirectory() && !st.isSymbolicLink();
    if (isDir) {
      if (recursive) await fsp.rm(target, { recursive: true, force: false });
      else await fsp.rmdir(target);
    } else {
      await fsp.unlink(target);
    }
    return { deleted: rel(target), type: isDir ? 'directory' : st.isSymbolicLink() ? 'symlink' : 'file' };
  }

  async function movePath({ source, destination, overwrite = false } = {}) {
    const src = await resolvePath(source, { follow: false, label: 'source' });
    const dest = await resolvePath(destination, { follow: false, label: 'destination' });
    if (src === root) throw new Error('Não é permitido mover a raiz.');
    if (src === dest) throw new Error('Origem e destino são iguais.');
    const st = await lstatOrNull(src);
    if (!st) throw new Error(`Caminho não encontrado: ${source}`);
    if (st.isDirectory() && isInside(src, dest)) {
      throw new Error('Não é possível mover uma pasta para dentro dela mesma.');
    }
    const destSt = await lstatOrNull(dest);
    if (destSt && !overwrite) throw new Error(`Destino já existe: ${destination}. Use overwrite=true para substituir.`);
    if (destSt && overwrite) await fsp.rm(dest, { recursive: true, force: true });
    await fsp.mkdir(path.dirname(dest), { recursive: true });
    try {
      await fsp.rename(src, dest);
    } catch (err) {
      if (err.code !== 'EXDEV') throw err;
      await fsp.cp(src, dest, { recursive: true, verbatimSymlinks: true });
      await fsp.rm(src, { recursive: true, force: true });
    }
    return { from: rel(src), to: rel(dest), type: st.isDirectory() ? 'directory' : 'file' };
  }

  async function copyPath({ source, destination, overwrite = false } = {}) {
    const src = await resolvePath(source, { label: 'source' });
    const dest = await resolvePath(destination, { follow: false, label: 'destination' });
    if (src === dest) throw new Error('Origem e destino são iguais.');
    const st = await statOrNull(src);
    if (!st) throw new Error(`Caminho não encontrado: ${source}`);
    if (st.isDirectory() && isInside(src, dest)) {
      throw new Error('Não é possível copiar uma pasta para dentro dela mesma.');
    }
    const destSt = await lstatOrNull(dest);
    if (destSt && !overwrite) throw new Error(`Destino já existe: ${destination}. Use overwrite=true para substituir.`);
    if (destSt && overwrite) await fsp.rm(dest, { recursive: true, force: true });
    await fsp.mkdir(path.dirname(dest), { recursive: true });
    await fsp.cp(src, dest, { recursive: true, force: true, errorOnExist: false, verbatimSymlinks: true });
    return { from: rel(src), to: rel(dest), type: st.isDirectory() ? 'directory' : 'file' };
  }

  async function searchFiles({ path: p = '.', pattern, case_sensitive = false, max_results = 50 } = {}) {
    if (typeof pattern !== 'string' || pattern === '') throw new Error('O parâmetro "pattern" é obrigatório.');
    const base = await resolvePath(p ?? '.');
    const st = await fsp.stat(base);
    if (!st.isDirectory()) throw new Error(`Não é uma pasta: ${p}`);
    const hasWildcard = /[*?]/.test(pattern);
    const regex = hasWildcard ? globToRegExp(pattern, case_sensitive === true) : null;
    const needle = case_sensitive === true ? pattern : pattern.toLowerCase();
    const max = Math.max(1, Math.min(Number.isFinite(Number(max_results)) ? Math.floor(Number(max_results)) : 50, 500));
    const matches = [];

    async function walk(dir) {
      if (matches.length >= max) return;
      let entries;
      try {
        entries = await fsp.readdir(dir, { withFileTypes: true });
      } catch {
        return;
      }
      entries.sort((a, b) => a.name.localeCompare(b.name));
      for (const e of entries) {
        if (matches.length >= max) return;
        const full = path.join(dir, e.name);
        const name = case_sensitive === true ? e.name : e.name.toLowerCase();
        const matched = regex ? regex.test(e.name) : name.includes(needle);
        if (matched) {
          matches.push({ path: rel(full), type: e.isDirectory() ? 'directory' : e.isSymbolicLink() ? 'symlink' : 'file' });
        }
        if (e.isDirectory() && !e.isSymbolicLink()) await walk(full);
      }
    }

    await walk(base);
    return {
      path: rel(base),
      pattern,
      count: matches.length,
      truncated: matches.length >= max,
      matches,
    };
  }

  async function fileInfo({ path: p } = {}) {
    const target = await resolvePath(p, { follow: false, label: 'path' });
    const st = await lstatOrNull(target);
    if (!st) throw new Error(`Caminho não encontrado: ${p}`);
    const info = {
      path: rel(target),
      absolute_path: target,
      type: st.isDirectory() ? 'directory' : st.isSymbolicLink() ? 'symlink' : st.isFile() ? 'file' : 'other',
      size_bytes: st.size,
      modified: st.mtime.toISOString(),
      created: st.birthtime.toISOString(),
      accessed: st.atime.toISOString(),
      permissions: '0' + (st.mode & 0o777).toString(8),
    };
    if (st.isSymbolicLink()) {
      try {
        info.link_target = await fsp.readlink(target);
      } catch {
        info.link_target = null;
      }
    }
    return info;
  }

  async function directoryTree({ path: p = '.', max_depth = 3 } = {}) {
    const base = await resolvePath(p ?? '.');
    const st = await fsp.stat(base);
    if (!st.isDirectory()) throw new Error(`Não é uma pasta: ${p}`);
    const requested = max_depth === undefined ? 3 : Number(max_depth);
    const depthLimit = Math.max(0, Math.min(Number.isFinite(requested) ? Math.floor(requested) : 3, 10));
    const lines = [rel(base) + '/'];
    let truncated = false;

    async function walk(dir, depth, prefix) {
      let entries;
      try {
        entries = await fsp.readdir(dir, { withFileTypes: true });
      } catch {
        return;
      }
      entries.sort((a, b) => {
        const da = a.isDirectory() ? 0 : 1;
        const db = b.isDirectory() ? 0 : 1;
        return da - db || a.name.localeCompare(b.name);
      });
      if (entries.length > MAX_TREE_ENTRIES) {
        entries = entries.slice(0, MAX_TREE_ENTRIES);
        truncated = true;
      }
      for (let i = 0; i < entries.length; i++) {
        const e = entries[i];
        const last = i === entries.length - 1;
        const isDir = e.isDirectory() && !e.isSymbolicLink();
        const branch = last ? '└── ' : '├── ';
        const childPrefix = prefix + (last ? '    ' : '│   ');
        lines.push(prefix + branch + e.name + (isDir ? '/' : e.isSymbolicLink() ? ' ->' : ''));
        if (isDir) {
          if (depth >= depthLimit) {
            truncated = true;
          } else {
            await walk(path.join(dir, e.name), depth + 1, childPrefix);
          }
        }
      }
    }

    if (depthLimit >= 1) await walk(base, 1, '');
    return { path: rel(base), max_depth: depthLimit, truncated, tree: lines.join('\n') };
  }

  const handlers = {
    list_directory: listDirectory,
    read_file: readFile,
    write_file: writeFile,
    create_directory: createDirectory,
    delete_path: deletePath,
    move_path: movePath,
    copy_path: copyPath,
    search_files: searchFiles,
    file_info: fileInfo,
    directory_tree: directoryTree,
  };
  const toolNames = Object.keys(handlers);

  return {
    root,
    toolNames,
    hasTool(name) {
      return Object.prototype.hasOwnProperty.call(handlers, name);
    },
    async callTool(name, args) {
      const handler = handlers[name];
      if (!handler) throw new Error(`Ferramenta desconhecida: ${name}`);
      const safeArgs = args && typeof args === 'object' && !Array.isArray(args) ? args : {};
      const data = await handler(safeArgs);
      return {
        content: [{ type: 'text', text: typeof data === 'string' ? data : JSON.stringify(data, null, 2) }],
      };
    },
  };
}

module.exports = { createFileExplorer, TOOL_DEFINITIONS };
