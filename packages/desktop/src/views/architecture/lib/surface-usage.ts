import type { ArchiRollupGroup } from '@/types/generated/bindings';

/**
 * 入向反查的索引形态：名字 → 声明使用它的元素 FQN。
 *
 * 两张表**互不充抵**：操作名只查 `apis`，类型名与透传名只查 `types`（模型侧只有这两张清单，
 * 透传键在模型侧也只能声明成「类型 / 定义名」）。并成一张「名字 → 声明者」的表会把「透传查
 * 哪张」这条判据藏进实现，调用点也就失去了显式选表的机会——同名同时出现在两张清单里时，两表
 * 各自记该声明者，但不跨表串。
 */
export interface SurfaceUsage {
  /** 操作名 → 声明使用它的元素 FQN（去重、字典序） */
  apis: Map<string, string[]>;
  /** 类型 / 定义名 → 声明使用它的元素 FQN（去重、字典序） */
  types: Map<string, string[]>;
}

/** 把一组名字清单摊进表（同一 `target` 对同名只记一次）。 */
function collect(into: Map<string, Set<string>>, names: string[], target: string): void {
  for (const name of names) {
    const callers = into.get(name);
    if (callers === undefined) {
      into.set(name, new Set([target]));
    } else {
      callers.add(target);
    }
  }
}

/** Set 表 → 字典序数组表（键序取首次出现序）。 */
function freeze(into: Map<string, Set<string>>): Map<string, string[]> {
  const frozen = new Map<string, string[]>();
  for (const [name, callers] of into) {
    frozen.set(
      name,
      [...callers].sort((left, right) => left.localeCompare(right)),
    );
  }
  return frozen;
}

/**
 * 入向汇总组 → 名字 → 声明者：入向反查的**单点**（角标与模块清单同一取法，分头各算会让
 * 计数与清单漂移）。
 *
 * 入参是 `archi_module` 的 `rollup.incoming` 汇总组（组粒度）——组的 `target` 即声明者，
 * 组内 `apis` / `types` 已是并集（底层算好），摊进两张表后按元素去重、`localeCompare`
 * 字典序：**组数即依赖数**（同一组内重复出现的同名不抬数），与关系图里看到的组一一对应。
 * 零 IO、零命令、确定性。
 *
 * MUST NOT 读 schema 的 `$ref`：`$ref` 是接口内部的引用关系，任何 `$ref` 都不等同于模块依赖
 * 声明。
 */
export function surfaceUsage(incoming: ArchiRollupGroup[]): SurfaceUsage {
  const apis = new Map<string, Set<string>>();
  const types = new Map<string, Set<string>>();
  for (const group of incoming) {
    collect(apis, group.apis, group.target);
    collect(types, group.types, group.target);
  }
  return { apis: freeze(apis), types: freeze(types) };
}

/**
 * 名字的入向声明者：**两张清单的并集**（同一 `target` 去重、`localeCompare` 字典序）。
 *
 * 消费侧种类（TS `type` 标记 / Rust 值引用）决定名字落 `apis` 还是 `types`，与目标
 * 符号在接口资产里的组别无关——API 面板按名字查依赖角标时 MUST NOT 按组固定查一张表
 * （同一个 op 名可能被不同关系声明进 `types`，类型名同理）。两张表仍各自保留，供
 * 声明清单与对拍使用。
 */
export function callersOf(usage: SurfaceUsage, name: string): string[] {
  const callers = new Set<string>(usage.apis.get(name) ?? []);
  for (const caller of usage.types.get(name) ?? []) callers.add(caller);
  return [...callers].sort((left, right) => left.localeCompare(right));
}
