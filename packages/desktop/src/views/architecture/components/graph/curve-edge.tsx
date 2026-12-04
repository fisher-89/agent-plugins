import { BaseEdge, type EdgeProps, getBezierPath } from '@xyflow/react';

import { EdgeArrowMarker } from './edge-arrow';

export function CurveEdge({
  id,
  sourceX,
  sourceY,
  sourcePosition,
  targetX,
  targetY,
  targetPosition,
  markerEnd,
  style,
}: EdgeProps): React.JSX.Element {
  const [edgePath] = getBezierPath({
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
    </>
  );
}
