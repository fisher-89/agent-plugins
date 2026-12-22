#!/usr/bin/env node
// 解析 openspec/changes/<name>/test-design.md 的测试单元章节，核对落点文件状态与粒度。
// 只依赖 Node 内置模块与同目录 module-model.mjs。

import { existsSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { deriveModuleTestFile, loadModules } from './module-model.mjs';

const TEST_FILE_PATTERN = /\.(test|spec)\.[^.]+$|_(test|spec)\.[^.]+$/;

function toPosix(value) {
  return value.replace(/\\/g, '/').replace(/^\.\//, '');
}

function stripBackticks(value) {
  return value.replace(/`/g, '').trim();
}

function parseRightSide(raw) {
  return raw
    .split(/\s+\/\s+/)
    .map((item) => stripBackticks(item))
    .map((item) => item.replace(/^["']|["']$/g, '').trim())
    .filter((item) => item.length > 0)
    .map(toPosix);
}

function parseSections(text) {
  const sections = [];
  let inUnitTests = false;
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i].trimEnd();
    if (/^##\s+/.test(line)) {
      inUnitTests = /^##\s+单元测试\s*$/.test(line);
      continue;
    }
    if (!inUnitTests) continue;
    const match = /^###\s+(.*\S)\s*$/.exec(line);
    if (match === null) continue;
    const heading = match[1];
    const arrow = heading.indexOf(' -> ');
    if (arrow < 0) continue;
    const left = stripBackticks(heading.slice(0, arrow));
    const right = parseRightSide(heading.slice(arrow + 4));
    sections.push({ heading, left, files: right, line: i + 1 });
  }
  return sections;
}

function fileState(root, relPath) {
  const full = resolve(root, relPath);
  if (!existsSync(full)) return { path: relPath, exists: false, nonEmpty: false, bytes: 0 };
  try {
    const stat = statSync(full);
    return { path: relPath, exists: true, nonEmpty: stat.isFile() && stat.size > 0, bytes: stat.size };
  } catch {
    return { path: relPath, exists: false, nonEmpty: false, bytes: 0 };
  }
}

function isPathLike(left) {
  return left.includes('/') || /\.(ts|tsx|js|jsx|mts|cts|mjs|cjs|rs)$/.test(left) || left.startsWith('.');
}

function pathInside(file, parent) {
  const a = toPosix(file).replace(/\/$/, '');
  const b = toPosix(parent).replace(/\/$/, '');
  return a.startsWith(`${b}/`);
}

function verifySections(root, sections) {
  const result = loadModules(root);
  const modules = new Map(result.modules.map((module) => [module.fqn, module]));
  const violations = [];
  const seenModuleSections = new Map();

  for (const section of sections) {
    if (isPathLike(section.left)) {
      // 文件级章节：若归属「入口已声明的模块」且不是入口本身，即为违规拆章
      for (const module of result.modules) {
        if (module.entry.state !== 'declared') continue;
        if (module.paths.some((p) => pathInside(section.left, p))) {
          if (toPosix(section.left) !== toPosix(module.entry.path)) {
            violations.push({
              rule: 'internal-file-section',
              line: section.line,
              section: section.left,
              message: `文件 ${section.left} 位于入口已声明的模块 ${module.fqn} 内，不得另立文件级章节（应接入模块级章节并登记 ## 间接覆盖）`,
            });
          }
        }
      }
      continue;
    }

    const module = modules.get(section.left);
    if (module === undefined) {
      if (section.left.includes('.')) {
        violations.push({
          rule: 'unknown-module',
          line: section.line,
          section: section.left,
          message: `章节左侧 ${section.left} 不像源文件路径，也不在模块模型中`,
        });
      }
      continue;
    }

    const count = (seenModuleSections.get(section.left) ?? 0) + 1;
    seenModuleSections.set(section.left, count);
    if (count > 1) {
      violations.push({
        rule: 'duplicate-module-section',
        line: section.line,
        section: section.left,
        message: `模块 ${section.left} 出现多个测试单元章节，应恰一个`,
      });
    }

    if (module.entry.state !== 'declared') {
      violations.push({
        rule: 'module-without-entry',
        line: section.line,
        section: section.left,
        message: `模块 ${section.left} 入口${module.entry.state === 'none' ? '为无入口' : '未声明'}，应降级为文件级章节，不得出模块级章节`,
      });
      continue;
    }

    const expected = deriveModuleTestFile(module.entry.path);
    const first = section.files[0] ?? null;
    if (first !== expected) {
      violations.push({
        rule: 'module-test-location',
        line: section.line,
        section: section.left,
        message: `模块级章节右侧首项应为入口同级测试文件 ${expected}，实际为 ${first ?? '空'}`,
      });
    }

    for (const file of section.files) {
      if (!TEST_FILE_PATTERN.test(file)) {
        violations.push({
          rule: 'not-a-test-file',
          line: section.line,
          section: section.left,
          message: `章节右侧 ${file} 不是测试文件命名`,
        });
      }
    }
  }

  return {
    mode: result.mode,
    modelDir: result.modelDir,
    violations,
  };
}

function summarize(sections, verify) {
  const totalFiles = sections.reduce((sum, section) => sum + section.files.length, 0);
  return {
    sectionCount: sections.length,
    fileCount: totalFiles,
    sections,
    verify,
  };
}

function renderText(report) {
  const lines = [];
  lines.push(`模式: ${report.verify.mode}`);
  lines.push(`章节数: ${report.sectionCount}，测试文件落点: ${report.fileCount}`);
  for (const section of report.sections) {
    const status = section.files
      .map((file) => `${file.exists ? (file.nonEmpty ? 'OK' : '空') : '缺失'}:${file.path}`)
      .join(' | ');
    lines.push(`- L${section.line} ${section.left} -> ${status || '（无右侧文件）'}`);
  }
  if (report.verify.violations.length > 0) {
    lines.push('');
    lines.push('违规项:');
    for (const violation of report.verify.violations) {
      lines.push(`- [${violation.rule}] L${violation.line} ${violation.message}`);
    }
  }
  return `${lines.join('\n')}\n`;
}

function resolveTestDesign(root, change) {
  const direct = resolve(root, change, 'test-design.md');
  if (existsSync(direct)) return direct;
  for (const candidate of [
    join(root, 'openspec', 'changes', change, 'test-design.md'),
    join(root, 'openspec', 'changes', 'archive', change, 'test-design.md'),
  ]) {
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

export function inspectTestDesign(root, change, options = {}) {
  const file = resolveTestDesign(root, change);
  if (file === null) {
    return { error: `未找到 ${toPosix(join(root, 'openspec', 'changes', change, 'test-design.md'))}（也未在 archive/ 下命中）`, sections: [] };
  }
  const text = readFileSync(file, 'utf8');
  const parsed = parseSections(text);
  const sections = parsed.map((section) => ({
    ...section,
    files: section.files.map((rel) => fileState(root, rel)),
  }));
  const verify = options.verify ? verifySections(root, parsed) : { mode: null, violations: [] };
  return summarize(sections, verify);
}

function parseArgs(argv) {
  const args = { root: process.cwd(), change: null, verify: false, json: false };
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token === '--root') args.root = resolve(argv[++i]);
    else if (token === '--change') args.change = argv[++i];
    else if (token === '--verify') args.verify = true;
    else if (token === '--json') args.json = true;
    else if (token === '--help' || token === '-h') args.help = true;
  }
  return args;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help || !args.change) {
    console.log('Usage: node test-design-status.mjs --root <dir> --change <name> [--verify] [--json]');
    process.exit(args.help ? 0 : 2);
  }
  const report = inspectTestDesign(args.root, args.change, { verify: args.verify });
  if (report.error) {
    console.error(report.error);
    process.exit(2);
  }
  if (report.sections.length === 0) {
    console.error('test-design.md 中没有找到 `### <左侧> -> <测试文件>` 章节');
    process.exit(2);
  }
  if (args.json) {
    process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
  } else {
    process.stdout.write(renderText(report));
  }
  const missing = report.sections.some((section) => section.files.some((file) => !file.exists || !file.nonEmpty));
  const violations = report.verify.violations.length > 0;
  process.exit(missing || violations ? 1 : 0);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
