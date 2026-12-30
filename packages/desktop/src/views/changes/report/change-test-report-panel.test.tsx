import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type {
  ChangeTestReport,
  FileCoverageView,
  FileTestReport,
  MutationCountsView,
  PlanCoverageView,
  PlanMutationView,
  PlanTestReport,
} from '../../../types/generated/bindings';
import { ChangeTestReportPanel } from './change-test-report-panel';

// ---------------------------------------------------------------------------
// 进程边界 Mock：`@tauri-apps/api/core` 的 `invoke`（`commands.getChangeTestReport`
// 唯一出口）。面板内部（`ReportBody` / `PlanCard` / `ModuleTable` /
// `useChangeTestReport`）与 UI 原语一律真实组合。
// ---------------------------------------------------------------------------

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
  Channel: class ChannelMock {},
}));

/** `get_change_test_report` 应答（null = 无报告空态；字符串 = 命令 reject 文本）。 */
let testReportResult: ChangeTestReport | string | null = null;

function getChangeTestReportCalls(): unknown[][] {
  return invokeMock.mock.calls.filter(([name]) => name === 'get_change_test_report');
}

beforeEach(() => {
  invokeMock.mockReset();
  testReportResult = null;
  invokeMock.mockImplementation((command: string) => {
    if (command === 'get_change_test_report') {
      if (typeof testReportResult === 'string') return Promise.reject(testReportResult);
      return Promise.resolve(testReportResult);
    }
    return Promise.resolve(null);
  });
});

afterEach(() => {
  cleanup();
});

// ---------------------------------------------------------------------------
// fixture
// ---------------------------------------------------------------------------

function mutationCounts(overrides: Partial<MutationCountsView> = {}): MutationCountsView {
  return {
    killed: 0,
    survived: 0,
    timeout: 0,
    noCoverage: 0,
    compileError: 0,
    runtimeError: 0,
    ignored: 0,
    total: 0,
    ...overrides,
  };
}

function fileCoverage(lines: number | null): FileCoverageView {
  return {
    lines,
    branches: null,
    functions: null,
    totalLines: null,
    coveredLines: null,
    totalBranches: null,
    coveredBranches: null,
    totalFunctions: null,
    coveredFunctions: null,
  };
}

function planCoverage(overrides: Partial<PlanCoverageView> = {}): PlanCoverageView {
  return {
    pass: true,
    lines: 96.8,
    branches: null,
    functions: 92.3,
    thresholdLines: 85,
    thresholdBranches: 75,
    thresholdFunctions: 80,
    ...overrides,
  };
}

function planMutation(overrides: Partial<PlanMutationView> = {}): PlanMutationView {
  return {
    pass: true,
    score: 75,
    threshold: 60,
    counts: mutationCounts({ killed: 3, survived: 1, total: 4 }),
    ...overrides,
  };
}

function fileReport(
  overrides: Partial<FileTestReport> & Pick<FileTestReport, 'file'>,
): FileTestReport {
  return {
    file: overrides.file,
    coverage: overrides.coverage ?? null,
    mutationScore: overrides.mutationScore ?? null,
    mutationCounts: overrides.mutationCounts ?? null,
    module: overrides.module ?? null,
  };
}

function planReport(
  overrides: Partial<PlanTestReport> & Pick<PlanTestReport, 'id'>,
): PlanTestReport {
  return {
    id: overrides.id,
    framework: overrides.framework ?? 'rust',
    root: overrides.root ?? 'src-tauri',
    timestamp: overrides.timestamp ?? '2026-12-11T07:49:32Z',
    tests: overrides.tests ?? { total: 2, passed: 2, failed: 0, skipped: 0 },
    coverage: overrides.coverage ?? null,
    mutation: overrides.mutation ?? null,
    mutationUpdatedAt: overrides.mutationUpdatedAt ?? null,
    files: overrides.files ?? [],
    error: overrides.error ?? null,
  };
}

function reportFixture(plans: PlanTestReport[]): ChangeTestReport {
  return {
    generatedAt: '2026-12-11T07:49:32Z',
    conclusion: 'pass',
    durationSeconds: 12,
    tests: { total: 120, passed: 120, failed: 0, skipped: 0 },
    plans,
  };
}

/** AC-1 全量并集样本：一 rust suite 两文件（x 覆盖 + 突变双在，y 覆盖缺席）。 */
function twoFilePlan(): PlanTestReport {
  return planReport({
    id: 'rust',
    coverage: planCoverage(),
    mutation: planMutation(),
    files: [
      fileReport({
        file: 'crates/core/src/x.rs',
        coverage: fileCoverage(96.8),
        mutationScore: 50,
        mutationCounts: mutationCounts({ killed: 1, survived: 1, total: 2 }),
        module: 'Backend.Core.Checks',
      }),
      fileReport({
        file: 'crates/core/src/y.rs',
        coverage: null,
        mutationScore: 100,
        mutationCounts: mutationCounts({ killed: 2, total: 2 }),
        module: 'Backend.Core.Checks',
      }),
    ],
  });
}

function renderPanel(overrides?: {
  root?: string | null;
  changeId?: string | null;
  revision?: string;
  running?: boolean;
}): ReturnType<typeof render> {
  return render(
    <ChangeTestReportPanel
      root={overrides?.root ?? '/repo'}
      changeId={overrides?.changeId ?? 'change-1'}
      revision={overrides?.revision ?? 'r1'}
      running={overrides?.running ?? false}
    />,
  );
}

// ---------------------------------------------------------------------------
// AC-1：全量并集（无编辑集收窄、无旧提示 / 旧后缀）
// ---------------------------------------------------------------------------

describe('ChangeTestReportPanel：全量并集展示', () => {
  it('应渲染两行文件行（不按编辑集收窄）并展示 suite 汇总与两枚徽章', async () => {
    testReportResult = reportFixture([twoFilePlan()]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    const plan = screen.getByTestId('test-report-plan');
    expect(plan.getAttribute('data-plan-id')).toBe('rust');
    expect(within(plan).getByText('覆盖 达标')).toBeTruthy();
    expect(within(plan).getByText('突变 达标')).toBeTruthy();

    const rows = within(plan).getAllByTestId('test-report-file-row');
    expect(rows).toHaveLength(2);
    expect(rows[0].textContent).toContain('crates/core/src/x.rs');
    expect(rows[0].textContent).toContain('96.80%');
    expect(rows[0].textContent).toContain('50.00%');
    expect(rows[1].textContent).toContain('crates/core/src/y.rs');
    expect(getChangeTestReportCalls()).toHaveLength(1);
  });

  it('应恒全量展示且不出「无法判定本次变更范围」提示与「仅本次变更」后缀', async () => {
    testReportResult = reportFixture([twoFilePlan()]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(2);
    expect(screen.queryByTestId('test-report-unknown-change')).toBeNull();
    const body = document.body.textContent ?? '';
    expect(body).not.toContain('· 仅本次变更');
    expect(body).not.toContain('无法判定本次变更范围');
  });
});

// ---------------------------------------------------------------------------
// AC-4：按模块分组（FQN 字典序 + 未归属末组 + 模型不可读不隐藏）
// ---------------------------------------------------------------------------

describe('ChangeTestReportPanel：模块分组', () => {
  it('应按模块 FQN 字典序分组并把无主文件落末组', async () => {
    testReportResult = reportFixture([
      planReport({
        id: 'rust',
        files: [
          fileReport({ file: 'crates/core/src/z.rs', module: 'Desktop.Views.Changes.Report' }),
          fileReport({ file: 'misc/x.txt', module: null }),
          fileReport({ file: 'crates/core/src/a.rs', module: 'Backend.Core.Checks' }),
        ],
      }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    const moduleRows = screen.getAllByTestId('test-report-module-row');
    expect(moduleRows.map((row) => row.getAttribute('data-module'))).toEqual([
      'Backend.Core.Checks',
      'Desktop.Views.Changes.Report',
      '',
    ]);
    expect(moduleRows[2].textContent).toContain('（未归属模块）');
    expect(moduleRows[0].textContent).toContain('Backend.Core.Checks');
    expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(3);
  });

  it('应在模型不可读（全部 module 为 null）时落「（未归属模块）」组且不隐藏文件', async () => {
    testReportResult = reportFixture([
      planReport({
        id: 'rust',
        files: [
          fileReport({ file: 'crates/core/src/x.rs', module: null }),
          fileReport({ file: 'crates/core/src/y.rs', module: null }),
        ],
      }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    const moduleRows = screen.getAllByTestId('test-report-module-row');
    expect(moduleRows).toHaveLength(1);
    expect(moduleRows[0].getAttribute('data-module')).toBe('');
    expect(moduleRows[0].textContent).toContain('（未归属模块）');
    expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(2);
  });
});

// ---------------------------------------------------------------------------
// 筛选面：路径子串（大小写不敏感 + trim）与「仅有突变结果」叠加
// ---------------------------------------------------------------------------

describe('ChangeTestReportPanel：路径与突变筛选', () => {
  it('应按路径子串过滤并支持大小写不敏感与前后空白', async () => {
    testReportResult = reportFixture([twoFilePlan()]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());

    fireEvent.change(screen.getByTestId('test-report-filter'), { target: { value: 'x.rs' } });
    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(1));
    expect(screen.getByTestId('test-report-file-row').textContent).toContain(
      'crates/core/src/x.rs',
    );

    fireEvent.change(screen.getByTestId('test-report-filter'), { target: { value: 'X.RS' } });
    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(1));

    fireEvent.change(screen.getByTestId('test-report-filter'), { target: { value: ' x.rs ' } });
    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(1));
  });

  it('应滤掉无突变计数的文件并与路径子串过滤叠加（AND）', async () => {
    testReportResult = reportFixture([
      planReport({
        id: 'rust',
        files: [
          fileReport({
            file: 'src/with-mutation.ts',
            mutationCounts: mutationCounts({ killed: 1, total: 1 }),
            module: 'App',
          }),
          fileReport({ file: 'src/no-mutation.ts', mutationCounts: null, module: 'App' }),
          fileReport({
            file: 'src/other-mutation.ts',
            mutationCounts: mutationCounts({ killed: 2, total: 2 }),
            module: 'App',
          }),
        ],
      }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(3));

    fireEvent.click(screen.getByTestId('test-report-mutation-only'));
    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(2));

    fireEvent.change(screen.getByTestId('test-report-filter'), {
      target: { value: 'with-mutation' },
    });
    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(1));
    expect(screen.getByTestId('test-report-file-row').textContent).toContain(
      'src/with-mutation.ts',
    );
  });
});

// ---------------------------------------------------------------------------
// AC-5：空态两态（无筛选 / 有筛选）与 suite 错误隔离
// ---------------------------------------------------------------------------

describe('ChangeTestReportPanel：空态两态', () => {
  it('应在报告零文件且无筛选时呈「报告中没有任何文件。」且不渲染空 suite 卡', async () => {
    testReportResult = reportFixture([planReport({ id: 'rust', files: [], error: null })]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-no-files')).toBeTruthy());
    const note = screen.getByTestId('test-report-no-files');
    expect(note.textContent).toContain('报告中没有任何文件。');
    expect(note.textContent).not.toContain('没有符合筛选条件的文件。');
    expect(screen.queryByTestId('test-report-plan')).toBeNull();
    expect(screen.queryByTestId('test-report-no-changed')).toBeNull();
    expect(document.body.textContent ?? '').not.toContain('本次变更未触及报告中的任何文件。');
  });

  it('应在路径过滤无命中时呈「没有符合筛选条件的文件。」空态', async () => {
    testReportResult = reportFixture([twoFilePlan()]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    fireEvent.change(screen.getByTestId('test-report-filter'), {
      target: { value: 'nothing-matches' },
    });

    await waitFor(() => expect(screen.queryByTestId('test-report-plan')).toBeNull());
    const note = screen.getByTestId('test-report-no-files');
    expect(note.textContent).toContain('没有符合筛选条件的文件。');
    expect(note.textContent).not.toContain('报告中没有任何文件。');
  });

  it('应在「仅有突变结果」筛选无命中时呈「没有符合筛选条件的文件。」空态', async () => {
    testReportResult = reportFixture([
      planReport({
        id: 'rust',
        files: [fileReport({ file: 'src/no-mutation.ts', mutationCounts: null, module: 'App' })],
      }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    fireEvent.click(screen.getByTestId('test-report-mutation-only'));

    await waitFor(() => expect(screen.queryByTestId('test-report-plan')).toBeNull());
    const note = screen.getByTestId('test-report-no-files');
    expect(note.textContent).toContain('没有符合筛选条件的文件。');
    expect(note.textContent).not.toContain('报告中没有任何文件。');
  });

  it('应在报告零文件且 query 为纯空白时仍判为无筛选空态', async () => {
    testReportResult = reportFixture([planReport({ id: 'rust', files: [], error: null })]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-no-files')).toBeTruthy());
    fireEvent.change(screen.getByTestId('test-report-filter'), { target: { value: '   ' } });

    await waitFor(() =>
      expect(screen.getByTestId('test-report-no-files').textContent).toContain(
        '报告中没有任何文件。',
      ),
    );
    expect(screen.getByTestId('test-report-no-files').textContent).not.toContain(
      '没有符合筛选条件的文件。',
    );
  });

  it('应在 suite 带 error 且无文件行时保留该 suite 卡而非整片空态', async () => {
    testReportResult = reportFixture([
      planReport({ id: 'rust', files: [], error: '子报告缺失或不可读' }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-plan')).toBeTruthy());
    expect(screen.getByTestId('test-report-plan-error').textContent).toContain(
      '子报告缺失或不可读',
    );
    expect(screen.queryByTestId('test-report-no-files')).toBeNull();

    fireEvent.change(screen.getByTestId('test-report-filter'), {
      target: { value: 'nothing-matches' },
    });
    await waitFor(() => expect(screen.getByTestId('test-report-plan-error')).toBeTruthy());
    expect(screen.queryByTestId('test-report-no-files')).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// 边界：大列表与逐列渲染格式
// ---------------------------------------------------------------------------

describe('ChangeTestReportPanel：大列表与行渲染格式', () => {
  it('应全量渲染 500 行文件行不截断（跨两模块组）', async () => {
    const files = Array.from({ length: 500 }, (_, index) =>
      fileReport({
        file: `src/f${index}.ts`,
        module: index % 2 === 0 ? 'Backend.Core.Checks' : 'Desktop.Views.Changes.Report',
      }),
    );
    testReportResult = reportFixture([planReport({ id: 'rust', files })]);
    renderPanel();

    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(500));
    expect(screen.getAllByTestId('test-report-module-row')).toHaveLength(2);
  });

  it('应按既有格式渲染覆盖率三维、突变得分与突变计数（缺席呈「—」）', async () => {
    testReportResult = reportFixture([
      planReport({
        id: 'rust',
        files: [
          fileReport({
            file: 'src/full.ts',
            coverage: { ...fileCoverage(96.8), functions: 92.3 },
            mutationScore: 50,
            mutationCounts: mutationCounts({ killed: 1, survived: 1, total: 2 }),
            module: 'App',
          }),
          fileReport({ file: 'src/absent.ts', coverage: null, module: 'App' }),
        ],
      }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getAllByTestId('test-report-file-row')).toHaveLength(2));
    const [fullRow, absentRow] = screen.getAllByTestId('test-report-file-row');
    const full = fullRow.textContent ?? '';
    expect(full).toContain('96.80%');
    expect(full).toContain('92.30%');
    expect(full).toContain('50.00%');
    expect(full).toContain('k 1 / s 1 / t 2');
    expect(full).toContain('—');
    const absent = absentRow.textContent ?? '';
    expect(absent).not.toContain('%');
    expect(absent).toContain('—');
  });
});

// ---------------------------------------------------------------------------
// 回归：无报告空态 / 命令 reject 错误态 / 无突变报告 suite 提示
// ---------------------------------------------------------------------------

describe('ChangeTestReportPanel：空态与错误态回归', () => {
  it('应在无报告（命令返回 null）时呈空态文案', async () => {
    testReportResult = null;
    renderPanel();

    await waitFor(() =>
      expect(screen.getByTestId('test-report-note').textContent).toContain('尚无测试执行报告'),
    );
    expect(screen.queryByTestId('test-report-plan')).toBeNull();
  });

  it('应在命令 reject 时呈错误态', async () => {
    testReportResult = 'summary.json 损坏';
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-error')).toBeTruthy());
    expect(screen.getByTestId('test-report-error').textContent).toContain('summary.json 损坏');
    expect(screen.queryByTestId('test-report-plan')).toBeNull();
  });

  it('应在 suite 无突变报告时显式提示而非静默', async () => {
    testReportResult = reportFixture([
      planReport({
        id: 'rust',
        files: [fileReport({ file: 'src/a.ts', module: 'App' })],
        mutation: null,
      }),
    ]);
    renderPanel();

    await waitFor(() => expect(screen.getByTestId('test-report-no-mutation')).toBeTruthy());
    expect(screen.getByTestId('test-report-no-mutation').textContent).toContain(
      '该 suite 未产出突变报告',
    );
  });
});
