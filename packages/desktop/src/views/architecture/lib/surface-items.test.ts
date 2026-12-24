import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import type { ArchiInterfaceAsset, ArchiRollupGroup } from '@/types/generated/bindings';

import { surfaceGroups } from './surface-items';
import { surfaceUsage } from './surface-usage';

function asset(overrides: Partial<ArchiInterfaceAsset> = {}): ArchiInterfaceAsset {
  return {
    path: null,
    present: true,
    bytes: 1,
    ops: [],
    classes: [],
    types: [],
    reexports: [],
    abstract: '',
    reexportedAs: [],
    ...overrides,
  };
}

/** 入向汇总组夹具（组 `target` 即声明者；组内清单已并集去重）。 */
function groupOf(target: string, lists: { apis?: string[]; types?: string[] }): ArchiRollupGroup {
  return {
    target,
    description: `[${target} -> App.Auth]\n`,
    apis: lists.apis ?? [],
    types: lists.types ?? [],
    edges: [{ from: target, to: 'App.Auth' }],
  };
}

describe('surfaceGroups：组序与过滤', () => {
  it('应按 class → function → type → reexport 固定序输出且空组缺席', () => {
    const groups = surfaceGroups(
      asset({
        classes: ['Runner'],
        ops: ['load'],
        types: ['Session'],
        reexports: ['AgentInput'],
      }),
      surfaceUsage([]),
    );
    expect(groups.map((group) => group.key)).toEqual(['classes', 'ops', 'types', 'reexports']);
    expect(groups.map((group) => group.label)).toEqual(['class', 'function', 'type', 'reexport']);
  });

  it('类型组应剔掉 class 与 reexport 名字并去重', () => {
    const groups = surfaceGroups(
      asset({
        classes: ['Runner'],
        types: ['Runner', 'Session', 'Session', 'AgentInput'],
        reexports: ['AgentInput'],
      }),
      surfaceUsage([]),
    );
    const types = groups.find((group) => group.key === 'types');
    expect(types?.items.map((item) => item.name)).toEqual(['Session']);
  });

  it('空资产应返回空数组', () => {
    expect(surfaceGroups(asset(), surfaceUsage([]))).toEqual([]);
  });
});

describe('surfaceGroups：依赖数排序', () => {
  it('应按依赖数倒序、同数按名字字典序', () => {
    const usage = surfaceUsage([
      groupOf('App.Zeta', { apis: ['a'] }),
      groupOf('App.Core', { apis: ['c'] }),
      groupOf('App.Infra', { apis: ['c'] }),
      groupOf('App.Other', { apis: ['b'] }),
    ]);
    const groups = surfaceGroups(asset({ ops: ['a', 'b', 'c'], types: ['t1', 't2'] }), usage);
    expect(groups[0]?.items.map((item) => item.name)).toEqual(['c', 'a', 'b']);
    expect(groups[0]?.items.map((item) => item.callers.length)).toEqual([2, 1, 1]);
    // 无依赖类型按名字字典序
    expect(groups[1]?.items.map((item) => item.name)).toEqual(['t1', 't2']);
  });

  it('应合并 apis / types 两张清单计数且按元素去重', () => {
    const usage = surfaceUsage([
      groupOf('App.Core', { apis: ['load'], types: ['load'] }),
      groupOf('App.Core', { types: ['load'] }),
      groupOf('App.Svc', { types: ['load'] }),
    ]);
    const groups = surfaceGroups(asset({ ops: ['load'] }), usage);
    expect(groups[0]?.items[0]?.callers).toEqual(['App.Core', 'App.Svc']);
  });
});

describe('surfaceGroups：op reexport 键自动入 function 组', () => {
  it('应把 op reexport 键与 x-function 键同列进 ops 组（四组键序不变）', () => {
    const groups = surfaceGroups(
      asset({
        classes: ['Runner'],
        ops: ['parse', 'ask_validate'],
        types: ['Session'],
        reexports: ['AgentInput'],
      }),
      surfaceUsage([]),
    );
    expect(groups.map((group) => group.key)).toEqual(['classes', 'ops', 'types', 'reexports']);
    const ops = groups.find((group) => group.key === 'ops');
    expect(ops?.items.map((item) => item.name)).toEqual(['ask_validate', 'parse']);
    expect(ops?.items.map((item) => item.kind)).toEqual(['function', 'function']);
  });
});

describe('surfaceGroups：协议声明集四数组与 categories 退役', () => {
  it('单数组有值应仅输出该组（四组互不扩张）', () => {
    const groups = surfaceGroups(asset({ types: ['Session'] }), surfaceUsage([]));
    expect(groups.map((group) => group.key)).toEqual(['types']);
    expect(groups[0]?.items.map((item) => item.name)).toEqual(['Session']);
  });

  it('categories 删除：输入对象无该字段仍正常工作，源码零读取', () => {
    const assetWithoutCategories = asset({ ops: ['load'] });
    expect('categories' in assetWithoutCategories).toBe(false);
    expect(
      surfaceGroups(assetWithoutCategories, surfaceUsage([])).map((group) => group.key),
    ).toEqual(['ops']);

    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/surface-items.ts'),
      'utf8',
    );
    expect(source).not.toContain('categories');
  });
});
