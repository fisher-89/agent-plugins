#!/usr/bin/env node
// 读取项目架构模型与接口契约，输出模块清单（FQN / 覆盖路径 / 入口三态 / 测试面）。
// 只依赖 Node 内置模块，不调用任何桌面端工具或脚本。

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, extname, join, posix, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const DEFAULT_MODEL_DIR = '.dev-team/architecture/graph/model';
const DEFAULT_CONTRACTS_DIR = '.dev-team/architecture/models';
const SOURCE_EXTENSIONS = new Set(['.ts', '.tsx', '.js', '.jsx', '.mts', '.cts', '.mjs', '.cjs']);
const SKIP_DIRS = new Set(['node_modules', 'dist', 'build', 'target', '.git', 'coverage', '.next']);

function toPosix(value) {
  return value.split(sep).join('/').replace(/^\.\//, '');
}

function stripLeadingDotSlash(value) {
  return value.replace(/^\.\//, '');
}

/** 解析 TOML 子集：只取 [element."FQN"] 表里的标量字符串与字符串数组。 */
function parseElementTables(content, filePath) {
  const elements = [];
  let current = null;
  let index = 0;
  const lines = content.split(/\r?\n/);

  const parseValue = (raw, startLine) => {
    const trimmed = raw.trim();
    if (trimmed.startsWith('[')) {
      const collected = [trimmed];
      let cursor = startLine;
      let joined = trimmed;
      while (!hasBalancedBrackets(joined)) {
        cursor += 1;
        if (cursor >= lines.length) {
          throw new Error(`${filePath}:${startLine + 1} 数组未闭合`);
        }
        collected.push(lines[cursor].trim());
        joined = collected.join(' ');
      }
      return parseStringArray(joined, filePath, startLine);
    }
    return parseString(trimmed, filePath, startLine);
  };

  for (index = 0; index < lines.length; index += 1) {
    const rawLine = lines[index];
    const line = stripComment(rawLine).trim();
    if (line.length === 0) continue;

    const tableMatch = /^\[element\."([^"]+)"\]$/.exec(line);
    if (tableMatch !== null) {
      current = {
        fqn: tableMatch[1],
        file: filePath,
        kind: null,
        api: 'declared',
        entry: { state: 'undeclared', path: null },
        paths: [],
        summary: null,
      };
      elements.push(current);
      continue;
    }
    if (line.startsWith('[')) {
      current = null;
      continue;
    }
    if (current === null) continue;

    const assignMatch = /^([A-Za-z_][A-Za-z0-9_-]*)\s*=\s*(.*)$/.exec(line);
    if (assignMatch === null) continue;
    const key = assignMatch[1];
    const value = parseValue(assignMatch[2], index);
    if (key === 'kind' && typeof value === 'string') current.kind = value;
    if (key === 'summary' && typeof value === 'string') current.summary = value;
    if (key === 'api' && typeof value === 'string') current.api = value;
    if (key === 'path' && Array.isArray(value)) {
      current.paths = value.map((item) => stripLeadingDotSlash(item));
    }
    if (key === 'entry' && typeof value === 'string') {
      current.entry =
        value === 'none'
          ? { state: 'none', path: null }
          : { state: 'declared', path: stripLeadingDotSlash(value) };
    }
  }
  return elements;
}

function stripComment(line) {
  let inString = false;
  let quote = '';
  let result = '';
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (inString) {
      if (ch === '\\') {
        result += ch + (line[i + 1] ?? '');
        i += 1;
        continue;
      }
      if (ch === quote) inString = false;
      result += ch;
      continue;
    }
    if (ch === '"' || ch === "'") {
      inString = true;
      quote = ch;
      result += ch;
      continue;
    }
    if (ch === '#') break;
    result += ch;
  }
  return result;
}

function hasBalancedBrackets(text) {
  let depth = 0;
  let inString = false;
  let quote = '';
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    if (inString) {
      if (ch === '\\') {
        i += 1;
        continue;
      }
      if (ch === quote) inString = false;
      continue;
    }
    if (ch === '"' || ch === "'") {
      inString = true;
      quote = ch;
      continue;
    }
    if (ch === '[') depth += 1;
    if (ch === ']') depth -= 1;
  }
  return depth <= 0;
}

function parseString(token, filePath, lineIndex) {
  const match = /^"((?:[^"\\]|\\.)*)"$/.exec(token);
  if (match === null) {
    throw new Error(`${filePath}:${lineIndex + 1} 无法解析字符串值: ${token}`);
  }
  return match[1].replace(/\\"/g, '"').replace(/\\\\/g, '\\');
}

function parseStringArray(token, filePath, lineIndex) {
  const inner = token.trim().replace(/^\[/, '').replace(/\]$/, '');
  const items = [];
  const pattern = /"((?:[^"\\]|\\.)*)"/g;
  let match = pattern.exec(inner);
  while (match !== null) {
    items.push(match[1].replace(/\\"/g, '"').replace(/\\\\/g, '\\'));
    match = pattern.exec(inner);
  }
  if (items.length === 0 && inner.trim().length > 0) {
    throw new Error(`${filePath}:${lineIndex + 1} 无法解析数组: ${token}`);
  }
  return items;
}

function walkFiles(dir, filter, skipDirs = SKIP_DIRS) {
  const results = [];
  if (!existsSync(dir)) return results;
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    let entries;
    try {
      entries = readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      if (entry.isDirectory()) {
        if (skipDirs.has(entry.name)) continue;
        stack.push(join(current, entry.name));
      } else if (entry.isFile()) {
        const full = join(current, entry.name);
        if (filter(full, entry.name)) results.push(full);
      }
    }
  }
  return results.sort();
}

function isTestFile(name) {
  return /\.(test|spec)\.[^.]+$/.test(name) || name.endsWith('.test.ts') || name.endsWith('.test.tsx');
}

function loadModelElements(root, modelDir) {
  const dir = resolve(root, modelDir);
  if (!existsSync(dir) || !statSync(dir).isDirectory()) {
    return { found: false, dir: toPosix(modelDir), elements: [] };
  }
  const files = readdirSync(dir)
    .filter((name) => name.endsWith('.toml'))
    .sort()
    .map((name) => join(dir, name));
  const elements = [];
  for (const file of files) {
    const content = readFileSync(file, 'utf8');
    elements.push(...parseElementTables(content, toPosix(relative(root, file))));
  }
  return { found: true, dir: toPosix(modelDir), elements };
}

function scanContracts(root, contractsDir) {
  const dir = resolve(root, contractsDir);
  const map = new Map();
  if (!existsSync(dir)) return map;
  const files = walkFiles(dir, (name) => name.endsWith('.schema.json'), new Set());
  for (const file of files) {
    let parsed;
    try {
      parsed = JSON.parse(readFileSync(file, 'utf8'));
    } catch {
      parsed = null;
    }
    const title = typeof parsed?.title === 'string' ? parsed.title : null;
    if (title === null) continue;
    const properties = parsed?.properties && typeof parsed.properties === 'object' ? parsed.properties : {};
    const defs = parsed?.$defs && typeof parsed.$defs === 'object' ? parsed.$defs : {};
    const ops = Object.entries(properties)
      .filter(([, value]) => value && typeof value === 'object' && 'x-function' in value)
      .map(([key]) => key);
    const types = Object.keys(defs);
    map.set(title, {
      schemaPath: toPosix(relative(root, file)),
      valid: ops.length > 0 || types.length > 0,
      ops,
      types,
    });
  }
  return map;
}

function docCandidates(root, contractsDir, fqn) {
  const base = resolve(root, contractsDir);
  const candidates = [];
  const parts = fqn.split('.');
  // 约定：<契约根>/<分层目录...>/<叶段>.md（分层段与 FQN 前缀一致时可命中）
  for (let drop = 1; drop < parts.length; drop += 1) {
    const stack = parts.slice(0, parts.length - drop);
    const leaf = parts[parts.length - drop];
    const candidate = join(base, ...stack, `${leaf}.md`);
    if (existsSync(candidate)) candidates.push(toPosix(relative(root, candidate)));
  }
  const flat = join(base, `${parts[parts.length - 1]}.md`);
  if (existsSync(flat)) candidates.push(toPosix(relative(root, flat)));
  return [...new Set(candidates)];
}

export function deriveModuleTestFile(entryPath) {
  const normalized = stripLeadingDotSlash(entryPath);
  const dir = posix.dirname(normalized);
  const base = posix.basename(normalized);
  const ext = posix.extname(base);
  const stem = base.slice(0, base.length - ext.length);
  if (ext === '.rs') {
    if (base === 'main.rs') return normalized;
    return posix.join(dir, `${stem}_test.rs`);
  }
  if (SOURCE_EXTENSIONS.has(ext)) {
    return posix.join(dir, `${stem}.test${ext}`);
  }
  return posix.join(dir, `${stem}.test${ext}`);
}

function expandModuleSources(root, paths) {
  const files = [];
  for (const item of paths) {
    const full = resolve(root, item);
    if (!existsSync(full)) continue;
    const stat = statSync(full);
    if (stat.isDirectory()) {
      const found = walkFiles(full, (name) => {
        const ext = extname(name);
        return (SOURCE_EXTENSIONS.has(ext) || ext === '.rs') && !isTestFile(name);
      });
      for (const file of found) files.push(toPosix(relative(root, file)));
    } else if (stat.isFile()) {
      const ext = extname(item);
      if ((SOURCE_EXTENSIONS.has(ext) || ext === '.rs') && !isTestFile(item)) {
        files.push(toPosix(item));
      }
    }
  }
  return [...new Set(files)].sort();
}

function pathOverlaps(a, b) {
  const left = a.replace(/\/$/, '');
  const right = b.replace(/\/$/, '');
  return left === right || left.startsWith(`${right}/`) || right.startsWith(`${left}/`);
}

function matchesScope(module, scope) {
  if (!scope) return true;
  if (scope.includes('/') || scope.startsWith('.')) {
    const normalized = stripLeadingDotSlash(toPosix(scope));
    return module.paths.some((p) => pathOverlaps(p, normalized));
  }
  return module.fqn === scope || module.fqn.startsWith(`${scope}.`);
}

export function loadModules(root, options = {}) {
  const modelDir = options.modelDir ?? DEFAULT_MODEL_DIR;
  const contractsDir = options.contractsDir ?? DEFAULT_CONTRACTS_DIR;
  const { found, dir, elements } = loadModelElements(root, modelDir);
  if (!found) {
    return { mode: 'none', modelDir: dir, contractsDir: toPosix(contractsDir), elements: [], modules: [] };
  }
  const contracts = scanContracts(root, contractsDir);
  const modules = elements.map((element) => {
    const contract = contracts.get(element.fqn) ?? null;
    const testFile = element.entry.state === 'declared' ? deriveModuleTestFile(element.entry.path) : null;
    return {
      fqn: element.fqn,
      kind: element.kind,
      api: element.api,
      summary: element.summary,
      file: element.file,
      paths: element.paths,
      entry: element.entry,
      contract: contract ?? {
        schemaPath: null,
        valid: false,
        ops: [],
        types: [],
      },
      docCandidates: docCandidates(root, contractsDir, element.fqn),
      testFile,
      sourceFiles: expandModuleSources(root, element.paths),
    };
  });
  return {
    mode: elements.length > 0 ? 'module' : 'none',
    modelDir: dir,
    contractsDir: toPosix(contractsDir),
    elements: elements.map((element) => element.fqn),
    modules,
  };
}

function renderMarkdown(result, scope) {
  const lines = [];
  lines.push('# 模块清单');
  lines.push('');
  lines.push(`- 模式: ${result.mode}`);
  lines.push(`- 模型目录: ${result.modelDir}`);
  lines.push(`- 契约目录: ${result.contractsDir}`);
  if (scope) lines.push(`- 范围: ${scope}`);
  lines.push('');
  lines.push('| FQN | kind | 入口 | 覆盖路径 | 契约 | 测试文件 | 源文件数 |');
  lines.push('|---|---|---|---|---|---|---|');
  for (const module of result.modules) {
    const entry = module.entry.state === 'declared' ? module.entry.path : module.entry.state === 'none' ? '无入口' : '未声明';
    const contract = module.contract.valid ? `有效 (${module.contract.ops.length} op / ${module.contract.types.length} type)` : '无';
    lines.push(
      `| ${module.fqn} | ${module.kind ?? '-'} | ${entry} | ${module.paths.join(', ') || '-'} | ${contract} | ${module.testFile ?? '-'} | ${module.sourceFiles.length} |`,
    );
  }
  lines.push('');
  lines.push('## 源文件');
  for (const module of result.modules) {
    lines.push('');
    lines.push(`### ${module.fqn}`);
    for (const file of module.sourceFiles) lines.push(`- ${file}`);
  }
  return `${lines.join('\n')}\n`;
}

function parseArgs(argv) {
  const args = { root: process.cwd(), modelDir: DEFAULT_MODEL_DIR, contractsDir: DEFAULT_CONTRACTS_DIR, scope: null, format: 'md' };
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token === '--root') args.root = resolve(argv[++i]);
    else if (token === '--model-dir') args.modelDir = argv[++i];
    else if (token === '--contracts-dir') args.contractsDir = argv[++i];
    else if (token === '--scope') args.scope = argv[++i];
    else if (token === '--format') args.format = argv[++i];
    else if (token === '--help' || token === '-h') args.help = true;
  }
  return args;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    console.log(
      'Usage: node module-model.mjs --root <dir> [--model-dir <rel>] [--contracts-dir <rel>] [--scope <FQN|path>] [--format json|md]',
    );
    process.exit(0);
  }
  if (!existsSync(args.root)) {
    console.error(`项目根不存在: ${args.root}`);
    process.exit(3);
  }
  let result;
  try {
    result = loadModules(args.root, { modelDir: args.modelDir, contractsDir: args.contractsDir });
  } catch (error) {
    console.error(String(error?.message ?? error));
    process.exit(3);
  }
  if (args.scope) {
    result.modules = result.modules.filter((module) => matchesScope(module, args.scope));
  }
  result.scope = args.scope;
  if (args.format === 'json') {
    process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
  } else {
    process.stdout.write(renderMarkdown(result, args.scope));
  }
  process.exit(result.mode === 'module' && result.modules.length > 0 ? 0 : 2);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
