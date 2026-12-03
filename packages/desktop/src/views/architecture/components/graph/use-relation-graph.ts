import {
  forceSimulation,
  forceLink,
  forceManyBody,
  forceCollide,
  type SimulationLinkDatum,
  forceX,
  forceY,
} from 'd3-force';
import { useMemo } from 'react';

import { type ArchiElement, type ArchiGraph, type ArchiRelation } from '@/types/dto';

const CHILD_NODE_SIZE = 20;
const CHILD_NODE_GAP = 60;

const OUTER_NODE_WIDTH = 160;
const OUTER_NODE_HEIGHT = 36;
const OUTER_NODE_GAP = 40;

const ZONE_PADDING = 30;
const ZONE_GAP = 120;

interface PositionNode {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  element: ArchiElement;
}

interface GraphZone {
  width: number;
  height: number;
  nodes: PositionNode[];
  x: number;
  y: number;
}

interface NeighborhoodRelations {
  inside: ArchiRelation[];
  outgoing: ArchiRelation[];
  incoming: ArchiRelation[];
}

interface Neighborhood {
  elements: {
    children: ArchiElement[];
    outgoing: ArchiElement[];
    incoming: ArchiElement[];
  };

  relations: NeighborhoodRelations;
}

export interface RelationGraphContext {
  zones: {
    inside: GraphZone;
    incoming: GraphZone | null;
    outgoing: GraphZone | null;
  };
  relations: NeighborhoodRelations;
}

function isElement(input: unknown): input is ArchiElement {
  return input !== null && typeof input === 'object' && Reflect.has(input, 'fqn');
}

/** 邻域三项（与 `ModelGraph` 邻域查询同构：出边 / 入边 / 直接子元素）。 */
function toNeighborhood(graph: ArchiGraph, focus: string): Neighborhood {
  const elementsByFqn = new Map(graph.elements.map((element) => [element.fqn, element]));
  const current = elementsByFqn.get(focus);
  if (!current) {
    throw new Error('未知异常：选中节点不在元素范围内');
  }

  const childFqnReg = new RegExp(`^${focus.replace('.', '\\.')}\\.[^.]+$`);
  const isChildFqn = (fqn: string) => childFqnReg.test(fqn);
  const children = graph.elements.filter(({ fqn }) => isChildFqn(fqn));
  const insideRelations = graph.relations.filter(
    ({ from, to }) => isChildFqn(from) && isChildFqn(to),
  );
  const outgoingRelations = graph.relations.filter(
    ({ from, to }) => from === focus && !isChildFqn(to),
  );
  const incomingRelations = graph.relations.filter(
    ({ from, to }) => to === focus && !isChildFqn(from),
  );

  return {
    elements: {
      children,
      outgoing: outgoingRelations.map(({ to }) => elementsByFqn.get(to)).filter(isElement),
      incoming: incomingRelations.map(({ from }) => elementsByFqn.get(from)).filter(isElement),
    },
    relations: {
      inside: insideRelations,
      outgoing: outgoingRelations,
      incoming: incomingRelations,
    },
  };
}

function runForceSimulation(elements: ArchiElement[], relations: ArchiRelation[]): PositionNode[] {
  const nodes: PositionNode[] = elements.map((element) => ({
    id: element.fqn,
    x: 0,
    y: 0,
    width: CHILD_NODE_SIZE,
    height: CHILD_NODE_SIZE,
    element,
  }));
  const links = relations.map(({ from, to, apis }) => ({
    source: from,
    target: to,
    weight: apis.length + 1,
  }));
  const simulation = forceSimulation<PositionNode>(nodes)
    .force(
      'link',
      forceLink<PositionNode, SimulationLinkDatum<PositionNode>>(links)
        .id((d) => d.id)
        .distance(CHILD_NODE_GAP)
        .strength(0.6),
    )
    .force('charge', forceManyBody().strength(-300))
    .force('collide', forceCollide().radius(CHILD_NODE_GAP).iterations(2))
    .force('x', forceX(((CHILD_NODE_SIZE + CHILD_NODE_GAP) * elements.length) / 2).strength(0.12))
    .force('y', forceY(((CHILD_NODE_SIZE + CHILD_NODE_GAP) * elements.length) / 2).strength(0.12))
    .stop();

  const ticks = Math.ceil(Math.log(simulation.alphaMin()) / Math.log(1 - simulation.alphaDecay()));
  for (let i = 0; i < ticks; ++i) {
    simulation.tick();
  }

  return nodes;
}

/**
 * 使用张量绘制内部节点
 * @param elements
 * @param relations
 */
function drawZoneByForce(elements: ArchiElement[], relations: ArchiRelation[]): GraphZone {
  const nodes = runForceSimulation(elements, relations);

  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const { x, y } of nodes) {
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
  }
  const rect: GraphZone = {
    x: -1,
    y: -1,
    width: Math.max(
      maxX - minX + CHILD_NODE_SIZE + ZONE_PADDING * 2 + OUTER_NODE_WIDTH,
      OUTER_NODE_WIDTH,
    ),
    height: Math.max(
      maxY - minY + CHILD_NODE_SIZE * 2 + ZONE_PADDING * 2 + OUTER_NODE_HEIGHT,
      OUTER_NODE_HEIGHT,
    ),
    nodes: nodes.map((item) => ({
      ...item,
      x: item.x - minX + ZONE_PADDING + OUTER_NODE_WIDTH / 2,
      y: item.y - minY + ZONE_PADDING + OUTER_NODE_HEIGHT,
    })),
  };
  return rect;
}

function drawZoneByVerticalLine(elements: ArchiElement[]): GraphZone {
  return {
    x: -1,
    y: -1,
    width: OUTER_NODE_WIDTH + ZONE_PADDING * 2,
    height:
      (OUTER_NODE_HEIGHT + OUTER_NODE_GAP) * elements.length -
      OUTER_NODE_GAP +
      ZONE_PADDING * 2 +
      OUTER_NODE_HEIGHT,
    nodes: elements.map((element, index) => ({
      id: element.fqn,
      x: ZONE_PADDING,
      y: ZONE_PADDING + OUTER_NODE_HEIGHT + (OUTER_NODE_HEIGHT + OUTER_NODE_GAP) * index,
      width: OUTER_NODE_WIDTH,
      height: OUTER_NODE_HEIGHT,
      element,
    })),
  };
}

function setZonePositions(
  inside: GraphZone,
  incoming: GraphZone | null,
  outgoing: GraphZone | null,
): void {
  const totalHeight = Math.max(
    inside.height,
    incoming ? incoming.height : 0,
    outgoing ? outgoing.height : 0,
  );
  let leftPadding = 0;
  if (incoming) {
    incoming.x = leftPadding;
    incoming.y = totalHeight / 2 - incoming.height / 2;
    leftPadding += incoming.width + ZONE_GAP;
  }
  inside.x = leftPadding;
  inside.y = totalHeight / 2 - inside.height / 2;
  leftPadding += inside.width + ZONE_GAP;
  if (outgoing) {
    outgoing.x = leftPadding;
    outgoing.y = totalHeight / 2 - outgoing.height / 2;
  }
}

export function useRelationGraph(graph: ArchiGraph, focus: string): RelationGraphContext {
  const neighborhood = useMemo(() => toNeighborhood(graph, focus), [graph, focus]);
  // 布局结果按邻域缓存：力模拟成本高，且节点的对象身份稳定才不会让 xyflow 每次渲染
  // 重新度量节点（重置 measured ⇒ 边从 DOM 消失一拍）。
  return useMemo(() => {
    const { elements, relations } = neighborhood;
    const insideZone = drawZoneByForce(elements.children, relations.inside);
    const incomingZone =
      elements.incoming.length > 0 ? drawZoneByVerticalLine(elements.incoming) : null;
    const outgoingZone =
      elements.outgoing.length > 0 ? drawZoneByVerticalLine(elements.outgoing) : null;
    setZonePositions(insideZone, incomingZone, outgoingZone);
    return {
      zones: { inside: insideZone, incoming: incomingZone, outgoing: outgoingZone },
      relations,
    };
  }, [neighborhood]);
}
