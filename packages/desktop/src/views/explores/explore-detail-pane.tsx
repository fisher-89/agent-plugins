import { ChevronLeftIcon } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useLocation, useNavigate, useParams } from 'react-router';

import { Button } from '@/components/ui/button';
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable';

import { AgentSessionView, type AgentSessionActions } from '../../components/agent';
import { ProgressOverlay } from '../../components/standard/progress-overlay';
import type { AgentUIMessage } from '../../lib/agent-adapter';
import { extractMarkdownTitle } from '../../lib/explore-title';
import { extractWorkflowType } from '../../lib/explore-workflow-type';
import { asRecord } from '../../lib/parse';
import type { ExploreRecord } from '../../types/dto';
import { ExploreComposer } from './components/explore-composer';
import { ExplorePreview } from './components/explore-preview';
import { useExploreDoc } from './hooks/use-explore-doc';
import type { ExploreListState } from './hooks/use-explore-list';
import { useExploreSession } from './hooks/use-explore-session';

export interface ExploreDetailPaneProps {
  /** 当前 workspace root（cwd 与读面入参） */
  root: string;
  /** 当前记录（父层按 URL name 从清单派生——id 桥三级链，旧名 miss 以快照
   * 兜底；清单未就绪且无快照时为 null） */
  record: ExploreRecord | null;
  /** 清单状态（promote / updateTitle / updateWorkflowType / refresh 动作来源；
   * 与清单同源） */
  list: ExploreListState;
}

/**
 * location.state 宽容解析 autoPrompt（非 string 一律 null——路由 state 无
 * schema 保证，back/forward 复现形态不可信）。
 */
function readAutoPrompt(state: unknown): string | null {
  if (state !== null && typeof state === 'object' && 'autoPrompt' in state) {
    const value = state.autoPrompt;
    if (typeof value === 'string') return value;
  }
  return null;
}

/**
 * 标题回填：消费 watch 防抖 / 终态定点重读后的**稳定内容**，解析首行
 * `# <标题>`，与 `record.title` 不同则经显式写命令 `update_explore_title`
 * 回填（读路径 `read_explore` 零写入）。解析失败（无标题行）或无差异 → 零
 * invoke；回填失败静默（record.title 保持原值，下次内容变化再试，不打扰会话）。
 */
function useTitleBackfill(
  content: string | null,
  recordName: string | null,
  currentTitle: string | null,
  promotedTo: string | null,
  updateTitle: (name: string, title: string) => Promise<void>,
): void {
  useEffect(() => {
    if (recordName === null || currentTitle === null || promotedTo !== null || content === null) {
      return;
    }
    const parsed = extractMarkdownTitle(content);
    if (parsed === null || parsed === currentTitle) return;
    updateTitle(recordName, parsed).catch(() => {
      // 回填失败静默：record.title 保持原值，下次内容变化再试
    });
  }, [content, recordName, currentTitle, promotedTo, updateTitle]);
}

/** promote 动作：在飞标记（防重复提交）、类型选择器本地态、行内错误（后端 Err 原文）与进度子任务 */
function usePromoteAction(
  record: ExploreRecord | null,
  promote: (name: string, workflowType: string, onStep?: (step: string) => void) => Promise<void>,
  updateWorkflowType: (name: string, workflowType: string) => Promise<void>,
): {
  promoting: boolean;
  promoteError: string | null;
  promoteSteps: string[];
  workflowType: string;
  onWorkflowTypeChange: (next: string) => void;
  onPromote: () => void;
} {
  const [promoting, setPromoting] = useState(false);
  const [promoteError, setPromoteError] = useState<string | null>(null);
  const [promoteSteps, setPromoteSteps] = useState<string[]>([]);
  // 选择器默认值 = `record.workflowType`（agent 推算值经 `extractWorkflowType`
  // 回填落库）；推算 / 人工改选后随记录值跟随（本地态即选择器现值）
  const stored = record?.workflowType ?? 'requirement';
  const [workflowType, setWorkflowType] = useState(stored);
  useEffect(() => {
    setWorkflowType(stored);
  }, [stored]);
  // 改即写：人工改选经显式写命令落库（沿 title 改即写模式；失败静默，选择器
  // 保持用户当前选择，下次进详情回落到库内值）
  const onWorkflowTypeChange = useCallback(
    (next: string) => {
      setWorkflowType(next);
      if (record === null) return;
      updateWorkflowType(record.name, next).catch(() => {
        // 回填失败静默：库内值保持原值，下次进详情回落到库内值
      });
    },
    [record, updateWorkflowType],
  );
  const onPromote = useCallback(() => {
    if (record === null || promoting) return;
    setPromoting(true);
    setPromoteError(null);
    setPromoteSteps([]);
    promote(record.name, workflowType, (step) => {
      setPromoteSteps((prev) => [...prev, step]);
    })
      .catch((err: unknown) => setPromoteError(String(err)))
      .finally(() => setPromoting(false));
  }, [record, promoting, workflowType, promote]);
  return {
    promoting,
    promoteError,
    promoteSteps,
    workflowType,
    onWorkflowTypeChange,
    onPromote,
  };
}

/**
 * 类型回填：消费 watch 防抖 / 终态定点重读后的**稳定内容**，解析约定标记行
 * `workflow_type: <requirement|test-only>`，与 `record.workflowType` 不同则经
 * 显式写命令 `update_explore_workflow_type` 回填（读路径 `read_explore` 零写入）。
 * 解析失败（无标记行 / 非法值）或无差异 → 零 invoke；回填失败静默
 * （`record.workflowType` 保持原值，用户可在 promote 入口改选）。
 */
function useWorkflowTypeBackfill(
  content: string | null,
  recordName: string | null,
  currentWorkflowType: string | null,
  promotedTo: string | null,
  updateWorkflowType: (name: string, workflowType: string) => Promise<void>,
): void {
  useEffect(() => {
    if (
      recordName === null ||
      currentWorkflowType === null ||
      promotedTo !== null ||
      content === null
    ) {
      return;
    }
    const parsed = extractWorkflowType(content);
    if (parsed === null || parsed === currentWorkflowType) return;
    updateWorkflowType(recordName, parsed).catch(() => {
      // 回填失败静默：record.workflowType 保持原值，下次内容变化再试
    });
  }, [content, recordName, currentWorkflowType, promotedTo, updateWorkflowType]);
}

/** 记录面回填单点：title 与 workflow_type 两路解析回填（均消费 watch 稳定内容、
 * 均静默失败——解析失败 / 无差异零 invoke）。 */
function useRecordBackfill(
  record: ExploreRecord | null,
  promotedTo: string | null,
  content: string | null,
  list: ExploreListState,
): void {
  useTitleBackfill(
    content,
    record?.name ?? null,
    record?.title ?? null,
    promotedTo,
    list.updateTitle,
  );
  useWorkflowTypeBackfill(
    content,
    record?.name ?? null,
    record?.workflowType ?? null,
    promotedTo,
    list.updateWorkflowType,
  );
}

/** 定名工具部件名（`tool-<工具名>` 信封；与后端 `create_explore_note` 工具名、
 * stance 文案三处同字面量，改动需同步） */
const NOTE_TOOL_PART = 'tool-create_explore_note';

/** promote 情景的进度说明（overlay 缺省为中立提示，场景文案由此传入） */
const PROMOTE_PROGRESS_DESCRIPTION = '创建 worktree 与安装依赖可能需要较长时间，请稍候';

/** 占位名前缀（与 store `EXPLORE_PLACEHOLDER_PREFIX`、`lib/explore-stance.ts`
 * 双源互链——前端不引后端常量，改动需同步） */
const DRAFT_NAME_PREFIX = 'draft-';

/** 定名工具**成功**结果的工具调用 id（非定名工具 / 未完成 / 错误结果 → null）。
 * `isError` 显式 `false` 才认成功——载荷形态无从保证，缺失按失败处理（宁缺
 * 勿滥：错误结果不会改名，无收敛对象）。 */
function noteSuccessId(part: AgentUIMessage['parts'][number]): string | null {
  if (part.type !== NOTE_TOOL_PART) return null;
  if (part.state !== 'output-available') return null;
  if (asRecord(part.output).isError !== false) return null;
  return part.toolCallId;
}

/**
 * 定名即时同步：`create_explore_note` 成功结果到达即刷新清单与文档，MUST NOT
 * 等 run 终态（工具执行体先落盘 + 记录改名、后出结果事件，此刻重取清单必得
 * 新名）。两个触发面：
 * - run 运行中观测到成功结果（实时镜像）；
 * - 重放历史含成功结果而当前记录仍为占位名——清单快照落后于库（中途离开后
 *   重进 / 终态时详情页未挂载），装载即对账。
 *
 * 按 `toolCallId` 记账：重放 / 重挂不重复触发；错误结果跳过（记录未改名，无
 * 收敛对象）。
 */
function useNoteBindingSync(
  session: ReturnType<typeof useExploreSession>['session'],
  staleRecord: boolean,
  running: boolean,
  onSynced: () => void,
): void {
  const handledRef = useRef<Set<string>>(new Set());
  useEffect(() => {
    const handled = handledRef.current;
    let synced = false;
    for (const message of session.messages) {
      for (const part of message.parts) {
        const id = noteSuccessId(part);
        if (id === null || handled.has(id)) continue;
        handled.add(id);
        synced = true;
      }
    }
    if (synced && (running || staleRecord)) onSynced();
  }, [running, staleRecord, session.messages, onSynced]);
}

/** promoted 态动作面：「已转变更」徽标 + 「查看变更」跳转（恒 id 寻址） */
function PromotedActions({ onJump }: { onJump: () => void }): React.JSX.Element {
  return (
    <>
      <span
        className="rounded-md bg-muted px-2 py-1 text-xs text-muted-foreground"
        data-testid="explore-promoted-badge"
      >
        已转变更
      </span>
      <button
        type="button"
        className="cursor-pointer rounded-md border border-border bg-transparent px-3 py-1.5 text-sm hover:bg-muted"
        data-testid="explore-promoted-jump"
        onClick={onJump}
      >
        查看变更
      </button>
    </>
  );
}

/** 草稿态动作面：工作流类型选择器（两字面选项普通 select，默认 = 推算值，改即写
 * 落库）+「启动变更」入口 */
function DraftActions({
  promoting,
  workflowType,
  onWorkflowTypeChange,
  onPromote,
}: {
  promoting: boolean;
  workflowType: string;
  onWorkflowTypeChange: (next: string) => void;
  onPromote: () => void;
}): React.JSX.Element {
  return (
    <>
      <select
        className="cursor-pointer rounded-md border border-border bg-transparent px-1.5 py-0.5 text-sm disabled:pointer-events-none disabled:opacity-50"
        data-testid="explore-workflow-type-select"
        disabled={promoting}
        value={workflowType}
        onChange={(event) => onWorkflowTypeChange(event.target.value)}
      >
        <option value="requirement">requirement</option>
        <option value="test-only">test-only</option>
      </select>
      <button
        type="button"
        className="cursor-pointer rounded-md border border-border bg-transparent px-3 py-1.5 text-sm hover:bg-muted disabled:pointer-events-none disabled:opacity-50"
        data-testid="explore-promote-trigger"
        disabled={promoting}
        onClick={onPromote}
      >
        启动变更
      </button>
    </>
  );
}

/**
 * 详情头：渲染 `title`（人类可读标题，恒非空——无空态回退分支）+ 变更动作面。
 * `promotedTo` 为空即草稿态：「工作流类型选择器」+「启动变更」入口 + 行内错误块；
 * 非空即 promoted 态：「已转变更」徽标 + 「查看变更」跳转（`/changes/<change_id>`，
 * MUST NOT 自动导航离开）。
 */
function ExploreDetailHeader({
  record,
  onJump,
  promoting,
  promoteError,
  workflowType,
  onWorkflowTypeChange,
  onPromote,
  onBack,
}: {
  record: ExploreRecord;
  onJump: () => void;
  promoting: boolean;
  promoteError: string | null;
  workflowType: string;
  onWorkflowTypeChange: (next: string) => void;
  onPromote: () => void;
  onBack: () => void;
}): React.JSX.Element {
  const promoted = record.promotedTo !== null;
  return (
    <div className="mb-3 flex flex-wrap items-center gap-2.5" data-testid="explore-detail-header">
      <Button variant="ghost" size="icon" title="返回列表" onClick={onBack}>
        <ChevronLeftIcon />
      </Button>
      <h2 className="m-0 break-all text-[17px]" data-testid="explore-detail-title">
        {record.title}
      </h2>
      {promoted ? (
        <PromotedActions onJump={onJump} />
      ) : (
        <DraftActions
          onPromote={onPromote}
          onWorkflowTypeChange={onWorkflowTypeChange}
          promoting={promoting}
          workflowType={workflowType}
        />
      )}
      {promoteError !== null && (
        <div
          className="w-full break-all rounded-md bg-fail-bg px-3 py-2 text-sm text-fail"
          data-testid="explore-promote-error"
        >
          启动变更失败：{promoteError}
        </div>
      )}
    </div>
  );
}

/** promoted 态右栏：笔记已随变更移走，不读 `.dev-team/explores/<name>.md`（停 read / watch） */
function PromotedPreview(): React.JSX.Element {
  return (
    <section
      className="flex min-h-0 flex-col overflow-hidden rounded-lg border border-border bg-card"
      data-testid="explore-promoted-preview"
    >
      <div className="border-b border-border px-3 py-2">
        <h2 className="m-0 text-[15px]">笔记预览</h2>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-3 text-muted-foreground">
        该探索已转变为变更，笔记已随变更移走（可在变更详情查看其 explore.md）。
      </div>
    </section>
  );
}

/** 左栏：对话区（会话级组件注入形态 + composer 插槽） */
function ChatPane({
  session,
}: {
  session: ReturnType<typeof useExploreSession>;
}): React.JSX.Element {
  return (
    <div className="flex h-full min-h-0 flex-col gap-3 pr-1.5">
      <AgentSessionView
        session={session.session}
        composer={({ running }: AgentSessionActions) => (
          <ExploreComposer running={running} onSend={session.send} onStop={session.stop} />
        )}
        askAnswer={{ onAnswer: session.session.answer }}
        data-testid="explore-chat"
      />
    </div>
  );
}

/** 右栏：草稿态笔记预览（随 watch 刷新）/ promoted 态提示面板 */
function PreviewPane({
  doc,
  promoted,
  onRefresh,
}: {
  doc: ReturnType<typeof useExploreDoc>;
  promoted: boolean;
  onRefresh: () => void;
}): React.JSX.Element {
  return (
    <div className="h-full min-h-0 pl-1.5">
      {promoted ? (
        <PromotedPreview />
      ) : (
        <ExplorePreview doc={doc.doc} loading={doc.loading} onRefresh={onRefresh} />
      )}
    </div>
  );
}

/** 记录未就绪（清单未加载 / 记录不存在）占位 */
function MissingRecord(): React.JSX.Element {
  return (
    <div className="text-muted-foreground" data-testid="explore-detail-missing">
      记录不存在或清单尚未就绪。
    </div>
  );
}

export function ExploreDetailPane({
  root,
  record,
  list,
}: ExploreDetailPaneProps): React.JSX.Element {
  const navigate = useNavigate();
  const backToList = useCallback(() => navigate('/explores'), [navigate]);
  const location = useLocation();
  const { name: routeName } = useParams<'name'>();
  const promotedTo = record?.promotedTo ?? null;
  // 已 promote：笔记已搬入 change 目录，停读 / 停 watch（name=null 早退）
  const name = record !== null && promotedTo === null ? record.name : null;
  const doc = useExploreDoc(root, name);
  const autoPrompt = readAutoPrompt(location.state);
  const session = useExploreSession(root, record, autoPrompt);
  const wasRunning = useRef(false);
  const { promoting, promoteError, promoteSteps, workflowType, onWorkflowTypeChange, onPromote } =
    usePromoteAction(record, list.promote, list.updateWorkflowType);

  useRecordBackfill(record, promotedTo, doc.doc?.content ?? null, list);

  // 文档 + 清单同点重读（定名即时同步 / 手动刷新 / run 终态兜底共用）
  const running = session.session.running;
  const refreshNoteAndList = useCallback(() => {
    doc.refresh();
    list.refresh();
  }, [doc.refresh, list.refresh]);

  // 定名成功结果到达即刷新（不待 run 终态；重放历史对账覆盖中途离开后重进）
  useNoteBindingSync(
    session.session,
    record?.name.startsWith(DRAFT_NAME_PREFIX) ?? false,
    running,
    refreshNoteAndList,
  );

  // run 终态定点重读文档（含本轮 agent 落盘 / 更新笔记的情形）+ 刷新清单
  // （id 桥数据半边）；挂载不触发。运行标记取库态（轮行含 running）
  useEffect(() => {
    if (wasRunning.current && !running) refreshNoteAndList();
    wasRunning.current = running;
  }, [running, refreshNoteAndList]);

  // 名变收敛（id 桥导航半边）：派生记录名与 URL 名分叉（create_explore_note
  // in-place 改名后按 id 重寻得新名）→ replace 至新名路径（不携带 state——
  // autoPrompt 已消费或被 chain 闸门拦截）
  useEffect(() => {
    if (record !== null && routeName !== undefined && record.name !== routeName) {
      void navigate(`/explores/${record.name}`, { replace: true });
    }
  }, [record, routeName, navigate]);

  if (record === null) return <MissingRecord />;

  return (
    <div className="h-full flex flex-col" data-testid="explore-detail">
      <ExploreDetailHeader
        onJump={() => void navigate(`/changes/${record.promotedTo}`)}
        onPromote={onPromote}
        onWorkflowTypeChange={onWorkflowTypeChange}
        promoteError={promoteError}
        promoting={promoting}
        record={record}
        workflowType={workflowType}
        onBack={backToList}
      />
      <ResizablePanelGroup className="min-h-0 flex-1" orientation="horizontal">
        <ResizablePanel defaultSize="55" minSize="25">
          <ChatPane session={session} />
        </ResizablePanel>
        <ResizableHandle withHandle />
        <ResizablePanel defaultSize="45" minSize="20">
          <PreviewPane doc={doc} onRefresh={refreshNoteAndList} promoted={promotedTo !== null} />
        </ResizablePanel>
      </ResizablePanelGroup>
      {promoting && (
        <ProgressOverlay
          description={PROMOTE_PROGRESS_DESCRIPTION}
          label={`正在启动变更「${record.name}」…`}
          steps={promoteSteps}
        />
      )}
    </div>
  );
}
