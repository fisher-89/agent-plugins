import { useEffect, useState } from 'react';

import { commands } from '@/types/generated/bindings';

export interface FileTextState {
  loading: boolean;
  content: string | null;
  error: string | null;
}

/** 相对 root 的 repo 相对路径 → 绝对路径（已绝对则原样）。 */
function absolutePath(root: string, path: string): string {
  if (path.startsWith('/') || /^[A-Za-z]:[\\/]/.test(path)) return path;
  return `${root.replace(/[\\/]+$/, '')}/${path.replace(/^[\\/]+/, '')}`;
}

/**
 * 通用读面取文件正文（`read_file`）：`root` 或 `path` 缺席即零 invoke。
 * 每次挂载取一次——无缓存、无轮询（抽屉页签内容各自按需挂载）。
 */
export function useFileText(root: string | null, path: string | null): FileTextState {
  const [state, setState] = useState<FileTextState>({
    loading: false,
    content: null,
    error: null,
  });
  useEffect(() => {
    if (root === null || path === null) {
      setState({ loading: false, content: null, error: null });
      return;
    }
    let cancelled = false;
    setState({ loading: true, content: null, error: null });
    commands
      .readFile(absolutePath(root, path), null, null)
      .then((slice) => {
        if (cancelled) return;
        if (slice === null) {
          setState({ loading: false, content: null, error: `文件不存在：${path}` });
          return;
        }
        setState({ loading: false, content: slice.content, error: null });
      })
      .catch((reason: unknown) => {
        if (cancelled) return;
        setState({ loading: false, content: null, error: String(reason) });
      });
    return () => {
      cancelled = true;
    };
  }, [root, path]);
  const pending = root !== null && path !== null;
  const loading = pending && (state.loading || (state.content === null && state.error === null));
  return { ...state, loading };
}
