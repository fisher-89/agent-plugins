import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { cleanup, renderHook } from '@testing-library/react';
import { afterEach, describe, expect, expectTypeOf, it } from 'vite-plus/test';

import type {
  ArchiElement,
  ArchiModulePage,
  ArchiRelation,
  ArchiRollupGroup,
} from '../../../../types/generated/bindings';
import {
  type RelationGraphContext,
  type RelationGraphPage,
  useRelationGraph,
} from './use-relation-graph';

/**
 * `useRelationGraph` 单测：聚焦卡片内部力导布局的**权重接线**——`apis` 记满权、
 * `types` 记半权（`weight = apis.length + types.length * 0.5 + 1`），归一化后接
 * `forceLink.strength`（最高权重才 0.9），`distance` 与其余力不动；零清单 / 单节点 /
 * 超大清单不抛错。
 *
 * 零 mock：真实 `d3-force`（`forceSimulation` 的默认随机源是确定性 LCG，固定 tick 数
 * ⇒ 坐标可复现）；断言收在「相对距离」而非绝对像素基线。不替身 `forceLink`——替身会
 * 让「权重进了 accessor」不可判。
 */

/** 子元素的最小合法投影（本用例只读 `fqn`）。 */
function element(fqn: string): ArchiElement {
  return {
    fqn,
    kind: 'module',
    api: 'declared',
    path: [],
    summary: null,
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/06-frontend.toml',
    modelLine: 2,
    entry: null,
    doc: null,
    mark: 'none',
  };
}

/** 关系投影（缺省两张清单皆空）。 */
function relation(from: string, to: string, overrides: Partial<ArchiRelation> = {}): ArchiRelation {
  return {
    from,
    to,
    description: null,
    mark: 'none',
    reason: null,
    apis: [],
    types: [],
    ...overrides,
  };
}

/** 邻域页（元素序 = 力导节点序）：切片 + 汇总组 + 直接子元素由「模型」派生，与后端同口径。 */
function graph(fqns: string[], relations: ArchiRelation[], focus = 'App'): RelationGraphPage {
  const inTree = (fqn: string): boolean => fqn === focus || fqn.startsWith(`${focus}.`);
  const tree = fqns.filter(inTree);
  const children = tree.filter((fqn) => {
    if (fqn === focus) return false;
    return !fqn.slice(focus.length + 1).includes('.');
  });
  const boundary = relations.filter(({ from, to }) => inTree(from) !== inTree(to));
  const members = new Set<string>(tree);
  for (const { from, to } of boundary) members.add(inTree(from) ? to : from);
  const sorted = (values: string[]): string[] =>
    [...new Set(values)].sort((left, right) => left.localeCompare(right));
  const groups = (
    bucket: ArchiRelation[],
    target: (relation: ArchiRelation) => string,
  ): ArchiRollupGroup[] => {
    const byTarget = new Map<string, ArchiRelation[]>();
    for (const relation of bucket) {
      const key = target(relation);
      byTarget.set(key, [...(byTarget.get(key) ?? []), relation]);
    }
    return [...byTarget.entries()]
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([key, list]) => ({
        target: key,
        description: list.map((relation) => `[${relation.from} -> ${relation.to}]\n`).join(''),
        apis: sorted(list.flatMap((relation) => relation.apis)),
        types: sorted(list.flatMap((relation) => relation.types)),
        edges: list.map((relation) => ({ from: relation.from, to: relation.to })),
      }));
  };
  return {
    detail: { children },
    slice: {
      elements: [...members].sort((left, right) => left.localeCompare(right)).map(element),
      relations: relations.filter(({ from, to }) => inTree(from) || inTree(to)),
    },
    rollup: {
      outgoing: groups(
        boundary.filter(({ from }) => inTree(from)),
        (relation) => relation.to,
      ),
      incoming: groups(
        boundary.filter(({ to }) => inTree(to)),
        (relation) => relation.from,
      ),
    },
  };
}

type Context = RelationGraphContext;

/** 子节点坐标（缺席即测试自身缺陷）。 */
function positionOf(context: Context, id: string): { x: number; y: number } {
  const node = context.zones.inside.nodes.find((candidate) => candidate.id === id);
  if (node === undefined) throw new Error(`聚焦卡片内应含子节点 ${id}`);
  return { x: node.x, y: node.y };
}

/** 两子节点的像素距离。 */
function distance(context: Context, from: string, to: string): number {
  const left = positionOf(context, from);
  const right = positionOf(context, to);
  return Math.hypot(left.x - right.x, left.y - right.y);
}

afterEach(() => {
  cleanup();
});

/** 渲染 hook 并取一次布局结果（页在场必有布局上下文）。 */
function layout(input: RelationGraphPage, focus = 'App'): Context {
  const { result } = renderHook(() => useRelationGraph(input, focus));
  if (result.current === null) throw new Error('页在场应给出布局上下文');
  return result.current;
}

describe('力导权重：类型依赖记半权', () => {
  it('应让两个类型名与一个 API 名的拉力等价（权重皆 2）', () => {
    const input = graph(
      ['App', 'App.A', 'App.B', 'App.C'],
      [
        relation('App.A', 'App.B', { apis: ['Token'] }),
        relation('App.A', 'App.C', { types: ['TypeA', 'TypeB'] }),
      ],
    );
    const context = layout(input);
    expect(context.relations.inside).toHaveLength(2);
    // 同权重 ⇒ 同 strength ⇒ 两条边的平衡距离相同（差异只剩确定性抖动的量级）
    const spread = Math.abs(
      distance(context, 'App.A', 'App.C') - distance(context, 'App.A', 'App.B'),
    );
    expect(spread).toBeLessThan(0.1);
  });

  it('应让单个类型名的拉力弱于一个 API 名（半权 ⇒ 距离更远）', () => {
    const input = graph(
      ['App', 'App.A', 'App.B', 'App.C'],
      [
        relation('App.A', 'App.B', { apis: ['Token'] }),
        relation('App.A', 'App.C', { types: ['TypeA'] }),
      ],
    );
    const context = layout(input);
    const full = distance(context, 'App.A', 'App.B');
    const half = distance(context, 'App.A', 'App.C');
    expect(half - full).toBeGreaterThan(0.15);
  });

  it('应逐链接给强度而非恒定 0.9（权重不同的两条边距离不相等）', () => {
    const input = graph(
      ['App', 'App.A', 'App.B', 'App.C'],
      [
        relation('App.A', 'App.B', { apis: ['Token'] }),
        relation('App.A', 'App.C', { types: ['TypeA'] }),
      ],
    );
    const context = layout(input);
    // `strength` 若是常量 0.9，两条边的平衡距离必须相等
    const spread = Math.abs(
      distance(context, 'App.A', 'App.C') - distance(context, 'App.A', 'App.B'),
    );
    expect(spread).toBeGreaterThan(0.15);
    // 力导连线零丢边：出参仍带两条邻域关系
    expect(context.relations.inside.map((edge) => `${edge.from}->${edge.to}`)).toEqual([
      'App.A->App.B',
      'App.A->App.C',
    ]);
  });

  it('应在唯一一条边时自归一化（apis 1 项加到 3 项 ⇒ 坐标逐值不变）', () => {
    const small = layout(
      graph(['App', 'App.A', 'App.B'], [relation('App.A', 'App.B', { apis: ['X'] })]),
    );
    const large = layout(
      graph(['App', 'App.A', 'App.B'], [relation('App.A', 'App.B', { apis: ['X', 'Y', 'Z'] })]),
    );
    // 权重与 maxWeight 同倍变化 ⇒ 强度恒 0.9 ⇒ 坐标逐值相等
    expect(positionOf(large, 'App.A')).toEqual(positionOf(small, 'App.A'));
    expect(positionOf(large, 'App.B')).toEqual(positionOf(small, 'App.B'));
  });
});

describe('力导权重：边界形态', () => {
  it('应在两张清单皆空时取权重 1 且坐标有限（不抛错）', () => {
    const context = layout(graph(['App', 'App.A', 'App.B'], [relation('App.A', 'App.B')]));
    const edge = context.relations.inside[0];
    expect(edge?.apis).toEqual([]);
    expect(edge?.types).toEqual([]);
    const position = positionOf(context, 'App.B');
    expect(Number.isFinite(position.x)).toBe(true);
    expect(Number.isFinite(position.y)).toBe(true);
    expect(distance(context, 'App.A', 'App.B')).toBeGreaterThan(0);
  });

  it('应在零关系 / 单元素时返回单节点零边且不抛错', () => {
    const empty = layout(graph(['App'], []));
    expect(empty.zones.inside.nodes).toEqual([]);
    expect(empty.relations.inside).toEqual([]);
    expect(Number.isFinite(empty.zones.inside.width)).toBe(true);
    expect(Number.isFinite(empty.zones.inside.height)).toBe(true);

    const isolated = layout(graph(['App', 'App.A'], []));
    expect(isolated.zones.inside.nodes.map((node) => node.id)).toEqual(['App.A']);
    expect(isolated.relations.inside).toEqual([]);
    expect(Number.isFinite(positionOf(isolated, 'App.A').x)).toBe(true);
  });

  it('应在超大清单时把强度压在 (0, 0.9] 且坐标有限（长边不把子元素拽散）', () => {
    const apis = Array.from({ length: 100 }, (_, index) => `Name${index}`);
    const context = layout(
      graph(['App', 'App.A', 'App.B'], [relation('App.A', 'App.B', { apis })]),
    );
    const edge = context.relations.inside[0];
    expect(edge?.apis).toHaveLength(100);
    const position = positionOf(context, 'App.B');
    expect(Number.isFinite(position.x)).toBe(true);
    expect(Number.isFinite(position.y)).toBe(true);
    expect(distance(context, 'App.A', 'App.B')).toBeGreaterThan(0);
  });
});

describe('内部边避让', () => {
  /** 确定性伪随机稠密图：12 个子元素、约半数元素对之间一条依赖边。 */
  function denseGraph(): RelationGraphPage {
    let seed = 12345;
    const random = () => {
      seed = (seed * 16807) % 2147483647;
      return (seed - 1) / 2147483646;
    };
    const fqns = Array.from({ length: 12 }, (_, index) => `App.N${`${index}`.padStart(2, '0')}`);
    const relations: ArchiRelation[] = [];
    for (let i = 0; i < fqns.length; ++i) {
      for (let j = i + 1; j < fqns.length; ++j) {
        if (random() < 0.55) relations.push(relation(fqns[i], fqns[j]));
      }
    }
    return graph(['App', ...fqns], relations);
  }

  /** 两条无共同端点、近平行（夹角正弦 < 0.3）且法向间距 < 12 的边：返回最大间距缺口。 */
  function worstOverlap(context: Context): number {
    const segments = context.relations.inside.map((edge) => ({
      ends: [edge.from, edge.to],
      source: positionOf(context, edge.from),
      target: positionOf(context, edge.to),
    }));
    let worst = 0;
    for (let i = 0; i < segments.length; ++i) {
      for (let j = i + 1; j < segments.length; ++j) {
        const left = segments[i];
        const right = segments[j];
        // 同点扇出（含反向的一对）属正常发散，不参与重叠判定
        if (right.ends.some((fqn) => left.ends.includes(fqn))) continue;
        const dx = left.target.x - left.source.x;
        const dy = left.target.y - left.source.y;
        const length = Math.hypot(dx, dy);
        const otherDx = right.target.x - right.source.x;
        const otherDy = right.target.y - right.source.y;
        const otherLength = Math.hypot(otherDx, otherDy);
        if (Math.abs(dx * otherDy - dy * otherDx) / (length * otherLength) >= 0.3) continue;
        const ux = dx / length;
        const uy = dy / length;
        const nX = -uy;
        const nY = ux;
        const offset =
          ((right.source.x - left.source.x) * nX +
            (right.source.y - left.source.y) * nY +
            (right.target.x - left.source.x) * nX +
            (right.target.y - left.source.y) * nY) /
          2;
        const startA =
          (right.source.x - left.source.x) * ux + (right.source.y - left.source.y) * uy;
        const startB =
          (right.target.x - left.source.x) * ux + (right.target.y - left.source.y) * uy;
        if (Math.max(startA, startB) < 0 || Math.min(startA, startB) > length) continue;
        worst = Math.max(worst, 12 - Math.abs(offset));
      }
    }
    return worst;
  }

  it('应把近平行贴太近的边推开（法向间距不小于净空）', () => {
    expect(worstOverlap(layout(denseGraph()))).toBeLessThan(0.5);
  });

  it('应保持圆节点最小圆心距（推开边不得把两个圆压到一起）', () => {
    const nodes = layout(denseGraph()).zones.inside.nodes;
    let closest = Infinity;
    for (let i = 0; i < nodes.length; ++i) {
      for (let j = i + 1; j < nodes.length; ++j) {
        closest = Math.min(closest, Math.hypot(nodes[i].x - nodes[j].x, nodes[i].y - nodes[j].y));
      }
    }
    expect(closest).toBeGreaterThanOrEqual(28);
  });

  it('应在只有一条边时不扰动布局（避让只在两条边以上生效）', () => {
    const input = graph(['App', 'App.A', 'App.B'], [relation('App.A', 'App.B')]);
    const context = layout(input);
    expect(Number.isFinite(positionOf(context, 'App.A').x)).toBe(true);
    expect(distance(context, 'App.A', 'App.B')).toBeGreaterThan(0);
  });
});

describe('力导几何与作用域回归', () => {
  /** 源文件全文（vitest 以包根为 cwd，`src/**` 为稳定相对面）。 */
  function sourceOf(): string {
    return readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/graph/use-relation-graph.ts'),
      'utf8',
    );
  }

  /** 子串出现次数（标识符 / 调用前缀不被插桩改写）。 */
  function occurrences(source: string, needle: string): number {
    return source.split(needle).length - 1;
  }

  it('应把层间距与类型半权折算各自单点持有（静态声明锚）', () => {
    const source = sourceOf();
    // 插桩不敏感形态：`ignoreStatic` 下只含字面量的静态声明逐字留在沙箱内；含标识符的
    // 初始化式（`CHILD_LAYER_GAP = CHILD_NODE_GAP * 2`）会被包成变异三元（`stryMutAct_*`）并且
    // perTest 覆盖包裹（`stryCov_*(...)`）会打断整表达式的逐字邻接，故只锚能存活的子串与次数
    // ——接线不变性由坐标面（同权重等距 / 自归一化上界）承接。
    for (const declaration of [
      'const CHILD_NODE_SIZE = 20;',
      'const CHILD_NODE_GAP = 80;',
      'const TYPES_WEIGHT = 0.5;',
    ]) {
      expect(source.includes(declaration), `源码应含 ${declaration}`).toBe(true);
    }
    // 单点持有：`CHILD_NODE_GAP * 2` 恰两处（层间距初值 + `distance`）；变异分支只改算符，
    // 该子串仍在未变异分支里留下一次，故次数在沙箱内稳定
    expect(occurrences(source, 'CHILD_NODE_GAP * 2')).toBe(2);
  });

  it('应保持五条力与单点 distance 的接线面（调用前缀计数）', () => {
    const source = sourceOf();
    // 力的条数不增不减：link / charge / collide / x / y 恰五处 `.force(`
    expect(occurrences(source, '.force(')).toBe(5);
    // `strength` 恰五处：link accessor + charge / collide / x / y 各一
    expect(occurrences(source, '.strength(')).toBe(5);
    // `distance` 单点一处：改它会二次影响 collide 的相对关系，必须唯一
    expect(occurrences(source, '.distance(')).toBe(1);
    expect(occurrences(source, '.iterations(')).toBe(2);
    expect(occurrences(source, '.tick()')).toBe(1);
    // 力工厂按裸名锚：插桩器剥类型参数后 `forceLink<…>(` 与 `forceLink(` 两种形态都命中
    for (const force of ['forceLink', 'forceManyBody', 'forceCollide', 'forceX', 'forceY']) {
      expect(source.includes(force), `源码应含 ${force}`).toBe(true);
    }
    expect(source).toMatch(/forceSimulation/);
  });

  it('应让 strength 读归一化权重而非常量（读取面下界 + 否定臂）', () => {
    const source = sourceOf();
    // 变异分支只会复制标识符（2 → 4/5）、从不减少，故断言下界而非等值：任何一项掉回 1 就是
    // 「死字段 / 常量强度」形态回潮（maxWeight = 声明 + accessor；TYPES_WEIGHT = 声明 + 权重式；
    // link.weight = maxWeight 归约 + accessor）；单点性由坐标面（同权重等距 / 自归一化上界）承接
    expect(occurrences(source, 'maxWeight')).toBeGreaterThanOrEqual(2);
    expect(occurrences(source, 'TYPES_WEIGHT')).toBeGreaterThanOrEqual(2);
    expect(occurrences(source, 'link.weight')).toBeGreaterThanOrEqual(2);
    // 否定臂：旧的常量强度形态与随机源零残留
    expect(source.includes('.strength(0.9')).toBe(false);
    expect(source.includes('Math.random')).toBe(false);
  });

  it('应只让聚焦卡片内部的布局受权重影响（入 / 出边分区仍竖直排布）', () => {
    const input = graph(
      ['App', 'App.A', 'App.B', 'Src'],
      [
        relation('App.A', 'App.B', { apis: ['Token'] }),
        relation('Src', 'App', { apis: ['Outer'] }),
      ],
    );
    const context = layout(input);
    expect(context.relations.incoming.map((group) => group.target)).toEqual(['Src']);
    const incoming = context.zones.incoming;
    expect(incoming).not.toBeNull();
    const nodes = incoming?.nodes ?? [];
    expect(nodes.map((node) => node.id)).toEqual(['Src']);
    // 竖直排布的第一个成员落在固定 padding 上（与权重无关）
    expect(nodes[0]?.x).toBe(30);
    expect(context.zones.outgoing).toBeNull();
  });
});

describe('分区派生零正则与空页边界', () => {
  it('应对三段 FQN 焦点只按 detail.children 精确集合取子元素（同前缀兄弟与孙元素不入）', () => {
    const input = graph(
      [
        'Backend.Core.Archi',
        'Backend.Core.Archi.Model',
        'Backend.Core.Archi.Model.Sub',
        'Backend.Core.ArchiApi',
        'Backend.Core.Other',
        'Backend.Core.Archi2.Leaf',
      ],
      [
        relation('Backend.Core.Archi.Model', 'Backend.Core.Archi.Model.Sub'),
        relation('Backend.Core.ArchiApi', 'Backend.Core.Archi'),
        relation('Backend.Core.Archi', 'Backend.Core.Other'),
      ],
      'Backend.Core.Archi',
    );
    const context = layout(input, 'Backend.Core.Archi');
    const insideIds = context.zones.inside.nodes.map((node) => node.id);
    expect(insideIds).toEqual(['Backend.Core.Archi.Model']);
    // 同前缀兄弟 / 点前缀兄弟都不进 `inside`（旧 FQN 前缀正则会把它们卷进来）
    expect(insideIds).not.toContain('Backend.Core.ArchiApi');
    expect(insideIds).not.toContain('Backend.Core.Archi2.Leaf');
    // 孙元素也不进（`children` 只给直接子元素）
    expect(insideIds).not.toContain('Backend.Core.Archi.Model.Sub');
    // 两端皆在 children 集合之外的边不算 inside 依赖
    expect(context.relations.inside).toEqual([]);
    // 分区成员 = 汇总组 target（同目标多条子边只出一枚）
    expect(context.zones.incoming?.nodes.map((node) => node.id)).toEqual(['Backend.Core.ArchiApi']);
    expect(context.zones.outgoing?.nodes.map((node) => node.id)).toEqual(['Backend.Core.Other']);
  });

  it('应零正则残留（toNeighborhood / isChildFqn / new RegExp 皆不在源码）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/graph/use-relation-graph.ts'),
      'utf8',
    );
    for (const retired of ['toNeighborhood', 'isChildFqn', 'new RegExp(', 'replace(']) {
      expect(source.includes(retired), `use-relation-graph.ts 零 ${retired}`).toBe(false);
    }
    expect(source).toContain('detail.children');
    expect(source).toContain('rollup.incoming');
    expect(source).toContain('rollup.outgoing');
  });

  it('应在 page 为 null 时返回 null 且不抛错（空切片 / 空汇总组同样不抛错）', () => {
    const { result } = renderHook(() => useRelationGraph(null, 'App'));
    expect(result.current).toBeNull();

    const empty: RelationGraphPage = {
      detail: { children: [] },
      slice: { elements: [element('App')], relations: [] },
      rollup: { outgoing: [], incoming: [] },
    };
    const context = layout(empty, 'App');
    expect(context.zones.inside.nodes).toEqual([]);
    expect(context.zones.incoming).toBeNull();
    expect(context.zones.outgoing).toBeNull();
    expect(context.relations.inside).toEqual([]);
  });
});

describe('分区成员为汇总组与缓存确定性（本变更）', () => {
  it('应让同目标多条子边只出一枚徽章并保留组并集，直接子元素之间的依赖进 inside', () => {
    const input = graph(
      ['App', 'App.A', 'App.B', 'Dst', 'Src'],
      [
        relation('App.A', 'Dst', { apis: ['load'] }),
        relation('App.B', 'Dst', { types: ['Session'] }),
        relation('Src', 'App.A', { apis: ['load'], types: ['Session'] }),
        relation('App.A', 'App.B', { apis: ['inner'] }),
      ],
    );
    const context = layout(input);

    // 入 / 出分区各一枚徽章（同目标多条子边不重复出节点）
    expect(context.zones.outgoing?.nodes.map((node) => node.id)).toEqual(['Dst']);
    expect(context.zones.incoming?.nodes.map((node) => node.id)).toEqual(['Src']);
    expect(context.relations.outgoing).toHaveLength(1);
    expect(context.relations.outgoing[0]).toMatchObject({
      target: 'Dst',
      apis: ['load'],
      types: ['Session'],
      edges: [
        { from: 'App.A', to: 'Dst' },
        { from: 'App.B', to: 'Dst' },
      ],
    });
    // 直接子元素之间的依赖进 inside（两端皆在 children 集合）
    expect(context.relations.inside.map((edge) => `${edge.from}->${edge.to}`)).toEqual([
      'App.A->App.B',
    ]);
  });

  it('应在同一 page 引用与 focus 重渲时返回相同引用（memo 命中），引用或 focus 变化即重算', () => {
    const input = graph(
      ['App', 'App.A', 'App.B'],
      [relation('App.A', 'App.B', { apis: ['inner'] })],
    );
    const { result, rerender } = renderHook(
      ({ page, focus }: { page: RelationGraphPage; focus: string }) =>
        useRelationGraph(page, focus),
      { initialProps: { page: input, focus: 'App' } },
    );
    const first = result.current;
    expect(first).not.toBeNull();

    // 同一 page 引用与 focus：memo 命中（同一对象引用）
    rerender({ page: input, focus: 'App' });
    expect(result.current).toBe(first);

    // page 引用变化（同内容新对象）→ 重算：新引用、深相等
    const next: RelationGraphPage = {
      detail: { children: [...input.detail.children] },
      slice: { elements: [...input.slice.elements], relations: [...input.slice.relations] },
      rollup: { outgoing: [], incoming: [] },
    };
    rerender({ page: next, focus: 'App' });
    expect(result.current).not.toBe(first);
    expect(result.current).toEqual(first);

    // focus 变化 → 按新焦点重算（memo 依赖含 focus）
    rerender({ page: input, focus: 'App.B' });
    expect(result.current).not.toBe(first);
    expect(result.current?.zones.inside).toBeTruthy();
  });
});

describe('RelationGraphPage / RelationGraphContext 类型面（本变更）', () => {
  it('应把 page 类型钉为 slice / rollup 同形 + detail.children，三分区形状不变', () => {
    expectTypeOf<RelationGraphPage>().toEqualTypeOf<
      Pick<ArchiModulePage, 'slice' | 'rollup'> & { detail: { children: string[] } }
    >();
    expectTypeOf<RelationGraphContext['relations']>().toEqualTypeOf<{
      inside: ArchiRelation[];
      outgoing: ArchiRollupGroup[];
      incoming: ArchiRollupGroup[];
    }>();
    expectTypeOf<RelationGraphContext['zones']['incoming']>().toEqualTypeOf<
      RelationGraphContext['zones']['inside'] | null
    >();
  });
});
