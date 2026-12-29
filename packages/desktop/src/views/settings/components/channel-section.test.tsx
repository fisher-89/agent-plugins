// @vitest-environment jsdom
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type {
  DeviceAuthEvent,
  NotificationChannelRecord,
  NotificationChannelView,
} from '../../../types/generated/bindings';
import { ChannelSection } from './channel-section';

// ---------------------------------------------------------------------------
// 进程边界 Mock：`invoke` 按命令名分派（可切 resolve / reject / pending）+
// `Channel` 与真实件同构的替身 + opener `openUrl` 替身 + `sonner` toast 替身
// （只断言零调用）。内部件（hook / 组件）真实组合。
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

// ---------------------------------------------------------------------------
// fixture 与可编程 IPC
// ---------------------------------------------------------------------------

type Behavior = (params?: unknown) => Promise<unknown>;

let behaviors: Record<string, Behavior>;

const DEFAULT_CHANNEL: NotificationChannelRecord = {
  id: 'wpsCollaboration',
  kind: 'wpsCollaboration',
  enabled: false,
  receiverType: 'user',
  receiverId: '',
  receiverName: null,
  updatedAt: 0,
};

function view(
  overrides: Partial<NotificationChannelRecord> = {},
  credentialsBuiltin = false,
): NotificationChannelView {
  return { channel: { ...DEFAULT_CHANNEL, ...overrides }, credentialsBuiltin };
}

function mockIpc(): void {
  ChannelMock.instances.length = 0;
  behaviors = {
    notification_channel_get: () => Promise.resolve(view()),
    notification_channel_save: (params) => {
      const input = params as {
        enabled: boolean;
        receiverId: string;
        receiverName: string | null;
      };
      return Promise.resolve({
        ...DEFAULT_CHANNEL,
        enabled: input.enabled,
        receiverId: input.receiverId,
        receiverName: input.receiverName,
        updatedAt: 1_727_000_000_000,
      });
    },
    notification_channel_test: () => Promise.resolve(null),
    notification_channel_authorize: () =>
      Promise.resolve({ receiverId: 'open-1', receiverName: '张三' }),
  };
  invokeMock.mockImplementation(
    (command: string, params?: unknown) => behaviors[command]?.(params) ?? Promise.resolve(null),
  );
}

function callsOf(command: string): unknown[][] {
  return invokeMock.mock.calls.filter(([name]) => name === command);
}

function lastParamsOf(command: string): Record<string, unknown> {
  const calls = callsOf(command);
  if (calls.length === 0) throw new Error(`命令 ${command} 无调用记录`);
  return calls.at(-1)?.[1] as Record<string, unknown>;
}

function channel(): InstanceType<typeof ChannelMock> {
  const instance = ChannelMock.instances.at(-1);
  if (!instance) throw new Error('无 Channel 实例（授权未发起）');
  return instance;
}

function toastCount(): number {
  return (
    toastMock.mock.calls.length +
    toastMock.success.mock.calls.length +
    toastMock.warning.mock.calls.length +
    toastMock.error.mock.calls.length
  );
}

/** 渲染并等取数完成（draft 到位后控制区才挂载）。 */
async function renderLoaded(): Promise<void> {
  render(<ChannelSection />);
  await waitFor(() => expect(screen.getByTestId('settings-channel-save')).toBeTruthy());
}

const AUTH_EVENT: DeviceAuthEvent = {
  verificationUriComplete: 'https://openapi.wps.cn/verify?code=dc-1',
  userCode: 'ABCD-EFGH',
  expiresIn: 600,
};

beforeEach(() => {
  invokeMock.mockReset();
  openUrlMock.mockReset();
  openUrlMock.mockResolvedValue(undefined);
  mockIpc();
  for (const mock of [toastMock, toastMock.success, toastMock.warning, toastMock.error]) {
    mock.mockClear();
  }
});

// ---------------------------------------------------------------------------
// 取数三态
// ---------------------------------------------------------------------------

describe('ChannelSection：取数三态', () => {
  it('取数挂载中（pending）：呈现加载态、不崩、不发起写命令', () => {
    behaviors.notification_channel_get = () => new Promise<unknown>(() => {});
    render(<ChannelSection />);

    expect(screen.getByTestId('settings-channel-loading')).toBeTruthy();
    expect(screen.queryByTestId('settings-channel-save')).toBeNull();
    expect(callsOf('notification_channel_save')).toHaveLength(0);
    expect(callsOf('notification_channel_test')).toHaveLength(0);
    expect(callsOf('notification_channel_authorize')).toHaveLength(0);
  });

  it('取数成功：回填 draft（enabled / receiverId / receiverName）与凭证状态行', async () => {
    behaviors.notification_channel_get = () =>
      Promise.resolve(view({ enabled: true, receiverId: 'open-1', receiverName: '张三' }, true));
    await renderLoaded();

    expect(screen.getByTestId('settings-channel-enabled').getAttribute('aria-checked')).toBe(
      'true',
    );
    expect(screen.getByTestId('settings-channel-receiver').textContent).toContain('张三');
    expect(screen.getByTestId('settings-channel-receiver').textContent).toContain('open-1');
    expect(screen.getByTestId('settings-credential-state').textContent).toContain('已内置');
    expect(screen.queryByTestId('settings-channel-loading')).toBeNull();
  });

  it('取数失败（reject）：loadError inline 呈现、零 toast', async () => {
    behaviors.notification_channel_get = () => Promise.reject(new Error('全局库不可用'));
    render(<ChannelSection />);

    await waitFor(() => expect(screen.getByTestId('settings-channel-error')).toBeTruthy());
    const error = screen.getByTestId('settings-channel-error');
    expect(error.textContent).toContain('读取渠道配置失败');
    expect(error.textContent).toContain('全局库不可用');
    expect(toastCount()).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 接收人只读展示
// ---------------------------------------------------------------------------

describe('ChannelSection：接收人只读展示', () => {
  it('未授权（空串 + null）：显示未配置、无 input / 无手输入口', async () => {
    await renderLoaded();

    const receiver = screen.getByTestId('settings-channel-receiver');
    expect(receiver.textContent).toBe('未配置');
    expect(receiver.querySelectorAll('input')).toHaveLength(0);
  });

  it('已授权：显示 open_id 与姓名、无 input / 无手输入口', async () => {
    behaviors.notification_channel_get = () =>
      Promise.resolve(view({ receiverId: 'open-1', receiverName: '张三' }));
    await renderLoaded();

    const receiver = screen.getByTestId('settings-channel-receiver');
    expect(receiver.textContent).toContain('张三');
    expect(receiver.textContent).toContain('open-1');
    expect(receiver.querySelectorAll('input')).toHaveLength(0);
  });
});

// ---------------------------------------------------------------------------
// 启用开关与保存
// ---------------------------------------------------------------------------

describe('ChannelSection：启用开关与保存', () => {
  it('切换开关后保存：入参逐值一致、成功提示 inline 且错误清空', async () => {
    behaviors.notification_channel_get = () =>
      Promise.resolve(view({ enabled: false, receiverId: 'open-1', receiverName: '张三' }));
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-enabled'));
    await waitFor(() =>
      expect(screen.getByTestId('settings-channel-enabled').getAttribute('aria-checked')).toBe(
        'true',
      ),
    );

    fireEvent.click(screen.getByTestId('settings-channel-save'));
    await waitFor(() => expect(screen.getByTestId('settings-channel-notice')).toBeTruthy());

    expect(callsOf('notification_channel_save')).toHaveLength(1);
    expect(lastParamsOf('notification_channel_save')).toEqual({
      enabled: true,
      receiverId: 'open-1',
      receiverName: '张三',
    });
    expect(screen.getByTestId('settings-channel-notice').textContent).toContain('渠道配置已保存');
    expect(screen.queryByTestId('settings-channel-error')).toBeNull();
    expect(toastCount()).toBe(0);
  });

  it('保存失败 inline 呈现后端文案（含指引串）、零 toast', async () => {
    behaviors.notification_channel_save = () =>
      Promise.reject(new Error('启用渠道前请先授权获取接收人'));
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-save'));

    await waitFor(() => expect(screen.getByTestId('settings-channel-error')).toBeTruthy());
    expect(screen.getByTestId('settings-channel-error').textContent).toContain(
      '启用渠道前请先授权获取接收人',
    );
    expect(screen.queryByTestId('settings-channel-notice')).toBeNull();
    expect(toastCount()).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 测试发送
// ---------------------------------------------------------------------------

describe('ChannelSection：测试发送', () => {
  it('测试发送成功：notice 呈现、错误清空、零 toast', async () => {
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-test'));

    await waitFor(() => expect(screen.getByTestId('settings-channel-notice')).toBeTruthy());
    expect(screen.getByTestId('settings-channel-notice').textContent).toContain(
      '测试消息已发送',
    );
    expect(screen.queryByTestId('settings-channel-error')).toBeNull();
    expect(callsOf('notification_channel_test')).toHaveLength(1);
    expect(toastCount()).toBe(0);
  });

  it('测试发送失败：inline 呈现后端文案、零 toast、在飞期间不重复发起', async () => {
    let rejectTest: ((reason: unknown) => void) | null = null;
    behaviors.notification_channel_test = () =>
      new Promise<unknown>((_resolve, reject) => {
        rejectTest = reject;
      });
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-test'));
    fireEvent.click(screen.getByTestId('settings-channel-test'));
    expect(callsOf('notification_channel_test')).toHaveLength(1);

    await act(async () => {
      rejectTest?.(
        new Error('接收人不在应用可用范围内：请在开放平台把当前用户加入可用范围'),
      );
    });

    await waitFor(() => expect(screen.getByTestId('settings-channel-error')).toBeTruthy());
    expect(screen.getByTestId('settings-channel-error').textContent).toContain('可用范围');
    expect(toastCount()).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 设备码授权
// ---------------------------------------------------------------------------

describe('ChannelSection：设备码授权', () => {
  it('授权进行中按钮禁用（authorizing 闸），完成后恢复可用', async () => {
    let resolveAuthorize: ((value: unknown) => void) | null = null;
    behaviors.notification_channel_authorize = () =>
      new Promise<unknown>((resolve) => {
        resolveAuthorize = resolve;
      });
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));
    await waitFor(() =>
      expect(screen.getByTestId('settings-channel-authorize').hasAttribute('disabled')).toBe(true),
    );
    fireEvent.click(screen.getByTestId('settings-channel-authorize'));
    expect(callsOf('notification_channel_authorize')).toHaveLength(1);

    await act(async () => {
      resolveAuthorize?.({ receiverId: 'open-1', receiverName: '张三' });
    });
    await waitFor(() =>
      expect(screen.getByTestId('settings-channel-authorize').hasAttribute('disabled')).toBe(false),
    );
  });

  it('授权事件到达：呈现用户码与验证链接并自动打开一次', async () => {
    behaviors.notification_channel_authorize = () => new Promise<unknown>(() => {});
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));
    await waitFor(() => expect(ChannelMock.instances.length).toBeGreaterThan(0));
    act(() => channel().deliver(AUTH_EVENT));

    await waitFor(() => expect(screen.getByTestId('settings-channel-auth-prompt')).toBeTruthy());
    expect(screen.getByTestId('settings-channel-user-code').textContent).toBe('ABCD-EFGH');
    const link = screen.getByTestId('settings-channel-verify-link');
    expect(link.textContent).toContain(AUTH_EVENT.verificationUriComplete);
    expect(link.getAttribute('href')).toBe(AUTH_EVENT.verificationUriComplete);
    expect(openUrlMock).toHaveBeenCalledTimes(1);
    expect(openUrlMock).toHaveBeenCalledWith(AUTH_EVENT.verificationUriComplete);
  });

  it('授权成功回填接收人不落库（零 save 调用）、authorizing 复位', async () => {
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));

    await waitFor(() =>
      expect(screen.getByTestId('settings-channel-receiver').textContent).toContain('张三'),
    );
    expect(screen.getByTestId('settings-channel-receiver').textContent).toContain('open-1');
    expect(callsOf('notification_channel_save')).toHaveLength(0);
    expect(screen.getByTestId('settings-channel-authorize').hasAttribute('disabled')).toBe(false);
    expect(screen.getByTestId('settings-channel-notice').textContent).toContain('授权成功');
    expect(toastCount()).toBe(0);
  });

  it('授权失败 inline（凭证未内置）：呈现文案、按钮复位、零 toast', async () => {
    behaviors.notification_channel_authorize = () =>
      Promise.reject(new Error('未内置 WPS 应用凭证：请设 env 后重新构建，或安装正式版'));
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));

    await waitFor(() => expect(screen.getByTestId('settings-channel-error')).toBeTruthy());
    expect(screen.getByTestId('settings-channel-error').textContent).toContain('未内置');
    expect(screen.getByTestId('settings-channel-authorize').hasAttribute('disabled')).toBe(false);
    expect(toastCount()).toBe(0);
  });

  it('授权失败 inline（授权失败指引串）：呈现文案、按钮复位、零 toast', async () => {
    behaviors.notification_channel_authorize = () =>
      Promise.reject(new Error('用户已拒绝授权：请重新发起授权并在浏览器中确认'));
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));

    await waitFor(() => expect(screen.getByTestId('settings-channel-error')).toBeTruthy());
    expect(screen.getByTestId('settings-channel-error').textContent).toContain('用户已拒绝授权');
    expect(screen.getByTestId('settings-channel-authorize').hasAttribute('disabled')).toBe(false);
    expect(toastCount()).toBe(0);
  });

  it('验证链接点击重开：再次以 verificationUriComplete 调 openUrl', async () => {
    behaviors.notification_channel_authorize = () => new Promise<unknown>(() => {});
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));
    await waitFor(() => expect(ChannelMock.instances.length).toBeGreaterThan(0));
    act(() => channel().deliver(AUTH_EVENT));
    await waitFor(() => expect(screen.getByTestId('settings-channel-verify-link')).toBeTruthy());
    expect(openUrlMock).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId('settings-channel-verify-link'));

    expect(openUrlMock).toHaveBeenCalledTimes(2);
    expect(openUrlMock).toHaveBeenLastCalledWith(AUTH_EVENT.verificationUriComplete);
  });

  it('验证链接打开失败静默：不打断呈现、不置 actionError', async () => {
    openUrlMock.mockRejectedValue(new Error('无法打开系统浏览器'));
    behaviors.notification_channel_authorize = () => new Promise<unknown>(() => {});
    await renderLoaded();

    fireEvent.click(screen.getByTestId('settings-channel-authorize'));
    await waitFor(() => expect(ChannelMock.instances.length).toBeGreaterThan(0));
    act(() => channel().deliver(AUTH_EVENT));
    await waitFor(() => expect(screen.getByTestId('settings-channel-verify-link')).toBeTruthy());

    fireEvent.click(screen.getByTestId('settings-channel-verify-link'));
    await act(async () => {
      await Promise.resolve();
    });

    expect(screen.getByTestId('settings-channel-auth-prompt')).toBeTruthy();
    expect(screen.queryByTestId('settings-channel-error')).toBeNull();
    expect(toastCount()).toBe(0);
  });
});
