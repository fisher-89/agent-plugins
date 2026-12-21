import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, expectTypeOf, it, vi } from 'vite-plus/test';

import type { ArchiInterfaceAsset, ArchiRollupGroup } from '@/types/generated/bindings';

import { ApiPanel, type ApiPanelProps } from './api-panel';

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const FQN = 'App.Auth';
const ROOT = '/ws';
const SCHEMA_PATH = '.dev-team/architecture/models/App.Auth.schema.json';
const GENERATED_PATH = 'src/auth/./index.i.ts';

function asset(overrides: Partial<ArchiInterfaceAsset> = {}): ArchiInterfaceAsset {
  return {
    path: SCHEMA_PATH,
    present: true,
    bytes: 1024,
    ops: ['load'],
    classes: [],
    types: ['Session'],
    reexports: ['AgentInput'],
    categories: { object: 2 },
    abstract: '接口面：一个操作、一个类型、一个透传',
    reexportedAs: [],
    ...overrides,
  };
}

/** 入向汇总组夹具（组 `target` 即声明者；组内清单已并集去重）。 */
function groupOf(
  target: string,
  lists: { apis?: string[]; types?: string[] } = {},
): ArchiRollupGroup {
  return {
    target,
    description: `[${target} -> ${FQN}]\n`,
    apis: lists.apis ?? [],
    types: lists.types ?? [],
    edges: [{ from: target, to: FQN }],
  };
}

function renderPanel(overrides: Partial<ApiPanelProps> = {}, onFocus = vi.fn()) {
  const base: ApiPanelProps = {
    asset: asset(),
    loading: false,
    error: null,
    incoming: [],
    fqn: FQN,
    onFocus,
    root: ROOT,
    schemaPath: SCHEMA_PATH,
    generatedPath: GENERATED_PATH,
    ...overrides,
  };
  const view = render(<ApiPanel {...base} />);
  return {
    onFocus,
    rerender: (next: Partial<ApiPanelProps> = {}): void => {
      view.rerender(<ApiPanel {...base} {...next} />);
    },
  };
}

function groups(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-group');
}

function groupKeys(): (string | null)[] {
  const keys: (string | null)[] = [];
  for (const group of groups()) {
    const key = group.getAttribute('data-group');
    if (keys[keys.length - 1] !== key) keys.push(key);
  }
  return keys;
}

function names(): HTMLElement[] {
  return groups();
}

function nameOf(name: string): HTMLElement | undefined {
  return groups().find((row) => row.getAttribute('data-name') === name);
}

function namesOfGroup(key: string): string[] {
  return groups()
    .filter((row) => row.getAttribute('data-group') === key)
    .map((row) => row.getAttribute('data-name')!);
}

function shapes(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-shape');
}

function sliceOf(content: string) {
  return {
    content,
    stat: { size: content.length, modifiedMs: null, isFile: true, isDir: false },
    offset: 0,
    nextOffset: content.length,
    truncated: false,
    encoding: 'utf8',
  };
}

const SCHEMA_TEXT = JSON.stringify({
  $id: 'App.Auth.schema.json',
  title: 'App.Auth',
  $defs: {
    Session: {
      type: 'object',
      description: '会话载体',
      properties: {
        id: { type: 'string', description: '会话标识' },
        count: { type: 'integer' },
      },
      required: ['id'],
    },
    Token: {
      oneOf: [{ const: 'a' }, { const: 'b' }],
    },
  },
  properties: {
    load: {
      'x-function': {
        description: '加载会话',
        params: [{ name: 'id', schema: { type: 'string' }, optional: false }],
        returns: { $ref: '#/$defs/Session' },
      },
    },
    Runner: {
      type: 'object',
      'x-class': true,
      description: '运行器',
      'x-constructor': {
        'x-function': { params: [{ name: 'path', schema: { type: 'string' } }] },
      },
      'x-static': {
        open: { 'x-function': { params: [], returns: { type: 'boolean' } } },
      },
      properties: {
        kind: { type: 'string' },
        run: {
          'x-function': {
            params: [{ name: 'times', schema: { type: 'integer' } }],
            returns: { type: 'boolean' },
          },
        },
      },
      required: ['kind'],
    },
  },
});

const GENERATED_TEXT = [
  '// 生成于 archi-api 0.1.0 · common.json@sha256:x —— 勿手改',
  '',
  'export interface Session {',
  '  id: string;',
  '  count?: number;',
  '}',
  '',
  'export type Token = "a" | "b";',
  '',
  'export type Load = (id: string) => Session;',
].join('\n');

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command !== 'read_file') return Promise.reject(new Error(`未预期命令: ${command}`));
    const path = typeof params?.path === 'string' ? params.path : '';
    if (path.endsWith('App.Auth.schema.json')) return Promise.resolve(sliceOf(SCHEMA_TEXT));
    if (path.endsWith('index.i.ts')) return Promise.resolve(sliceOf(GENERATED_TEXT));
    return Promise.resolve(null);
  });
});

afterEach(() => {
  cleanup();
});

describe('ApiPanel：四态早退', () => {
  it('应在取数中只渲「读取中」占位', () => {
    renderPanel({ loading: true, asset: null });

    expect(screen.getByTestId('archi-api-loading').textContent).toContain('读取中');
    expect(groups()).toHaveLength(0);
    expect(screen.queryByTestId('archi-api-empty')).toBeNull();
  });

  it('应在取数中与错误并存时仍只渲「读取中」', () => {
    renderPanel({ loading: true, asset: null, error: 'archi_module 失败' });

    expect(screen.getByTestId('archi-api-loading')).toBeTruthy();
    expect(screen.queryByTestId('archi-api-error')).toBeNull();
  });

  it('应在取数失败时只落错误块并逐字回显原文', () => {
    const error = 'archi_module 失败：C:\\x 不存在';
    renderPanel({ error, loading: false, asset: null });

    expect(screen.getByTestId('archi-api-error').textContent).toBe(error);
    expect(groups()).toHaveLength(0);
  });

  it('应在 schema 不在盘或三组全空时只渲 abstract 一行', () => {
    renderPanel({
      asset: asset({
        present: false,
        bytes: 0,
        path: null,
        ops: [],
        classes: [],
        types: [],
        reexports: [],
        abstract: '接口未写（`.schema.json` 不在盘）',
      }),
    });
    expect(screen.getByTestId('archi-api-empty').textContent).toBe(
      '接口未写（`.schema.json` 不在盘）',
    );
    expect(groups()).toHaveLength(0);

    cleanup();
    renderPanel({
      asset: asset({
        present: true,
        abstract: '接口面留白（schema 在盘且无 op / 无类型）',
        ops: [],
        classes: [],
        types: [],
        reexports: [],
      }),
    });
    expect(screen.getByTestId('archi-api-empty').textContent).toContain('留白');
    expect(groups()).toHaveLength(0);
  });

  it('应在 asset === null 时并入空态', () => {
    renderPanel({ asset: null, loading: false, error: null });

    expect(screen.getByTestId('archi-api-empty').textContent).toBe('');
  });
});

describe('ApiPanel：摘要与分组', () => {
  it('应按 categories 逐个出形状徽章', () => {
    renderPanel({ asset: asset({ categories: { class: 2, enum: 1 } }) });

    expect(shapes().map((shape) => shape.textContent)).toEqual(['class 2', 'enum 1']);
  });

  it('应按 class → function → type → reexport 的顺序分组且标题带计数', () => {
    renderPanel({
      asset: asset({
        classes: ['Runner'],
        ops: ['load', 'save'],
        types: ['Session', 'Token'],
        reexports: ['AgentInput'],
      }),
    });

    expect(groupKeys()).toEqual(['classes', 'ops', 'types', 'reexports']);
    expect(
      screen.getAllByTestId('archi-api-group-trigger').map((trigger) => trigger.textContent),
    ).toEqual(['class (1)', 'function (2)', 'type (2)', 'reexport (1)']);
  });

  it('应在某组为空时整组不渲', () => {
    renderPanel({ asset: asset({ classes: [], ops: ['load'], types: [], reexports: [] }) });

    expect(groupKeys()).toEqual(['ops']);
  });

  it('第一层不折叠：所有条目首屏直接可见', () => {
    renderPanel({
      asset: asset({ classes: ['Runner'], ops: ['load'], types: ['Session'], reexports: [] }),
    });

    expect(names().map((row) => row.getAttribute('data-name'))).toEqual([
      'Runner',
      'load',
      'Session',
    ]);
  });

  it('类型组应剔掉已在 class / reexport 组里的名字', () => {
    renderPanel({
      asset: asset({
        classes: ['Runner'],
        types: ['Runner', 'Session', 'AgentInput'],
        reexports: ['AgentInput'],
      }),
    });

    expect(namesOfGroup('types')).toEqual(['Session']);
  });

  it('组内应按依赖数倒序、同数按名字字典序', () => {
    renderPanel({
      asset: asset({ classes: [], ops: ['b', 'a', 'c'], types: [], reexports: [] }),
      incoming: [
        groupOf('App.Core', { apis: ['a'] }),
        groupOf('App.Svc', { apis: ['c'] }),
        groupOf('App.Infra', { apis: ['c'] }),
        groupOf('App.Zeta', { apis: ['b'] }),
      ],
    });

    expect(names().map((row) => row.getAttribute('data-name'))).toEqual(['c', 'a', 'b']);
  });

  it('每行应显示引用数量（零引用显「引用 0」）', () => {
    renderPanel({
      asset: asset({ classes: [], ops: ['load', 'ghost'], types: [], reexports: [] }),
      incoming: [groupOf('App.Core', { apis: ['load'] })],
    });

    expect(within(nameOf('load')!).getByTestId('archi-api-deps').textContent).toBe('引用 1');
    expect(within(nameOf('ghost')!).getByTestId('archi-api-deps').textContent).toBe('引用 0');
  });

  it('应在合并两张清单后计依赖数（同名声明的元素去重）', () => {
    renderPanel({
      asset: asset({ classes: [], ops: ['load'], types: [], reexports: [] }),
      incoming: [
        groupOf('App.Core', { apis: ['load'], types: ['load'] }),
        groupOf('App.Svc', { types: ['load'] }),
      ],
    });

    expect(within(nameOf('load')!).getByTestId('archi-api-deps').textContent).toBe('引用 2');
  });

  it('应在组内同名重复时只计一次（组内并集，不因重复名抬数）', () => {
    renderPanel({
      asset: asset({ classes: [], ops: ['a'], types: ['b'], reexports: [] }),
      incoming: [groupOf('App.Core', { apis: ['a', 'a'], types: ['b', 'b'] })],
    });

    expect(within(nameOf('a')!).getByTestId('archi-api-deps').textContent).toBe('引用 1');
    expect(within(nameOf('b')!).getByTestId('archi-api-deps').textContent).toBe('引用 1');
  });
});

describe('ApiPanel：条目抽屉', () => {
  it('应在点击条目后打开抽屉（标题为条目名、三个页签在位）', async () => {
    renderPanel();

    fireEvent.click(nameOf('load')!);

    const drawer = await screen.findByTestId('archi-api-drawer');
    expect(within(drawer).getByRole('heading', { name: 'load' })).toBeTruthy();
    const tabs = within(drawer)
      .getAllByRole('tab')
      .map((tab) => tab.textContent);
    expect(tabs).toEqual(['属性 / 签名', '类型代码', '被引用']);
  });

  it('属性页签应显示函数的入参与返回类型', async () => {
    renderPanel();

    fireEvent.click(nameOf('load')!);
    const panel = await screen.findByTestId('archi-api-drawer-attributes');
    await waitFor(() => expect(panel.textContent).toContain('(id: string) => Session'));
    expect(panel.textContent).toContain('id: string');
    expect(panel.textContent).toContain('加载会话');
  });

  it('属性页签应显示 class 的属性、构造器、方法与静态方法', async () => {
    renderPanel({ asset: asset({ classes: ['Runner'], ops: [], types: [], reexports: [] }) });

    fireEvent.click(nameOf('Runner')!);
    const panel = await screen.findByTestId('archi-api-drawer-attributes');
    await waitFor(() => expect(panel.textContent).toContain('kind: string'));
    expect(panel.textContent).toContain('(path: string) => Runner');
    expect(panel.textContent).toContain('run');
    expect(panel.textContent).toContain('open');
  });

  it('属性页签应显示类型条目形状（对象字段 / 枚举取值）', async () => {
    renderPanel({
      asset: asset({ classes: [], ops: [], types: ['Session', 'Token'], reexports: [] }),
    });

    fireEvent.click(nameOf('Session')!);
    const sessionPanel = await screen.findByTestId('archi-api-drawer-attributes');
    await waitFor(() => expect(sessionPanel.textContent).toContain('id: string'));
    expect(sessionPanel.textContent).toContain('count?: number');

    fireEvent.click(screen.getByRole('button', { name: '关闭' }));
    fireEvent.click(nameOf('Token')!);
    const tokenPanel = await screen.findByTestId('archi-api-drawer-attributes');
    const values = await within(tokenPanel).findByTestId('archi-api-drawer-values');
    expect(values.textContent).toContain('a');
    expect(values.textContent).toContain('b');
  });

  it('属性页签应经 read_file 读 schema（只读一次、路径拼 root）', async () => {
    renderPanel();

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-op');

    expect(invokeMock).toHaveBeenCalledWith('read_file', {
      path: `${ROOT}/${SCHEMA_PATH}`,
      offset: null,
      limit: null,
    });
  });

  it('类型代码页签应在切到该页签时才读生成物并抽出条目片段', async () => {
    renderPanel();

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-op');
    expect(invokeMock.mock.calls.filter(([command]) => command === 'read_file')).toHaveLength(1);

    fireEvent.click(screen.getByRole('tab', { name: '类型代码' }));
    const code = await screen.findByTestId('archi-api-drawer-code');
    expect(code.textContent).toContain('export type Load = (id: string) => Session;');
    expect(code.textContent).not.toContain('export interface Session');
    const paths = invokeMock.mock.calls
      .filter(([command]) => command === 'read_file')
      .map(([, params]) => (params as { path: string }).path);
    expect(paths).toEqual([`${ROOT}/${SCHEMA_PATH}`, `${ROOT}/${GENERATED_PATH}`]);
  });

  it('无生成物路径时片段页签应提示无生成物入口且零读取', async () => {
    renderPanel({ generatedPath: null });

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-op');
    fireEvent.click(screen.getByRole('tab', { name: '类型代码' }));

    expect(screen.getByTestId('archi-api-drawer-snippet').textContent).toContain('无生成物入口');
    expect(invokeMock.mock.calls.filter(([command]) => command === 'read_file')).toHaveLength(1);
  });

  it('被引用页签应列出声明者（短名 + title 全 FQN）并在点击时聚焦', async () => {
    const { onFocus } = renderPanel({
      incoming: [
        groupOf('App.Zeta', { apis: ['load'] }),
        groupOf('App.Auth.Core', { apis: ['load'] }),
      ],
    });

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-attributes');
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));

    const rows = screen.queryAllByTestId('archi-api-dependency');
    expect(rows.map((row) => row.textContent)).toEqual(['Core', 'Zeta']);
    expect(rows.map((row) => row.getAttribute('title'))).toEqual(['App.Auth.Core', 'App.Zeta']);

    const before = invokeMock.mock.calls.length;
    fireEvent.click(rows[0]!);
    expect(onFocus).toHaveBeenCalledTimes(1);
    expect(onFocus).toHaveBeenCalledWith('App.Auth.Core');
    // 点依赖行切聚焦零取数（invoke 计数不变）
    expect(invokeMock.mock.calls.length).toBe(before);
  });

  it('被引用页签在零声明者时应呈「无模块声明使用」', async () => {
    renderPanel({ incoming: [] });

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-attributes');
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));

    expect(screen.getByTestId('archi-api-drawer-no-deps').textContent).toBe('无模块声明使用');
  });

  it('schema 文件不存在时属性页签应显「文件不存在」且不崩', async () => {
    invokeMock.mockImplementation(() => Promise.resolve(null));
    renderPanel();

    fireEvent.click(nameOf('load')!);

    await waitFor(() =>
      expect(screen.getByTestId('archi-api-drawer-attributes').textContent).toContain('文件不存在'),
    );
  });

  it('关闭抽屉后应回到明文清单（抽屉卸载）', async () => {
    renderPanel();

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer');
    fireEvent.click(screen.getByRole('button', { name: '关闭' }));

    await waitFor(() => expect(screen.queryByTestId('archi-api-drawer')).toBeNull());
  });

  it('应在面板内点击条目后零重新取详情的 archi_module 调用', async () => {
    renderPanel();

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-op');

    const commands = invokeMock.mock.calls.map(([command]) => command);
    expect(commands.every((command) => command === 'read_file')).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// op reexport 条目：行内徽章与条目分组（DD11 / DD15 / AC-6）
// ---------------------------------------------------------------------------

const OP_REF = './Ask.schema.json#/properties/validate';
const ORCHESTRATION = 'Backend.Core.Orchestration';

const OP_SCHEMA_TEXT = JSON.stringify({
  $id: 'App.Auth.schema.json',
  title: 'App.Auth',
  $defs: {},
  properties: {
    ask_validate: { $ref: OP_REF },
  },
});

const TARGET_SCHEMA_TEXT = JSON.stringify({
  $id: 'Ask.schema.json',
  title: 'App.Auth.Ask',
  $defs: {},
  properties: {
    validate: {
      'x-function': {
        description: '校验',
        params: [{ name: 'input', schema: { type: 'string' } }],
        returns: { type: 'boolean' },
      },
    },
  },
});

/** op 指针场景的 `read_file` 分发（本元素 schema / 目标子元素 schema / 生成物）。 */
function installOpInvoke(): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command !== 'read_file') return Promise.reject(new Error(`未预期命令: ${command}`));
    const path = typeof params?.path === 'string' ? params.path : '';
    if (path.endsWith('App.Auth.schema.json')) return Promise.resolve(sliceOf(OP_SCHEMA_TEXT));
    if (path.endsWith('Ask.schema.json')) return Promise.resolve(sliceOf(TARGET_SCHEMA_TEXT));
    if (path.endsWith('index.i.ts')) return Promise.resolve(sliceOf(GENERATED_TEXT));
    return Promise.resolve(null);
  });
}

function readPaths(): string[] {
  return invokeMock.mock.calls
    .filter(([command]) => command === 'read_file')
    .map(([, params]) => (params as { path: string }).path);
}

describe('ApiPanel：op reexport 行内徽章', () => {
  it('应在零引用且有别名时呈再导出徽章（不裸显「引用 0」）', () => {
    renderPanel({
      asset: asset({
        classes: [],
        ops: ['ask_validate', 'ghost'],
        types: [],
        reexports: [],
        reexportedAs: [{ name: 'ask_validate', element: ORCHESTRATION, alias: 'ask_validate' }],
      }),
      incoming: [],
    });

    const row = nameOf('ask_validate')!;
    const badge = within(row).getByTestId('archi-api-reexport-badge');
    expect(badge.textContent).toBe(`再导出 → ${ORCHESTRATION}.ask_validate`);
    expect(row.textContent).not.toContain('引用 0');
    expect(within(nameOf('ghost')!).getByTestId('archi-api-deps').textContent).toBe('引用 0');
  });

  it('应把 op reexport 条目与 x-function 键同列进 function 组', () => {
    renderPanel({
      asset: asset({
        classes: [],
        ops: ['parse', 'ask_validate'],
        types: [],
        reexports: [],
      }),
    });

    expect(namesOfGroup('ops')).toEqual(['ask_validate', 'parse']);
    for (const row of groups()) {
      expect(row.getAttribute('data-kind')).toBe('function');
    }
  });

  it('应在 callers 非空时保留引用数与声明者清单（徽章只作补充）', () => {
    renderPanel({
      asset: asset({
        classes: [],
        ops: ['ask_validate'],
        types: [],
        reexports: [],
        reexportedAs: [{ name: 'ask_validate', element: ORCHESTRATION, alias: 'ask_validate' }],
      }),
      incoming: [groupOf('App.Core', { apis: ['ask_validate'] })],
    });

    const row = nameOf('ask_validate')!;
    expect(within(row).getByTestId('archi-api-deps').textContent).toBe('引用 1');
    expect(within(row).getByTestId('archi-api-reexport-badge').textContent).toBe(
      `再导出 → ${ORCHESTRATION}.ask_validate`,
    );
  });

  it('应按 name 精确匹配别名（大小写与前后缀不同不串行）', () => {
    renderPanel({
      asset: asset({
        classes: [],
        ops: ['load'],
        types: [],
        reexports: [],
        reexportedAs: [
          { name: 'Load', element: ORCHESTRATION, alias: 'wrongCase' },
          { name: 'load_more', element: ORCHESTRATION, alias: 'wrongSuffix' },
          { name: 'load', element: ORCHESTRATION, alias: 'ask_load' },
        ],
      }),
    });

    const badges = screen.queryAllByTestId('archi-api-reexport-badge');
    expect(badges).toHaveLength(1);
    expect(badges[0]!.textContent).toBe(`再导出 → ${ORCHESTRATION}.ask_load`);
  });

  it('应让别名不进入向计数（依赖数仍为 0）', () => {
    renderPanel({
      asset: asset({
        classes: [],
        ops: ['ask_validate'],
        types: [],
        reexports: [],
        reexportedAs: [{ name: 'ask_validate', element: ORCHESTRATION, alias: 'ask_validate' }],
      }),
      incoming: [],
    });

    expect(screen.queryAllByTestId('archi-api-deps')).toHaveLength(0);
    expect(screen.getByTestId('archi-api-reexport-badge').textContent).toContain('再导出 →');
  });
});

describe('ApiPanel：抽屉的 op 指针与再导出别名', () => {
  it('属性页签应为 function-ref 读目标 schema 并渲真签名 + 透传来源', async () => {
    installOpInvoke();
    renderPanel({
      asset: asset({ classes: [], ops: ['ask_validate'], types: [], reexports: [] }),
    });

    fireEvent.click(nameOf('ask_validate')!);
    const ref = await screen.findByTestId('archi-api-drawer-function-ref');
    await waitFor(() => expect(ref.textContent).toContain('(input: string) => boolean'));
    expect(ref.textContent).toContain(`透传自 ${OP_REF}`);
    expect(readPaths()).toContain(`${ROOT}/.dev-team/architecture/models/Ask.schema.json`);
    expect(
      readPaths().filter((path) => path.endsWith('/.dev-team/architecture/models/Ask.schema.json')),
    ).toHaveLength(1);
  });

  it('属性页签应在目标 schema 不在盘时降级为「透传引用 <target>」', async () => {
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command !== 'read_file') return Promise.reject(new Error(`未预期命令: ${command}`));
      const path = typeof params?.path === 'string' ? params.path : '';
      if (path.endsWith('App.Auth.schema.json')) return Promise.resolve(sliceOf(OP_SCHEMA_TEXT));
      return Promise.resolve(null);
    });
    renderPanel({
      asset: asset({ classes: [], ops: ['ask_validate'], types: [], reexports: [] }),
    });

    fireEvent.click(nameOf('ask_validate')!);
    const ref = await screen.findByTestId('archi-api-drawer-function-ref');
    await waitFor(() => expect(ref.textContent).toContain(`透传引用 ${OP_REF}`));
    expect(within(ref).queryByTestId('archi-api-drawer-op')).toBeNull();
  });

  it('属性页签应在目标解析不出 / 条目缺失 / x-function 缺席时降级为「透传引用 <target>」', async () => {
    const brokenTargets: [string, string][] = [
      ['非 JSON', 'not-json{{{'],
      [
        '条目缺失',
        JSON.stringify({ $defs: {}, properties: { other: { 'x-function': { params: [] } } } }),
      ],
      [
        'x-function 缺席',
        JSON.stringify({ $defs: {}, properties: { validate: { description: '只有说明' } } }),
      ],
    ];
    for (const [label, body] of brokenTargets) {
      invokeMock.mockReset();
      invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
        if (command !== 'read_file') return Promise.reject(new Error(`未预期命令: ${command}`));
        const path = typeof params?.path === 'string' ? params.path : '';
        if (path.endsWith('App.Auth.schema.json')) return Promise.resolve(sliceOf(OP_SCHEMA_TEXT));
        if (path.endsWith('Ask.schema.json')) return Promise.resolve(sliceOf(body));
        return Promise.resolve(null);
      });
      renderPanel({
        asset: asset({ classes: [], ops: ['ask_validate'], types: [], reexports: [] }),
      });

      fireEvent.click(nameOf('ask_validate')!);
      const ref = await screen.findByTestId('archi-api-drawer-function-ref');
      await waitFor(() => expect(ref.textContent, label).toContain(`透传引用 ${OP_REF}`));
      expect(within(ref).queryByTestId('archi-api-drawer-op'), label).toBeNull();
      cleanup();
    }
  });

  it('属性页签应在 $ref 形态非法（resolveRefTarget 为 null）时零 invoke 并降级', async () => {
    installOpInvoke();
    const badRef = '#/properties/validate';
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command !== 'read_file') return Promise.reject(new Error(`未预期命令: ${command}`));
      const path = typeof params?.path === 'string' ? params.path : '';
      if (path.endsWith('App.Auth.schema.json')) {
        return Promise.resolve(
          sliceOf(
            JSON.stringify({
              $defs: {},
              properties: { ask_validate: { $ref: badRef } },
            }),
          ),
        );
      }
      return Promise.resolve(null);
    });
    renderPanel({
      asset: asset({ classes: [], ops: ['ask_validate'], types: [], reexports: [] }),
    });

    fireEvent.click(nameOf('ask_validate')!);
    const ref = await screen.findByTestId('archi-api-drawer-function-ref');
    await waitFor(() => expect(ref.textContent).toContain(`透传引用 ${badRef}`));
    expect(readPaths()).toEqual([`${ROOT}/${SCHEMA_PATH}`]);
  });

  it('被引用页签应在零引用且有别名时呈别名可点跳转（零新增 invoke）', async () => {
    installOpInvoke();
    const { onFocus } = renderPanel({
      asset: asset({
        classes: [],
        ops: ['ask_validate'],
        types: [],
        reexports: [],
        reexportedAs: [{ name: 'ask_validate', element: ORCHESTRATION, alias: 'ask_validate' }],
      }),
      incoming: [],
    });

    fireEvent.click(nameOf('ask_validate')!);
    await screen.findByTestId('archi-api-drawer-attributes');
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));

    const deps = await screen.findByTestId('archi-api-drawer-deps');
    expect(deps.textContent).toContain(`无直接引用；经 ${ORCHESTRATION}.ask_validate 再导出`);
    const aliasButton = screen.getByTestId('archi-api-reexport-alias');
    const callsBefore = invokeMock.mock.calls.length;
    fireEvent.click(aliasButton);
    expect(onFocus).toHaveBeenCalledTimes(1);
    expect(onFocus).toHaveBeenCalledWith(ORCHESTRATION);
    expect(invokeMock.mock.calls.length).toBe(callsBefore);
  });

  it('被引用页签应在 callers 非空时仍呈声明者清单（别名不替换清单）', async () => {
    renderPanel({
      asset: asset({
        classes: [],
        ops: ['load'],
        types: [],
        reexports: [],
        reexportedAs: [{ name: 'load', element: ORCHESTRATION, alias: 'ask_load' }],
      }),
      incoming: [groupOf('App.Core', { apis: ['load'] })],
    });

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer-attributes');
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));

    const rows = screen.queryAllByTestId('archi-api-dependency');
    expect(rows.map((row) => row.getAttribute('title'))).toEqual(['App.Core']);
    expect(screen.queryByText(/无直接引用；经/)).toBeNull();
  });

  it('页签懒读：类型代码页签只读生成物，不再重读目标 schema', async () => {
    installOpInvoke();
    renderPanel({
      asset: asset({ classes: [], ops: ['ask_validate'], types: [], reexports: [] }),
    });

    fireEvent.click(nameOf('ask_validate')!);
    await screen.findByTestId('archi-api-drawer-function-ref');
    const targetReads = (): number =>
      readPaths().filter((path) => path.endsWith('/Ask.schema.json')).length;
    await waitFor(() => expect(targetReads()).toBe(1));

    fireEvent.click(screen.getByRole('tab', { name: '类型代码' }));
    await waitFor(() => expect(readPaths().some((path) => path.endsWith('index.i.ts'))).toBe(true));
    expect(targetReads()).toBe(1);
  });

  it('ApiPanelProps 应把 asset.reexportedAs 传给抽屉（源码自证）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/api-panel.tsx'),
      'utf8',
    );
    expect(source).toContain('reexportedAs={asset.reexportedAs}');

    const drawer = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/api-item-drawer.tsx'),
      'utf8',
    );
    expect(drawer).toContain('reexportedAs: ArchiReexportAlias[]');
    expect(drawer).toContain('data-testid="archi-api-drawer-function-ref"');
  });
});

describe('ApiPanel：挂载与 props 边界', () => {
  it('应只经 props 取数：schemaPath / generatedPath 缺席时抽屉照常开（零 invoke）', async () => {
    renderPanel({ root: null, schemaPath: null, generatedPath: null });

    fireEvent.click(nameOf('load')!);
    await screen.findByTestId('archi-api-drawer');

    expect(invokeMock).not.toHaveBeenCalled();
  });
});

describe('ApiPanel：源码自证', () => {
  it('面板本件应零 invoke / 零 effect，分组派生单点走 surfaceGroups', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/api-panel.tsx'),
      'utf8',
    );

    for (const absent of ['useEffect', 'setInterval', 'setTimeout', 'invoke(', 'commands.']) {
      expect(source.includes(absent), `api-panel.tsx 零 ${absent}`).toBe(false);
    }
    expect(source.match(/surfaceGroups\(/g) ?? []).toHaveLength(1);
    expect(source.match(/surfaceUsage\(/g) ?? []).toHaveLength(1);
    expect(source).toContain('export function ApiPanel(');
    expect(source).toContain('export interface ApiPanelProps');
  });

  it('应持有新的 testid 清单', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/api-panel.tsx'),
      'utf8',
    );

    for (const testId of [
      'archi-api-panel',
      'archi-api-summary',
      'archi-api-shape',
      'archi-api-group',
      'archi-api-group-trigger',
      'archi-api-name',
      'archi-api-deps',
      'archi-api-loading',
      'archi-api-error',
      'archi-api-empty',
    ]) {
      expect(source.includes(`data-testid="${testId}"`), `源码含 ${testId}`).toBe(true);
    }
  });
});

describe('ApiPanelProps 类型面（本变更）', () => {
  it('应以 incoming: ArchiRollupGroup[] 取代 relations（编译期断言）', () => {
    expectTypeOf<ApiPanelProps['incoming']>().toEqualTypeOf<ArchiRollupGroup[]>();
    expectTypeOf<'relations' extends keyof ApiPanelProps ? true : false>().toEqualTypeOf<false>();
  });
});
