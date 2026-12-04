import { Handle, type Node, type NodeProps, Position } from '@xyflow/react';
import { CircleIcon } from 'lucide-react';

import { TextTooltip } from '@/components/standard/tooltip';

export type ArchiNodeData = { label: string };

/** 隐形把手（连线锚点：入边左 / 出边右）；xyflow 无把手即不求边位置，边不入 DOM。 */
function NodeHandles(): React.JSX.Element {
  const rounded = {
    width: '100%',
    height: '100%',
    top: 0,
    left: 0,
    opacity: 0,
    transform: 'none',
  };
  return (
    <>
      <Handle type="target" position={Position.Left} isConnectable={false} style={rounded} />
      <Handle type="source" position={Position.Right} isConnectable={false} style={rounded} />
    </>
  );
}

export function CardNode({ data }: NodeProps<Node<ArchiNodeData>>): React.JSX.Element {
  return (
    <div
      className="h-full w-full bg-stone-700 rounded-2xl border-stone-500 border-2 border-solid"
      data-testid="archi-canvas-node"
    >
      <NodeHandles />
      <div className="p-1 text-card-foreground text-center truncate font-bold">{data.label}</div>
    </div>
  );
}

export function CircleNode({ data }: NodeProps<Node<ArchiNodeData>>): React.JSX.Element {
  return (
    <div className="h-full w-full text-secondary-foreground" data-testid="archi-canvas-node">
      <NodeHandles />
      <CircleIcon className="h-full w-full" fill="black" fillOpacity="0.6" />
      <div className="absolute -translate-x-1/2 left-1/2 max-w-40 truncate text-card-foreground/80 font-bold">
        {data.label}
      </div>
    </div>
  );
}

export function BadgeNode({ data }: NodeProps<Node<ArchiNodeData>>): React.JSX.Element {
  return (
    <div
      className="h-full w-full px-3 py-1 bg-stone-800 rounded-full text-center text-card-foreground/80 truncate font-bold border-stone-700 border-2 border-solid"
      data-testid="archi-canvas-node"
    >
      <NodeHandles />
      <TextTooltip text={data.label}>
        <span>{data.label}</span>
      </TextTooltip>
    </div>
  );
}

export function ZoneNode({ data }: NodeProps<Node<ArchiNodeData>>): React.JSX.Element {
  return (
    <div
      className="h-full w-full border-muted-foreground/50 border-2 border-dashed rounded-md text-center truncate"
      data-testid="archi-canvas-node"
    >
      <NodeHandles />
      <div className="p-2 text-muted-foreground text-center truncate">{data.label}</div>
    </div>
  );
}
