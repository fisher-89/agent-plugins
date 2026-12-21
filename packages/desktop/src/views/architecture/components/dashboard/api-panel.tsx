import { useMemo, useState } from 'react';

import {
  Badge,
  ScrollArea,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui';
import type {
  ArchiInterfaceAsset,
  ArchiReexportAlias,
  ArchiRollupGroup,
} from '@/types/generated/bindings';

import { type SurfaceGroup, surfaceGroups, type SurfaceItem } from '../../lib/surface-items';
import { surfaceUsage } from '../../lib/surface-usage';
import { ApiItemDrawer } from './api-item-drawer';

export interface ApiPanelProps {
  /** 接口摘要载荷（元素详情未回 / 无接口资产时为 null） */
  asset: ArchiInterfaceAsset | null;
  /** 元素详情取数中（来自 useArchiModule 的 loading） */
  loading: boolean;
  /** 元素详情取数失败原文（命令 reject；只落本分段） */
  error: string | null;
  /** 父级已取的入向汇总组（`rollup.incoming`，入向反查的输入） */
  incoming: ArchiRollupGroup[];
  /** 本元素 FQN（反查终点 + 短名收窄的基准） */
  fqn: string;
  /** 聚焦切换（纯前端，零取数） */
  onFocus: (fqn: string) => void;
  /** 观察根（抽屉经通用 `read_file` 读 schema / 生成物） */
  root: string | null;
  /** 接口定义文件路径（`api.schemaPath`；抽屉属性页签的读面） */
  schemaPath: string | null;
  /** 生成物路径（`api.generatedPath`；抽屉片段页签的读面） */
  generatedPath: string | null;
}

/** 分段的外壳（四态共用）：滚动容器 + 占位块同款内边距。 */
function Shell({ children }: { children: React.ReactNode }): React.JSX.Element {
  return (
    <ScrollArea className="h-full" data-testid="archi-api-panel">
      <div className="flex flex-col gap-2 p-5">{children}</div>
    </ScrollArea>
  );
}

/** 摘要（常显）：逐形状计数徽章。 */
function SummaryLayer({ asset }: { asset: ArchiInterfaceAsset }): React.JSX.Element {
  const shapes = Object.entries(asset.categories);
  return (
    <div className="flex flex-col gap-1" data-testid="archi-api-summary">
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

/** 每组：标题 + 常显条目清单（第一层不折叠）。 */
function GroupSection({
  label,
  groupKey,
  items,
  reexportedAs,
  onSelect,
}: {
  label: string;
  groupKey: string;
  items: SurfaceItem[];
  reexportedAs: ArchiReexportAlias[];
  onSelect: (item: SurfaceItem) => void;
}): React.JSX.Element {
  return (
    <>
      <TableRow data-testid="archi-api-group-trigger">
        <TableHead className="text-xs font-medium text-muted-foreground" colSpan={3}>
          {label} ({items.length})
        </TableHead>
      </TableRow>
      {items.map((item) => {
        const alias = reexportedAs.find((candidate) => candidate.name === item.name);
        return (
          <TableRow
            className="cursor-pointer"
            data-group={groupKey}
            data-kind={item.kind}
            data-name={item.name}
            data-testid="archi-api-group"
            key={item.name}
            onClick={() => onSelect(item)}
          >
            <TableCell className="font-mono text-xs" data-testid="archi-api-name">
              {item.name}
            </TableCell>
            <TableCell>{item.kind}</TableCell>
            <TableCell>
              {item.callers.length === 0 && alias !== undefined ? (
                <Badge data-testid="archi-api-reexport-badge" variant="secondary">
                  再导出 → {alias.element}.{alias.alias}
                </Badge>
              ) : (
                <>
                  <Badge data-testid="archi-api-deps" variant="secondary">
                    引用 {item.callers.length}
                  </Badge>
                  {alias !== undefined && (
                    <Badge data-testid="archi-api-reexport-badge" variant="secondary">
                      再导出 → {alias.element}.{alias.alias}
                    </Badge>
                  )}
                </>
              )}
            </TableCell>
          </TableRow>
        );
      })}
    </>
  );
}

function ApiList({
  groups,
  reexportedAs,
  onSelect,
}: {
  groups: SurfaceGroup[];
  reexportedAs: ArchiReexportAlias[];
  onSelect: (item: SurfaceItem) => void;
}): React.JSX.Element {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>名称</TableHead>
          <TableHead>类型</TableHead>
          <TableHead>被引用</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {groups.map((group) => (
          <GroupSection
            groupKey={group.key}
            items={group.items}
            key={group.key}
            label={group.label}
            onSelect={onSelect}
            reexportedAs={reexportedAs}
          />
        ))}
      </TableBody>
    </Table>
  );
}

/**
 * 右栏「公共面」分段：本元素接口清单按 class / function / type / reexport 分组常显，
 * 组内按依赖数倒序；点条目开抽屉看属性 / 签名、类型代码与被引用。
 *
 * 数据来自 props（摘要与关系清单零新取数）；schema 与生成物正文由抽屉内的页签经通用
 * `read_file` 按需读取（开到对应页签才发一次 invoke）。
 */
export function ApiPanel({
  asset,
  loading,
  error,
  incoming,
  fqn,
  onFocus,
  root,
  schemaPath,
  generatedPath,
}: ApiPanelProps): React.JSX.Element {
  const usage = useMemo(() => surfaceUsage(incoming), [incoming]);
  const groups = useMemo(() => (asset === null ? [] : surfaceGroups(asset, usage)), [asset, usage]);
  const [selected, setSelected] = useState<SurfaceItem | null>(null);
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
  if (
    asset === null ||
    asset.ops.length + asset.classes.length + asset.types.length + asset.reexports.length === 0
  ) {
    return (
      <Shell>
        <div className="text-[13px] text-muted-foreground" data-testid="archi-api-empty">
          {asset?.abstract ?? ''}
        </div>
      </Shell>
    );
  }
  return (
    <>
      <Shell>
        <SummaryLayer asset={asset} />
        <ApiList groups={groups} onSelect={setSelected} reexportedAs={asset.reexportedAs} />
      </Shell>
      <ApiItemDrawer
        fqn={fqn}
        generatedPath={generatedPath}
        item={selected}
        onClose={() => setSelected(null)}
        onFocus={onFocus}
        reexportedAs={asset.reexportedAs}
        root={root}
        schemaPath={schemaPath}
      />
    </>
  );
}
