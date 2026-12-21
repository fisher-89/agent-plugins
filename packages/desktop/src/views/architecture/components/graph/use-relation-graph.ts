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

import { type ArchiElement, type ArchiRelation } from '@/types/dto';
import type { ArchiModulePage, ArchiRollupGroup } from '@/types/generated/bindings';

const CHILD_NODE_SIZE = 20;
const CHILD_NODE_GAP = 80;
const CHILD_LAYER_GAP = CHILD_NODE_GAP * 2;

const OUTER_NODE_WIDTH = 160;
const OUTER_NODE_HEIGHT = 36;
const OUTER_NODE_GAP = 40;

const ZONE_PADDING = 30;
const ZONE_GAP = 120;

/** 类型依赖对拉力的折算比例：值依赖记满权、类型依赖记半权（依赖越重、拉力越强）。 */
const TYPES_WEIGHT = 0.5;

/** 内部边（子元素之间的圆心连线）之间的最小垂直净空。 */
const EDGE_CLEARANCE = 12;
/** 夹角正弦低于此值才算「近平行」：X 形交叉是图形常态，不算重叠。 */
const EDGE_PARALLEL_SIN = 0.3;
/** 圆节点最小圆心距（圆直径 + 净空）：避让不得把两个圆压到一起。 */
const CHILD_NODE_MIN_DISTANCE = CHILD_NODE_SIZE + 8;
/** 边避让的松弛轮数、位移阻尼与收敛阈值（纯几何后处理、无随机源 ⇒ 结果确定）。 */
const EDGE_RELAX_PASSES = 96;
const EDGE_RELAX_DAMPING = 0.6;
const EDGE_RELAX_EPSILON = 0.005;

interface PositionNode {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  element: ArchiElement;
}

/**
 * 力导链路的局部形态：`weight` 是本模块的算术结果，`d3-force` 只读 `strength` /
 * `distance` 两个 accessor，故 `strength` 必须由本接口承载权重才读得到。
 */
interface ChildLink extends SimulationLinkDatum<PositionNode> {
  weight: number;
}

interface GraphZone {
  width: number;
  height: number;
  nodes: PositionNode[];
  x: number;
  y: number;
}

/** 画布数据面：`archi_module` 的切片 + 汇总组 + 直接子元素清单（同一份页载荷）。 */
export type RelationGraphPage = Pick<ArchiModulePage, 'slice' | 'rollup'> & {
  detail: { children: string[] };
};

interface NeighborhoodRelations {
  inside: ArchiRelation[];
  /** 出向分区成员（汇总组：每组一枚徽章节点） */
  outgoing: ArchiRollupGroup[];
  /** 入向分区成员（汇总组：每组一枚徽章节点） */
  incoming: ArchiRollupGroup[];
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

/**
 * 邻域三项取自页载荷（零正则、零前端再切）：直接子元素 = `detail.children` 的**精确
 * FQN 集合**；子元素之间的依赖 = `slice.relations` 里两端皆在 children 集合的叶子边；
 * 入 / 出边分区成员 = `rollup.incoming` / `rollup.outgoing` 的汇总组（每组 `target`
 * 一枚徽章，同目标多条子边只出一枚）。
 */
function deriveNeighborhood(page: RelationGraphPage, focus: string): Neighborhood {
  const elementsByFqn = new Map(page.slice.elements.map((element) => [element.fqn, element]));
  if (!elementsByFqn.has(focus)) {
    throw new Error('未知异常：选中节点不在元素范围内');
  }

  const childFqns = new Set(page.detail.children);
  const children = page.detail.children.map((fqn) => elementsByFqn.get(fqn)).filter(isElement);
  const inside = page.slice.relations.filter(
    ({ from, to }) => childFqns.has(from) && childFqns.has(to),
  );
  const membersOf = (groups: ArchiRollupGroup[]): ArchiElement[] =>
    groups.map((group) => elementsByFqn.get(group.target)).filter(isElement);

  return {
    elements: {
      children,
      outgoing: membersOf(page.rollup.outgoing),
      incoming: membersOf(page.rollup.incoming),
    },
    relations: {
      inside,
      outgoing: page.rollup.outgoing,
      incoming: page.rollup.incoming,
    },
  };
}

/**
 * 依赖深度分层：依赖方（from）在第 0 层，沿 from → to 递增，
 * 让箭头整体呈从左向右的阅读方向；环内节点无法定层，留在初始层。
 */
function dependencyLayers(relations: ArchiRelation[]): Map<string, number> {
  const layers = new Map<string, number>();
  const indegrees = new Map<string, number>();
  const outgoing = new Map<string, string[]>();
  for (const { from, to } of relations) {
    if (!layers.has(from)) layers.set(from, 0);
    if (!layers.has(to)) layers.set(to, 0);
    indegrees.set(to, (indegrees.get(to) ?? 0) + 1);
    const targets = outgoing.get(from);
    if (targets) targets.push(to);
    else outgoing.set(from, [to]);
  }

  const queue = [...layers.keys()].filter((fqn) => (indegrees.get(fqn) ?? 0) === 0);
  for (let i = 0; i < queue.length; ++i) {
    const from = queue[i];
    const fromLayer = layers.get(from) ?? 0;
    for (const to of outgoing.get(from) ?? []) {
      layers.set(to, Math.max(layers.get(to) ?? 0, fromLayer + 1));
      const remaining = (indegrees.get(to) ?? 0) - 1;
      indegrees.set(to, remaining);
      if (remaining === 0) queue.push(to);
    }
  }
  return layers;
}

/** `forceLink` 初始化后把 link 两端的 id 换成节点对象；未命中的 id 仍是字面量。 */
function isPositionNode(input: unknown): input is PositionNode {
  return (
    input !== null &&
    typeof input === 'object' &&
    Number.isFinite(Reflect.get(input, 'x')) &&
    Number.isFinite(Reflect.get(input, 'y'))
  );
}

/** 一条内部依赖边的两端节点（渲染侧按圆心连线缩进，重叠判定用同一几何）。 */
interface EdgeSegment {
  source: PositionNode;
  target: PositionNode;
}

interface Displacement {
  x: number;
  y: number;
}

/** 近平行两边的法向间距：`nX` / `nY` 是左边的单位法向，`offset` 是右边相对左边的有符号偏移。 */
interface ParallelOffset {
  nX: number;
  nY: number;
  offset: number;
}

function edgeSegments(links: ChildLink[]): EdgeSegment[] {
  const segments: EdgeSegment[] = [];
  for (const link of links) {
    if (!isPositionNode(link.source) || !isPositionNode(link.target)) continue;
    segments.push({ source: link.source, target: link.target });
  }
  return segments;
}

/** 共用端点的边属同点扇出（夹角再小也是正常发散），不参与避让。 */
function sharesEndpoint(left: EdgeSegment, right: EdgeSegment): boolean {
  return (
    left.source === right.source ||
    left.source === right.target ||
    left.target === right.source ||
    left.target === right.target
  );
}

/**
 * 两近边平行时的法向间距；X 形交叉（夹角正弦 ≥ `EDGE_PARALLEL_SIN`）或沿边方向
 * 一前一后不相接时返回 null——这两类都是图形常态，不算重叠。
 */
function parallelOffset(left: EdgeSegment, right: EdgeSegment): ParallelOffset | null {
  const dx = left.target.x - left.source.x;
  const dy = left.target.y - left.source.y;
  const length = Math.hypot(dx, dy);
  const otherDx = right.target.x - right.source.x;
  const otherDy = right.target.y - right.source.y;
  const otherLength = Math.hypot(otherDx, otherDy);
  if (length === 0 || otherLength === 0) return null;
  if (Math.abs(dx * otherDy - dy * otherDx) / (length * otherLength) >= EDGE_PARALLEL_SIN) {
    return null;
  }
  const ux = dx / length;
  const uy = dy / length;
  const nX = -uy;
  const nY = ux;
  const sourceOffset =
    (right.source.x - left.source.x) * nX + (right.source.y - left.source.y) * nY;
  const targetOffset =
    (right.target.x - left.source.x) * nX + (right.target.y - left.source.y) * nY;
  const offset = (sourceOffset + targetOffset) / 2;
  if (Math.abs(offset) >= EDGE_CLEARANCE) return null;
  const startA = (right.source.x - left.source.x) * ux + (right.source.y - left.source.y) * uy;
  const startB = (right.target.x - left.source.x) * ux + (right.target.y - left.source.y) * uy;
  if (Math.max(startA, startB) < 0 || Math.min(startA, startB) > length) return null;
  return { nX, nY, offset };
}

function accumulate(
  shift: Map<PositionNode, Displacement>,
  node: PositionNode,
  dx: number,
  dy: number,
): void {
  const current = shift.get(node);
  if (current) {
    current.x += dx;
    current.y += dy;
  } else {
    shift.set(node, { x: dx, y: dy });
  }
}

function applyShift(shift: Map<PositionNode, Displacement>): void {
  for (const [node, delta] of shift) {
    node.x += delta.x;
    node.y += delta.y;
  }
}

/** 把近平行且贴得太近的边沿法向推开；返回本轮累计间距缺口（0 ⇒ 已无重叠）。 */
function relaxEdgeConflicts(segments: EdgeSegment[]): number {
  const shift = new Map<PositionNode, Displacement>();
  let defect = 0;
  for (let i = 0; i < segments.length; ++i) {
    for (let j = i + 1; j < segments.length; ++j) {
      const left = segments[i];
      const right = segments[j];
      if (sharesEndpoint(left, right)) continue;
      const separation = parallelOffset(left, right);
      if (separation === null) continue;
      const gap = EDGE_CLEARANCE - Math.abs(separation.offset);
      if (gap <= 0) continue;
      const sign = separation.offset >= 0 ? 1 : -1;
      const amount = gap * EDGE_RELAX_DAMPING * 0.25 * sign;
      accumulate(shift, left.source, -separation.nX * amount, -separation.nY * amount);
      accumulate(shift, left.target, -separation.nX * amount, -separation.nY * amount);
      accumulate(shift, right.source, separation.nX * amount, separation.nY * amount);
      accumulate(shift, right.target, separation.nX * amount, separation.nY * amount);
      defect += gap;
    }
  }
  applyShift(shift);
  return defect;
}

/** 边被推开时兜住圆节点最小圆心距：避让不得把两个圆压到一起。 */
function separateNodes(nodes: PositionNode[]): number {
  const shift = new Map<PositionNode, Displacement>();
  let defect = 0;
  for (let i = 0; i < nodes.length; ++i) {
    for (let j = i + 1; j < nodes.length; ++j) {
      const left = nodes[i];
      const right = nodes[j];
      const dx = right.x - left.x;
      const dy = right.y - left.y;
      const distance = Math.hypot(dx, dy);
      const overlap = CHILD_NODE_MIN_DISTANCE - distance;
      if (overlap <= 0) continue;
      const ux = distance === 0 ? 1 : dx / distance;
      const uy = distance === 0 ? 0 : dy / distance;
      const amount = overlap * EDGE_RELAX_DAMPING * 0.5;
      accumulate(shift, left, -ux * amount, -uy * amount);
      accumulate(shift, right, ux * amount, uy * amount);
      defect += overlap;
    }
  }
  applyShift(shift);
  return defect;
}

/**
 * 内部边避让：力模拟只看节点间斥力，不知道边与边是否贴在一起——两条近平行的链边会
 * 叠成一根。这里以「法向间距 ≥ `EDGE_CLEARANCE`」为目标做确定性几何松弛：把冲突边的
 * 两端沿法向等量推开（边长与方向大体保持），再兜住圆节点最小距。轮数与阻尼定值、
 * 不用随机源，同一输入坐标逐值可复现。
 */
function relaxEdgeClearance(nodes: PositionNode[], links: ChildLink[]): void {
  const segments = edgeSegments(links);
  if (segments.length < 2) return;
  for (let pass = 0; pass < EDGE_RELAX_PASSES; ++pass) {
    const defect = relaxEdgeConflicts(segments) + separateNodes(nodes);
    if (defect < EDGE_RELAX_EPSILON) break;
  }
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
  const links: ChildLink[] = relations.map(({ from, to, apis, types }) => ({
    source: from,
    target: to,
    weight: apis.length + types.length * TYPES_WEIGHT + 1,
  }));
  // 归一化后才接 `strength`：不归一化时「declared 名多」的边强度可差数倍，长边会把
  // 子元素布局拽散。值域压在 (0, 0.9]——最高权重才拿到 0.9；`distance` 不动（改它会
  // 二次影响 `collide` 的相对关系）。
  const maxWeight = Math.max(1, ...links.map((link) => link.weight));
  const centerX = ((CHILD_NODE_SIZE + CHILD_NODE_GAP) * elements.length) / 2;
  const layers = dependencyLayers(relations);
  const maxLayer = Math.max(0, ...layers.values());
  const layerX = (node: PositionNode): number => {
    const layer = layers.get(node.id);
    return layer === undefined ? centerX : centerX + (layer - maxLayer / 2) * CHILD_LAYER_GAP;
  };
  const simulation = forceSimulation<PositionNode>(nodes)
    .force(
      'link',
      forceLink<PositionNode, ChildLink>(links)
        .id((d) => d.id)
        .distance(CHILD_NODE_GAP * 2)
        .strength((link) => 0.9 * (link.weight / maxWeight))
        .iterations(5),
    )
    .force('charge', forceManyBody().strength(-300))
    .force(
      'collide',
      forceCollide()
        .radius(CHILD_NODE_GAP * 0.6)
        .strength(0.8)
        .iterations(2),
    )
    .force('x', forceX(layerX).strength(0.2))
    .force('y', forceY(((CHILD_NODE_SIZE + CHILD_NODE_GAP) * elements.length) / 2).strength(0.05))
    .stop();

  const ticks = Math.ceil(Math.log(simulation.alphaMin()) / Math.log(1 - simulation.alphaDecay()));
  for (let i = 0; i < ticks; ++i) {
    simulation.tick();
  }

  relaxEdgeClearance(nodes, links);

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
      OUTER_NODE_HEIGHT, // 头部高度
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
  inside.y = totalHeight / 2 - inside.height / 2 + OUTER_NODE_HEIGHT / 2;
  leftPadding += inside.width + ZONE_GAP;
  if (outgoing) {
    outgoing.x = leftPadding;
    outgoing.y = totalHeight / 2 - outgoing.height / 2;
  }
}

export function useRelationGraph(
  page: RelationGraphPage | null,
  focus: string,
): RelationGraphContext | null {
  const neighborhood = useMemo(
    () => (page === null ? null : deriveNeighborhood(page, focus)),
    [page, focus],
  );
  // 布局结果按邻域缓存：力模拟成本高，且节点的对象身份稳定才不会让 xyflow 每次渲染
  // 重新度量节点（重置 measured ⇒ 边从 DOM 消失一拍）。
  return useMemo(() => {
    if (neighborhood === null) return null;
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
