import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type { ArchiInterfaceAsset, ArchiRollupGroup } from '@/types/generated/bindings';

import { ApiPanel, type ApiPanelProps } from './api-panel';

/**
 * `ApiPanel` 单测：四态早退（loading / error / 空 / 列表）、四组分组与组内计数、依赖数角标、
 * 再导出角标、抽屉「类型代码」页签经 `apiPath` 懒读协议、「被引用」页签的聚焦回调，以及
 * 「只经 props 取数」的边界。
 *
 * 进程边界 mock：`@tauri-apps/api/core` 的 `invoke`（只接 `read_file`）。
 */

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const ROOT = '/ws';
const FQN = 'App.Auth';
const API_PATH = 'src/auth/lib.i.rs';

function asset(overrides: Partial<ArchiInterfaceAsset> = {}): ArchiInterfaceAsset {
  return {
    path: API_PATH,
    present: true,
    bytes: 128,
    ops: ['load'],
    classes: [],
    types: ['Session'],
    reexports: [],
    abstract: '既有操作也有类型',
    reexportedAs: [],
    ...overrides,
  };
}

function groupOf(target: string, lists: { apis?: string[]; types?: string[] }): ArchiRollupGroup {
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
    apiPath: API_PATH,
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

function groupRows(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-group');
}

function rowOf(name: string): HTMLElement | undefined {
  return groupRows().find((row) => row.getAttribute('data-name') === name);
}

function counts(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-group-count');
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

/** 读组件源码（源码自证用例的取数面）。 */
function sourceOf(relativePath: string): string {
  return readFileSync(resolve(process.cwd(), relativePath), 'utf8');
}

const API_PANEL_SOURCE = 'src/views/architecture/components/dashboard/api-panel.tsx';
const DRAWER_SOURCE = 'src/views/architecture/components/dashboard/api-item-drawer.tsx';

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation((command: string) => {
    if (command === 'read_file') {
      return Promise.resolve(sliceOf('pub trait Ops {\n    fn load(&self);\n}\n'));
    }
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
});

afterEach(() => {
  cleanup();
});

describe('ApiPanel：四态早退', () => {
  it('加载且无资产时应渲「读取中」', () => {
    renderPanel({ asset: null, loading: true });
    expect(screen.getByTestId('archi-api-loading').textContent).toContain('读取中');
  });

  it('error 非空时应渲错误块', () => {
    renderPanel({ asset: null, error: '模型读不出来' });
    expect(screen.getByTestId('archi-api-error').textContent).toContain('模型读不出来');
  });

  it('四组全空时应渲空态文案（abstract 原文）', () => {
    renderPanel({
      asset: asset({
        ops: [],
        classes: [],
        types: [],
        reexports: [],
        abstract: '协议未写（i 文件不在盘）',
      }),
    });
    expect(screen.getByTestId('archi-api-empty').textContent).toBe('协议未写（i 文件不在盘）');
  });

  it('asset = null 且非加载时应渲空串', () => {
    renderPanel({ asset: null, loading: false, error: null });
    expect(screen.getByTestId('archi-api-empty').textContent).toBe('');
  });
});

describe('ApiPanel：摘要与分组', () => {
  it('应以 apiPath 入参渲染（无 schemaPath / generatedPath prop）且 archi-api-summary 在场、archi-api-shape 零命中', () => {
    renderPanel({ apiPath: API_PATH });
    expect(screen.getByTestId('archi-api-summary')).toBeTruthy();
    expect(screen.queryByTestId('archi-api-shape')).toBeNull();
    const source = sourceOf(API_PANEL_SOURCE);
    expect(source, '组件只吃单个 apiPath').toContain('apiPath');
    expect(source, '旧 schemaPath prop 零命中').not.toContain('schemaPath');
    expect(source, '旧 generatedPath prop 零命中').not.toContain('generatedPath');
  });

  it('摘要层四组计数：archi-api-summary 保留、archi-api-shape 零命中、SummaryLayer 已删', () => {
    renderPanel({ asset: asset({ classes: ['Runner'], ops: ['load'], types: ['Session'] }) });
    expect(screen.getByTestId('archi-api-summary')).toBeTruthy();
    expect(screen.queryByTestId('archi-api-shape')).toBeNull();
    const source = sourceOf(API_PANEL_SOURCE);
    expect(source, 'SummaryLayer 已删除').not.toContain('SummaryLayer');
    expect(source, '旧形状锚零命中').not.toContain('archi-api-shape');
  });

  it('旧 categories 零命中：组件源码与渲染输出均无 categories / archi-api-shape', () => {
    renderPanel();
    const html = screen.getByTestId('archi-api-panel').outerHTML;
    expect(html).not.toContain('categories');
    expect(html).not.toContain('archi-api-shape');
    const source = sourceOf(API_PANEL_SOURCE);
    expect(source).not.toContain('categories');
    expect(source).not.toContain('archi-api-shape');
  });

  it('摘要应逐组给计数徽章（class / op / type / reexport）', () => {
    renderPanel({ asset: asset({ classes: ['Runner', 'Widget'], ops: ['load'] }) });
    expect(counts().map((badge) => badge.textContent)).toEqual([
      'class 2',
      'op 1',
      'type 1',
      'reexport 0',
    ]);
  });

  it('应按 class → op → type → reexport 的顺序分组且标题带计数', () => {
    renderPanel({
      asset: asset({
        classes: ['Runner'],
        ops: ['load', 'save'],
        types: ['Session'],
        reexports: ['AgentInput'],
      }),
    });
    expect(screen.getByTestId('archi-api-panel').textContent).toContain('class (1)');
    expect(screen.getByTestId('archi-api-panel').textContent).toContain('function (2)');
    expect(screen.getByTestId('archi-api-panel').textContent).toContain('type (1)');
    expect(screen.getByTestId('archi-api-panel').textContent).toContain('reexport (1)');
    expect(groupRows().map((row) => row.getAttribute('data-name'))).toEqual([
      'Runner',
      'load',
      'save',
      'Session',
      'AgentInput',
    ]);
  });

  it('组内应按依赖数倒序（同数按名字字典序）', () => {
    renderPanel({
      asset: asset({ ops: ['alpha', 'beta'] }),
      incoming: [groupOf('App.Core', { apis: ['beta'] })],
    });
    const ops = groupRows()
      .filter((row) => row.getAttribute('data-group') === 'ops')
      .map((row) => row.getAttribute('data-name'));
    expect(ops).toEqual(['beta', 'alpha']);
  });

  it('依赖数角标应随入向反查', () => {
    renderPanel({
      asset: asset({ ops: ['load'] }),
      incoming: [groupOf('App.Core', { apis: ['load'] }), groupOf('App.Ui', { types: ['load'] })],
    });
    expect(rowOf('load')?.textContent).toContain('引用 2');
  });

  it('再导出条目应带再导出角标（名字命中 reexportedAs 时）', () => {
    renderPanel({
      asset: asset({
        ops: [],
        types: [],
        reexports: ['AgentInput'],
        reexportedAs: [{ name: 'AgentInput', element: 'App.Core.Agent', alias: 'agent_input' }],
      }),
    });
    const row = rowOf('AgentInput');
    expect(row?.textContent).toContain('再导出 → App.Core.Agent.agent_input');
  });
});

describe('ApiPanel：抽屉', () => {
  it('点条目应开抽屉（标题 = 条目名）', () => {
    renderPanel();
    fireEvent.click(rowOf('load')!);
    expect(screen.getByTestId('archi-api-drawer').textContent).toContain('load');
  });

  it('「类型代码」页签应经 apiPath 懒读协议并抽出 `pub trait Ops` 段落', async () => {
    renderPanel();
    fireEvent.click(rowOf('load')!);
    fireEvent.click(screen.getByRole('tab', { name: '类型代码' }));
    await waitFor(() => expect(screen.getByTestId('archi-api-drawer-code')).toBeTruthy());
    expect(screen.getByTestId('archi-api-drawer-code').textContent).toContain('pub trait Ops');
    const paths = invokeMock.mock.calls
      .filter(([command]) => command === 'read_file')
      .map(([, params]) => (params as { path: string }).path);
    expect(paths).toEqual([`${ROOT}/${API_PATH}`]);
  });

  it('无协议路径时应提示无在盘协议文件且零读取', async () => {
    renderPanel({ apiPath: null });
    fireEvent.click(rowOf('load')!);
    fireEvent.click(screen.getByRole('tab', { name: '类型代码' }));
    expect(screen.getByTestId('archi-api-drawer-snippet').textContent).toContain('无在盘协议文件');
    expect(invokeMock.mock.calls.filter(([command]) => command === 'read_file')).toHaveLength(0);
  });

  it('被引用页签应列出声明者并在点击时聚焦', async () => {
    const { onFocus } = renderPanel({
      incoming: [groupOf('App.Core', { apis: ['load'] })],
    });
    fireEvent.click(rowOf('load')!);
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));
    const dependency = await screen.findByTestId('archi-api-dependency');
    expect(dependency.getAttribute('title')).toBe('App.Core');
    fireEvent.click(dependency);
    expect(onFocus).toHaveBeenCalledWith('App.Core');
  });

  it('零引用且无再导出别名时被引用页签应提示无模块声明使用', async () => {
    renderPanel();
    fireEvent.click(rowOf('load')!);
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));
    expect(screen.getByTestId('archi-api-drawer-no-deps').textContent).toContain('无模块声明使用');
  });

  it('应零「属性 / 签名」页签（schema 解析面已退役）', () => {
    renderPanel();
    fireEvent.click(rowOf('load')!);
    expect(screen.getByRole('tab', { name: '类型代码' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: '被引用' })).toBeTruthy();
    expect(screen.queryByTestId('archi-api-drawer-attributes')).toBeNull();
    expect(screen.queryByRole('tab', { name: '属性 / 签名' })).toBeNull();
  });

  it('抽屉两页签在位：类型代码与被引用齐备，属性 / 签名页签零命中', () => {
    renderPanel();
    fireEvent.click(rowOf('load')!);
    expect(screen.getByRole('tab', { name: '类型代码' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: '被引用' })).toBeTruthy();
    expect(screen.queryByTestId('archi-api-drawer-attributes')).toBeNull();
  });

  it('协议读取失败时应呈错误文本且不崩溃（抽屉照常可辨）', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'read_file') return Promise.reject(new Error('读取失败：无权限'));
      return Promise.reject(new Error(`未预期命令: ${command}`));
    });
    renderPanel();
    fireEvent.click(rowOf('load')!);
    fireEvent.click(screen.getByRole('tab', { name: '类型代码' }));
    await waitFor(() =>
      expect(screen.getByTestId('archi-api-drawer-snippet').textContent).toContain(
        '读取失败：无权限',
      ),
    );
    expect(screen.getByTestId('archi-api-drawer')).toBeTruthy();
  });

  it('interface-detail 依赖清零：抽屉源码零导入且 interface-detail.ts 已删除', () => {
    const drawer = sourceOf(DRAWER_SOURCE);
    expect(drawer).not.toContain('interface-detail');
    expect(
      existsSync(resolve(process.cwd(), 'src/views/architecture/lib/interface-detail.ts')),
      'interface-detail.ts 整件删除',
    ).toBe(false);
  });
});

describe('ApiPanel：props 边界', () => {
  it('应只经 props 取数：root 与 apiPath 皆 null 时抽屉照常开且零 invoke', async () => {
    renderPanel({ root: null, apiPath: null });
    fireEvent.click(rowOf('load')!);
    expect(screen.getByTestId('archi-api-drawer')).toBeTruthy();
    expect(invokeMock).not.toHaveBeenCalled();
  });
});
