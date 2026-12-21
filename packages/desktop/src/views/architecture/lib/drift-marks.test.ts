import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import type {
  ArchiDriftEntry,
  ArchiDriftReport,
  ArchiDriftSuppressedEntry,
  ArchiGraph,
  ArchiRelation,
  ArchiRollupGroup,
} from '../../../types/generated/bindings';
import { driftMarks, rollupGroupMark } from './drift-marks';

/**
 * `driftMarks` 单测：只读 `errors[] ∪ warnings[]` 的声明侧条目与 `suppressed[]` 两段——
 * `unfulfilledDeclaration` → 边 `unfulfilled`、`suppressed` → 边 `exempt`（reason）、
 * 其余保持 `none`；只产边标记（节点标记不呈现，元素 `mark` 原样透传）；畸形报告不抛错。
 *
 * 零 mock：生成绑定的报告 / 图类型字面量直构，纯函数直调。
 */

/** 两元素一关系的健康图（标记全 `none`）。 */
function graph(): ArchiGraph {
  return {
    elements: [
      {
        fqn: 'App.Auth',
        kind: 'composite',
        api: 'declared',
        path: ['./src/auth/'],
        summary: '认证域',
        metadata: {},
        modelFile: '.dev-team/architecture/graph/model/03-auth.toml',
        modelLine: 3,
        entry: null,
        doc: null,
        mark: 'none',
      },
      {
        fqn: 'App.Billing',
        kind: 'composite',
        api: 'declared',
        path: ['./src/billing/'],
        summary: '计费域',
        metadata: {},
        modelFile: '.dev-team/architecture/graph/model/03-auth.toml',
        modelLine: 9,
        entry: null,
        doc: null,
        mark: 'none',
      },
    ],
    relations: [
      {
        from: 'App.Auth',
        to: 'App.Billing',
        description: '认证读取计费配置',
        mark: 'none',
        reason: null,
        apis: [],
        types: [],
      },
    ],
    diagnostics: [],
  };
}

/** 单条声明侧条目（`warnings[]` 形态；观察桶退役后它与 `errors[]` 同形）。 */
function observation(from: string, to: string): ArchiDriftEntry {
  return {
    kind: 'unfulfilledDeclaration',
    from,
    to,
    message: `本次扫描面内未见 ${from} → ${to} 的 import`,
    occurrences: [],
  };
}

/** 单条成对锚点豁免留痕。 */
function suppressed(from: string, to: string, reason: string): ArchiDriftSuppressedEntry {
  return {
    kind: 'undeclaredDependency',
    element: null,
    from,
    to,
    reason,
  };
}

/** 报告（只填两段；其余字段取稳定默认值）。 */
function report(
  overrides: Partial<Pick<ArchiDriftReport, 'warnings' | 'suppressed' | 'errors' | 'status'>> = {},
): ArchiDriftReport {
  return {
    version: 5,
    timestamp: '2026-10-20T08:31:12Z',
    root: '/ws',
    change: null,
    modelHash: 'sha256:00ff',
    model: {
      elements: 2,
      relations: 1,
      structuralErrors: [],
      warnings: [],
    },
    scan: {
      scannedFiles: 2,
      excluded: [],
      unmatchedFiles: [],
      matched: [],
      unresolved: [],
    },
    errors: [],
    warnings: [],
    suppressed: [],
    apiFindings: [],
    status: 'clean',
    ...overrides,
  };
}

/** 边标记（按 `(from, to)` 查）。 */
function edgeMark(result: ArchiGraph, from: string, to: string) {
  return result.relations.find((relation) => relation.from === from && relation.to === to);
}

describe('driftMarks 空报告面', () => {
  it('应在报告为 null 时原样返回入参图', () => {
    const input = graph();
    const result = driftMarks(null, input);
    expect(result).toEqual(input);
    expect(result.relations.every((relation) => relation.mark === 'none')).toBe(true);
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应在 clean / skipped / noChanges 三态报告下保持全 none', () => {
    for (const status of ['clean', 'skipped', 'noChanges'] as const) {
      const result = driftMarks(report({ status }), graph());
      expect(result.relations[0]?.mark, `${status} 态边零标记`).toBe('none');
      expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
    }
  });

  it('应只在两段非空时标记——errors / warnings 非空但两段空 => 全 none', () => {
    const result = driftMarks(
      report({
        status: 'errors',
        errors: [
          {
            kind: 'undeclaredDependency',
            from: 'App.Auth',
            to: 'App.Billing',
            message: '未声明依赖',
            occurrences: [],
          },
        ],
      }),
      graph(),
    );
    expect(result.relations[0]?.mark).toBe('none');
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });
});

describe('driftMarks 未兑现声明', () => {
  it('应只把未兑现声明的边标为 unfulfilled（节点标记不派生）', () => {
    const result = driftMarks(
      report({ warnings: [observation('App.Auth', 'App.Billing')] }),
      graph(),
    );
    expect(edgeMark(result, 'App.Auth', 'App.Billing')?.mark).toBe('unfulfilled');
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应在 errors[] 命中未兑现声明时标 unfulfilled 且 reason 为 null（节点标记不派生）', () => {
    const result = driftMarks(
      report({ status: 'errors', errors: [observation('App.Auth', 'App.Billing')] }),
      graph(),
    );
    const edge = edgeMark(result, 'App.Auth', 'App.Billing');
    expect(edge?.mark).toBe('unfulfilled');
    expect(edge?.reason).toBeNull();
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应在仅 warnings[] 命中（errors 空）时仍标 unfulfilled——取数层不区分三条降级档', () => {
    const payload = report({
      status: 'warnings',
      errors: [],
      warnings: [observation('App.Auth', 'App.Billing')],
    });
    expect(payload.errors).toHaveLength(0);
    expect(payload.warnings).toHaveLength(1);

    const result = driftMarks(payload, graph());
    expect(edgeMark(result, 'App.Auth', 'App.Billing')?.mark).toBe('unfulfilled');
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应在两段各命中一条时标两条边，同一元素对两段都命中只标一条边', () => {
    const input = graph();
    input.elements.push({
      fqn: 'App.Search',
      kind: 'composite',
      api: 'declared',
      path: ['./src/search/'],
      summary: null,
      metadata: {},
      modelFile: '.dev-team/architecture/graph/model/03-auth.toml',
      modelLine: 15,
      entry: null,
      doc: null,
      mark: 'none',
    });
    input.relations.push({
      from: 'App.Auth',
      to: 'App.Search',
      description: null,
      mark: 'none',
      reason: null,
      apis: [],
      types: [],
    });

    // 两段各命中一条不同元素对
    const split = driftMarks(
      report({
        errors: [observation('App.Auth', 'App.Billing')],
        warnings: [observation('App.Auth', 'App.Search')],
      }),
      input,
    );
    expect(edgeMark(split, 'App.Auth', 'App.Billing')?.mark).toBe('unfulfilled');
    expect(edgeMark(split, 'App.Auth', 'App.Search')?.mark).toBe('unfulfilled');
    expect(split.relations.filter((relation) => relation.mark === 'unfulfilled')).toHaveLength(2);

    // 同一元素对两段都命中 ⇒ 集合去重，仍只一条边
    const both = driftMarks(
      report({
        errors: [observation('App.Auth', 'App.Billing')],
        warnings: [observation('App.Auth', 'App.Billing')],
      }),
      input,
    );
    expect(both.relations.filter((relation) => relation.mark === 'unfulfilled')).toHaveLength(1);
    expect(edgeMark(both, 'App.Auth', 'App.Billing')?.mark).toBe('unfulfilled');
    expect(edgeMark(both, 'App.Auth', 'App.Billing')?.reason).toBeNull();
  });

  it('应在同一 from 对 3 个 to 时标 3 条边且元素标记不变', () => {
    const input = graph();
    input.elements.push(
      {
        fqn: 'App.Search',
        kind: 'composite',
        api: 'declared',
        path: ['./src/search/'],
        summary: null,
        metadata: {},
        modelFile: '.dev-team/architecture/graph/model/03-auth.toml',
        modelLine: 15,
        entry: null,
        doc: null,
        mark: 'none',
      },
      {
        fqn: 'App.Docs',
        kind: 'composite',
        api: 'declared',
        path: ['./src/docs/'],
        summary: null,
        metadata: {},
        modelFile: '.dev-team/architecture/graph/model/03-auth.toml',
        modelLine: 21,
        entry: null,
        doc: null,
        mark: 'none',
      },
    );
    input.relations.push(
      {
        from: 'App.Auth',
        to: 'App.Search',
        description: null,
        mark: 'none',
        reason: null,
        apis: [],
        types: [],
      },
      {
        from: 'App.Auth',
        to: 'App.Docs',
        description: null,
        mark: 'none',
        reason: null,
        apis: [],
        types: [],
      },
    );
    const result = driftMarks(
      report({
        warnings: [
          observation('App.Auth', 'App.Billing'),
          observation('App.Auth', 'App.Search'),
          observation('App.Auth', 'App.Docs'),
        ],
      }),
      input,
    );
    const marked = result.relations.filter((relation) => relation.mark === 'unfulfilled');
    expect(marked).toHaveLength(3);
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });
});

describe('driftMarks 豁免留痕', () => {
  it.each(['undeclaredDependency', 'unfulfilledDeclaration'] as const)(
    '应在 kind = %s 的成对锚点条目下把边标为 exempt 并带 reason',
    (kind) => {
      const entry: ArchiDriftSuppressedEntry = {
        ...suppressed('App.Auth', 'App.Billing', '迁移期'),
        kind,
      };
      const result = driftMarks(report({ suppressed: [entry] }), graph());
      const edge = edgeMark(result, 'App.Auth', 'App.Billing');
      expect(edge?.mark).toBe('exempt');
      expect(edge?.reason).toBe('迁移期');
      expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
    },
  );

  it('应在 reason 为空串时如实透传空串（不擅自补文案）', () => {
    const result = driftMarks(
      report({ suppressed: [suppressed('App.Auth', 'App.Billing', '')] }),
      graph(),
    );
    const edge = edgeMark(result, 'App.Auth', 'App.Billing');
    expect(edge?.mark).toBe('exempt');
    expect(edge?.reason).toBe('');
  });

  it('应在同一元素对同时命中两段时取 unfulfilled', () => {
    const result = driftMarks(
      report({
        warnings: [observation('App.Auth', 'App.Billing')],
        suppressed: [suppressed('App.Auth', 'App.Billing', '迁移期')],
      }),
      graph(),
    );
    const edge = edgeMark(result, 'App.Auth', 'App.Billing');
    expect(edge?.mark).toBe('unfulfilled');
    expect(edge?.reason).toBeNull();
  });
});

describe('driftMarks 未命中与既有标记', () => {
  it('应在报告条目指向不存在的边 / 元素时不新增节点也不抛错', () => {
    const input = graph();
    const result = driftMarks(
      report({
        warnings: [observation('App.Ghost', 'App.Nowhere')],
        suppressed: [suppressed('App.Nobody', 'App.Nothing', 'x')],
      }),
      input,
    );
    expect(result.elements).toHaveLength(input.elements.length);
    expect(result.relations).toHaveLength(input.relations.length);
    expect(result.relations.every((relation) => relation.mark === 'none')).toBe(true);
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应保持既有 crossKind 标记不被覆写', () => {
    const input = graph();
    input.relations[0] = { ...input.relations[0]!, mark: 'crossKind' };
    const result = driftMarks(report({ warnings: [] }), input);
    expect(result.relations[0]?.mark).toBe('crossKind');
  });

  it('应在空图 + 非空报告时返回空图', () => {
    const empty: ArchiGraph = { elements: [], relations: [], diagnostics: [] };
    const result = driftMarks(
      report({ warnings: [observation('App.Auth', 'App.Billing')] }),
      empty,
    );
    expect(result.elements).toEqual([]);
    expect(result.relations).toEqual([]);
  });
});

describe('driftMarks 取数面源码自证', () => {
  /** 源文件全文（vitest 以包根为 cwd，`src/**` 为稳定相对面）。 */
  function sourceOf(relative: string): string {
    return readFileSync(resolve(process.cwd(), relative), 'utf8');
  }

  it('应零引用 observations（取数面只读 errors ∪ warnings ∪ suppressed 三段）', () => {
    const source = sourceOf('src/views/architecture/lib/drift-marks.ts');
    expect(source.includes('observations'), 'drift-marks.ts 零 observations').toBe(false);
    expect(source).toContain('report.errors');
    expect(source).toContain('report.warnings');
    expect(source).toContain('report.suppressed');
  });

  it('应零 FileTreeMark 分支（`ambiguous` 在取数面与视觉映射面均零命中）', () => {
    for (const relative of [
      'src/views/architecture/lib/drift-marks.ts',
      'src/views/architecture/lib/marks.ts',
    ]) {
      const source = sourceOf(relative);
      // 文件树词表五→四只动 `FileTreeMark` 自身，两处视觉映射零分支可触达
      expect(source.includes('FileTreeMark'), `${relative} 零 FileTreeMark`).toBe(false);
      expect(source.includes('ambiguous'), `${relative} 零 ambiguous`).toBe(false);
    }
  });

  it('应把 unfulfilled 的 doc 措辞换成状态色（旧「灰虚线」叙述零残留）', () => {
    const source = sourceOf('src/views/architecture/lib/drift-marks.ts');
    expect(source.includes('灰虚线'), 'drift-marks.ts 零「灰虚线」叙述').toBe(false);
    expect(source).toContain('状态色');
  });
});

describe('driftMarks 纯函数性', () => {
  it('应不改写入参且两次调用结果深相等', () => {
    const input = graph();
    const snapshot = structuredClone(input);
    const first = driftMarks(report({ warnings: [observation('App.Auth', 'App.Billing')] }), input);
    const second = driftMarks(
      report({ warnings: [observation('App.Auth', 'App.Billing')] }),
      input,
    );
    expect(input).toEqual(snapshot);
    expect(first).toEqual(second);
    expect(first).not.toBe(input);
  });

  it('应在 1000 条观察 + 1000 条豁免 + 1000 条边时正确标记且不爆时', () => {
    const big: ArchiGraph = { elements: [], relations: [], diagnostics: [] };
    for (let index = 0; index < 1000; index += 1) {
      big.elements.push({
        fqn: `App.E${index}`,
        kind: 'module',
        api: 'declared',
        path: [`./src/e${index}/`],
        summary: null,
        metadata: {},
        modelFile: '.dev-team/architecture/graph/model/09-big.toml',
        modelLine: index + 1,
        entry: null,
        doc: null,
        mark: 'none',
      });
      big.relations.push({
        from: `App.E${index}`,
        to: `App.E${(index + 1) % 1000}`,
        description: null,
        mark: 'none',
        reason: null,
        apis: [],
        types: [],
      });
    }
    const observations: ArchiDriftEntry[] = [];
    const suppressedEntries: ArchiDriftSuppressedEntry[] = [];
    for (let index = 0; index < 1000; index += 1) {
      observations.push(observation(`App.E${index}`, `App.E${(index + 1) % 1000}`));
      suppressedEntries.push(suppressed(`App.E${index}`, `App.E${(index + 2) % 1000}`, 'r'));
    }
    const result = driftMarks(
      report({ warnings: observations, suppressed: suppressedEntries }),
      big,
    );
    // 每个 (from, to) 都命中声明侧条目 ⇒ 全部 unfulfilled（声明侧优先）
    expect(result.relations.every((relation) => relation.mark === 'unfulfilled')).toBe(true);
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });
});

describe('driftMarks 畸形报告降级', () => {
  it('应忽略越集 kind 与空串 FQN 等畸形条目而不抛错', () => {
    const malformed = {
      ...report(),
      warnings: [
        { kind: 'unusedDeclaration', from: 'App.Auth', to: 'App.Billing', message: 'x' },
        { kind: 'someFutureKind', from: 'App.Auth', to: 'App.Billing', message: 'x' },
        { kind: 'unfulfilledDeclaration', from: '', to: '', message: 'x' },
      ],
      suppressed: [{ kind: 'undeclaredDependency', element: null, from: '', to: '', reason: '' }],
    } as unknown as ArchiDriftReport;
    const result = driftMarks(malformed, graph());
    expect(result.relations[0]?.mark).toBe('none');
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应在声明侧为空而 suppressed 为畸形值时降级为零标记', () => {
    const malformed = {
      ...report(),
      warnings: [],
      suppressed: 'not-an-array',
    } as unknown as ArchiDriftReport;
    expect(() => driftMarks(malformed, graph())).not.toThrow();
    const result = driftMarks(malformed, graph());
    expect(result.relations[0]?.mark).toBe('none');
  });
});

describe('driftMarks 按检查项屏蔽的新留痕形状', () => {
  it('应在任意 kind 的成对锚点条目下置 exempt（不按 kind 过滤）', () => {
    for (const kind of [
      'unusedDeclaration',
      'siblingOverlap',
      'ancestorContainment',
      'globImport',
      'apiRefMissing',
    ]) {
      const entry: ArchiDriftSuppressedEntry = {
        kind,
        element: null,
        from: 'App.Auth',
        to: 'App.Billing',
        reason: `${kind} 存量`,
      };
      const result = driftMarks(report({ suppressed: [entry] }), graph());
      const edge = edgeMark(result, 'App.Auth', 'App.Billing');
      expect(edge?.mark, `kind = ${kind} 的成对条目置 exempt`).toBe('exempt');
      expect(edge?.reason).toBe(`${kind} 存量`);
    }
  });

  it('应在单元素锚点条目（from / to 为 null）时跳过且不崩溃', () => {
    const single: ArchiDriftSuppressedEntry = {
      kind: 'apiWithoutPath',
      element: 'App.Ghost',
      from: null,
      to: null,
      reason: '存量',
    };
    const result = driftMarks(report({ suppressed: [single] }), graph());
    expect(result.relations.every((relation) => relation.mark === 'none')).toBe(true);
    expect(result.elements.every((element) => element.mark === 'none')).toBe(true);
  });

  it('应在 from 或 to 任一为 null 时跳过（不生成 null->… 键）', () => {
    const partial = [
      {
        kind: 'undeclaredDependency',
        element: null,
        from: 'App.Auth',
        to: null,
        reason: '缺 to',
      },
      {
        kind: 'undeclaredDependency',
        element: null,
        from: null,
        to: 'App.Billing',
        reason: '缺 from',
      },
    ] as ArchiDriftSuppressedEntry[];
    const result = driftMarks(report({ suppressed: partial }), graph());
    expect(result.relations.every((relation) => relation.mark === 'none')).toBe(true);
  });

  it('应在同一元素对两条成对条目下按报告出现序以 \n 拼接 reason 且 kind 不影响判定', () => {
    const entries: ArchiDriftSuppressedEntry[] = [
      {
        kind: 'undeclaredDependency',
        element: null,
        from: 'App.Auth',
        to: 'App.Billing',
        reason: '首条理由',
      },
      {
        kind: 'unusedDeclaration',
        element: null,
        from: 'App.Auth',
        to: 'App.Billing',
        reason: '后条理由',
      },
    ];
    const result = driftMarks(report({ suppressed: entries }), graph());
    const edge = edgeMark(result, 'App.Auth', 'App.Billing');
    expect(edge?.mark).toBe('exempt');
    expect(edge?.reason).toBe('首条理由\n后条理由');
  });

  it('应在 suppressed 为空数组时全边保持 none', () => {
    const result = driftMarks(report({ suppressed: [] }), graph());
    expect(result.relations.every((relation) => relation.mark === 'none')).toBe(true);
  });

  it('应只消费成对锚点三键（源码零 via / file / line 读取）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/drift-marks.ts'),
      'utf8',
    );
    expect(source).toContain('entry.from');
    expect(source).toContain('entry.to');
    expect(source).toContain('entry.reason');
    for (const retired of ['entry.via', 'entry.file', 'entry.line', 'ArchiSuppressVia']) {
      expect(source.includes(retired), `drift-marks.ts 零 ${retired}`).toBe(false);
    }
    // 插桩不敏感形态：`||` 逻辑表达式在沙箱内被 `stryMutAct_*` / `stryCov_*` 拆开，
    // 只锚两侧空判与跳过关键字；成对 / 单元素条目的跳过行为由上方渲染断言承载。
    expect(source).toContain('entry.from === null');
    expect(source).toContain('entry.to === null');
    expect(source).toContain('continue;');
  });
});

// ---------------------------------------------------------------------------
// 切片入参（与整图同源）与 `rollupGroupMark` 组级聚合
// ---------------------------------------------------------------------------

/** 已带标记的切片叶子边（`rollupGroupMark` 的 `relations` 入参形态）。 */
function markedRelation(
  from: string,
  to: string,
  mark: ArchiRelation['mark'],
  reason: string | null = null,
): ArchiRelation {
  return { from, to, description: null, mark, reason, apis: [], types: [] };
}

/** 汇总组（`edges` 按给入序，即模型 `(from, to)` 序）。 */
function rollupGroup(target: string, edges: [string, string][]): ArchiRollupGroup {
  return {
    target,
    description: edges.map(([from, to]) => `[${from} -> ${to}]\n`).join(''),
    apis: [],
    types: [],
    edges: edges.map(([from, to]) => ({ from, to })),
  };
}

describe('driftMarks 喂切片与喂整图一致', () => {
  it('应在切片入参与同源整图上逐边标记相等（键同叶子 (from, to)）', () => {
    const whole = graph();
    const slice: ArchiGraph = {
      elements: whole.elements,
      relations: whole.relations,
      diagnostics: [],
    };
    const drift = report({ errors: [observation('App.Auth', 'App.Billing')] });

    const fromWhole = driftMarks(drift, whole);
    const fromSlice = driftMarks(drift, slice);
    expect(fromSlice.relations).toEqual(fromWhole.relations);
    expect(fromSlice.relations.map((relation) => [relation.mark, relation.reason])).toEqual([
      ['unfulfilled', null],
    ]);
    expect(fromSlice.relations[0].from).toBe('App.Auth');
    expect(fromSlice.relations[0].to).toBe('App.Billing');
  });

  it('应在切片入参上同样以 reason 标 exempt（切片外元素不出现）', () => {
    const whole = graph();
    const slice: ArchiGraph = {
      elements: whole.elements,
      relations: whole.relations,
      diagnostics: [],
    };
    const drift = report({
      suppressed: [suppressed('App.Auth', 'App.Billing', '平台层特例')],
    });
    const fromWhole = driftMarks(drift, whole);
    const fromSlice = driftMarks(drift, slice);
    expect(fromSlice.relations[0].mark).toBe('exempt');
    expect(fromSlice.relations[0].reason).toBe('平台层特例');
    expect(fromSlice.relations).toEqual(fromWhole.relations);

    const tiny: ArchiGraph = {
      elements: [whole.elements[0]],
      relations: [],
      diagnostics: [],
    };
    const result = driftMarks(drift, tiny);
    expect(result.elements.map((element) => element.fqn)).toEqual(['App.Auth']);
    expect(result.relations).toEqual([]);
  });
});

describe('rollupGroupMark 组级聚合', () => {
  it('应取组内最严重的贡献子边标记（unfulfilled > crossKind > exempt > none）', () => {
    const group = rollupGroup('App.Billing', [
      ['App.Auth', 'App.Billing'],
      ['App.Auth.Role', 'App.Billing'],
      ['App.Auth.Token', 'App.Billing'],
    ]);

    expect(
      rollupGroupMark(group, [
        markedRelation('App.Auth', 'App.Billing', 'none'),
        markedRelation('App.Auth.Role', 'App.Billing', 'exempt', '平台层特例'),
        markedRelation('App.Auth.Token', 'App.Billing', 'unfulfilled'),
      ]).mark,
    ).toBe('unfulfilled');

    expect(
      rollupGroupMark(group, [
        markedRelation('App.Auth', 'App.Billing', 'none'),
        markedRelation('App.Auth.Role', 'App.Billing', 'exempt', '平台层特例'),
      ]).mark,
    ).toBe('exempt');

    expect(
      rollupGroupMark(group, [
        markedRelation('App.Auth', 'App.Billing', 'none'),
        markedRelation('App.Auth.Role', 'App.Billing', 'none'),
        markedRelation('App.Auth.Token', 'App.Billing', 'none'),
      ]).mark,
    ).toBe('none');

    expect(
      rollupGroupMark(group, [
        markedRelation('App.Auth', 'App.Billing', 'exempt', '平台层特例'),
        markedRelation('App.Auth.Role', 'App.Billing', 'crossKind'),
      ]).mark,
    ).toBe('crossKind');
  });

  it('应只把带 reason 的贡献子边拼成 [<from> -> <to>]\\n <reason>\\n 且顺序与入参数组无关', () => {
    const group = rollupGroup('App.Billing', [
      ['App.Auth', 'App.Billing'],
      ['App.Auth.Role', 'App.Billing'],
      ['App.Auth.Token', 'App.Billing'],
    ]);
    const relations = [
      markedRelation('App.Auth', 'App.Billing', 'exempt', '平台层特例'),
      markedRelation('App.Auth.Role', 'App.Billing', 'unfulfilled'),
      markedRelation('App.Auth.Token', 'App.Billing', 'exempt', '临时豁免'),
    ];

    const result = rollupGroupMark(group, relations);
    expect(result.mark).toBe('unfulfilled');
    expect(result.reason).toBe(
      '[App.Auth -> App.Billing]\n 平台层特例\n[App.Auth.Token -> App.Billing]\n 临时豁免\n',
    );

    const shuffled = rollupGroupMark(group, [...relations].reverse());
    expect(shuffled.reason).toBe(result.reason);
    expect(shuffled.mark).toBe(result.mark);
  });

  it('应在全无 reason / 空组 / 未见关系三形态下退化为 none 与 null', () => {
    const group = rollupGroup('App.Billing', [
      ['App.Auth', 'App.Billing'],
      ['App.Auth.Token', 'App.Billing'],
    ]);
    const noReason = rollupGroupMark(group, [
      markedRelation('App.Auth', 'App.Billing', 'unfulfilled'),
      markedRelation('App.Auth.Token', 'App.Billing', 'exempt'),
    ]);
    expect(noReason.mark).toBe('unfulfilled');
    expect(noReason.reason).toBeNull();

    expect(
      rollupGroupMark(rollupGroup('App.Billing', []), [
        markedRelation('App.Auth', 'App.Billing', 'unfulfilled'),
      ]),
    ).toEqual({ mark: 'none', reason: null });

    expect(rollupGroupMark(group, [])).toEqual({ mark: 'none', reason: null });
    expect(rollupGroupMark(group, [markedRelation('Other', 'Node', 'unfulfilled')])).toEqual({
      mark: 'none',
      reason: null,
    });
  });

  it('应是纯函数且不改写入参与确定性', () => {
    const group = rollupGroup('App.Billing', [['App.Auth', 'App.Billing']]);
    const relations = [markedRelation('App.Auth', 'App.Billing', 'exempt', '平台层特例')];
    const groupBefore = JSON.parse(JSON.stringify(group));
    const relationsBefore = JSON.parse(JSON.stringify(relations));

    const first = rollupGroupMark(group, relations);
    const second = rollupGroupMark(group, relations);
    expect(second).toEqual(first);
    expect(group).toEqual(groupBefore);
    expect(relations).toEqual(relationsBefore);
  });
});
