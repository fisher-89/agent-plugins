/**
 * 抽屉取数 hook：元素关系图页（`archi_module`，`fqn` 变化即重取）。显式取数（零
 * watch 零轮询）；文档正文由 `components/file` 的 `FileViewer` 自取。
 *
 * 一次 `archi_module` 应答整页（`detail` / `slice` / `rollup`），本 hook 按
 * `loadedKey === currentKey` 把三段一并交出（要么三值同页、要么全 null）。
 */
import { useEffect, useState } from 'react';

import {
  commands,
  type ArchiModuleDetail,
  type ArchiModulePage,
} from '../../../types/generated/bindings';

export interface ArchiModuleState {
  /** 元素详情段（无根 / 无选中为 null） */
  detail: ArchiModuleDetail | null;
  /** 子树切片段（无根 / 无选中为 null） */
  slice: ArchiModulePage['slice'] | null;
  /** 汇总组段（无根 / 无选中为 null） */
  rollup: ArchiModulePage['rollup'] | null;
  /** 取数进行中 */
  loading: boolean;
  /** 取数失败（命令 reject） */
  error: string | null;
}

export function useArchiModule(root: string | null, fqn: string | null): ArchiModuleState {
  const [page, setPage] = useState<ArchiModulePage | null>(null);
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (root === null || fqn === null) {
      setPage(null);
      setLoadedKey(null);
      setLoading(false);
      setError(null);
      return;
    }
    const key = `${root}\u0000${fqn}`;
    let cancelled = false;
    setLoading(true);
    setError(null);
    commands
      .archiModule(root, fqn)
      .then((result) => {
        if (cancelled) return;
        setPage(result);
        setLoadedKey(key);
        setLoading(false);
      })
      .catch((reason: unknown) => {
        if (cancelled) return;
        setError(String(reason));
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [root, fqn]);

  const currentKey = root === null || fqn === null ? null : `${root}\u0000${fqn}`;
  if (loadedKey !== currentKey || page === null) {
    return { detail: null, slice: null, rollup: null, loading, error };
  }
  return {
    // 三段按段交出：应答缺段（旧形态载荷）时按 null 兜底，调用点零 `undefined` 分支
    detail: page.detail ?? null,
    slice: page.slice ?? null,
    rollup: page.rollup ?? null,
    loading,
    error,
  };
}
