// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type { ExploreDoc } from '../hooks/use-explore-doc';
import { ExplorePreview } from './explore-preview';

// ---------------------------------------------------------------------------
// 右栏预览：流式 delta 期间 doc/loading/onRefresh 稳定，不应重解析笔记；
// 只有内容字符串变化才重新触发 react-markdown（保留真实实现，仅观测调用）。
// ---------------------------------------------------------------------------

const { markdownSpy } = vi.hoisted(() => ({ markdownSpy: vi.fn() }));

vi.mock(import('react-markdown'), async (importOriginal) => {
  const actual = await importOriginal();
  markdownSpy.mockImplementation(actual.default);
  return { ...actual, default: markdownSpy };
});

const DOC: ExploreDoc = { name: 'ipc-zod-runtime-schema', content: '# 笔记标题\n\n正文' };
const refresh = vi.fn();

beforeEach(() => {
  markdownSpy.mockClear();
  refresh.mockClear();
});

afterEach(() => {
  cleanup();
});

describe('ExplorePreview：流式期间不重解析笔记', () => {
  it('同 doc / 仅 loading 变化 → 零解析；内容变化 → 恰一次解析', () => {
    const { rerender } = render(<ExplorePreview doc={DOC} loading={false} onRefresh={refresh} />);
    expect(markdownSpy).toHaveBeenCalledTimes(1);

    markdownSpy.mockClear();
    rerender(<ExplorePreview doc={DOC} loading={false} onRefresh={refresh} />);
    expect(markdownSpy).not.toHaveBeenCalled();

    rerender(<ExplorePreview doc={DOC} loading onRefresh={refresh} />);
    expect(markdownSpy).not.toHaveBeenCalled();

    markdownSpy.mockClear();
    rerender(
      <ExplorePreview
        doc={{ ...DOC, content: '# 新标题\n\n新正文' }}
        loading={false}
        onRefresh={refresh}
      />,
    );
    expect(markdownSpy).toHaveBeenCalledTimes(1);
  });
});

describe('ExplorePreview：刷新入口仅在文档在盘时呈现', () => {
  it('空态（doc = null，未落盘 / 已删除）→ 无刷新入口', () => {
    render(<ExplorePreview doc={null} loading={false} onRefresh={refresh} />);

    expect(screen.getByTestId('preview-empty')).toBeTruthy();
    expect(screen.queryByTestId('preview-refresh')).toBeNull();
  });

  it('文档在盘 → 刷新入口在场，点击回调 onRefresh', () => {
    render(<ExplorePreview doc={DOC} loading={false} onRefresh={refresh} />);

    fireEvent.click(screen.getByTestId('preview-refresh'));
    expect(refresh).toHaveBeenCalledTimes(1);
  });
});
