import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import { edgeVisual, granularityDash, markSeverity } from './marks';

/**
 * `marks.ts` 单测：边标记 → 描边色（`edgeVisual`）与声明形态 → 线形（`granularityDash`）
 * 两条**正交通道**的确定性映射、词汇外退化与纯函数性。上一期的「颜色 + 线形同出
 * `edgeVisual`」形态已被拆开：`dasharray` 收面删除，虚线只由 `granularityDash` 给。
 *
 * 纯函数零渲染、零 IPC、零环境垫片。
 */

/** 边标记词汇（封闭四值；与 Rust 侧 `EdgeMark` 词表手工同源）。 */
const EDGE_MARKS = ['none', 'unfulfilled', 'crossKind', 'exempt'] as const;

describe('边标记视觉映射（只出描边色）', () => {
  it('应逐值为四类边给出确定性描边色（状态色）', () => {
    expect(edgeVisual('none')).toEqual({ stroke: 'var(--chart-2)' });
    expect(edgeVisual('unfulfilled')).toEqual({ stroke: 'var(--fail)' });
    expect(edgeVisual('crossKind')).toEqual({ stroke: 'var(--warn)' });
    expect(edgeVisual('exempt')).toEqual({ stroke: 'var(--muted-foreground)' });
  });

  it('应把 unfulfilled 渲成失败色且与 exempt 的灰可分（状态不再借线形表达）', () => {
    const unfulfilled = edgeVisual('unfulfilled');
    const exempt = edgeVisual('exempt');
    expect(unfulfilled.stroke).toBe('var(--fail)');
    expect(unfulfilled.stroke).not.toBe('var(--muted-foreground)');
    expect(unfulfilled.stroke).not.toBe(exempt.stroke);
  });

  it('应在词汇外值上退化为与 none 同款中性样式且不抛错', () => {
    const neutral = edgeVisual('none');
    for (const mark of ['', 'unknown', 'None', 'crosskind', 'UNFULFILLED ']) {
      expect(() => edgeVisual(mark)).not.toThrow();
      expect(edgeVisual(mark)).toEqual(neutral);
    }
  });

  it('应只返回 stroke 一个字段（线形不属颜色通道）', () => {
    for (const mark of [...EDGE_MARKS, 'unknown']) {
      const visual = edgeVisual(mark);
      expect(Object.keys(visual)).toEqual(['stroke']);
      expect(typeof visual.stroke).toBe('string');
      expect(visual.stroke.length).toBeGreaterThan(0);
      expect(edgeVisual(mark)).toEqual(visual);
    }
  });
});

describe('声明形态线形映射', () => {
  it('应只在「apis 空且 types 非空」时给虚线，其余三态皆实线', () => {
    expect(granularityDash({ apis: [], types: ['ArchiGraph'] })).toBe('6 4');
    expect(granularityDash({ apis: ['Token'], types: [] })).toBeNull();
    expect(granularityDash({ apis: ['Token'], types: ['ArchiGraph'] })).toBeNull();
    expect(granularityDash({ apis: [], types: [] })).toBeNull();
  });

  it('应只读两张清单、不读 mark（同清单同输出）', () => {
    // 入参类型是 `Pick<ArchiRelation, 'apis' | 'types'>`：无 mark 字段也可编译可跑
    const relation = { apis: [] as string[], types: ['TypeA', 'TypeB'] };
    expect(granularityDash(relation)).toBe('6 4');
    expect(granularityDash({ ...relation })).toBe(granularityDash(relation));
    expect(granularityDash({ apis: ['X'], types: ['TypeA'] })).toBeNull();
  });

  it('应在四值 × 四态全组合下纯函数等值且不抛错（两通道互不读取）', () => {
    const shapes = [
      { apis: [] as string[], types: [] as string[] },
      { apis: [], types: ['A'] },
      { apis: ['X'], types: [] },
      { apis: ['X'], types: ['A'] },
    ];
    for (const mark of EDGE_MARKS) {
      const visual = edgeVisual(mark);
      for (const shape of shapes) {
        const dash = granularityDash(shape);
        expect(edgeVisual(mark)).toEqual(visual);
        expect(granularityDash(shape)).toBe(dash);
        expect(dash === null || dash === '6 4').toBe(true);
      }
      // 颜色不随清单变：同一 mark 在两对极端清单下颜色逐值相同
      expect(edgeVisual(mark).stroke).toBe(visual.stroke);
    }
  });
});

/** 严重度序（降序）：与 `markSeverity` 单点的四值定义逐位对应。 */
const SEVERITY_ORDER = ['unfulfilled', 'crossKind', 'exempt', 'none'] as const;

describe('边标记严重度序（单点）', () => {
  it('应按 unfulfilled > crossKind > exempt > none 给出四值全序', () => {
    expect(markSeverity('unfulfilled')).toBe(3);
    expect(markSeverity('crossKind')).toBe(2);
    expect(markSeverity('exempt')).toBe(1);
    expect(markSeverity('none')).toBe(0);

    const severities = SEVERITY_ORDER.map((mark) => markSeverity(mark));
    for (let index = 1; index < severities.length; index += 1) {
      expect(severities[index]).toBeLessThan(severities[index - 1]);
    }
    // `crossKind` 当前无生产者仍参与比较（不得被裁出序）
    expect(markSeverity('crossKind')).toBeGreaterThan(markSeverity('exempt'));
    expect(markSeverity('crossKind')).toBeLessThan(markSeverity('unfulfilled'));
  });

  it('应把词表外值按 none 参与比较且不抛错', () => {
    const long = 'X'.repeat(1001);
    for (const mark of ['', 'UNFULFILLED', 'unknown', 'none ', '🙂', long]) {
      expect(() => markSeverity(mark)).not.toThrow();
      expect(markSeverity(mark)).toBe(0);
      expect(markSeverity(mark)).toBe(markSeverity('none'));
    }
  });

  it('应是纯函数且源码四值全定义（crossKind 零裁剪）', () => {
    for (const mark of [...SEVERITY_ORDER, 'unknown']) {
      expect(markSeverity(mark)).toBe(markSeverity(mark));
      expect(typeof markSeverity(mark)).toBe('number');
      expect(Number.isFinite(markSeverity(mark))).toBe(true);
    }

    const source = readFileSync(resolve('src/views/architecture/lib/marks.ts'), 'utf8');
    // 三条显式分支 + 缺省 0：四值全定义（`crossKind` 零裁剪）。
    // 插桩不敏感形态：Stryker 沙箱把 switch 标签包成
    // `case stryMutAct_*(…) ? "" : (stryCov_*(…), 'unfulfilled'):`，`case '…':` 的逐字
    // 邻接随之消失 ⇒ 锚「同一行内 `case` → 字面量 → 冒号」的骨架（字面量不经插桩改写），
    // 并以 `case` 关键字总数对账（零第四条分支）。
    const labels = [...source.matchAll(/case[^\n]*'([A-Za-z]+)'[^\n]*:/g)].map((match) => match[1]);
    expect(new Set(labels)).toEqual(new Set(['unfulfilled', 'crossKind', 'exempt']));
    expect(source.match(/\bcase\b/g) ?? []).toHaveLength(labels.length);
    expect(source).toMatch(/\bdefault\s*:/);
  });
});
