import { BaseEdge, type EdgeProps, useInternalNode } from '@xyflow/react';

export function StraightEdge({ id, source, target, markerEnd, style, data }: EdgeProps) {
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

  // 3. 计算首尾缩进半径（优先使用 edge.data.radius，否则自动取节点宽高一半作为半径）
  // 你也可以在这里额外加上一点间隙，比如 + 4
  const sourceRadius =
    typeof data?.sourceRadius === 'number'
      ? data.sourceRadius
      : Math.min(sourceWidth, sourceHeight) / 2;

  const targetRadius =
    typeof data?.targetRadius === 'number'
      ? data.targetRadius
      : Math.min(targetWidth, targetHeight) / 2;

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
      <defs>
        <marker
          id={customMarkerId}
          viewBox="0 0 10 10"
          refX="8" // 8 让箭头尖端刚好贴合 endX, endY（即节点边缘）
          refY="5"
          markerWidth="12"
          markerHeight="12"
          orient="auto-start-reverse"
        >
          <path d="M 0 1.5 L 8 5 L 0 8.5 z" fill={strokeColor} />
        </marker>
      </defs>

      <BaseEdge
        id={id}
        path={edgePath}
        markerEnd={markerEnd || `url(#${customMarkerId})`}
        style={style}
      />
    </>
  );
}
