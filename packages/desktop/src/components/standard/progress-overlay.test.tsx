import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vite-plus/test';

import { ProgressOverlay } from './progress-overlay';

afterEach(() => {
  cleanup();
  document.getElementById('root')?.remove();
});

/** 生产形态的 React 根（overlay 的 inert 作用对象；RTL 容器不在其内）。 */
function mountDesktopRoot(): HTMLDivElement {
  const root = document.createElement('div');
  root.id = 'root';
  document.body.appendChild(root);
  return root;
}

describe('ProgressOverlay：桌面级阻塞进度层', () => {
  it('正向：portal 挂到 body，呈现文案 / 中立缺省说明与等待指示；#root 置 inert', () => {
    const root = mountDesktopRoot();

    render(<ProgressOverlay label="正在创建变更「fix-bug」…" />);

    const overlay = screen.getByTestId('progress-overlay');
    expect(overlay.textContent).toContain('正在创建变更「fix-bug」…');
    expect(overlay.textContent).toContain('操作进行中，请稍候');
    expect(screen.getByTestId('progress-overlay-pending')).toBeTruthy();
    // 键盘 / 指针面全桌面收敛；overlay 自身在 #root 外，不受 inert 影响
    expect(root.hasAttribute('inert')).toBe(true);
    expect(root.contains(overlay)).toBe(false);
  });

  it('边界：description 可覆写；卸载后 #root 的 inert 移除', () => {
    const root = mountDesktopRoot();
    const view = render(
      <ProgressOverlay label="正在启动变更「api-retry」…" description="自定义说明" />,
    );

    expect(screen.getByTestId('progress-overlay').textContent).toContain('自定义说明');

    view.unmount();
    expect(root.hasAttribute('inert')).toBe(false);
  });

  it('正向：steps 非空时逐项呈现子任务，末项进行中、前项已完成', () => {
    render(
      <ProgressOverlay
        label="正在创建变更「fix-bug」…"
        steps={['校验参数与环境', '创建 worktree', '安装依赖']}
      />,
    );

    const items = screen.getAllByTestId('progress-overlay-step');
    expect(items.map((item) => item.textContent)).toEqual([
      '校验参数与环境',
      '创建 worktree',
      '安装依赖',
    ]);
    expect(items.map((item) => item.getAttribute('data-status'))).toEqual([
      'done',
      'done',
      'active',
    ]);
    expect(items[2]?.getAttribute('aria-current')).toBe('step');
    expect(screen.queryByTestId('progress-overlay-pending')).toBeNull();
  });
});
