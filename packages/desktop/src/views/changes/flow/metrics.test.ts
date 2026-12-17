import { describe, expect, it } from 'vite-plus/test';

import {
  aggregateChangeMetrics,
  runningDurationLabel,
  settledDurationLabel,
  totalDurationLabel,
} from './metrics';
import type { RuntimeFlowNode } from './types';

// ---------------------------------------------------------------------------
// metrics 纯函数直测（desktop-step-running-snapshot / D8 / D10）：零 mock——
// `formatDurationMs` 模块私有不导出（knip test-only export 纪律），分级断言
// 全部经两个导出标签函数（settled / running）覆盖；now 参数注入（running）
// 零 Date.now() 依赖。缺席 / 0ms 判定收本模块单点：`startedAt <= 0` /
// `endedAt <= startedAt` 口径逐用例钉死，调用侧无 0 魔数散落（R4）。
// ---------------------------------------------------------------------------

describe('settledDurationLabel：已收口步耗时段（缺席判定单点）', () => {
  it('分秒级分级互斥：(1_000_000, 1_200_000) 差 200_000ms → "3m20s"（不落秒小数）', () => {
    expect(settledDurationLabel(1_000_000, 1_200_000)).toBe('3m20s');
  });

  it('秒级一位小数：(1_000_000, 1_001_234) → "1.2s"、(1_000_000, 1_059_900) → "59.9s"', () => {
    expect(settledDurationLabel(1_000_000, 1_001_234)).toBe('1.2s');
    expect(settledDurationLabel(1_000_000, 1_059_900)).toBe('59.9s');
  });

  it('时级两位补零分：差 3_600_000 → "1h00m"、差 3_900_000 → "1h05m"、差 7_200_000 → "2h00m"', () => {
    expect(settledDurationLabel(1_000_000, 1_000_000 + 3_600_000)).toBe('1h00m');
    expect(settledDurationLabel(1_000_000, 1_000_000 + 3_900_000)).toBe('1h05m');
    expect(settledDurationLabel(1_000_000, 1_000_000 + 7_200_000)).toBe('2h00m');
  });

  it('999ms → "1.0s"（秒阶边界留痕，D8）', () => {
    expect(settledDurationLabel(1_000_000, 1_000_999)).toBe('1.0s');
  });

  it('ended == started（0ms 瞬步）→ null（省显——调用侧不渲染该段）', () => {
    expect(settledDurationLabel(1_000_000, 1_000_000)).toBeNull();
  });

  it('ended < started（逆序 / 容差）→ null（`<=` 判定省显）', () => {
    expect(settledDurationLabel(1_000_000, 999_999)).toBeNull();
  });

  it('startedAt = 0（旧库行缺省）→ "-"；startedAt < 0 → "-"（缺席判定单点，R4）', () => {
    expect(settledDurationLabel(0, 1_200_000)).toBe('-');
    expect(settledDurationLabel(-1, 1_200_000)).toBe('-');
  });

  it('endedAt = null（running / 库读史残留）→ "-"', () => {
    expect(settledDurationLabel(1_000_000, null)).toBe('-');
  });

  it('startedAt / endedAt 含 NaN → 不抛错（缺席或原样分级，无抛错路径）', () => {
    expect(() => settledDurationLabel(Number.NaN, 1_200_000)).not.toThrow();
    expect(() => settledDurationLabel(1_000_000, Number.NaN)).not.toThrow();
    // endedAt = NaN 非 null 且不满足 <= 判定（NaN 比较）→ 落分级臂但不炸
    expect(typeof settledDurationLabel(1_000_000, Number.NaN)).toBe('string');
  });
});

describe('runningDurationLabel：running 走秒段（now 参数注入纯函数）', () => {
  it('秒级：(1_000_000, 1_001_234) → "1.2s"（零 Date.now() 依赖）', () => {
    expect(runningDurationLabel(1_000_000, 1_001_234)).toBe('1.2s');
  });

  it('时阶界：(1, 3_600_000) 差 3_599_999 → "59m59s"；(1, 3_600_001) → "1h00m"', () => {
    expect(runningDurationLabel(1, 3_600_000)).toBe('59m59s');
    expect(runningDurationLabel(1, 3_600_001)).toBe('1h00m');
  });

  it('长跑形态：差 7_200_000 → "2h00m"', () => {
    expect(runningDurationLabel(1, 1 + 7_200_000)).toBe('2h00m');
  });

  it('startedAt = 0 → "-"；startedAt < 0 → "-"（缺席口径与 settled 同源单点）', () => {
    expect(runningDurationLabel(0, 1_001_234)).toBe('-');
    expect(runningDurationLabel(-1, 1_001_234)).toBe('-');
  });

  it('now == startedAt（刚起步 0ms）→ "0.0s"（running 恒显、无省显路径）', () => {
    expect(runningDurationLabel(1_000_000, 1_000_000)).toBe('0.0s');
  });

  it('now < startedAt（时钟回拨形态）→ 不抛错、非空串输出（负差防御）', () => {
    let label: string | undefined;
    expect(() => {
      label = runningDurationLabel(1_000_000, 999_999);
    }).not.toThrow();
    expect(typeof label).toBe('string');
    expect(label!.length).toBeGreaterThan(0);
  });
});

// ---------------------------------------------------------------------------
// 变更整体汇总（aggregateChangeMetrics / totalDurationLabel）：耗时 = 全部步
// 耗时累加（步间暂停不计——只累加步自身持续时长）、token = workerAgent 步累加。
// ---------------------------------------------------------------------------

/** 宽松默认值构造图节点（仅汇总相关字段在用例中覆盖）。 */
function metricNode(overrides: Partial<RuntimeFlowNode> = {}): RuntimeFlowNode {
  return {
    id: 'run:implement:1:executor',
    kind: 'runtime',
    phase: 'implement',
    attempt: 1,
    colIndex: 3,
    order: 0,
    parentId: 'col:implement',
    runId: 'run-1727',
    runStepKind: 'executor',
    group: 'workerAgent',
    role: 'executor',
    instanceNo: 0,
    status: 'passed',
    sessionId: 'ses-exec-1',
    detail: null,
    outputRef: null,
    startedAt: 1_000_000,
    endedAt: 1_002_000,
    tokenInput: 100,
    tokenOutput: 20,
    live: false,
    ...overrides,
  };
}

describe('aggregateChangeMetrics：变更整体耗时与 token 汇总', () => {
  it('耗时 = 各步持续时长累加（步间空隙 / 暂停不计）；token 仅累加 workerAgent 步', () => {
    const metrics = aggregateChangeMetrics(
      [
        metricNode({ startedAt: 1_000, endedAt: 4_000, tokenInput: 12_000, tokenOutput: 3_000 }),
        metricNode({
          startedAt: 5_000_000,
          endedAt: 5_200_000,
          group: 'workerAgent',
          tokenInput: 1_000,
          tokenOutput: 500,
        }),
        metricNode({
          startedAt: 9_000_000,
          endedAt: 9_050_000,
          group: 'toolStep',
          runStepKind: 'staticCheck',
          role: null,
          tokenInput: 999,
          tokenOutput: 999,
        }),
      ],
      0,
    );
    expect(metrics.stepCount).toBe(3);
    expect(metrics.durationMs).toBe(3_000 + 200_000 + 50_000);
    expect(metrics.tokenInput).toBe(13_000);
    expect(metrics.tokenOutput).toBe(3_500);
    expect(metrics.totalTokens).toBe(16_500);
  });

  it('空步数组 → durationMs null、token 归零（整行省显判据）', () => {
    expect(aggregateChangeMetrics([], 1_000)).toEqual({
      stepCount: 0,
      durationMs: null,
      tokenInput: 0,
      tokenOutput: 0,
      totalTokens: 0,
    });
  });

  it('仅活面 running 步按 now 走秒；库读史 running 残留（live=false, endedAt=null）不计入', () => {
    const liveStep = metricNode({
      status: 'running',
      endedAt: null,
      live: true,
      startedAt: 1_000,
      tokenInput: null,
      tokenOutput: null,
    });
    expect(aggregateChangeMetrics([liveStep], 3_500).durationMs).toBe(2_500);
    const staleStep = { ...liveStep, live: false };
    expect(aggregateChangeMetrics([staleStep], 3_500).durationMs).toBeNull();
  });

  it('旧库缺时间行（startedAt <= 0）不计耗时；workerAgent 缺 token 按 0 归并', () => {
    const metrics = aggregateChangeMetrics(
      [metricNode({ startedAt: 0, endedAt: null, tokenInput: null, tokenOutput: null })],
      1_000,
    );
    expect(metrics.durationMs).toBeNull();
    expect(metrics.totalTokens).toBe(0);
  });

  it('endedAt < startedAt（逆序容差）按 0 计，不产生负耗时', () => {
    const metrics = aggregateChangeMetrics([metricNode({ startedAt: 1_000, endedAt: 500 })], 1_000);
    expect(metrics.durationMs).toBe(0);
  });
});

describe('totalDurationLabel：整体耗时段标签', () => {
  it('null → "-"；0ms → "0.0s"（整体汇总恒在场）；分级与步级同源', () => {
    expect(totalDurationLabel(null)).toBe('-');
    expect(totalDurationLabel(0)).toBe('0.0s');
    expect(totalDurationLabel(200_000)).toBe('3m20s');
    expect(totalDurationLabel(3_600_000)).toBe('1h00m');
  });
});
