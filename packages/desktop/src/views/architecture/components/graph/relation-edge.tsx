import {
  BaseEdge,
  type Edge,
  EdgeLabelRenderer,
  type EdgeProps,
  getBezierPath,
  useInternalNode,
} from '@xyflow/react';

import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card';

export type ArchiEdgeData = {
  apis: string[];
  types: string[];
};

/** 图标开关延后（同变更流程图的带标签边：标记点密集时防误触）。 */
const OPEN_DELAY_MS = 120;

/** 边箭头 marker：实心三角，`refX` 让尖端贴合路径终点；填充色随边描边。 */
function EdgeArrowMarker({ id, color }: { id: string; color: string }): React.JSX.Element {
  return (
    <defs>
      <marker
        id={id}
        viewBox="0 0 10 10"
        refX="8"
        refY="5"
        markerWidth="12"
        markerHeight="12"
        orient="auto-start-reverse"
      >
        <path d="M 0 1.5 L 8 5 L 0 8.5 z" fill={color} />
      </marker>
    </defs>
  );
}

type EdgeLabelProps = {
  x: number;
  y: number;
  color: string;
} & ArchiEdgeData;

/**
 * 边中点标记点：悬停经 HoverCard 列出该关系声明的 API 清单。
 * 未声明 API 的边不落标记（清单为空没有可呈现的内容）。
 */
function EdgeLabel({ x, y, color, apis, types }: EdgeLabelProps): React.JSX.Element | null {
  const hasApi = apis.length > 0;
  const hasType = types.length > 0;
  if (!hasApi && !hasType) {
    return null;
  }
  const relationCount = apis.length + types.length;
  const labels = [];
  if (hasApi) {
    labels.push(`API（${apis.length}）：${apis.join('、')}`);
  }
  if (hasType) {
    labels.push(`TYPE（${types.length}）：${types.join('、')}`);
  }
  return (
    <EdgeLabelRenderer>
      <HoverCard>
        <HoverCardTrigger
          delay={OPEN_DELAY_MS}
          render={
            <button
              type="button"
              // overlay 容器默认 pointer-events: none（不拦画布平移）——标记点
              // 自带 pointer-events-auto 才可悬停；nodrag / nopan 防拖拽与滚轮平移
              className="text-xs nodrag nopan pointer-events-auto absolute flex size-4 z-10 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border bg-stone-800"
              style={{ left: x, top: y, color, borderColor: color }}
              aria-label={labels.join('；')}
              data-testid="archi-edge-label"
            >
              {relationCount}
            </button>
          }
        />
        <HoverCardContent className="max-w-70" sideOffset={8}>
          {hasApi && (
            <>
              <div className="mb-1.5 text-[13px] font-medium text-muted-foreground">
                API（{apis.length}）
              </div>
              <ul className="m-0 flex max-h-64 list-none flex-col gap-0.5 overflow-auto p-0 font-mono text-xs wrap-break-word">
                {apis.map((api, index) => (
                  <li key={`${api}:${index}`}>{api}</li>
                ))}
              </ul>
            </>
          )}
          {hasType && (
            <>
              <div className="mb-1.5 text-[13px] font-medium text-muted-foreground">
                TYPE（{types.length}）
              </div>
              <ul className="m-0 flex max-h-64 list-none flex-col gap-0.5 overflow-auto p-0 font-mono text-xs wrap-break-word">
                {types.map((api, index) => (
                  <li key={`${api}:${index}`}>{api}</li>
                ))}
              </ul>
            </>
          )}
        </HoverCardContent>
      </HoverCard>
    </EdgeLabelRenderer>
  );
}

export function CurveEdge({
  id,
  data,
  sourceX,
  sourceY,
  sourcePosition,
  targetX,
  targetY,
  targetPosition,
  markerEnd,
  style,
}: EdgeProps<Edge<ArchiEdgeData>>): React.JSX.Element {
  const [edgePath, labelX, labelY] = getBezierPath({
    sourceX,
    sourceY,
    sourcePosition,
    targetX,
    targetY,
    targetPosition,
  });

  const customMarkerId = `center-arrow-${id}`;
  const strokeColor = style?.stroke || '#b1b1b7';

  return (
    <>
      <EdgeArrowMarker id={customMarkerId} color={strokeColor} />
      <BaseEdge
        id={id}
        path={edgePath}
        markerEnd={markerEnd || `url(#${customMarkerId})`}
        style={style}
      />
      <EdgeLabel
        x={labelX}
        y={labelY}
        color={strokeColor}
        apis={data?.apis ?? []}
        types={data?.types ?? []}
      />
    </>
  );
}

export function StraightEdge({
  id,
  source,
  target,
  markerEnd,
  style,
}: EdgeProps<Edge<ArchiEdgeData>>) {
  const sourceNode = useInternalNode(source);
  const targetNode = useInternalNode(target);

  if (!sourceNode || !targetNode) {
    return null;
  }

  // 1. 获取节点宽高并计算圆心坐标
  const sourceWidth = sourceNode.measured.width ?? 0;
  const sourceHeight = sourceNode.measured.height ?? 0;
  const sourceCenterX = sourceNode.internals.positionAbsolute.x + sourceWidth / 2;
  const sourceCenterY = sourceNode.internals.positionAbsolute.y + sourceHeight / 2;

  const targetWidth = targetNode.measured.width ?? 0;
  const targetHeight = targetNode.measured.height ?? 0;
  const targetCenterX = targetNode.internals.positionAbsolute.x + targetWidth / 2;
  const targetCenterY = targetNode.internals.positionAbsolute.y + targetHeight / 2;

  // 2. 计算两点之间的向量与总距离
  const dx = targetCenterX - sourceCenterX;
  const dy = targetCenterY - sourceCenterY;
  const distance = Math.hypot(dx, dy);

  // 防止两节点完全重合导致除以 0
  if (distance === 0) {
    return null;
  }

  // 3. 计算首尾缩进半径（自动取节点宽高一半作为半径）
  const sourceRadius = Math.min(sourceWidth, sourceHeight) / 2;

  const targetRadius = Math.min(targetWidth, targetHeight) / 2;

  // 如果两个节点已经重叠（总距离小于两边半径之和），不渲染连线避免箭头反向
  if (distance <= sourceRadius + targetRadius) {
    return null;
  }

  // 4. 沿连线方向计算单位向量，分别向内缩进对应半径
  const unitX = dx / distance;
  const unitY = dy / distance;

  const startX = sourceCenterX + unitX * sourceRadius;
  const startY = sourceCenterY + unitY * sourceRadius;

  const endX = targetCenterX - unitX * targetRadius;
  const endY = targetCenterY - unitY * targetRadius;

  const edgePath = `M ${startX},${startY} L ${endX},${endY}`;

  // 5. 生成默认箭头
  const customMarkerId = `center-arrow-${id}`;
  const strokeColor = style?.stroke || '#b1b1b7';

  return (
    <>
      <EdgeArrowMarker id={customMarkerId} color={strokeColor} />

      <BaseEdge
        id={id}
        path={edgePath}
        markerEnd={markerEnd || `url(#${customMarkerId})`}
        style={style}
      />
    </>
  );
}
