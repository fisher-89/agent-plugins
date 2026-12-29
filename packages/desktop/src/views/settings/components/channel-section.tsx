import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { FieldLabel } from '@/components/ui/field';

import type { DeviceAuthEvent } from '../../../types/generated/bindings';
import {
  type ChannelDraft,
  type NotificationChannelState,
  openVerifyLink,
  useNotificationChannel,
} from '../hooks/use-notification-channel';

/** 凭证状态行：只显示「已内置 / 未内置」文本（凭证是构建期内置常量，无输入框） */
function CredentialStateRow({ builtin }: { builtin: boolean }): React.JSX.Element {
  return (
    <div className="flex items-center gap-2 text-sm" data-testid="settings-credential-state">
      <span className="text-muted-foreground">应用凭证：</span>
      <span className={builtin ? '' : 'text-fail'}>{builtin ? '已内置' : '未内置'}</span>
    </div>
  );
}

/** 接收人只读行：只由授权成功回填（open_id + 姓名），不提供手输入口 */
function ReceiverRow({ draft }: { draft: ChannelDraft }): React.JSX.Element {
  const configured = draft.receiverId.trim() !== '';
  const label = configured
    ? draft.receiverName !== null && draft.receiverName !== ''
      ? `${draft.receiverName}（${draft.receiverId}）`
      : draft.receiverId
    : '未配置';
  return (
    <span className="break-all text-sm" data-testid="settings-channel-receiver">
      {label}
    </span>
  );
}

/** 授权提示区：用户码 + 验证链接（点击再开系统浏览器；打开失败静默） */
function AuthPrompt({ event }: { event: DeviceAuthEvent }): React.JSX.Element {
  return (
    <div
      className="flex flex-col gap-1 rounded-md border border-border bg-muted/40 px-3 py-2 text-sm"
      data-testid="settings-channel-auth-prompt"
    >
      <div>
        <span className="text-muted-foreground">用户码：</span>
        <span className="font-mono" data-testid="settings-channel-user-code">
          {event.userCode}
        </span>
      </div>
      <div className="flex items-center gap-2">
        <span className="text-muted-foreground">验证链接：</span>
        <a
          className="break-all text-primary underline-offset-4 hover:underline"
          data-testid="settings-channel-verify-link"
          href={event.verificationUriComplete}
          rel="noreferrer"
          onClick={(click) => {
            click.preventDefault();
            openVerifyLink(event.verificationUriComplete);
          }}
        >
          {event.verificationUriComplete}
        </a>
      </div>
      <div className="text-xs text-muted-foreground">
        请在浏览器中确认授权（{event.expiresIn} 秒内有效），完成后本页自动回填接收人。
      </div>
    </div>
  );
}

/** 渠道操作区：接收人 + 授权获取 + 启用开关 + 保存 + 测试发送 */
function ChannelControls({
  draft,
  state,
}: {
  draft: ChannelDraft;
  state: NotificationChannelState;
}): React.JSX.Element {
  return (
    <>
      <div className="flex items-center gap-2">
        <span className="text-sm text-muted-foreground">接收人：</span>
        <ReceiverRow draft={draft} />
        <Button
          data-testid="settings-channel-authorize"
          disabled={state.authorizing}
          onClick={() => void state.authorize()}
          size="sm"
          variant="outline"
        >
          {state.authorizing ? '授权中…' : '授权获取'}
        </Button>
      </div>
      {state.authPrompt !== null && <AuthPrompt event={state.authPrompt} />}
      <div className="flex items-center gap-2">
        <Checkbox
          checked={draft.enabled}
          data-testid="settings-channel-enabled"
          id="settings-channel-enabled"
          onCheckedChange={(checked) => state.setEnabled(checked === true)}
        />
        <FieldLabel htmlFor="settings-channel-enabled">
          启用渠道（仅变更完成 / 失败终态外发）
        </FieldLabel>
      </div>
      <div className="flex items-center gap-2">
        <Button data-testid="settings-channel-save" onClick={() => void state.save()}>
          保存
        </Button>
        <Button
          data-testid="settings-channel-test"
          onClick={() => void state.test()}
          variant="outline"
        >
          测试发送
        </Button>
      </div>
    </>
  );
}

/**
 * 「通知渠道 · WPS 协作」区：凭证状态行 / 接收人（授权获取 + 只读展示）/ 启用开关 /
 * 保存 / 测试发送 / inline 失败与成功提示。失败一律 inline（零 toast）；授权进行中
 * 按钮禁用。无任何凭证输入框。
 */
export function ChannelSection(): React.JSX.Element {
  const state = useNotificationChannel();
  const errorText =
    state.loadError !== null ? `读取渠道配置失败：${state.loadError}` : state.actionError;
  return (
    <section className="flex flex-col gap-3 rounded-lg border border-border bg-card px-4 py-3.5">
      <h3 className="m-0 text-sm font-medium">通知渠道 · WPS 协作</h3>
      <CredentialStateRow builtin={state.credentialsBuiltin} />
      {state.loading && (
        <div className="text-muted-foreground" data-testid="settings-channel-loading">
          读取渠道配置中…
        </div>
      )}
      {errorText !== null && (
        <div
          className="break-all rounded-md bg-fail-bg px-3 py-2 text-fail"
          data-testid="settings-channel-error"
        >
          {errorText}
        </div>
      )}
      {state.draft !== null && <ChannelControls draft={state.draft} state={state} />}
      {state.actionNotice !== null && (
        <div
          className="rounded-md bg-muted px-3 py-2 text-sm"
          data-testid="settings-channel-notice"
        >
          {state.actionNotice}
        </div>
      )}
    </section>
  );
}
