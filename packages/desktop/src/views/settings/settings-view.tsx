import { ChannelSection } from './components/channel-section';
import { PreflightSection } from './components/preflight-section';

/**
 * 系统设置页（壳态可达，`/settings`）：user 维度（跨工作区）系统配置——首期只有
 * 「通知渠道 · WPS 协作」一区 + 可折叠前置准备。无 props、不依赖当前工作区根
 *（渠道配置落全局库，取数与授权都不带 root）。
 */
export function SettingsView(): React.JSX.Element {
  return (
    <div className="flex flex-col gap-3" data-testid="settings-view">
      <h2 className="m-0 text-[15px]">系统设置</h2>
      <ChannelSection />
      <PreflightSection />
    </div>
  );
}
