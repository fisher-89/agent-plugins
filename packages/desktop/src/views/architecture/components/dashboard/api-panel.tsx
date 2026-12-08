import { ChevronRightIcon } from 'lucide-react';
import { useMemo } from 'react';

import {
  Badge,
  Button,
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
  ScrollArea,
} from '@/components/ui';
import type { ArchiInterfaceAsset, ArchiRelation } from '@/types/generated/bindings';

import { shortName } from '../../lib/fqn';
import { surfaceUsage, type SurfaceUsage } from '../../lib/surface-usage';

export interface ApiPanelProps {
  /** 接口摘要载荷（元素详情未回 / 无接口资产时为 null） */
  asset: ArchiInterfaceAsset | null;
  /** 元素详情取数中（来自 useArchiModule 的 loading） */
  loading: boolean;
  /** 元素详情取数失败原文（命令 reject；只落本分段） */
  error: string | null;
  /** 父级已取的全量关系清单（入向反查的输入） */
  relations: ArchiRelation[];
  /** 本元素 FQN（反查终点 + 短名收窄的基准） */
  fqn: string;
  /** 聚焦切换（纯前端，零取数） */
  onFocus: (fqn: string) => void;
}

/** 一组接口键名的渲染规格：组序即数组序（操作 → 类型 → 透传），`table` 是查表的那一侧。 */
interface GroupSpec {
  /** 载荷数组（也作 `data-group`） */
  key: 'ops' | 'types' | 'reexports';
  label: string;
  table: keyof SurfaceUsage;
}

const GROUPS: GroupSpec[] = [
  { key: 'ops', label: '操作', table: 'apis' },
  { key: 'types', label: '类型', table: 'types' },
  { key: 'reexports', label: '透传', table: 'types' },
];

/** 分段的外壳（四态共用）：滚动容器 + 占位块同款内边距。 */
function Shell({ children }: { children: React.ReactNode }): React.JSX.Element {
  return (
    <ScrollArea className="h-full" data-testid="archi-api-panel">
      <div className="flex flex-col gap-2 p-5">{children}</div>
    </ScrollArea>
  );
}

/** 第 0 层摘要（常显）：一句话判读 + 路径与体量 + 逐形状计数徽章。 */
function SummaryLayer({ asset }: { asset: ArchiInterfaceAsset }): React.JSX.Element {
  const shapes = Object.entries(asset.categories);
  return (
    <div className="flex flex-col gap-1" data-testid="archi-api-summary">
      <div className="text-[13px]">{asset.abstract}</div>
      {/* 体量恒出、路径可缺（派生不出路径是 DTO 的合法形态）：不补占位字面量，也不隐藏体量 */}
      <div className="break-all font-mono text-[11px] text-muted-foreground">
        {asset.path === null ? '' : `${asset.path} · `}
        {asset.bytes} B
      </div>
      {shapes.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {shapes.map(([shape, count]) => (
            <Badge key={shape} data-testid="archi-api-shape" variant="secondary">
              {shape} {count}
            </Badge>
          ))}
        </div>
      )}
    </div>
  );
}

/** 第 2 / 3 层：名字行 + 其下的模块清单（零声明者 ⇒ 静态行，不设展开入口）。 */
function NameRow({
  name,
  callers,
  fqn,
  onFocus,
}: {
  name: string;
  callers: string[];
  fqn: string;
  onFocus: (fqn: string) => void;
}): React.JSX.Element {
  if (callers.length === 0) {
    return (
      <div className="flex items-center gap-1 pl-1" data-name={name} data-testid="archi-api-name">
        <span className="min-w-0 flex-1 truncate font-mono text-xs">{name}</span>
        <span className="text-[11px] text-muted-foreground">无模块声明使用</span>
      </div>
    );
  }
  return (
    <Collapsible>
      <CollapsibleTrigger
        render={({ onClick }, state) => (
          <Button
            className="w-full justify-start"
            data-name={name}
            data-testid="archi-api-name"
            onClick={onClick}
            size="sm"
            variant="ghost"
          >
            <ChevronRightIcon className={`transition-transform ${state.open ? 'rotate-90' : ''}`} />
            <span className="min-w-0 flex-1 truncate text-left font-mono text-xs">{name}</span>
            {/* 角标与展开入口同体：两级折叠期间恒可见，计数不依赖点开 */}
            <Badge variant="secondary">依赖 {callers.length}</Badge>
          </Button>
        )}
      />
      <CollapsibleContent className="ml-6 flex flex-col items-start">
        {callers.map((caller) => (
          <Button
            data-testid="archi-api-dependency"
            key={caller}
            onClick={() => onFocus(caller)}
            size="sm"
            title={caller}
            variant="ghost"
          >
            {shortName(caller, fqn)}
          </Button>
        ))}
      </CollapsibleContent>
    </Collapsible>
  );
}

/** 第 1 层一组（缺省折叠，标题带计数）：组内名字按载荷原序。 */
function GroupLayer({
  asset,
  group,
  usage,
  fqn,
  onFocus,
}: {
  asset: ArchiInterfaceAsset;
  group: GroupSpec;
  usage: SurfaceUsage;
  fqn: string;
  onFocus: (fqn: string) => void;
}): React.JSX.Element {
  const names = asset[group.key];
  const table = usage[group.table];
  return (
    <div className="flex flex-col" data-group={group.key} data-testid="archi-api-group">
      <Collapsible>
        <CollapsibleTrigger
          render={({ onClick }, state) => (
            <Button
              className="justify-start"
              data-testid="archi-api-group-trigger"
              onClick={onClick}
              size="sm"
              variant="ghost"
            >
              <ChevronRightIcon
                className={`transition-transform ${state.open ? 'rotate-90' : ''}`}
              />
              {group.label} ({names.length})
            </Button>
          )}
        />
        <CollapsibleContent className="flex flex-col">
          {names.map((name) => (
            <NameRow
              callers={table.get(name) ?? []}
              fqn={fqn}
              key={name}
              name={name}
              onFocus={onFocus}
            />
          ))}
        </CollapsibleContent>
      </Collapsible>
    </div>
  );
}

/**
 * 右栏「公共面」分段：本元素接口清单的四层渐进展开（摘要 / 组 / 名字 / 声明使用它的模块）。
 *
 * 纯展示 + 派生——零 effect、零 invoke、不需要 `root`：数据全部经 props 进来。四态早退的判据
 * 全读现成字段，「不在盘」与「在盘但三组全空」靠**同一个 `if`** 合流（`present === false` 按
 * `ArchiInterfaceAsset` 的约定必然三数组皆空），判别留给后端 `abstract` 的文案，本件零新字面量
 * 判据。范围边界靠入参面：拿不到 `api.status` / 判据 / 入口解析 / 签名，写错也无从下手。
 */
export function ApiPanel({
  asset,
  loading,
  error,
  relations,
  fqn,
  onFocus,
}: ApiPanelProps): React.JSX.Element {
  const usage = useMemo(() => surfaceUsage(relations, fqn), [relations, fqn]);
  if (loading && asset === null) {
    return (
      <Shell>
        <div className="text-[13px] text-muted-foreground" data-testid="archi-api-loading">
          读取中
        </div>
      </Shell>
    );
  }
  if (error !== null) {
    return (
      <Shell>
        <div
          className="break-all rounded-md bg-fail-bg px-3 py-2 text-[13px] text-fail"
          data-testid="archi-api-error"
        >
          {error}
        </div>
      </Shell>
    );
  }
  if (asset === null || asset.ops.length + asset.types.length + asset.reexports.length === 0) {
    return (
      <Shell>
        <div className="text-[13px] text-muted-foreground" data-testid="archi-api-empty">
          {asset?.abstract ?? ''}
        </div>
      </Shell>
    );
  }
  const groups = GROUPS.filter((group) => asset[group.key].length > 0);
  return (
    <Shell>
      <SummaryLayer asset={asset} />
      {groups.map((group) => (
        <GroupLayer
          asset={asset}
          fqn={fqn}
          group={group}
          key={group.key}
          onFocus={onFocus}
          usage={usage}
        />
      ))}
    </Shell>
  );
}
