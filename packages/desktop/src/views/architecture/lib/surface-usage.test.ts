import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import type { ArchiRollupGroup } from '@/types/generated/bindings';

import { callersOf, surfaceUsage, type SurfaceUsage } from './surface-usage';

/**
 * `surface-usage.ts` 单测：入向反查单点（入参是 `rollup.incoming` 的汇总组：组 `target`
 * 即声明者）、`apis` / `types` 两张表互不充抵、声明者去重 + `localeCompare` 字典序、
 * 组内重复同名不抬数、`callersOf` 的跨清单并集，以及「零 IO / 零命令 / 零 `$ref` /
 * 导出面恰三处」的源码自证。
 *
 * 纯函数零渲染、零 IPC：本文件不装配 `vi.mock('@tauri-apps/api/core')` —— 实现若偷调
 * 命令，测试会因未 mock 的 `invoke` 与 jsdom 无 Tauri 宿主而直接失败（反向锚）。
 */

/** 入向汇总组构造器（组内两张清单按需补齐；`edges` 与组内并集同源）。 */
function group(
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

const FQN = 'App.Auth';

describe('surfaceUsage：分表摊平', () => {
  it('应把单组的清单各摊进各表（零交叉）', () => {
    const usage = surfaceUsage([
      group('App.Core', { apis: ['load', 'save'], types: ['Session', 'AgentInput'] }),
    ]);

    expect([...usage.apis.keys()].sort()).toEqual(['load', 'save']);
    expect([...usage.types.keys()].sort()).toEqual(['AgentInput', 'Session']);
    // 操作名不进类型表，类型名也不进操作表
    expect(usage.types.has('load')).toBe(false);
    expect(usage.apis.has('Session')).toBe(false);
  });
});

describe('surfaceUsage：两表互不充抵', () => {
  it('应在同名跨两张清单时各表各自记声明者（不并表、不补空数组）', () => {
    const usage = surfaceUsage([
      group('A', { apis: ['X'], types: ['X'] }),
      group('B', { apis: ['load'] }),
    ]);

    // 同名 `X` 在两表各自记 A：两表互不充抵，也不合并成一张「名字 → 声明者」表
    expect(usage.apis.get('X')).toEqual(['A']);
    expect(usage.types.get('X')).toEqual(['A']);
    // `load` 只被声明成操作名 ⇒ 类型表零键（不跨表充抵）
    expect(usage.types.has('load')).toBe(false);
  });
});

describe('surfaceUsage：声明者去重与字典序', () => {
  it('应按组去重声明者（同目标多组只记一次，不按组条数计）', () => {
    const repeatedGroups = surfaceUsage([
      group('App.Core', { apis: ['load'] }),
      group('App.Core', { apis: ['load'] }),
      group('App.Core', { apis: ['load'] }),
    ]);
    expect(repeatedGroups.apis.get('load')).toEqual(['App.Core']);

    // 同一组内同名重复出现：同一 `target` 仍只记一次（组数即依赖数，组内不抬数）
    const repeatedNames = surfaceUsage([group('App.Core', { apis: ['load', 'load'] })]);
    expect(repeatedNames.apis.get('load')).toEqual(['App.Core']);
  });

  it('应把声明者清单排成字典序（不保留输入序）', () => {
    const usage = surfaceUsage([
      group('App.Zeta', { apis: ['load'] }),
      group('App.Core', { apis: ['load'] }),
      group('App.Infra', { apis: ['load'] }),
    ]);
    expect(usage.apis.get('load')).toEqual(['App.Core', 'App.Infra', 'App.Zeta']);

    // 大小写混排：清单逐字等于该数组按 localeCompare 的结果（与元素树 / 契约面板同口径）
    const mixed = ['App.b', 'App.B', 'App.a'];
    const mixedUsage = surfaceUsage(mixed.map((target) => group(target, { apis: ['load'] })));
    expect(mixedUsage.apis.get('load')).toEqual(
      [...mixed].sort((left, right) => left.localeCompare(right)),
    );
  });
});

describe('surfaceUsage：零命中与退化形态', () => {
  it('应在 incoming = [] 时返回两张空表（零键、零抛错）', () => {
    const usage = surfaceUsage([]);
    expect(usage.apis.size).toBe(0);
    expect(usage.types.size).toBe(0);
    expect(() => surfaceUsage([])).not.toThrow();
  });

  it('应把全是空清单的组摊成两张空表（组在场但零名字）', () => {
    const usage = surfaceUsage([group('App.Core'), group('App.Infra', {})]);
    expect(usage.apis.size).toBe(0);
    expect(usage.types.size).toBe(0);
  });

  it('应把自环组按组目标计入（组粒度不另加排除）', () => {
    const usage = surfaceUsage([group(FQN, { apis: ['load'] })]);
    expect(usage.apis.get('load')).toEqual([FQN]);
  });
});

describe('surfaceUsage：名字与组目标的形态边界', () => {
  it('应逐字保留名字形态（空名 / 换行 / emoji / 超长名不 trim、不截断、不合并）', () => {
    const names = ['', 'a\nb', '🚀', 'A'.repeat(1200)];
    const usage = surfaceUsage(names.map((name, index) => group(`From${index}`, { apis: [name] })));

    expect(usage.apis.size).toBe(names.length);
    for (const [index, name] of names.entries()) {
      expect(usage.apis.get(name)).toEqual([`From${index}`]);
    }
  });

  it('应逐字保留组目标形态（空串 / 空白 / 超长 / 换行 / NUL / emoji 不归一）', () => {
    const targets = ['', '   ', 'X'.repeat(1200), 'App\nAuth', 'App\0Auth', 'App.🚀'];
    const usage = surfaceUsage(targets.map((target) => group(target, { apis: ['load'] })));
    expect(usage.apis.get('load')).toEqual(
      [...targets].sort((left, right) => left.localeCompare(right)),
    );
    // 零归一：`app.auth` 与 `App.Auth` 是两个不同的声明者（顺序按 localeCompare 契约）
    const cased = surfaceUsage([
      group('App.Auth', { apis: ['load'] }),
      group('app.auth', { apis: ['load'] }),
    ]);
    expect(cased.apis.get('load')).toEqual(
      ['App.Auth', 'app.auth'].sort((left, right) => left.localeCompare(right)),
    );
  });
});

describe('surfaceUsage：规模面与确定性', () => {
  it('应在 200 组入向下完整清单不截断、零抛错', () => {
    const groups: ArchiRollupGroup[] = [];
    for (let index = 0; index < 200; index += 1) {
      groups.push(group(`Caller${String(index).padStart(3, '0')}`, { apis: ['load'] }));
    }

    const usage = surfaceUsage(groups);
    expect(usage.apis.get('load')).toHaveLength(200);
    expect(usage.apis.size).toBe(1);
    expect(usage.types.size).toBe(0);
  });

  it('应为纯函数：同入参两次调用两表逐字相等，等价组换序后值清单不变', () => {
    const groups = [
      group('B', { apis: ['load'] }),
      group('A', { apis: ['load'] }),
      group('C', { types: ['Session'] }),
    ];
    const first = surfaceUsage(groups);
    const second = surfaceUsage(groups);
    expect([...second.apis.entries()]).toEqual([...first.apis.entries()]);
    expect([...second.types.entries()]).toEqual([...first.types.entries()]);

    // 仅顺序不同：值序恒字典序，不渗输入序
    const shuffled = surfaceUsage([groups[2]!, groups[0]!, groups[1]!]);
    expect([...shuffled.apis.entries()]).toEqual([...first.apis.entries()]);
    expect([...shuffled.types.entries()]).toEqual([...first.types.entries()]);
  });

  it('应按键集合（排序后）与预期名字集合相等（键序不作判据）', () => {
    const usage = surfaceUsage([
      group('App.Core', { apis: ['save', 'load'], types: ['Session'] }),
      group('App.Infra', { types: ['AgentInput', 'Session'] }),
    ]);

    expect([...usage.apis.keys()].sort()).toEqual(['load', 'save']);
    expect([...usage.types.keys()].sort()).toEqual(['AgentInput', 'Session']);
  });
});

describe('callersOf：按名字合并两张清单', () => {
  it('同名跨 apis / types 取并集，同一声明者去重 + 字典序', () => {
    const usage = surfaceUsage([
      group('App.Core', { apis: ['load'] }),
      group('App.Infra', { types: ['load'] }),
      group('App.Core', { types: ['load'] }),
    ]);
    expect(callersOf(usage, 'load')).toEqual(['App.Core', 'App.Infra']);
    expect(callersOf(usage, 'missing')).toEqual([]);
  });

  it('只进 types 的名字同样可按名字命中（消费侧种类与目标组别无关）', () => {
    const usage = surfaceUsage([group('App.Infra', { types: ['Session'] })]);
    expect(callersOf(usage, 'Session')).toEqual(['App.Infra']);
  });
});

describe('surfaceUsage：返回值形态', () => {
  it('应返回两张 Map（值为 string[]），某表零声明者时该表存在且为空', () => {
    const usage: SurfaceUsage = surfaceUsage([group('App.Core', { apis: ['load'] })]);
    expect(usage.apis).toBeInstanceOf(Map);
    expect(usage.types).toBeInstanceOf(Map);
    for (const callers of usage.apis.values()) expect(Array.isArray(callers)).toBe(true);

    // 零声明者的一侧不被省略（调用方因此可用 `?? []` 落「无模块声明使用」）
    expect(usage.types).toBeInstanceOf(Map);
    expect(usage.types.size).toBe(0);
    expect(usage.types.get('load') ?? []).toEqual([]);

    const empty = surfaceUsage([]);
    expect(empty.apis).toBeInstanceOf(Map);
    expect(empty.types).toBeInstanceOf(Map);
    expect(empty.apis.get('load') ?? []).toEqual([]);
  });
});

describe('surfaceUsage：源码自证（零 IO / 零命令 / 零 $ref / 导出面）', () => {
  /** 真实源文件全文（vitest 以包根为 cwd，`src/**` 为稳定相对面）。 */
  function sourceOf(relative: string): string {
    return readFileSync(resolve(process.cwd(), relative), 'utf8');
  }

  /** 去掉注释（`$ref` 只在注释里被提「不读」，实现体零出现）。 */
  function stripComments(source: string): string {
    return source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/[^\n]*/g, '');
  }

  it('应零 invoke / 零命令 / 零 react / 零 UI 原语 / 零 $ref 读取', () => {
    const source = sourceOf('src/views/architecture/lib/surface-usage.ts');
    const code = stripComments(source);

    expect(code.includes('invoke('), 'surface-usage.ts 零 invoke(').toBe(false);
    expect(code.includes('commands.'), 'surface-usage.ts 零 commands.').toBe(false);
    expect(source.includes('@tauri-apps'), 'surface-usage.ts 零 @tauri-apps').toBe(false);
    expect(source.includes("from 'react'"), 'surface-usage.ts 零 react').toBe(false);
    expect(source.includes('@/components/ui'), 'surface-usage.ts 零 UI 原语').toBe(false);
    // 反查不读 schema 的内部引用（`$ref` 不是模块依赖声明）
    expect(code.includes('$ref'), 'surface-usage.ts 实现体零 $ref').toBe(false);
  });

  it('应恰三处导出（surfaceUsage / callersOf / SurfaceUsage），零其他导出', () => {
    const source = sourceOf('src/views/architecture/lib/surface-usage.ts');
    expect(source.match(/^export /gm) ?? []).toHaveLength(3);
    expect(source).toContain('export function surfaceUsage(');
    expect(source).toContain('export function callersOf(');
    expect(source).toContain('export interface SurfaceUsage');
  });
});

describe('surfaceUsage：本变更（汇总组入参）边界与源码锚', () => {
  it('应在 500 组（其中 200 组同名）入向下完整清单不截断、零抛错', () => {
    const groups: ArchiRollupGroup[] = [];
    for (let index = 0; index < 500; index += 1) {
      groups.push(
        group(`Caller${String(index).padStart(3, '0')}`, {
          apis: index < 200 ? ['load'] : [`op${index}`],
        }),
      );
    }

    const usage = surfaceUsage(groups);
    expect(usage.apis.get('load')).toHaveLength(200);
    expect(usage.apis.size).toBe(301);
    expect(usage.types.size).toBe(0);
  });

  it('应只收 incoming 汇总组（无 fqn 形参、无 to === fqn 过滤残留）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/surface-usage.ts'),
      'utf8',
    );
    const code = source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/[^\n]*/g, '');
    expect(code.includes('fqn'), 'surface-usage.ts 零 fqn 形参残留').toBe(false);
    expect(code.includes('to === fqn'), 'surface-usage.ts 零 to === fqn 过滤残留').toBe(false);
    expect(code.includes('ArchiRelation'), 'surface-usage.ts 零 ArchiRelation 清单读取').toBe(
      false,
    );
    expect(source).toContain('export function surfaceUsage(incoming: ArchiRollupGroup[])');
    // 组 target 与任意焦点字符串不同也整组计入（无焦点过滤）
    const usage = surfaceUsage([group('Completely.Other', { apis: ['load'] })]);
    expect(usage.apis.get('load')).toEqual(['Completely.Other']);
  });
});

describe('surfaceUsage：本变更（doc 注释换协议口径）', () => {
  it('应让源码 doc 含协议口径新句且旧 schema `$ref` 句零命中', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/surface-usage.ts'),
      'utf8',
    );
    expect(source).toContain('MUST NOT 读协议正文：协议内部的类型引用不等同于模块依赖声明');
    expect(source).not.toContain('MUST NOT 读 schema');
    expect(source).not.toContain('$ref');
  });
});
