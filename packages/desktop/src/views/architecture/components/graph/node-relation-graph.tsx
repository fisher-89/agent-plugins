import { Background, type Edge, ReactFlow, ReactFlowProvider, type Node } from '@xyflow/react';
import { useMemo } from 'react';

import type { ArchiGraph, ArchiRelation, ArchiRollupGroup } from '@/types/generated/bindings';

import { rollupGroupMark } from '../../lib/drift-marks';
import { shortName } from '../../lib/fqn';
import { edgeVisual, granularityDash } from '../../lib/marks';
import { BadgeNode, CardNode, CircleNode, type ArchiNodeData, ZoneNode } from './element-node';
import { type ArchiEdgeData, CurveEdge, StraightEdge } from './relation-edge';
import {
  type RelationGraphContext,
  type RelationGraphPage,
  useRelationGraph,
} from './use-relation-graph';

/** 初视口适配全图：留边距，单节点不过度放大。 */
const FIT_VIEW_OPTIONS = { padding: 0.2, minZoom: 0.5, maxZoom: 1 };

type ArchiFlowNode = Node<ArchiNodeData, 'focus' | 'child' | 'sibling' | 'zone'>;

type ArchiFlowEdge = Edge<ArchiEdgeData, 'straight' | 'curve'>;

const nodeTypes = {
  focus: CardNode,
  child: CircleNode,
  sibling: BadgeNode,
  zone: ZoneNode,
};
const edgeTypes = { straight: StraightEdge, curve: CurveEdge };

function toNodes(focus: string, zones: RelationGraphContext['zones']): { nodes: ArchiFlowNode[] } {
  const nodes: ArchiFlowNode[] = [];
  nodes.push({
    id: focus,
    type: 'focus',
    position: { x: zones.inside.x, y: zones.inside.y },
    width: zones.inside.width,
    height: zones.inside.height,
    data: { label: shortName(focus) },
  });
  for (const child of zones.inside.nodes) {
    nodes.push({
      id: child.id,
      type: 'child',
      parentId: focus,
      extent: 'parent',
      position: { x: child.x, y: child.y },
      width: child.width,
      height: child.height,
      data: { label: shortName(child.id) },
    });
  }

  if (zones.incoming) {
    nodes.push({
      id: 'incoming',
      type: 'zone',
      position: { x: zones.incoming.x, y: zones.incoming.y },
      width: zones.incoming.width,
      height: zones.incoming.height,
      data: { label: '被以下模块引用' },
    });
    for (const incoming of zones.incoming.nodes) {
      nodes.push({
        id: incoming.id,
        type: 'sibling',
        parentId: 'incoming',
        extent: 'parent',
        position: { x: incoming.x, y: incoming.y },
        width: incoming.width,
        height: incoming.height,
        data: { label: shortName(incoming.id, focus) },
      });
    }
  }

  if (zones.outgoing) {
    nodes.push({
      id: 'outgoing',
      type: 'zone',
      position: { x: zones.outgoing.x, y: zones.outgoing.y },
      width: zones.outgoing.width,
      height: zones.outgoing.height,
      data: { label: '引用以下模块' },
    });
    for (const outgoing of zones.outgoing.nodes) {
      nodes.push({
        id: outgoing.id,
        type: 'sibling',
        parentId: 'outgoing',
        extent: 'parent',
        position: { x: outgoing.x, y: outgoing.y },
        width: outgoing.width,
        height: outgoing.height,
        data: { label: shortName(outgoing.id, focus) },
      });
    }
  }

  return { nodes };
}

/** 分区边（入 / 出各一条）：一端是汇总组徽章、一端是聚焦卡片；颜色取组级最严重标记。 */
function groupEdge(
  focus: string,
  group: ArchiRollupGroup,
  marked: ArchiRelation[],
  incoming: boolean,
): ArchiFlowEdge {
  const source = incoming ? group.target : focus;
  const target = incoming ? focus : group.target;
  const mark = rollupGroupMark(group, marked);
  return {
    id: `${source}->${target}`,
    type: 'curve',
    source,
    target,
    style: {
      stroke: edgeVisual(mark.mark).stroke,
      strokeDasharray: granularityDash(group) ?? undefined,
    },
    data: { apis: group.apis, types: group.types },
  };
}

function toEdges(
  focus: string,
  relations: RelationGraphContext['relations'],
  marked: ArchiRelation[],
): ArchiFlowEdge[] {
  const edges: ArchiFlowEdge[] = [];
  for (const group of relations.incoming) {
    edges.push(groupEdge(focus, group, marked, true));
  }
  for (const group of relations.outgoing) {
    edges.push(groupEdge(focus, group, marked, false));
  }
  for (const relation of relations.inside) {
    const id = `${relation.from}->${relation.to}`;
    edges.push({
      id,
      type: 'straight',
      source: relation.from,
      target: relation.to,
      style: {
        stroke: edgeVisual(relation.mark).stroke,
        strokeDasharray: granularityDash(relation) ?? undefined,
      },
      data: { apis: relation.apis, types: relation.types },
    });
  }
  return edges;
}

/** 漂移取数失败行内提示（叠加信息，不阻断图）。 */
function DriftErrorNotice({ message }: { message: string }): React.JSX.Element {
  return (
    <div className="px-2 py-1 text-[11px] text-muted-foreground" data-testid="archi-drift-error">
      漂移取数失败：{message}（图照常渲染，零标记）
    </div>
  );
}

function RelationGraphCanvas({
  page,
  marked,
  focus,
  setFocusOverride,
}: {
  page: RelationGraphPage;
  marked: ArchiRelation[];
  focus: string;
  setFocusOverride: (focus: string) => void;
}): React.JSX.Element {
  const context = useRelationGraph(page, focus);
  const zones = context?.zones ?? null;
  const relations = context?.relations ?? null;
  const nodes = useMemo(() => (zones === null ? [] : toNodes(focus, zones).nodes), [focus, zones]);
  const edges = useMemo(
    () => (relations === null ? [] : toEdges(focus, relations, marked)),
    [focus, relations, marked],
  );
  return (
    <ReactFlow
      nodes={nodes}
      edges={edges}
      nodeTypes={nodeTypes}
      edgeTypes={edgeTypes}
      onNodeClick={(_event, node) => setFocusOverride(node.id)}
      nodesDraggable={false}
      nodesConnectable={false}
      fitView={true}
      fitViewOptions={FIT_VIEW_OPTIONS}
      zoomOnScroll={false}
      zoomOnDoubleClick={false}
      panOnScroll
    >
      <Background bgColor="black" />
    </ReactFlow>
  );
}

/**
 * 关系图画布（右栏「关系图」分段）：数据面 = `archi_module` 的 `slice` / `rollup` 与
 * `detail.children`（零前端再切邻域）。入 / 出边分区按汇总组出徽章，子元素之间的依赖走
 * 直线边；边不可点（点边详情命令已退役）。
 */
export function NodeRelationGraph({
  page,
  markedSlice,
  focus,
  setFocusOverride,
  driftError,
}: {
  page: RelationGraphPage | null;
  /** 带标记的切片（`driftMarks(report, slice)` 的产物；报告未到时为全 `none`） */
  markedSlice: ArchiGraph | null;
  focus: string;
  setFocusOverride: (focus: string) => void;
  driftError: string | null;
}): React.JSX.Element {
  const marked = useMemo(
    () =>
      page === null || markedSlice === null
        ? null
        : {
            detail: page.detail,
            rollup: page.rollup,
            slice: { elements: markedSlice.elements, relations: markedSlice.relations },
          },
    [page, markedSlice],
  );
  return (
    <ReactFlowProvider>
      {driftError === null ? null : <DriftErrorNotice message={driftError} />}
      {marked === null || markedSlice === null ? (
        <div className="text-[13px] text-muted-foreground" data-testid="archi-graph-loading">
          读取中
        </div>
      ) : (
        <RelationGraphCanvas
          marked={markedSlice.relations}
          page={marked}
          focus={focus}
          setFocusOverride={setFocusOverride}
        />
      )}
    </ReactFlowProvider>
  );
}
