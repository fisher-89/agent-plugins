import type { ArchiInterfaceAsset } from '@/types/generated/bindings';

import { callersOf, type SurfaceUsage } from './surface-usage';

/** 接口条目形态（与 schema 协议词同源：x-class / x-function / 类型 / 透传）。 */
export type SurfaceItemKind = 'class' | 'function' | 'type' | 'reexport';

/** 分组键（组序即展示序）。 */
type SurfaceGroupKey = 'classes' | 'ops' | 'types' | 'reexports';

/** 单个接口条目：名字 + 声明者清单（倒序排序的输入）。 */
export interface SurfaceItem {
  name: string;
  kind: SurfaceItemKind;
  /** 声明使用它的元素 FQN（去重、字典序） */
  callers: string[];
}

/** 一组接口条目（组内已按依赖数倒序、同名次按字典序）。 */
export interface SurfaceGroup {
  key: SurfaceGroupKey;
  label: string;
  items: SurfaceItem[];
}

const GROUPS: { key: SurfaceGroupKey; label: string; kind: SurfaceItemKind }[] = [
  { key: 'classes', label: 'class', kind: 'class' },
  { key: 'ops', label: 'function', kind: 'function' },
  { key: 'types', label: 'type', kind: 'type' },
  { key: 'reexports', label: 'reexport', kind: 'reexport' },
];

/** 组内排序：依赖数倒序 → 名字字典序（同依赖数保持确定性）。 */
function byDependencies(left: SurfaceItem, right: SurfaceItem): number {
  const difference = right.callers.length - left.callers.length;
  return difference !== 0 ? difference : left.name.localeCompare(right.name);
}

/** 某组的载荷名字清单：类型组剔掉 class 与透传（二者各有自己的组）。 */
function namesOf(
  group: SurfaceGroupKey,
  asset: ArchiInterfaceAsset,
): { name: string; kind: SurfaceItemKind }[] {
  if (group === 'classes') return asset.classes.map((name) => ({ name, kind: 'class' }));
  if (group === 'ops') return asset.ops.map((name) => ({ name, kind: 'function' }));
  if (group === 'reexports') return asset.reexports.map((name) => ({ name, kind: 'reexport' }));
  const excluded = new Set([...asset.classes, ...asset.reexports]);
  return asset.types.filter((name) => !excluded.has(name)).map((name) => ({ name, kind: 'type' }));
}

/**
 * 接口资产 + 入向反查 → 分组条目清单（单点派生）。
 *
 * 组序固定 class → function → type → reexport；空组不出现；组内按依赖数（`callers` 长度）
 * 倒序、再按名字字典序。依赖计数与被引用清单同源（`callersOf`），不读 schema 的 `$ref`。
 */
export function surfaceGroups(asset: ArchiInterfaceAsset, usage: SurfaceUsage): SurfaceGroup[] {
  const groups: SurfaceGroup[] = [];
  for (const spec of GROUPS) {
    const seen = new Set<string>();
    const items: SurfaceItem[] = [];
    for (const { name, kind } of namesOf(spec.key, asset)) {
      if (seen.has(name)) continue;
      seen.add(name);
      items.push({ name, kind, callers: callersOf(usage, name) });
    }
    if (items.length === 0) continue;
    items.sort(byDependencies);
    groups.push({ key: spec.key, label: spec.label, items });
  }
  return groups;
}
