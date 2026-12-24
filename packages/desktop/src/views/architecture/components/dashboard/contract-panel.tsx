import { useMemo, useState } from 'react';

import { FileViewerDrawer } from '@/components/file/file-viewer';
import { StandardDialog } from '@/components/standard/dailog';
import { Button } from '@/components/ui/button';
import { ScrollArea } from '@/components/ui/scroll-area';
import { notify } from '@/lib/notify';
import { commands, type ArchiApiCheck, type ArchiApiFinding } from '@/types/generated/bindings';

import { useArchiApiCheck } from '../../hooks/use-archi-api-check';
import type { CanvasMode } from '../model-info';

/** `sha256:<hex>` → 短形（与协议头注释同形；DTO 出的始终是全量摘要）。 */
function shortDigest(digest: string): string {
  const [, hex] = digest.split(':');
  return (hex ?? digest).slice(0, 12);
}

/** 协议对账的两组（次序即声明序：头注释未刷 → 孤儿）。 */
const ARTIFACT_GROUPS: { kind: 'unformatted' | 'orphaned'; label: string }[] = [
  { kind: 'unformatted', label: '未刷格式' },
  { kind: 'orphaned', label: '孤儿' },
];

export interface ContractPanelProps {
  /** 观察根（`null` 时零 invoke） */
  root: string | null;
  /** 能力差异：`full` 只读 / `incremental` 可整理格式 */
  mode: CanvasMode;
  /** 契约判据（父级同一份漂移报告，零新取数） */
  findings: ArchiApiFinding[];
  /** 条目点击的聚焦语义（与元素树 / 文件树同款） */
  onFocus: (fqn: string) => void;
}

/** 协议对账差异的一条（路径行 + 「打开」走通用读面）。 */
function ArtifactRow({
  root,
  path,
  kind,
}: {
  root: string | null;
  path: string;
  kind: string;
}): React.JSX.Element {
  return (
    <div
      className="flex items-center gap-1 rounded-md px-1 py-0.5 hover:bg-muted"
      data-axis="artifacts"
      data-kind={kind}
      data-testid="archi-contract-item"
    >
      <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-muted-foreground">
        {path}
      </span>
      {root !== null && (
        <FileViewerDrawer
          root={root}
          files={[{ path }]}
          trigger={
            <Button variant="ghost" size="sm" title={path}>
              打开
            </Button>
          }
        />
      )}
    </div>
  );
}

/** 判据条目（`element` 非空才可聚焦；空归属只呈文本）。 */
function FindingRow({
  finding,
  onFocus,
}: {
  finding: ArchiApiFinding;
  onFocus: (fqn: string) => void;
}): React.JSX.Element {
  const element = finding.element;
  return (
    <div
      className={`flex flex-col gap-0.5 rounded-md px-1 py-0.5 ${element === null ? '' : 'cursor-pointer hover:bg-muted'}`}
      data-axis="findings"
      data-kind={finding.kind}
      data-testid="archi-contract-item"
      onClick={element === null ? undefined : () => onFocus(element)}
      title={finding.message}
    >
      <span className="text-[11px] text-muted-foreground">
        {finding.kind}
        {element === null ? '' : ` · ${element}`}
        {finding.target === null ? '' : ` · ${finding.target}`}
      </span>
      <span className="wrap-break-word text-xs">{finding.message}</span>
    </div>
  );
}

/** 整理格式确认正文（三件事写死：改写份数 / 保留孤儿 / 非原子）。 */
function formatPrompt(check: ArchiApiCheck): React.JSX.Element {
  return (
    <div className="flex flex-col gap-1 text-[13px]">
      <div>将改写 {check.unformatted.length} 份协议文件的头注释块</div>
      <div>保留 {check.orphaned.length} 份孤儿协议不做处理</div>
      <div className="text-muted-foreground">写盘非原子：中途失败时失败点之前已写，不回滚</div>
    </div>
  );
}

/**
 * 面板头部：标题 + 「检查」+（`incremental`）二次确认的「整理格式」。入口在 `check`
 * 未回时也在场但禁用——入口缺席会让「可整理」被误读成「不能整理」。
 */
function ContractHeader({
  check,
  mode,
  busy,
  onCheck,
  onFormat,
}: {
  check: ArchiApiCheck | null;
  mode: CanvasMode;
  busy: boolean;
  onCheck: () => void;
  onFormat: () => void;
}): React.JSX.Element {
  return (
    <header className="flex shrink-0 items-center justify-between gap-1">
      <h2 className="m-0 text-[13px] font-medium text-muted-foreground">契约</h2>
      <div className="flex items-center gap-1">
        <Button
          data-testid="archi-contract-check"
          disabled={busy}
          onClick={onCheck}
          size="sm"
          variant="outline"
        >
          检查
        </Button>
        {mode === 'incremental' &&
          (check === null ? (
            // 载入中 / 未载入：生成入口在场但禁用（确认正文的份数无从取值，MUST NOT 缺席）
            <Button data-testid="archi-contract-format" disabled size="sm" variant="default">
              整理格式
            </Button>
          ) : (
            <StandardDialog
              title="整理协议格式"
              content={formatPrompt(check)}
              onSubmit={(close) => {
                close();
                onFormat();
              }}
              trigger={
                <Button
                  data-testid="archi-contract-format"
                  disabled={busy}
                  size="sm"
                  variant="default"
                >
                  整理格式
                </Button>
              }
            />
          ))}
      </div>
    </header>
  );
}

/** 上轴：协议对账（两组分组 + 各自计数；合计只在本轴出现）。 */
function ArtifactsAxis({
  check,
  root,
}: {
  check: ArchiApiCheck | null;
  root: string | null;
}): React.JSX.Element {
  const total = check === null ? 0 : check.unformatted.length + check.orphaned.length;
  return (
    <div className="flex flex-col gap-1" data-testid="archi-contract-axis-artifacts">
      <h3 className="m-0 text-[13px] font-medium text-muted-foreground">协议对账（{total}）</h3>
      {check === null
        ? null
        : ARTIFACT_GROUPS.map((group) => {
            const paths = check[group.kind];
            return (
              <div className="flex flex-col" key={group.kind}>
                <div className="text-[11px] text-muted-foreground">
                  {group.label} {paths.length}
                </div>
                {paths.map((path) => (
                  <ArtifactRow key={path} kind={group.kind} path={path} root={root} />
                ))}
              </div>
            );
          })}
    </div>
  );
}

/** 下轴：契约判据（chip 由数据派生、零前端词表；计数只在本轴）。 */
function FindingsAxis({
  findings,
  onFocus,
}: {
  findings: ArchiApiFinding[];
  onFocus: (fqn: string) => void;
}): React.JSX.Element {
  const [category, setCategory] = useState<string | null>(null);
  const categories = useMemo(() => {
    const counts = new Map<string, number>();
    for (const finding of findings) {
      counts.set(finding.category, (counts.get(finding.category) ?? 0) + 1);
    }
    return [...counts.entries()].sort(([left], [right]) => left.localeCompare(right));
  }, [findings]);
  const visible =
    category === null ? findings : findings.filter((finding) => finding.category === category);
  return (
    <div className="mt-2 flex flex-col gap-1" data-testid="archi-contract-axis-findings">
      <h3 className="m-0 text-[13px] font-medium text-muted-foreground">
        判据（{findings.length}）
      </h3>
      <div className="flex flex-wrap gap-1">
        {categories.map(([name, count]) => (
          <button
            key={name}
            type="button"
            aria-pressed={category === name}
            className={`cursor-pointer rounded-md border px-2 py-0.5 text-[11px] ${
              category === name
                ? 'border-primary/40 bg-muted font-medium text-foreground'
                : 'border-transparent bg-transparent text-muted-foreground hover:text-foreground'
            }`}
            data-category={name}
            data-testid="archi-contract-chip"
            onClick={() => setCategory(category === name ? null : name)}
          >
            {name} {count}
          </button>
        ))}
      </div>
      {visible.length === 0 ? (
        <div className="text-[13px] text-muted-foreground">无契约判据</div>
      ) : (
        visible.map((finding, index) => (
          <FindingRow
            // 判据无稳定 id（同 kind / element / target 可多条）：序即身份
            key={`${finding.kind}:${finding.target ?? ''}:${index}`}
            finding={finding}
            onFocus={onFocus}
          />
        ))
      )}
    </div>
  );
}

/**
 * 面板状态词（五态里「呈文字」的四个；`check` 失败不渲状态词，成因只由错误块承载）。
 *
 * 冷启动态（收录集与盘上一致 ⇒ 两列全空是正确读数）不再有专门的「未启用」文案：它由
 * 判据轴的读数（`apiMissing` / `docMissing` / `apiEntryMissing`）表达，本函数零二次
 * 判据、零额外 invoke。
 */
function statusText(
  root: string | null,
  error: string | null,
  loading: boolean,
  check: ArchiApiCheck | null,
  findings: ArchiApiFinding[],
): string | null {
  if (root === null) return '无工作区根';
  if (error !== null) return null;
  if (loading || check === null) return '解析中…';
  const artifacts = check.unformatted.length + check.orphaned.length;
  if (artifacts === 0 && findings.length === 0) return '协议格式已对齐，判据 0 条';
  return null;
}

/**
 * 左栏契约视图：两轴并列（上轴 = 协议格式对账，可机器修；下轴 = 协议 vs 代码，要人或
 * agent 修），**MUST NOT** 出现跨轴合并总数（两轴可修复者不同）。chip 由 `findings` 的
 * `category` 派生（零前端词表、零计数类别不渲 chip）；条目点击 = 聚焦（与元素树同语义）；
 * 路径行经 `FileViewer` + 通用 `read_file` 打开。整理格式仅 `incremental` 且有二次确认。
 */
export function ContractPanel({
  root,
  mode,
  findings,
  onFocus,
}: ContractPanelProps): React.JSX.Element {
  const { check, loading, error, refresh } = useArchiApiCheck(root);
  const [formatting, setFormatting] = useState(false);
  const [formatError, setFormatError] = useState<string | null>(null);

  const runFormat = (): void => {
    if (root === null) return;
    setFormatting(true);
    setFormatError(null);
    commands
      .archiApiFormat(root)
      .then((outcome) => {
        notify('info', `改写 ${outcome.written.length} 份 / 未变 ${outcome.unchanged.length} 份`);
        setFormatting(false);
        refresh();
      })
      .catch((reason: unknown) => {
        setFormatting(false);
        setFormatError(String(reason));
      });
  };

  const status = statusText(root, error, loading, check, findings);
  return (
    <ScrollArea className="h-full">
      <div className="flex flex-col gap-1.5" data-testid="archi-contract-panel">
        <ContractHeader
          check={check}
          mode={mode}
          busy={loading || formatting}
          onCheck={refresh}
          onFormat={runFormat}
        />
        {mode === 'full' && (
          <div className="text-[11px] text-muted-foreground" data-testid="archi-contract-readonly">
            整理格式需开 change，或让左侧会话调用工具
          </div>
        )}
        {check !== null && (
          <div className="shrink-0 text-[11px] text-muted-foreground">
            协议面 {check.meta.toolVersion} · 规则 {shortDigest(check.meta.commonDigest)}
          </div>
        )}
        {formatError !== null && (
          <div
            className="break-all rounded-md bg-fail-bg px-2 py-1 text-xs text-fail"
            data-source="format"
            data-testid="archi-contract-error"
          >
            整理失败：{formatError}（非原子：失败点之前已写，不回滚）
          </div>
        )}
        {error !== null && (
          <div
            className="break-all rounded-md bg-fail-bg px-2 py-1 text-xs text-fail"
            data-source="check"
            data-testid="archi-contract-error"
          >
            检查失败：{error}（画布照常渲染）
          </div>
        )}
        {status !== null && (
          <div className="text-[13px] text-muted-foreground" data-testid="archi-contract-status">
            {status}
          </div>
        )}
        <ArtifactsAxis check={check} root={root} />
        <FindingsAxis findings={findings} onFocus={onFocus} />
      </div>
    </ScrollArea>
  );
}
