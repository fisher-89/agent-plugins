import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type { ArchiInterfaceAsset, ArchiRelation } from '@/types/generated/bindings';

import { ApiPanel, type ApiPanelProps } from './api-panel';

/**
 * `ApiPanel` 单测：四态早退的固定判序、四层渐进展开（摘要 → 组 → 名字 → 模块清单）、
 * 入向反查的查表落地（`ops` 查 `apis`，`types` / `reexports` 查 `types`）与零第二份过滤、
 * 以及「全流程零 invoke」的反向锚。
 *
 * 按 props 直挂（零图 / 零漂移装置）：`Collapsible` / `Badge` / `ScrollArea` 与
 * `surfaceUsage` 全部真实渲染与真实派生 —— 替身会让「缺省折叠」「角标与清单同源」
 * 「透传查哪张表」三处失去判据。进程边界只替 `invoke`，仅作调用计数断言。
 *
 * 查询锚一律取 spec 逐字给出的 testid（`archi-api-*`）与 `data-group` / `data-name`。
 */

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const FQN = 'App.Auth';

/**
 * 八字段接口资产夹具：**缺省即正常态**——在盘 + 三组各一项 + 形状非空 + 体量非零。
 *
 * `overrides` 逐字段叠加（基座铺底、只改所写字段），故摘要层 / 组层 / 名字行用例只需
 * 覆写所测字段，三组不会被顺带清空。需要落空态（`asset === null` 或三组全空）的用例
 * MUST 显式写出 `ops: []` / `types: []` / `reexports: []`——`present: false` 单独
 * 不足以落空态。
 */
function asset(overrides: Partial<ArchiInterfaceAsset> = {}): ArchiInterfaceAsset {
  return {
    path: '.dev-team/architecture/models/App.Auth.schema.json',
    present: true,
    bytes: 1024,
    ops: ['load'],
    types: ['Session'],
    reexports: ['AgentInput'],
    categories: { class: 2, enum: 1 },
    abstract: '接口面：一个操作、一个类型、一个透传',
    ...overrides,
  };
}

/** 七字段关系夹具（两张清单按需补齐）。 */
function relation(
  from: string,
  to: string,
  lists: { apis?: string[]; types?: string[] } = {},
): ArchiRelation {
  return {
    from,
    to,
    description: null,
    mark: 'none',
    reason: null,
    apis: lists.apis ?? [],
    types: lists.types ?? [],
  };
}

function renderPanel(overrides: Partial<ApiPanelProps> = {}, onFocus = vi.fn()) {
  const base: ApiPanelProps = {
    asset: asset(),
    loading: false,
    error: null,
    relations: [],
    fqn: FQN,
    onFocus,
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

function panelText(): string {
  return screen.getByTestId('archi-api-panel').textContent ?? '';
}

function groups(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-group');
}

function groupKeys(): (string | null)[] {
  return groups().map((group) => group.getAttribute('data-group'));
}

function groupOf(key: string): HTMLElement {
  const found = groups().find((group) => group.getAttribute('data-group') === key);
  if (found === undefined) throw new Error(`组 ${key} 未渲染`);
  return found;
}

function triggerOf(key: string): HTMLElement {
  return within(groupOf(key)).getByTestId('archi-api-group-trigger');
}

function groupTitle(key: string): string {
  return triggerOf(key).textContent ?? '';
}

function openGroup(key: string): void {
  fireEvent.click(triggerOf(key));
}

function names(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-name');
}

function nameOf(name: string): HTMLElement | undefined {
  return names().find((row) => row.getAttribute('data-name') === name);
}

function dependencies(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-dependency');
}

function shapes(): HTMLElement[] {
  return screen.queryAllByTestId('archi-api-shape');
}

function summaryText(): string {
  return screen.getByTestId('archi-api-summary').textContent ?? '';
}

beforeEach(() => {
  invokeMock.mockReset();
});

afterEach(() => {
  cleanup();
});

// ---------------------------------------------------------------------------
// 四态早退（判序固定）
// ---------------------------------------------------------------------------

describe('ApiPanel：四态早退', () => {
  it('应在取数中只渲「读取中」占位（零摘要、零组、零空态）', () => {
    renderPanel({ loading: true, asset: null });

    expect(screen.getByTestId('archi-api-panel')).toBeTruthy();
    expect(screen.getByTestId('archi-api-loading').textContent).toContain('读取中');
    expect(screen.queryByTestId('archi-api-summary')).toBeNull();
    expect(groups()).toHaveLength(0);
    expect(screen.queryByTestId('archi-api-empty')).toBeNull();
  });

  it('应在取数中与错误并存时仍只渲「读取中」（loading && asset === null 先判）', () => {
    renderPanel({ loading: true, asset: null, error: 'archi_module 失败' });

    expect(screen.getByTestId('archi-api-loading').textContent).toContain('读取中');
    expect(screen.queryByTestId('archi-api-error')).toBeNull();
    expect(screen.queryByTestId('archi-api-empty')).toBeNull();
  });

  it('应在重取（loading 为真但资产已落定）时照常渲四层且零「读取中」', () => {
    renderPanel({ loading: true, asset: asset() });

    expect(screen.queryByTestId('archi-api-loading')).toBeNull();
    expect(screen.getByTestId('archi-api-summary')).toBeTruthy();
    expect(groupKeys()).toEqual(['ops', 'types', 'reexports']);
  });

  it('应在取数失败时只落错误块并逐字回显错误原文（零组、零空态）', () => {
    const error = 'archi_module 失败：C:\\x 不存在';
    renderPanel({ error, loading: false, asset: null });

    const block = screen.getByTestId('archi-api-error');
    expect(block.textContent).toBe(error);
    expect(groups()).toHaveLength(0);
    expect(screen.queryByTestId('archi-api-loading')).toBeNull();
    expect(screen.queryByTestId('archi-api-empty')).toBeNull();
  });

  it('应在错误与三组全空并存时落错误面（失败不静默成「留白」）', () => {
    renderPanel({
      error: 'archi_module 失败',
      asset: asset({ ops: [], types: [], reexports: [] }),
    });

    expect(screen.getByTestId('archi-api-error')).toBeTruthy();
    expect(screen.queryByTestId('archi-api-empty')).toBeNull();
  });

  it('应在 schema 不在盘时只渲空态且文本逐字等于 abstract', () => {
    const abstract = '接口未写（`.schema.json` 不在盘）';
    renderPanel({
      asset: asset({
        present: false,
        bytes: 0,
        path: null,
        abstract,
        ops: [],
        types: [],
        reexports: [],
      }),
    });

    expect(screen.getByTestId('archi-api-empty').textContent).toBe(abstract);
    expect(groups()).toHaveLength(0);
    expect(shapes()).toHaveLength(0);
    expect(names()).toHaveLength(0);
    expect(screen.queryByTestId('archi-api-summary')).toBeNull();
  });

  it('应在在盘但三组全空（留白）时渲同一空态 testid', () => {
    const abstract = '接口面留白（schema 在盘且无 op / 无类型）';
    renderPanel({
      asset: asset({ present: true, abstract, ops: [], types: [], reexports: [] }),
    });

    expect(screen.getByTestId('archi-api-empty').textContent).toBe(abstract);
    expect(groups()).toHaveLength(0);
    expect(shapes()).toHaveLength(0);
  });

  it('应在在盘但三组全空（不可解析）时与「留白」同结构、仅文本不同', () => {
    const blank = snapshotOf(
      asset({
        present: true,
        abstract: '接口面留白（schema 在盘且无 op / 无类型）',
        ops: [],
        types: [],
        reexports: [],
      }),
    );
    const broken = snapshotOf(
      asset({
        present: true,
        abstract: '接口文件不可解析（第 3 行）',
        ops: [],
        types: [],
        reexports: [],
      }),
    );

    expect(blank.emptyCount).toBe(1);
    expect(broken.emptyCount).toBe(1);
    // 两态 testid 集合逐字相等 ⇒ 结构差异为零（单一 if 合流的副作用面）
    expect(blank.testIds).toEqual(broken.testIds);
    for (const state of [blank, broken]) {
      expect(state.groupCount).toBe(0);
      expect(state.shapeCount).toBe(0);
      expect(state.buttonsInEmpty).toBe(0);
      expect(state.svgCount).toBe(0);
      expect(state.nameCount).toBe(0);
    }
    // 判别只由后端 abstract 文案承载
    expect(blank.emptyText).not.toBe(broken.emptyText);
  });

  it('应在 asset === null 且非取数中非错误时并入空态（文本为空串、零组）', () => {
    renderPanel({ asset: null, loading: false, error: null });

    expect(screen.getByTestId('archi-api-empty').textContent).toBe('');
    expect(groups()).toHaveLength(0);
    expect(screen.queryByTestId('archi-api-loading')).toBeNull();
    expect(screen.queryByTestId('archi-api-error')).toBeNull();
  });
});

/** 渲染一态并取其结构读数（返回前 cleanup，便于两态对照）。 */
function snapshotOf(payload: ArchiInterfaceAsset): {
  testIds: string[];
  emptyCount: number;
  emptyText: string;
  groupCount: number;
  nameCount: number;
  shapeCount: number;
  buttonsInEmpty: number;
  svgCount: number;
} {
  renderPanel({ asset: payload });
  const empty = screen.getByTestId('archi-api-empty');
  const snapshot = {
    testIds: Array.from(document.querySelectorAll('[data-testid]'))
      .map((element) => element.getAttribute('data-testid') ?? '')
      .sort(),
    emptyCount: screen.queryAllByTestId('archi-api-empty').length,
    emptyText: empty.textContent ?? '',
    groupCount: groups().length,
    nameCount: names().length,
    shapeCount: shapes().length,
    buttonsInEmpty: within(empty).queryAllByRole('button').length,
    svgCount: empty.querySelectorAll('svg').length,
  };
  cleanup();
  return snapshot;
}

// ---------------------------------------------------------------------------
// 第 0 层摘要
// ---------------------------------------------------------------------------

describe('ApiPanel：摘要层', () => {
  it('应在正常态常显摘要（abstract 全文 + path 原文 + 分隔点 + 体量）', () => {
    const payload = asset({ path: 'models/App.Auth.schema.json', bytes: 2048 });
    renderPanel({ asset: payload });

    expect(screen.getByTestId('archi-api-summary')).toBeTruthy();
    expect(summaryText()).toContain(payload.abstract);
    expect(summaryText()).toContain(payload.path ?? '');
    expect(summaryText()).toContain('·');
    expect(summaryText()).toContain('2048 B');
  });

  it('应在 path === null 时只渲体量（零分隔点、零占位字面量）', () => {
    renderPanel({ asset: asset({ path: null, bytes: 12345 }) });

    expect(summaryText()).toContain('12345 B');
    expect(summaryText()).not.toContain('·');
    expect(summaryText()).not.toContain('null');
    expect(summaryText()).not.toContain('—');
  });

  it('应在体量大数下原样出字节数（不换算 KiB / MB / kB）', () => {
    renderPanel({ asset: asset({ bytes: 12345678 }) });

    expect(summaryText()).toContain('12345678 B');
    for (const unit of ['KiB', 'MB', 'kB', 'MiB']) {
      expect(summaryText()).not.toContain(unit);
    }
  });

  it('应在体量为 0 与 32 位上限时逐字符照出（不隐藏、不科学计数）', () => {
    renderPanel({ asset: asset({ bytes: 0 }) });
    expect(summaryText()).toContain('0 B');

    cleanup();
    renderPanel({ asset: asset({ bytes: 4294967295 }) });
    expect(summaryText()).toContain('4294967295 B');
    expect(summaryText()).not.toContain('e+');
    expect(summaryText()).not.toContain('E+');
  });

  it('应按 categories 逐个出形状徽章（形状名 + 条数）', () => {
    renderPanel({ asset: asset({ categories: { class: 2, enum: 1, object: 2 } }) });

    expect(shapes().map((shape) => shape.textContent)).toEqual(['class 2', 'enum 1', 'object 2']);
  });

  it('应保持 categories 插入序（前端零二次排序）', () => {
    renderPanel({ asset: asset({ categories: { variant: 1, class: 2, enum: 3 } }) });

    expect(shapes().map((shape) => shape.textContent)).toEqual(['variant 1', 'class 2', 'enum 3']);
  });

  it('应在 categories = {} 时零徽章（不补「无形状」占位，摘要三项照渲）', () => {
    renderPanel({ asset: asset({ categories: {} }) });

    expect(shapes()).toHaveLength(0);
    expect(summaryText()).toContain('接口面：一个操作、一个类型、一个透传');
    expect(summaryText()).toContain('.schema.json');
    expect(summaryText()).toContain('1024 B');
  });

  it('应在超长 path（>1000 字符）下摘要内逐字完整（零截断、零省略号）', () => {
    const path = `${'models/'.repeat(200)}App.Auth.schema.json`;
    expect(path.length).toBeGreaterThan(1000);
    renderPanel({ asset: asset({ path, bytes: 7 }) });

    expect(summaryText()).toContain(path);
    expect(summaryText()).not.toContain('…');
    expect(summaryText()).not.toContain('...');
  });
});

// ---------------------------------------------------------------------------
// 第 1 层：三组与计数 / 缺省折叠
// ---------------------------------------------------------------------------

describe('ApiPanel：组层', () => {
  it('应按 操作 → 类型 → 透传 的顺序渲三组且标题带计数', () => {
    renderPanel({
      asset: asset({
        ops: ['a', 'b', 'c'],
        types: ['T1', 'T2', 'T3', 'T4', 'T5'],
        reexports: ['R1', 'R2'],
      }),
    });

    expect(groupKeys()).toEqual(['ops', 'types', 'reexports']);
    expect([groupTitle('ops'), groupTitle('types'), groupTitle('reexports')]).toEqual([
      '操作 (3)',
      '类型 (5)',
      '透传 (2)',
    ]);
  });

  it('应在某组为空时整组不渲（零「(0)」文本、零空组占位）', () => {
    renderPanel({ asset: asset({ ops: ['load'], types: [], reexports: [] }) });

    expect(groups()).toHaveLength(1);
    expect(groupKeys()).toEqual(['ops']);
    expect(panelText()).not.toContain('类型 (0)');
    expect(panelText()).not.toContain('透传 (0)');
  });

  it('应在首屏缺省折叠（名字行零挂载，仅摘要与三个计数）', () => {
    renderPanel({
      asset: asset({
        ops: Array.from({ length: 30 }, (_, index) => `op${String(index).padStart(2, '0')}`),
      }),
    });

    expect(names()).toHaveLength(0);
    expect(groupTitle('ops')).toBe('操作 (30)');
    expect(screen.getByTestId('archi-api-summary')).toBeTruthy();
  });

  it('应在点开组后按载荷原序出名字行（前端零排序）', () => {
    const ops = ['save', 'load', 'update'];
    renderPanel({ asset: asset({ ops }) });

    openGroup('ops');

    expect(names()).toHaveLength(ops.length);
    expect(names().map((row) => row.getAttribute('data-name'))).toEqual(ops);
    expect(groupTitle('ops')).toBe('操作 (3)');
  });

  it('应在组的两级折叠往返后名字行逐字不变（幂等）', () => {
    const ops = ['save', 'load', 'update'];
    renderPanel({ asset: asset({ ops }) });

    openGroup('ops');
    const first = names().map((row) => row.getAttribute('data-name'));
    openGroup('ops');
    expect(names()).toHaveLength(0);
    openGroup('ops');

    expect(names().map((row) => row.getAttribute('data-name'))).toEqual(first);
  });
});

// ---------------------------------------------------------------------------
// 第 2 / 3 层：名字行（角标 + 模块清单）与查表落地
// ---------------------------------------------------------------------------

describe('ApiPanel：名字行与模块清单', () => {
  it('应在组展开后即显依赖角标（名字行未展开也可判）', () => {
    renderPanel({
      asset: asset({ ops: ['load'] }),
      relations: [
        relation('App.Core', FQN, { apis: ['load'] }),
        relation('App.Svc', FQN, { apis: ['load'] }),
      ],
    });

    openGroup('ops');

    expect(nameOf('load')?.textContent ?? '').toContain('依赖 2');
    expect(dependencies()).toHaveLength(0);
  });

  it('应在零声明者时呈「无模块声明使用」且页内零「依赖 0」', () => {
    renderPanel({ asset: asset({ ops: ['ghost'] }), relations: [] });

    openGroup('ops');

    expect(nameOf('ghost')?.textContent ?? '').toContain('无模块声明使用');
    expect(panelText()).not.toContain('依赖 0');
  });

  it('应在零声明者行点击后仍零展开入口（静态行，不成空块）', () => {
    renderPanel({ asset: asset({ ops: ['ghost'] }), relations: [] });
    openGroup('ops');
    const row = nameOf('ghost')!;

    expect(within(row).queryAllByRole('button')).toHaveLength(0);
    fireEvent.click(row);

    expect(dependencies()).toHaveLength(0);
    expect(within(row).queryAllByRole('button')).toHaveLength(0);
  });

  it('应让角标与清单同源（去重后的声明者数，非关系条数）', () => {
    renderPanel({
      asset: asset({ ops: ['load'] }),
      relations: [
        relation('App.Core', FQN, { apis: ['load', 'load'] }),
        relation('App.Svc', FQN, { apis: ['load'] }),
        relation('App.Infra', FQN, { apis: ['load'] }),
      ],
    });
    openGroup('ops');

    expect(nameOf('load')?.textContent ?? '').toContain('依赖 3');
    fireEvent.click(nameOf('load')!);
    expect(dependencies()).toHaveLength(3);
  });

  it('应在点名字行后展开模块清单（短名文案 + title 全 FQN）', () => {
    renderPanel({
      asset: asset({ types: ['Session'] }),
      relations: [
        relation('App.Zeta', FQN, { types: ['Session'] }),
        relation('App.Core', FQN, { types: ['Session'] }),
      ],
    });
    openGroup('types');
    fireEvent.click(nameOf('Session')!);

    const rows = dependencies();
    expect(rows.map((row) => row.textContent)).toEqual(['Core', 'Zeta']);
    expect(rows.map((row) => row.getAttribute('title'))).toEqual(['App.Core', 'App.Zeta']);
  });

  it('应按短名收窄语义出模块行（同前缀取剩余段，零公共前缀给全 FQN）', () => {
    renderPanel({
      asset: asset({ ops: ['load'] }),
      relations: [
        relation('App.Auth.Token', FQN, { apis: ['load'] }),
        relation('Other.Svc', FQN, { apis: ['load'] }),
      ],
    });
    openGroup('ops');
    fireEvent.click(nameOf('load')!);

    expect(dependencies().map((row) => row.textContent)).toEqual(['Token', 'Other.Svc']);
    expect(dependencies().map((row) => row.getAttribute('title'))).toEqual([
      'App.Auth.Token',
      'Other.Svc',
    ]);
  });

  it('应按反查清单（字典序）呈现模块行（不保留声明输入序）', () => {
    renderPanel({
      asset: asset({ types: ['Session'] }),
      relations: [
        relation('App.Zeta', FQN, { types: ['Session'] }),
        relation('App.Core', FQN, { types: ['Session'] }),
      ],
    });
    openGroup('types');
    fireEvent.click(nameOf('Session')!);

    expect(dependencies().map((row) => row.getAttribute('title'))).toEqual([
      'App.Core',
      'App.Zeta',
    ]);
  });

  it('应在点模块行时恰触发一次聚焦切换（入参为该声明者全 FQN）', () => {
    const { onFocus } = renderPanel({
      asset: asset({ types: ['Session'] }),
      relations: [relation('App.Core', FQN, { types: ['Session'] })],
    });
    openGroup('types');
    fireEvent.click(nameOf('Session')!);

    fireEvent.click(dependencies()[0]!);

    expect(onFocus).toHaveBeenCalledTimes(1);
    expect(onFocus).toHaveBeenCalledWith('App.Core');
  });
});

describe('ApiPanel：查表落地（按名字合并两张清单）', () => {
  it('应让透传键查 types 表（关系以 types 声明即命中）', () => {
    renderPanel({
      asset: asset({ ops: [], types: [], reexports: ['AgentInput'] }),
      relations: [relation('App.Core', FQN, { types: ['AgentInput'] })],
    });
    openGroup('reexports');

    expect(nameOf('AgentInput')?.textContent ?? '').toContain('依赖 1');
    fireEvent.click(nameOf('AgentInput')!);
    expect(dependencies()).toHaveLength(1);
  });

  it('透传键按名字合并查找：关系声明在 apis 也命中', () => {
    renderPanel({
      asset: asset({ ops: [], types: [], reexports: ['X'] }),
      relations: [relation('App.Core', FQN, { apis: ['X'] })],
    });
    openGroup('reexports');

    expect(nameOf('X')?.textContent ?? '').toContain('依赖 1');
  });

  it('操作键按名字合并查找：关系声明在 types 也命中', () => {
    renderPanel({
      asset: asset({ ops: ['load'], types: [], reexports: [] }),
      relations: [relation('App.Core', FQN, { types: ['load'] })],
    });
    openGroup('ops');

    expect(nameOf('load')?.textContent ?? '').toContain('依赖 1');
  });

  it('同名跨两张清单命同一声明者时只计一次', () => {
    renderPanel({
      asset: asset({ ops: ['load'], types: [], reexports: [] }),
      relations: [relation('App.Core', FQN, { apis: ['load'], types: ['load'] })],
    });
    openGroup('ops');

    expect(nameOf('load')?.textContent ?? '').toContain('依赖 1');
  });
});

// ---------------------------------------------------------------------------
// 入参面 / 范围边界 / 零取数
// ---------------------------------------------------------------------------

describe('ApiPanel：入参面与范围边界', () => {
  it('应在越界态不可分叉：正常载荷照渲三组，入参面无 api / findings / resolvedEntry', () => {
    renderPanel({ asset: asset({ ops: ['load'], types: ['Session'], reexports: ['AgentInput'] }) });

    expect(groupKeys()).toEqual(['ops', 'types', 'reexports']);
    expect(panelText()).not.toContain('无接口面');
    expect(screen.queryByTestId('archi-api-empty')).toBeNull();

    // 入参面自证：拿不到 `api.status` / 判据 / 入口解析 / 条目清单
    const source = sourceOf('src/views/architecture/components/dashboard/api-panel.tsx');
    const start = source.indexOf('export interface ApiPanelProps {');
    const block = source.slice(start, source.indexOf('\n}', start));
    for (const absent of ['findings', 'resolvedEntry', 'entries', 'api:']) {
      expect(block.includes(absent), `ApiPanelProps 零 ${absent}`).toBe(false);
    }
    for (const field of ['asset', 'loading', 'error', 'relations', 'fqn', 'onFocus']) {
      expect(block.includes(`${field}:`), `ApiPanelProps 含 ${field}`).toBe(true);
    }
  });

  it('应零「入口」第四组（组取值 ⊆ ops / types / reexports，组数 ≤ 3）', () => {
    renderPanel({ asset: asset({ ops: ['load'], types: ['Session'], reexports: ['AgentInput'] }) });

    expect(groups().length).toBeLessThanOrEqual(3);
    for (const key of groupKeys()) {
      expect(['ops', 'types', 'reexports']).toContain(key);
    }
    expect(panelText()).not.toContain('入口');
  });

  it('应在四态切换与三级展开的全流程中零 invoke', () => {
    const { rerender } = renderPanel({ asset: null, loading: true });
    expect(screen.getByTestId('archi-api-loading')).toBeTruthy();

    rerender({ loading: false, error: 'archi_module 失败' });
    expect(screen.getByTestId('archi-api-error')).toBeTruthy();

    rerender({
      error: null,
      asset: asset({ ops: ['load'], types: ['Session'] }),
      relations: [relation('App.Core', FQN, { apis: ['load'], types: ['Session'] })],
    });
    openGroup('ops');
    fireEvent.click(nameOf('load')!);
    fireEvent.click(dependencies()[0]!);

    rerender({
      asset: asset({
        present: false,
        abstract: '接口未写（`.schema.json` 不在盘）',
        ops: [],
        types: [],
        reexports: [],
      }),
    });
    expect(screen.getByTestId('archi-api-empty')).toBeTruthy();

    expect(invokeMock).not.toHaveBeenCalled();
  });
});

// ---------------------------------------------------------------------------
// 源码自证（零 effect / 零 invoke / 单点派生 / testid 全清单）
// ---------------------------------------------------------------------------

describe('ApiPanel：源码自证', () => {
  it('应零 effect / 零定时器 / 零 invoke，且 surfaceUsage 与 useMemo 各一处（零第二份过滤）', () => {
    const source = sourceOf('src/views/architecture/components/dashboard/api-panel.tsx');

    for (const absent of ['useEffect', 'setInterval', 'setTimeout', 'invoke(', 'commands.']) {
      expect(source.includes(absent), `api-panel.tsx 零 ${absent}`).toBe(false);
    }
    expect(source.match(/surfaceUsage\(/g) ?? []).toHaveLength(1);
    expect(source.match(/useMemo\(/g) ?? []).toHaveLength(1);
    expect(source.includes('relations.filter(')).toBe(false);
    expect(source.match(/^export /gm) ?? []).toHaveLength(2);
    expect(source).toContain('export function ApiPanel(');
    expect(source).toContain('export interface ApiPanelProps');
  });

  it('应逐字持有十枚 testid 与 data-group / data-name 三取值', () => {
    const source = sourceOf('src/views/architecture/components/dashboard/api-panel.tsx');

    for (const testId of [
      'archi-api-panel',
      'archi-api-summary',
      'archi-api-shape',
      'archi-api-group',
      'archi-api-group-trigger',
      'archi-api-name',
      'archi-api-dependency',
      'archi-api-loading',
      'archi-api-error',
      'archi-api-empty',
    ]) {
      expect(source.includes(`data-testid="${testId}"`), `源码含 ${testId}`).toBe(true);
    }
    for (const key of ["'ops'", "'types'", "'reexports'"]) {
      expect(source.includes(key), `源码含组键 ${key}`).toBe(true);
    }
    expect(source.includes('data-group={group.key}')).toBe(true);
    expect(source.includes('data-name={name}')).toBe(true);
  });
});

/** 真实源文件全文（vitest 以包根为 cwd，`src/**` 为稳定相对面）。 */
function sourceOf(relative: string): string {
  return readFileSync(resolve(process.cwd(), relative), 'utf8');
}

// ---------------------------------------------------------------------------
// 夹具口径自证（正常态基座 = 三组非空；落空态显式三组全空）
// ---------------------------------------------------------------------------

describe('ApiPanel：夹具口径', () => {
  /** 本测试文件自身的真实源全文（夹具口径回退即判红）。 */
  function selfSource(): string {
    return sourceOf('src/views/architecture/components/dashboard/api-panel.test.tsx');
  }

  it('应让缺省夹具即正常态，并让落空态的用例显式写出三组空数组', () => {
    const own = selfSource();
    const start = own.indexOf('function asset(');
    const body = own.slice(start, own.indexOf('\n}', start));

    expect(body).toContain('present: true');
    for (const group of ["ops: ['load']", "types: ['Session']", "reexports: ['AgentInput']"]) {
      expect(body.includes(group), `asset() 缺省含 ${group}`).toBe(true);
    }
    expect(body).toContain('bytes: 1024');
    expect(body).toContain('categories: {');
    expect(body.includes('ops: []'), 'asset() 缺省不清空三组').toBe(false);

    // 判序② / 不在盘 / 留白 / 不可解析（两态各一次）/「零取数」末拍
    const explicit = own.match(/ops: \[\],\s*types: \[\],\s*reexports: \[\]/g) ?? [];
    expect(explicit.length).toBeGreaterThanOrEqual(5);
  });
});
