import { describe, expect, it } from 'vite-plus/test';

import type { ArchiInterfaceAsset, ArchiRelation } from '@/types/generated/bindings';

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
    categories: {},
    abstract: '',
    reexportedAs: [],
    ...overrides,
  };
}

function relation(from: string, to: string, lists: { apis?: string[]; types?: string[] }) {
  const value: ArchiRelation = {
    from,
    to,
    description: null,
    mark: 'none',
    reason: null,
    apis: lists.apis ?? [],
    types: lists.types ?? [],
  };
  return value;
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
      surfaceUsage([], 'App.Auth'),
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
      surfaceUsage([], 'App.Auth'),
    );
    const types = groups.find((group) => group.key === 'types');
    expect(types?.items.map((item) => item.name)).toEqual(['Session']);
  });

  it('空资产应返回空数组', () => {
    expect(surfaceGroups(asset(), surfaceUsage([], 'App.Auth'))).toEqual([]);
  });
});

describe('surfaceGroups：依赖数排序', () => {
  it('应按依赖数倒序、同数按名字字典序', () => {
    const usage = surfaceUsage(
      [
        relation('App.Zeta', 'App.Auth', { apis: ['a'] }),
        relation('App.Core', 'App.Auth', { apis: ['c'] }),
        relation('App.Infra', 'App.Auth', { apis: ['c'] }),
        relation('App.Other', 'App.Auth', { apis: ['b'] }),
      ],
      'App.Auth',
    );
    const groups = surfaceGroups(asset({ ops: ['a', 'b', 'c'], types: ['t1', 't2'] }), usage);
    expect(groups[0]?.items.map((item) => item.name)).toEqual(['c', 'a', 'b']);
    expect(groups[0]?.items.map((item) => item.callers.length)).toEqual([2, 1, 1]);
    // 无依赖类型按名字字典序
    expect(groups[1]?.items.map((item) => item.name)).toEqual(['t1', 't2']);
  });

  it('应合并 apis / types 两张清单计数且按元素去重', () => {
    const usage = surfaceUsage(
      [
        relation('App.Core', 'App.Auth', { apis: ['load'], types: ['load'] }),
        relation('App.Core', 'App.Auth', { types: ['load'] }),
        relation('App.Svc', 'App.Auth', { types: ['load'] }),
      ],
      'App.Auth',
    );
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
      surfaceUsage([], 'App.Auth'),
    );
    expect(groups.map((group) => group.key)).toEqual(['classes', 'ops', 'types', 'reexports']);
    const ops = groups.find((group) => group.key === 'ops');
    expect(ops?.items.map((item) => item.name)).toEqual(['ask_validate', 'parse']);
    expect(ops?.items.map((item) => item.kind)).toEqual(['function', 'function']);
  });
});
