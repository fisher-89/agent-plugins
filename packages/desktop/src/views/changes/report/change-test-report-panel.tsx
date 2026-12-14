import { cn } from 'cn';
import { RefreshCwIcon } from 'lucide-react';
import { useMemo, useState } from 'react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';

import type {
  ChangeTestReport,
  FileTestReport,
  MutationCountsView,
  PlanCoverageView,
  PlanMutationView,
  PlanTestReport,
} from '../../../types/generated/bindings';
import { useChangeTestReport } from './use-change-test-report';

/** 未归属文件的分组标题（模块列缺席时的兜底）。 */
const UNOWNED_LABEL = '（未归属模块）';

/** 百分点两位（null → `—`）。 */
function pct(value: number | null | undefined): string {
  if (value === null || value === undefined) return '—';
  return `${value.toFixed(2)}%`;
}

function count(value: number): string {
  return value.toLocaleString();
}

function ResultBadge({ pass, label }: { pass: boolean; label: string }): React.JSX.Element {
  return <Badge variant={pass ? 'pass' : 'fail'}>{`${label} ${pass ? '达标' : '未达标'}`}</Badge>;
}

/** 覆盖率三维（阈值在括号内，null 维度整段省显）。 */
function CoverageMetrics({ coverage }: { coverage: PlanCoverageView }): React.JSX.Element {
  return (
    <div className="flex flex-wrap gap-3 text-xs" data-testid="coverage-metrics">
      <span>
        行 {pct(coverage.lines)}{' '}
        <span className="text-muted-foreground">(≥ {pct(coverage.thresholdLines)})</span>
      </span>
      {coverage.branches !== null && (
        <span>
          分支 {pct(coverage.branches)}{' '}
          <span className="text-muted-foreground">(≥ {pct(coverage.thresholdBranches)})</span>
        </span>
      )}
      {coverage.functions !== null && (
        <span>
          函数 {pct(coverage.functions)}{' '}
          <span className="text-muted-foreground">(≥ {pct(coverage.thresholdFunctions)})</span>
        </span>
      )}
    </div>
  );
}

/** 突变计数行（八类精简为四类主项 + 总数）。 */
function MutationMetrics({ mutation }: { mutation: PlanMutationView }): React.JSX.Element {
  const counts: MutationCountsView = mutation.counts;
  return (
    <div className="flex flex-wrap gap-3 text-xs" data-testid="mutation-metrics">
      <span>
        得分 {pct(mutation.score)}{' '}
        <span className="text-muted-foreground">(≥ {pct(mutation.threshold)})</span>
      </span>
      <span>killed {count(counts.killed)}</span>
      <span>survived {count(counts.survived)}</span>
      <span>timeout {count(counts.timeout)}</span>
      {counts.noCoverage > 0 && <span>noCoverage {count(counts.noCoverage)}</span>}
      {counts.compileError > 0 && <span>compileError {count(counts.compileError)}</span>}
      {counts.ignored > 0 && <span>ignored {count(counts.ignored)}</span>}
      <span className="text-muted-foreground">total {count(counts.total)}</span>
    </div>
  );
}

/** 单文件行（文件 | 行 | 分支 | 函数 | 突变得分 | 突变计数）。 */
function FileRows({ files }: { files: FileTestReport[] }): React.JSX.Element {
  return (
    <>
      {files.map((file) => (
        <TableRow data-testid="test-report-file-row" key={file.file}>
          <TableCell className="break-all font-mono text-xs">{file.file}</TableCell>
          <TableCell className="tabular-nums">{pct(file.coverage?.lines)}</TableCell>
          <TableCell className="tabular-nums">{pct(file.coverage?.branches)}</TableCell>
          <TableCell className="tabular-nums">{pct(file.coverage?.functions)}</TableCell>
          <TableCell className="tabular-nums">{pct(file.mutationScore)}</TableCell>
          <TableCell className="whitespace-nowrap text-xs text-muted-foreground">
            {file.mutationCounts === null
              ? '—'
              : `k ${count(file.mutationCounts.killed)} / s ${count(file.mutationCounts.survived)} / t ${count(file.mutationCounts.total)}`}
          </TableCell>
        </TableRow>
      ))}
    </>
  );
}

/** 模块分组（模块 FQN → 文件行；组按 FQN 排序、组内按路径排序）。 */
interface ModuleGroup {
  module: string | null;
  files: FileTestReport[];
}

function groupByModule(files: FileTestReport[]): ModuleGroup[] {
  const groups = new Map<string | null, FileTestReport[]>();
  for (const file of files) {
    const key = file.module ?? null;
    const bucket = groups.get(key);
    if (bucket === undefined) groups.set(key, [file]);
    else bucket.push(file);
  }
  const ordered = [...groups.entries()].map(([module, entries]) => ({
    module,
    files: entries,
  }));
  ordered.sort((left, right) => {
    if (left.module === right.module) return 0;
    if (left.module === null) return 1;
    if (right.module === null) return -1;
    return left.module.localeCompare(right.module);
  });
  return ordered;
}

/** 按模块分组的文件表：组头是模块 FQN，组内是文件行。 */
function ModuleTable({ groups }: { groups: ModuleGroup[] }): React.JSX.Element {
  return (
    <Table data-testid="test-report-file-table">
      <TableHeader>
        <TableRow>
          <TableHead>文件</TableHead>
          <TableHead>行</TableHead>
          <TableHead>分支</TableHead>
          <TableHead>函数</TableHead>
          <TableHead>突变得分</TableHead>
          <TableHead>突变计数</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {groups.map((group) => (
          <ModuleSection key={group.module ?? UNOWNED_LABEL} group={group} />
        ))}
      </TableBody>
    </Table>
  );
}

function ModuleSection({ group }: { group: ModuleGroup }): React.JSX.Element {
  return (
    <>
      <TableRow
        className="bg-muted/40 hover:bg-muted/40"
        data-testid="test-report-module-row"
        data-module={group.module ?? ''}
      >
        <TableCell colSpan={6} className="py-1.5">
          <span className="font-medium">{group.module ?? UNOWNED_LABEL}</span>
          <span className="ml-2 text-xs text-muted-foreground">{group.files.length} 个文件</span>
        </TableCell>
      </TableRow>
      <FileRows files={group.files} />
    </>
  );
}

/** 单 suite 的文件过滤（变更范围 + 突变 + 路径；范围可知时只留本次变更触及的文件）。 */
function visibleFiles(
  plan: PlanTestReport,
  query: string,
  mutationOnly: boolean,
): { files: FileTestReport[]; changedKnown: boolean } {
  const needle = query.trim().toLowerCase();
  const changedKnown = plan.files.some((file) => file.changed !== null);
  const files = plan.files.filter((file) => {
    if (changedKnown && file.changed !== true) return false;
    if (mutationOnly && file.mutationCounts === null) return false;
    return needle === '' || file.file.toLowerCase().includes(needle);
  });
  return { files, changedKnown };
}

/** 单 suite 卡：头（id / framework / root / 两枚结果徽章）+ 指标行 + 模块分组文件表。 */
function PlanCard({
  plan,
  files,
  changedKnown,
}: {
  plan: PlanTestReport;
  files: FileTestReport[];
  changedKnown: boolean;
}): React.JSX.Element {
  const groups = groupByModule(files);
  return (
    <section
      className="rounded-lg border border-border bg-card px-4 py-3.5"
      data-testid="test-report-plan"
      data-plan-id={plan.id}
    >
      <div className="mb-2 flex flex-wrap items-center gap-2">
        <span className="font-mono text-sm" data-testid="test-report-plan-id">
          {plan.id}
        </span>
        <Badge variant="secondary">{plan.framework}</Badge>
        <span className="break-all text-xs text-muted-foreground">{plan.root}</span>
        {plan.coverage !== null && <ResultBadge pass={plan.coverage.pass} label="覆盖" />}
        {plan.mutation !== null ? (
          <ResultBadge pass={plan.mutation.pass} label="突变" />
        ) : (
          <Badge variant="outline">无突变报告</Badge>
        )}
        <span className="ml-auto text-xs text-muted-foreground">
          用例 {count(plan.tests.passed)}/{count(plan.tests.total)}
          {plan.timestamp !== null && ` · ${plan.timestamp}`}
          {plan.mutationUpdatedAt !== null && ` · 突变 ${plan.mutationUpdatedAt}`}
        </span>
      </div>
      {plan.error !== null && (
        <div
          className="mb-2 break-all rounded-md bg-fail-bg px-2 py-1 text-xs text-fail"
          data-testid="test-report-plan-error"
        >
          {plan.error}
        </div>
      )}
      <div className="mb-2 flex flex-col gap-1">
        {plan.coverage !== null && <CoverageMetrics coverage={plan.coverage} />}
        {plan.mutation !== null && <MutationMetrics mutation={plan.mutation} />}
        {plan.mutation === null && (
          <div className="text-xs text-muted-foreground" data-testid="test-report-no-mutation">
            该 suite 未产出突变报告（未执行 / 无可突变文件 / 无执行器）。
          </div>
        )}
        {!changedKnown && (
          <div className="text-xs text-muted-foreground" data-testid="test-report-unknown-change">
            无法判定本次变更范围（如已归档 change），显示报告全量文件。
          </div>
        )}
      </div>
      <ModuleTable groups={groups} />
    </section>
  );
}

/** 空态 / 加载 / 错误三臂。 */
function ReportPlaceholder({
  message,
  error = false,
}: {
  message: string;
  error?: boolean;
}): React.JSX.Element {
  return (
    <div
      className={cn(
        'text-[13px]',
        error ? 'break-all rounded-md bg-fail-bg px-3 py-2 text-fail' : 'text-muted-foreground',
      )}
      data-testid={error ? 'test-report-error' : 'test-report-note'}
    >
      {message}
    </div>
  );
}

/** 顶栏：生成时刻 / 结论 / 刷新 / 过滤（状态由页签主体持有，本组件只管呈现）。 */
function ReportToolbar({
  report,
  refreshing,
  onRefresh,
  changedOnly,
  query,
  onQuery,
  mutationOnly,
  onMutationOnly,
}: {
  report: ChangeTestReport;
  refreshing: boolean;
  onRefresh: () => void;
  changedOnly: boolean;
  query: string;
  onQuery: (value: string) => void;
  mutationOnly: boolean;
  onMutationOnly: (value: boolean) => void;
}): React.JSX.Element {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <div className="flex items-center gap-1.5">
        <h2 className="m-0 text-[15px]">测试覆盖与突变</h2>
        <Button
          variant="outline"
          size="icon-sm"
          title="刷新报告"
          aria-label="刷新报告"
          disabled={refreshing}
          onClick={onRefresh}
          data-testid="refresh-test-report-button"
        >
          <RefreshCwIcon className={cn({ 'animate-spin': refreshing })} />
        </Button>
      </div>
      {report.conclusion !== null && (
        <Badge variant={report.conclusion === 'pass' ? 'pass' : 'fail'}>
          结论 {report.conclusion}
        </Badge>
      )}
      <span className="text-xs text-muted-foreground">
        {report.generatedAt ?? '—'}
        {report.durationSeconds !== null && ` · ${report.durationSeconds.toFixed(0)}s`}
        {` · 用例 ${count(report.tests.passed)}/${count(report.tests.total)}`}
        {changedOnly && ' · 仅本次变更'}
      </span>
      <div className="ml-auto flex items-center gap-2">
        <Input
          className="h-7 w-52"
          placeholder="按路径过滤…"
          value={query}
          onChange={(event) => onQuery(event.target.value)}
          data-testid="test-report-filter"
        />
        <label className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <Checkbox
            checked={mutationOnly}
            onCheckedChange={(checked) => onMutationOnly(checked === true)}
            data-testid="test-report-mutation-only"
          />
          仅有突变结果
        </label>
      </div>
    </div>
  );
}

/** 页签主体：顶栏（时间 / 结论 / 过滤）+ 按模块分组的 suite 卡列表。 */
function ReportBody({
  report,
  refreshing,
  onRefresh,
}: {
  report: ChangeTestReport;
  refreshing: boolean;
  onRefresh: () => void;
}): React.JSX.Element {
  const [query, setQuery] = useState('');
  const [mutationOnly, setMutationOnly] = useState(false);
  const plans = useMemo(
    () =>
      report.plans
        .map((plan) => ({ plan, ...visibleFiles(plan, query, mutationOnly) }))
        .filter((entry) => entry.files.length > 0 || entry.plan.error !== null),
    [report.plans, query, mutationOnly],
  );
  const changedOnly = report.plans.some((plan) => plan.files.some((file) => file.changed !== null));
  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <ReportToolbar
        report={report}
        refreshing={refreshing}
        onRefresh={onRefresh}
        changedOnly={changedOnly}
        query={query}
        onQuery={setQuery}
        mutationOnly={mutationOnly}
        onMutationOnly={setMutationOnly}
      />
      <div className="min-h-0 flex-1 overflow-auto">
        {plans.length === 0 ? (
          <div className="text-[13px] text-muted-foreground" data-testid="test-report-no-changed">
            本次变更未触及报告中的任何文件。
          </div>
        ) : (
          <div className="flex flex-col gap-3 pb-2">
            {plans.map((entry) => (
              <PlanCard
                key={entry.plan.id}
                plan={entry.plan}
                files={entry.files}
                changedKnown={entry.changedKnown}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

export interface ChangeTestReportPanelProps {
  root: string | null;
  changeId: string | null;
  /** 重取信号（门禁步收口 / 时间戳变化） */
  revision: string;
  /** 当前 run 是否有测试 / 突变门禁步在跑（顶部提示用） */
  running?: boolean;
}

/** 变更详情「测试」页签：最近一次 test-execution / mutation-test 的覆盖与突变。 */
export function ChangeTestReportPanel({
  root,
  changeId,
  revision,
  running = false,
}: ChangeTestReportPanelProps): React.JSX.Element {
  const { report, loading, error, refresh } = useChangeTestReport(root, changeId, revision);
  if (error !== null) {
    return <ReportPlaceholder message={`报告读取失败：${error}`} error />;
  }
  if (loading && report === null) {
    return <ReportPlaceholder message="加载中…" />;
  }
  if (report === null) {
    return (
      <ReportPlaceholder message="该 change 尚无测试执行报告（运行 test-execution 相位后生成）。" />
    );
  }
  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      {running && (
        <div
          className="rounded-md bg-muted px-3 py-1.5 text-xs text-muted-foreground"
          data-testid="test-report-running-note"
        >
          执行中，报告将在该步骤结束后更新。
        </div>
      )}
      <div className="min-h-0 flex-1">
        <ReportBody report={report} refreshing={loading} onRefresh={refresh} />
      </div>
    </div>
  );
}
