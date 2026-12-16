import { CheckIcon } from 'lucide-react';
import { useEffect } from 'react';
import { createPortal } from 'react-dom';

import { Spinner } from '@/components/ui/spinner';

/** 中立补充行（场景文案由调用方经 `description` 传入） */
const DEFAULT_DESCRIPTION = '操作进行中，请稍候';

/**
 * 覆盖层在场期间把 `#root` 置 inert：全桌面键盘 / 焦点面随指针一起收敛。
 * overlay 经 portal 挂在 body、位于 `#root` 之外，不受影响；卸载时还原
 * （覆盖层挂载前已 inert 的形态不误清）。
 */
function useDesktopInert(): void {
  useEffect(() => {
    const root = document.getElementById('root');
    if (root === null) return;
    const alreadyInert = root.hasAttribute('inert');
    root.setAttribute('inert', '');
    return () => {
      if (!alreadyInert) root.removeAttribute('inert');
    };
  }, []);
}

export interface ProgressOverlayProps {
  /** 主行文案（如「正在创建变更…」） */
  label: string;
  /** 补充说明（缺省为中立提示；场景文案由调用方传入） */
  description?: string;
  /** 已到达的子任务文案（按到达序；末项为进行中，其余为已完成） */
  steps?: readonly string[];
}

/**
 * 桌面级阻塞进度层：固定满屏遮罩 + 子任务清单。新建变更与 explore「启动变更」
 * 在飞期间使用——创建含 git worktree 与依赖安装，期间用户不可操作；完成 /
 * 失败后由调用方卸载。未收到子任务事件前只呈现加载指示与说明，到达后逐项
 * 列出（末项进行中，前项已完成）。
 */
export function ProgressOverlay({
  label,
  description = DEFAULT_DESCRIPTION,
  steps = [],
}: ProgressOverlayProps): React.JSX.Element {
  useDesktopInert();
  const lastIndex = steps.length - 1;
  return createPortal(
    <div
      className="fixed inset-0 z-100 flex items-center justify-center bg-black/40 supports-backdrop-filter:backdrop-blur-xs"
      data-testid="progress-overlay"
      aria-busy="true"
    >
      <div
        className="w-80 max-w-[calc(100%-2rem)] rounded-xl bg-popover p-4 text-popover-foreground ring-1 ring-foreground/10"
        role="status"
        aria-live="polite"
      >
        <p className="m-0 text-sm font-medium">{label}</p>
        <p className="mt-1 mb-3 text-xs text-muted-foreground">{description}</p>
        {steps.length > 0 ? (
          <ol
            className="m-0 flex list-none flex-col gap-1.5 p-0"
            data-testid="progress-overlay-steps"
          >
            {steps.map((step, index) => {
              const active = index === lastIndex;
              return (
                <li
                  key={`${index}-${step}`}
                  className="flex items-center gap-2 text-xs"
                  data-testid="progress-overlay-step"
                  data-status={active ? 'active' : 'done'}
                  aria-current={active ? 'step' : undefined}
                >
                  {active ? (
                    <Spinner className="size-3.5" />
                  ) : (
                    <CheckIcon className="size-3.5 text-muted-foreground" />
                  )}
                  <span className={active ? '' : 'text-muted-foreground'}>{step}</span>
                </li>
              );
            })}
          </ol>
        ) : (
          <div className="flex items-center gap-2" data-testid="progress-overlay-pending">
            <Spinner className="size-3.5" />
          </div>
        )}
      </div>
    </div>,
    document.body,
  );
}
