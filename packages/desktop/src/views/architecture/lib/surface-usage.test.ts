import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import type { ArchiRelation } from '@/types/generated/bindings';

import { callersOf, surfaceUsage, type SurfaceUsage } from './surface-usage';

/**
 * `surface-usage.ts` 单测：入向反查单点（只认 `to === fqn` 的声明）、`apis` / `types`
 * 两张表互不充抵、声明者去重 + `localeCompare` 字典序、名字与 FQN 的逐字精确匹配、
 * `callersOf` 的跨清单并集，以及「零 IO / 零命令 / 零 `$ref` / 导出面恰三处」的源码自证。
 *
 * 纯函数零渲染、零 IPC：本文件不装配 `vi.mock('@tauri-apps/api/core')` —— 实现若偷调
 * 命令，测试会因未 mock 的 `invoke` 与 jsdom 无 Tauri 宿主而直接失败（反向锚）。
 */

/** 七字段关系的构造器（两张清单按需补齐）。 */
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

const FQN = 'App.Auth';

describe('surfaceUsage：入向过滤与分表摊平', () => {
  it('应只把 to === fqn 的声明记入反查表（出向关系不是依赖）', () => {
    const usage = surfaceUsage(
      [
        relation('App.Core', FQN, { apis: ['load'] }),
        // 出向同形关系：判据只看 `to`，本元素调用别人的声明不进任何一张表
        relation(FQN, 'App.Core', { apis: ['save'] }),
      ],
      FQN,
    );

    expect(usage.apis.get('load')).toEqual(['App.Core']);
    expect(usage.apis.has('save')).toBe(false);
    expect(usage.apis.size).toBe(1);
    expect(usage.types.size).toBe(0);
  });

  it('应把单条关系的两张清单各摊进各表（零交叉）', () => {
    const usage = surfaceUsage(
      [
        relation('App.Core', FQN, {
          apis: ['load', 'save'],
          types: ['Session', 'AgentInput'],
        }),
      ],
      FQN,
    );

    expect([...usage.apis.keys()].sort()).toEqual(['load', 'save']);
    expect([...usage.types.keys()].sort()).toEqual(['AgentInput', 'Session']);
    // 操作名不进类型表，类型名也不进操作表
    expect(usage.types.has('load')).toBe(false);
    expect(usage.apis.has('Session')).toBe(false);
  });
});

describe('surfaceUsage：两表互不充抵', () => {
  it('应在同名跨两张清单时各表各自记声明者（不并表、不补空数组）', () => {
    const usage = surfaceUsage(
      [relation('A', FQN, { apis: ['X'], types: ['X'] }), relation('B', FQN, { apis: ['load'] })],
      FQN,
    );

    // 同名 `X` 在两表各自记 A：两表互不充抵，也不合并成一张「名字 → 声明者」表
    expect(usage.apis.get('X')).toEqual(['A']);
    expect(usage.types.get('X')).toEqual(['A']);
    // `load` 只被声明成操作名 ⇒ 类型表零键（不跨表充抵）
    expect(usage.types.has('load')).toBe(false);
  });
});

describe('surfaceUsage：声明者去重与字典序', () => {
  it('应按元素去重声明者（同名重复写只记一次，不按关系条数计）', () => {
    const repeatedRelations = surfaceUsage(
      [
        relation('App.Core', FQN, { apis: ['load'] }),
        relation('App.Core', FQN, { apis: ['load'] }),
        relation('App.Core', FQN, { apis: ['load'] }),
      ],
      FQN,
    );
    expect(repeatedRelations.apis.get('load')).toEqual(['App.Core']);

    // 单条关系内同名重复写：同一 `from` 仍只记一次
    const repeatedNames = surfaceUsage(
      [relation('App.Core', FQN, { apis: ['load', 'load'] })],
      FQN,
    );
    expect(repeatedNames.apis.get('load')).toEqual(['App.Core']);
  });

  it('应把声明者清单排成字典序（不保留输入序）', () => {
    const usage = surfaceUsage(
      [
        relation('App.Zeta', FQN, { apis: ['load'] }),
        relation('App.Core', FQN, { apis: ['load'] }),
        relation('App.Infra', FQN, { apis: ['load'] }),
      ],
      FQN,
    );
    expect(usage.apis.get('load')).toEqual(['App.Core', 'App.Infra', 'App.Zeta']);

    // 大小写混排：清单逐字等于该数组按 localeCompare 的结果（与元素树 / 契约面板同口径）
    const mixed = ['App.b', 'App.B', 'App.a'];
    const mixedUsage = surfaceUsage(
      mixed.map((from) => relation(from, FQN, { apis: ['load'] })),
      FQN,
    );
    expect(mixedUsage.apis.get('load')).toEqual(
      [...mixed].sort((left, right) => left.localeCompare(right)),
    );
  });
});

describe('surfaceUsage：零命中与退化形态', () => {
  it('应在 relations = [] 时返回两张空表（零键、零抛错）', () => {
    const usage = surfaceUsage([], FQN);
    expect(usage.apis.size).toBe(0);
    expect(usage.types.size).toBe(0);
    expect(() => surfaceUsage([], FQN)).not.toThrow();
  });

  it('应在无任何 to === fqn 的关系时返回两张空表（含本元素出向关系）', () => {
    const usage = surfaceUsage(
      [
        relation(FQN, 'App.Core', { apis: ['load'] }),
        relation('App.Core', 'App.Billing', { apis: ['load'], types: ['Session'] }),
      ],
      FQN,
    );
    expect(usage.apis.size).toBe(0);
    expect(usage.types.size).toBe(0);
  });

  it('应把自环关系按入向计入（判据只看 to，不另加排除）', () => {
    const usage = surfaceUsage([relation(FQN, FQN, { apis: ['load'] })], FQN);
    expect(usage.apis.get('load')).toEqual([FQN]);
  });
});

describe('surfaceUsage：名字与 FQN 的形态边界', () => {
  it('应对 fqn 逐字精确匹配（空串 / 空白 / 超长 / 换行 / NUL / emoji / 大小写变体，零归一）', () => {
    const fqns = ['', '   ', 'X'.repeat(1200), 'App\nAuth', 'App\0Auth', 'App.🚀'];
    const relations: ArchiRelation[] = [
      ...fqns.map((to, index) => relation(`From${index}`, to, { apis: ['load'] })),
      relation('App.Core', 'App.Auth', { apis: ['load'] }),
    ];

    for (const [index, fqn] of fqns.entries()) {
      const usage = surfaceUsage(relations, fqn);
      // 每条 fqn 只命中自己的那条声明：空串 fqn 只命中 `to === ''`
      expect(usage.apis.get('load')).toEqual([`From${index}`]);
    }
    expect(surfaceUsage(relations, 'App.Auth').apis.get('load')).toEqual(['App.Core']);

    // 零归一：`'app.auth'` 与 `'App.Auth'` 是两个不同的终点，互不命中
    const cased = [
      relation('App.Core', 'App.Auth', { apis: ['load'] }),
      relation('App.Lower', 'app.auth', { apis: ['load'] }),
    ];
    expect(surfaceUsage(cased, 'App.Auth').apis.get('load')).toEqual(['App.Core']);
    expect(surfaceUsage(cased, 'app.auth').apis.get('load')).toEqual(['App.Lower']);
  });

  it('应逐字保留名字形态（空名 / 换行 / emoji / 超长名不 trim、不截断、不合并）', () => {
    const names = ['', 'a\nb', '🚀', 'A'.repeat(1200)];
    const usage = surfaceUsage(
      names.map((name, index) => relation(`From${index}`, FQN, { apis: [name] })),
      FQN,
    );

    expect(usage.apis.size).toBe(names.length);
    for (const [index, name] of names.entries()) {
      expect(usage.apis.get(name)).toEqual([`From${index}`]);
    }
  });
});

describe('surfaceUsage：规模面与确定性', () => {
  it('应在 500 条关系（其中 200 条入向）下完整清单不截断、零抛错', () => {
    const relations: ArchiRelation[] = [];
    for (let index = 0; index < 300; index += 1) {
      relations.push(relation(`Noise${index}`, 'Other.Element', { apis: [`noise${index}`] }));
    }
    for (let index = 0; index < 200; index += 1) {
      relations.push(relation(`Caller${String(index).padStart(3, '0')}`, FQN, { apis: ['load'] }));
    }

    const usage = surfaceUsage(relations, FQN);
    expect(usage.apis.get('load')).toHaveLength(200);
    expect(usage.apis.size).toBe(1);
    expect(usage.types.size).toBe(0);
  });

  it('应为纯函数：同入参两次调用两表逐字相等，等价关系换序后值清单不变', () => {
    const relations = [
      relation('B', FQN, { apis: ['load'] }),
      relation('A', FQN, { apis: ['load'] }),
      relation('C', FQN, { types: ['Session'] }),
    ];
    const first = surfaceUsage(relations, FQN);
    const second = surfaceUsage(relations, FQN);
    expect([...second.apis.entries()]).toEqual([...first.apis.entries()]);
    expect([...second.types.entries()]).toEqual([...first.types.entries()]);

    // 仅顺序不同：值序恒字典序，不渗输入序
    const shuffled = surfaceUsage([relations[2]!, relations[0]!, relations[1]!], FQN);
    expect([...shuffled.apis.entries()]).toEqual([...first.apis.entries()]);
    expect([...shuffled.types.entries()]).toEqual([...first.types.entries()]);
  });

  it('应按键集合（排序后）与预期名字集合相等（键序不作判据）', () => {
    const usage = surfaceUsage(
      [
        relation('App.Core', FQN, { apis: ['save', 'load'], types: ['Session'] }),
        relation('App.Infra', FQN, { types: ['AgentInput', 'Session'] }),
      ],
      FQN,
    );

    expect([...usage.apis.keys()].sort()).toEqual(['load', 'save']);
    expect([...usage.types.keys()].sort()).toEqual(['AgentInput', 'Session']);
  });
});

describe('callersOf：按名字合并两张清单', () => {
  it('同名跨 apis / types 取并集，同一声明者去重 + 字典序', () => {
    const usage = surfaceUsage(
      [
        relation('App.Core', FQN, { apis: ['load'] }),
        relation('App.Infra', FQN, { types: ['load'] }),
        relation('App.Core', FQN, { types: ['load'] }),
      ],
      FQN,
    );
    expect(callersOf(usage, 'load')).toEqual(['App.Core', 'App.Infra']);
    expect(callersOf(usage, 'missing')).toEqual([]);
  });

  it('只进 types 的名字同样可按名字命中（消费侧种类与目标组别无关）', () => {
    const usage = surfaceUsage([relation('App.Infra', FQN, { types: ['Session'] })], FQN);
    expect(callersOf(usage, 'Session')).toEqual(['App.Infra']);
  });
});

describe('surfaceUsage：返回值形态', () => {
  it('应返回两张 Map（值为 string[]），某表零声明者时该表存在且为空', () => {
    const usage: SurfaceUsage = surfaceUsage([relation('App.Core', FQN, { apis: ['load'] })], FQN);
    expect(usage.apis).toBeInstanceOf(Map);
    expect(usage.types).toBeInstanceOf(Map);
    for (const callers of usage.apis.values()) expect(Array.isArray(callers)).toBe(true);

    // 零声明者的一侧不被省略（调用方因此可用 `?? []` 落「无模块声明使用」）
    expect(usage.types).toBeInstanceOf(Map);
    expect(usage.types.size).toBe(0);
    expect(usage.types.get('load') ?? []).toEqual([]);

    const empty = surfaceUsage([], FQN);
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
