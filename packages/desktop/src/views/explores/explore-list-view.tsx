import { FilePlusCornerIcon, PlusIcon, TrashIcon } from 'lucide-react';
import { useCallback } from 'react';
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
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Empty, EmptyContent, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty';
import { Spinner } from '@/components/ui/spinner';

import { groupExploreRecords } from '../../lib/explore-groups';
import type { ExploreRecord } from '../../types/dto';
import { ExploreCreateDialog } from './components/explore-create-dialog';
import { ExploreOpenFile } from './components/explore-open-file';
import { useExploreRouteContext } from './explore-layout';
import type { ExploreListState } from './hooks/use-explore-list';

type CreateCallback = (name: string, autoPrompt: string | null) => void;

/** 清单条目：标题（title，恒非空）+ 建档时间 + 删除入口（删记录不动磁盘文件） */
function ExploreListItem({
  record,
  onOpen,
  onRemove,
  removing,
}: {
  record: ExploreRecord;
  onOpen: (name: string) => void;
  onRemove: (name: string) => void;
  removing: boolean;
}): React.JSX.Element {
  return (
    <Item
      variant="outline"
      render={
        <Button
          variant="ghost"
          className="h-fit"
          data-testid="explore-item"
          data-name={record.name}
          onClick={() => onOpen(record.name)}
        >
          <ItemContent>
            <ItemTitle data-testid="explore-item-title">{record.title}</ItemTitle>
            <ItemDescription>{record.name}</ItemDescription>
          </ItemContent>
          <ItemContent>
            <ItemDescription>{new Date(record.createdAt).toLocaleString()}</ItemDescription>
          </ItemContent>
          <ItemActions>
            <TextTooltip text={removing ? '删除中…' : '删除'}>
              <Button
                variant="ghost-destructive"
                size="icon"
                data-testid="explore-item-delete"
                disabled={removing}
                aria-busy={removing}
                aria-label={removing ? '删除中' : '删除'}
                onClick={(e) => {
                  e.stopPropagation();
                  onRemove(record.name);
                }}
              >
                {removing ? <Spinner /> : <TrashIcon />}
              </Button>
            </TextTooltip>
          </ItemActions>
        </Button>
      }
    ></Item>
  );
}

/** 清单分组：组标题（组名 + 计数，层级较外层「探索清单」`<h2>` 降一级）+ 条目列表；
 * 组内为空呈现占位文案（不以组缺席表达空集） */
function ExploreGroup({
  groupTestId,
  label,
  records,
  emptyText,
  onOpen,
  onRemove,
  removing,
}: {
  groupTestId: string;
  label: string;
  records: ExploreRecord[];
  emptyText: string;
  onOpen: (name: string) => void;
  onRemove: (name: string) => void;
  removing: ReadonlySet<string>;
}): React.JSX.Element {
  return (
    <section
      className="mt-4 rounded-lg border border-border bg-card px-4 py-3.5"
      data-testid={groupTestId}
    >
      <h2 className="m-0 mb-2 text-[15px]">
        {label} <span className="text-muted-foreground">({records.length})</span>
      </h2>
      {records.length === 0 ? (
        <div className="text-muted-foreground">{emptyText}</div>
      ) : (
        <ItemGroup>
          {records.map((record) => (
            <ExploreListItem
              key={record.id}
              onOpen={onOpen}
              onRemove={onRemove}
              record={record}
              removing={removing.has(record.name)}
            />
          ))}
        </ItemGroup>
      )}
    </section>
  );
}

/** 新建 / 导入两个入口的图标触发器（base-ui 触发 props 由消费方原样落地） */
function ExploreActions({
  root,
  onCreated,
}: {
  root: string;
  onCreated: CreateCallback;
}): React.JSX.Element {
  return (
    <div className="flex justify-end">
      <ExploreCreateDialog
        root={root}
        onCreated={onCreated}
        trigger={({ onClick }) => (
          <TextTooltip text="新建探索">
            <Button
              data-testid="explore-create-open"
              variant="outline"
              size="icon"
              aria-label="新建探索"
              onClick={onClick}
            >
              <PlusIcon />
            </Button>
          </TextTooltip>
        )}
      />
      <ExploreOpenFile
        root={root}
        onCreated={onCreated}
        trigger={(triggerProps) => (
          <TextTooltip text="导入探索文档">
            <Button
              {...triggerProps}
              data-testid="explore-import-open"
              variant="outline"
              size="icon"
              aria-label="导入探索文档"
            >
              <FilePlusCornerIcon />
            </Button>
          </TextTooltip>
        )}
      />
    </div>
  );
}

function EmptyNotice({ root, onCreated }: { root: string; onCreated: CreateCallback }) {
  return (
    <Empty data-testid="explore-list-empty">
      <EmptyHeader>
        <EmptyMedia></EmptyMedia>
        <EmptyTitle>当前 workspace 暂无探索记录</EmptyTitle>
      </EmptyHeader>
      <EmptyContent>
        <ExploreCreateDialog
          root={root}
          onCreated={onCreated}
          trigger={({ onClick }) => (
            <Button aria-label="新建探索" onClick={onClick}>
              新建探索
            </Button>
          )}
        />
      </EmptyContent>
    </Empty>
  );
}

/** 清单数据区：分组派生 + 加载 / 错误 / 空态三态（渲染期纯派生，零 useMemo） */
function ListBody({
  list,
  root,
  onOpen,
  onCreated,
}: {
  list: ExploreListState;
  root: string;
  onOpen: (name: string) => void;
  onCreated: CreateCallback;
}): React.JSX.Element {
  const groups = groupExploreRecords(list.records);
  return (
    <div data-testid="explore-list">
      <ExploreActions onCreated={onCreated} root={root} />
      {list.error !== null && (
        <Alert variant="destructive" data-testid="explore-list-error">
          清单加载失败：{list.error}
        </Alert>
      )}
      {list.loading && (
        <div className="text-muted-foreground" data-testid="explore-list-loading">
          加载中…
        </div>
      )}
      {!list.loading && list.records.length === 0 && list.error === null && (
        <EmptyNotice root={root} onCreated={onCreated} />
      )}
      {list.records.length > 0 && (
        <>
          <ExploreGroup
            emptyText="无进行中的探索。"
            groupTestId="explore-group-active"
            label="进行中"
            onOpen={onOpen}
            onRemove={list.remove}
            records={groups.active}
            removing={list.removing}
          />
          <ExploreGroup
            emptyText="暂无已转变更。"
            groupTestId="explore-group-promoted"
            label="已转变更"
            onOpen={onOpen}
            onRemove={list.remove}
            records={groups.promoted}
            removing={list.removing}
          />
        </>
      )}
    </div>
  );
}

/**
 * 探索清单页（路由 `/explores`，清单状态取自路由布局）：清单按当前 workspace
 * 过滤（非实时扫目录），新建成功后携 `state.autoPrompt` 导航进详情页。
 */
export function ExploreListView({ root }: { root: string }): React.JSX.Element {
  const { list } = useExploreRouteContext();
  const navigate = useNavigate();
  const openExplore = useCallback((target: string) => navigate(`/explores/${target}`), [navigate]);
  const onCreated = useCallback(
    (created: string, autoPrompt: string | null) => {
      list.refresh(); // 对话框直连建档，清单经此显式刷新（布局持有，导航后即见）
      void navigate(
        `/explores/${created}`,
        autoPrompt === null ? undefined : { state: { autoPrompt } },
      );
    },
    [list.refresh, navigate],
  );
  return <ListBody list={list} onCreated={onCreated} onOpen={openExplore} root={root} />;
}
