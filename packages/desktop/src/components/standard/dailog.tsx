import { type DialogTriggerState, type UseRenderRenderProp } from '@base-ui/react';
import { useCallback } from 'react';

import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';

import { useOpen } from './hooks/use-open';

type StandardDialogProps = {
  title: string;
  content: React.JSX.Element;
  trigger?: UseRenderRenderProp<DialogTriggerState>;
  onSubmit?: (close: () => void) => void;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** 在飞态：footer 按钮禁用、关闭入口（X / 取消 / 遮罩 / Esc）全收敛。
   * 进度呈现由调用方负责（如桌面级 ProgressOverlay）。 */
  busy?: boolean;
};

export function StandardDialog({
  title,
  trigger,
  content,
  onSubmit,
  open: outerOpen,
  onOpenChange: onOuterOpenChange,
  busy = false,
  ...rest
}: StandardDialogProps) {
  const hasTrigger = trigger !== undefined;
  const hasSubmit = typeof onSubmit === 'function';

  const [open, setOpen] = useOpen(outerOpen, onOuterOpenChange);
  const close = useCallback(() => setOpen(false), []);
  // 在飞态只放行开、不收关闭请求（Esc / 遮罩 / 取消按钮同路经过此处）
  const handleOpenChange = useCallback(
    (next: boolean) => {
      if (busy && !next) return;
      setOpen(next);
    },
    [busy, setOpen],
  );

  return (
    <Dialog disablePointerDismissal={busy} open={open} onOpenChange={handleOpenChange}>
      {hasTrigger && <DialogTrigger render={trigger} />}
      <DialogContent {...rest} showCloseButton={!busy}>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
        </DialogHeader>
        {content}
        <DialogFooter>
          <DialogClose disabled={busy} render={<Button variant="outline" />}>
            {hasSubmit ? '取消' : '关闭'}
          </DialogClose>
          {hasSubmit && (
            <Button variant="default" disabled={busy} onClick={() => onSubmit?.(close)}>
              提交
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
