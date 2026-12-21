import { PlusIcon, RefreshCwIcon, TrashIcon } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router';

import { TextTooltip } from '@/components/standard/tooltip';
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemTitle,
} from '@/components/ui';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';

import type { ChangeList, ChangeSummary } from '../../types/dto';
import { ChangeCreateDialog } from './components/change-create-dialog';
import { ChangeDeleteDialog } from './components/change-delete-dialog';
import { useChangeList } from './hooks/use-change-list';

/** 行内动作：进入详情 + 删除（删除走二次确认弹窗）。 */
function ChangeRow({
  summary,
  onSelect,
  onDelete,
}: {
  summary: ChangeSummary;
  onSelect: (id: string) => void;
  onDelete: (summary: ChangeSummary) => void;
}) {
  return (
    <Item
      variant="outline"
      render={
        <Button
          variant="ghost"
          className="h-fit"
          onClick={() => onSelect(summary.id)}
          data-testid="change-row"
        >
          <ItemContent>
            <ItemTitle>
              {summary.title}
              {summary.activePhase !== null && (
                <Badge variant="secondary">
                  运行中 · {summary.activePhase.phase} · attempt {summary.activePhase.attempt}
                </Badge>
              )}
            </ItemTitle>
            <ItemDescription>
              {summary.name} ·{' '}
              {summary.created !== null && (
                <span data-testid="created">
                  {summary.created}
                  {summary.archivedAt ? ` ~ ${summary.archivedAt}` : ''}
                </span>
              )}
            </ItemDescription>
          </ItemContent>
          <ItemActions>
            <TextTooltip text="删除">
              <Button
                variant="ghost-destructive"
                size="icon"
                aria-label={`删除「${summary.title}」`}
                data-testid="change-delete"
                onClick={(e) => {
                  e.stopPropagation();
                  onDelete(summary);
                }}
              >
                <TrashIcon />
              </Button>
            </TextTooltip>
          </ItemActions>
        </Button>
      }
    ></Item>
  );
}

/** archive 按月分组列表（"未知时间"组置尾） */
function ArchiveGroups({
  groups,
  onSelect,
  onDelete,
}: {
  groups: ChangeList['archiveGroups'];
  onSelect: (id: string) => void;
  onDelete: (summary: ChangeSummary) => void;
}) {
  return (
    <>
      {groups.map((group) => (
        <section
          className="mb-4 rounded-lg border border-border bg-card px-4 py-3.5"
          key={group.month ?? 'unknown'}
        >
          <h2 className="m-0 mb-2.5 text-[15px]">
            {group.month ?? '未知时间'}{' '}
            <span className="text-muted-foreground">({group.changes.length})</span>
          </h2>
          <ItemGroup>
            {group.changes.map((summary) => (
              <ChangeRow
                key={summary.id}
                summary={summary}
                onSelect={onSelect}
                onDelete={onDelete}
              />
            ))}
          </ItemGroup>
        </section>
      ))}
    </>
  );
}

/** 数据区：active 列表 + archive 分组 + 空态提示 */
function ListSections({
  data,
  onSelect,
  onDelete,
}: {
  data: ChangeList;
  onSelect: (id: string) => void;
  onDelete: (summary: ChangeSummary) => void;
}) {
  return (
    <>
      <section className="mb-4 rounded-lg border border-border bg-card px-4 py-3.5">
        <h2 className="m-0 mb-2.5 text-[15px]">
          进行中 <span className="text-muted-foreground">({data.active.length})</span>
        </h2>
        {data.active.length === 0 ? (
          <div className="text-muted-foreground">无进行中的 change。</div>
        ) : (
          <ItemGroup>
            {data.active.map((summary) => (
              <ChangeRow
                key={summary.id}
                summary={summary}
                onSelect={onSelect}
                onDelete={onDelete}
              />
            ))}
          </ItemGroup>
        )}
      </section>
      <ArchiveGroups groups={data.archiveGroups} onSelect={onSelect} onDelete={onDelete} />
      {data.active.length === 0 && data.archiveGroups.length === 0 && (
        <div className="text-muted-foreground">该 workspace 下未发现已建档 change。</div>
      )}
    </>
  );
}

/** 删除确认流：行删除置位目标（null = 闭合）；确认直接转发清单删除动作。
 * 仅进行中条目呈「同时清空 worktree」勾选（归档 change 无 worktree 执行面）。
 * root 切换即闭合（跨 workspace 的待删目标无意义，防误删他根同 id 记录）。 */
function useDeleteFlow(
  root: string | null,
  remove: (id: string, cleanWorktree: boolean) => Promise<void>,
) {
  const [pending, setPending] = useState<ChangeSummary | null>(null);
  useEffect(() => setPending(null), [root]);
  const target =
    pending === null
      ? null
      : { id: pending.id, title: pending.title, worktreeCapable: pending.source === 'active' };
  const onOpenChange = useCallback((open: boolean) => {
    if (!open) setPending(null);
  }, []);
  const onConfirm = useCallback(
    (cleanWorktree: boolean) =>
      pending === null ? Promise.resolve() : remove(pending.id, cleanWorktree),
    [pending, remove],
  );
  return { target, onOpenChange, onConfirm, open: setPending };
}

/** change 列表视图 */
export function ChangeListView({ root }: { root: string | null }) {
  const state = useChangeList(root);
  const { data, loading, error } = state;

  const navigate = useNavigate();
  const openChange = useCallback((id: string) => navigate(`/changes/${id}`), [navigate]);
  const onCreated = useCallback(
    (id: string) => {
      state.refresh();
      void navigate(`/changes/${id}`);
    },
    [state.refresh, navigate],
  );
  const deleteFlow = useDeleteFlow(root, state.remove);
  return (
    <div>
      {/* 头部行（始终渲染）：刷新控件语义自 App header 迁入 */}
      <div className="mb-3 flex gap-2 items-center justify-end">
        <TextTooltip text="刷新">
          <Button
            data-testid="refresh-changes"
            variant="outline"
            size="icon"
            aria-label="刷新"
            disabled={state.loading}
            onClick={state.refresh}
          >
            <RefreshCwIcon />
          </Button>
        </TextTooltip>
        {root !== null && (
          <ChangeCreateDialog
            root={root}
            onCreated={onCreated}
            trigger={({ onClick }) => (
              <TextTooltip text="新建变更">
                <Button
                  data-testid="new-change"
                  variant="outline"
                  size="icon"
                  aria-label="新建变更"
                  disabled={state.loading}
                  onClick={onClick}
                >
                  <PlusIcon />
                </Button>
              </TextTooltip>
            )}
          ></ChangeCreateDialog>
        )}
      </div>
      {error !== null && (
        <div
          className="mb-3 break-all rounded-md bg-fail-bg px-3 py-2 text-fail"
          data-testid="error-note"
        >
          列表加载失败：{error}
        </div>
      )}
      {loading && <div className="text-muted-foreground">加载中…</div>}
      {!loading && data === null && !error && (
        <div className="text-muted-foreground">暂无数据，点击刷新获取。</div>
      )}
      {data !== null && (
        <ListSections data={data} onSelect={openChange} onDelete={deleteFlow.open} />
      )}
      <ChangeDeleteDialog
        target={deleteFlow.target}
        onOpenChange={deleteFlow.onOpenChange}
        onConfirm={deleteFlow.onConfirm}
      />
    </div>
  );
}
