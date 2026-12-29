// @vitest-environment jsdom
import { render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type {
  NotificationChannelRecord,
  NotificationChannelView,
} from '../../types/generated/bindings';
import { SettingsView } from './index';

// ---------------------------------------------------------------------------
// 进程边界 Mock：`invoke` 按命令名分派 + `Channel` 替身 + opener / toast 替身。
// `SettingsView` 经目录入口 `./index` 导入，内部组件（ChannelSection /
// PreflightSection / hook）真实组合。
// ---------------------------------------------------------------------------

const { ChannelMock, invokeMock, openUrlMock, toastMock } = vi.hoisted(() => {
  class ChannelMock {
    #onmessage: ((event: unknown) => void) | null = () => {};
    public static instances: ChannelMock[] = [];
    constructor() {
      ChannelMock.instances.push(this);
    }
    public get onmessage(): ((event: unknown) => void) | null {
      return this.#onmessage;
    }
    public set onmessage(handler: ((event: unknown) => void) | null) {
      this.#onmessage = handler;
    }
    public deliver(event: unknown): void {
      if (typeof this.#onmessage === 'function') this.#onmessage(event);
    }
  }

  const toastMock = Object.assign(vi.fn(), {
    success: vi.fn(),
    warning: vi.fn(),
    error: vi.fn(),
  });

  return { ChannelMock, invokeMock: vi.fn(), openUrlMock: vi.fn(), toastMock };
});

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock, Channel: ChannelMock }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: openUrlMock }));
vi.mock('sonner', () => ({ toast: toastMock }));

const DEFAULT_CHANNEL: NotificationChannelRecord = {
  id: 'wpsCollaboration',
  kind: 'wpsCollaboration',
  enabled: false,
  receiverType: 'user',
  receiverId: '',
  receiverName: null,
  updatedAt: 0,
};

let currentView: NotificationChannelView;

function mockIpc(): void {
  ChannelMock.instances.length = 0;
  currentView = { channel: { ...DEFAULT_CHANNEL }, credentialsBuiltin: false };
  invokeMock.mockImplementation((command: string) => {
    if (command === 'notification_channel_get') return Promise.resolve(currentView);
    return Promise.resolve(null);
  });
}

function callsOf(command: string): unknown[][] {
  return invokeMock.mock.calls.filter(([name]) => name === command);
}

beforeEach(() => {
  invokeMock.mockReset();
  openUrlMock.mockReset();
  openUrlMock.mockResolvedValue(undefined);
  mockIpc();
  for (const mock of [toastMock, toastMock.success, toastMock.warning, toastMock.error]) {
    mock.mockClear();
  }
});

describe('SettingsView：渲染组合', () => {
  it('页面根 / 标题 / 渠道区与前置准备 testid 齐备，且无任何凭证输入框', async () => {
    render(<SettingsView />);

    await waitFor(() => expect(screen.getByTestId('settings-channel-save')).toBeTruthy());

    expect(screen.getByTestId('settings-view')).toBeTruthy();
    expect(screen.getByRole('heading', { name: '系统设置' })).toBeTruthy();
    for (const testId of [
      'settings-credential-state',
      'settings-channel-receiver',
      'settings-channel-authorize',
      'settings-channel-enabled',
      'settings-channel-save',
      'settings-channel-test',
      'settings-channel-preflight',
    ]) {
      expect(screen.getByTestId(testId)).toBeTruthy();
    }

    // 凭证是构建期内置常量：页面只有状态行，无任何凭证输入框
    expect(document.querySelectorAll('input[type="password"]')).toHaveLength(0);
    expect(
      document.querySelectorAll('input[type="text"], input[type="email"], textarea'),
    ).toHaveLength(0);
    expect(screen.getByTestId('settings-credential-state').tagName).not.toBe('INPUT');
  });

  it('无 props / 不依赖当前根：挂载以零参数发起 notification_channel_get', async () => {
    render(<SettingsView />);

    await waitFor(() => expect(callsOf('notification_channel_get')).toHaveLength(1));
    const [call] = callsOf('notification_channel_get');
    expect(call).toHaveLength(1);
    expect(call[0]).toBe('notification_channel_get');
  });
});

describe('SettingsView：凭证状态行', () => {
  it('已内置：状态行显示「已内置」且为文本行（非 input）', async () => {
    currentView = { channel: { ...DEFAULT_CHANNEL }, credentialsBuiltin: true };
    render(<SettingsView />);

    await waitFor(() =>
      expect(screen.getByTestId('settings-credential-state').textContent).toContain('已内置'),
    );
    const row = screen.getByTestId('settings-credential-state');
    expect(row.tagName).not.toBe('INPUT');
    expect(row.querySelectorAll('input')).toHaveLength(0);
  });

  it('未内置：状态行显示「未内置」且为文本行（非 input）', async () => {
    currentView = { channel: { ...DEFAULT_CHANNEL }, credentialsBuiltin: false };
    render(<SettingsView />);

    await waitFor(() =>
      expect(screen.getByTestId('settings-credential-state').textContent).toContain('未内置'),
    );
    const row = screen.getByTestId('settings-credential-state');
    expect(row.tagName).not.toBe('INPUT');
    expect(row.querySelectorAll('input')).toHaveLength(0);
  });
});
