import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, expectTypeOf, it, vi } from 'vite-plus/test';

import type {
  DeviceAuthEvent,
  NotificationChannelRecord,
  NotificationChannelView,
} from '../../../types/generated/bindings';
import {
  type ChannelDraft,
  type NotificationChannelState,
  useNotificationChannel,
} from './use-notification-channel';

// ---------------------------------------------------------------------------
// 进程边界 Mock：`invoke` 按命令名分派（可切 resolve / reject / pending）+
// `Channel` 与真实件同构的替身（原型 accessor + 私有字段）+ opener `openUrl`
// 替身 + `sonner` toast 替身（只断言零调用）。内部件（hook 本体）真实组合。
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

/** 挂载 hook 并等取数完成（draft 非 null）。 */
async function mountLoaded() {
  const hook = renderHook(() => useNotificationChannel());
  await waitFor(() => expect(hook.result.current.loading).toBe(false));
  return hook;
}

function sourceOf(relativePath: string): string {
  return readFileSync(resolve(process.cwd(), 'src', relativePath), 'utf8');
}

/** 去注释后的代码文本（结构锚只数代码字面）。 */
function codeOf(source: string): string {
  return source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
}

/** 递归收集前端产品源码（排除测试文件）。 */
function productSources(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      productSources(full, out);
    } else if (
      (entry.name.endsWith('.ts') || entry.name.endsWith('.tsx')) &&
      !entry.name.includes('.test.')
    ) {
      out.push(full);
    }
  }
  return out;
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

// ---------------------------------------------------------------------------
// 状态面与动作
// ---------------------------------------------------------------------------

describe('useNotificationChannel：状态面与动作', () => {
  it('返回对象键面恰为 design 字段面 + 动作，挂载恰一次 notification_channel_get', async () => {
    const { result } = await mountLoaded();

    expect(Object.keys(result.current).sort()).toEqual(
      [
        'actionError',
        'actionNotice',
        'authPrompt',
        'authorize',
        'authorizing',
        'credentialsBuiltin',
        'draft',
        'loadError',
        'loading',
        'save',
        'setEnabled',
        'test',
      ].sort(),
    );
    expect(callsOf('notification_channel_get')).toHaveLength(1);
    expect(result.current.draft).toEqual({
      enabled: false,
      receiverId: '',
      receiverName: null,
    });
    expect(result.current.credentialsBuiltin).toBe(false);
    expect(result.current.loadError).toBeNull();
    expect(result.current.authorizing).toBe(false);
    expect(result.current.authPrompt).toBeNull();
  });

  it('取数失败：loadError 落错误串、loading 复位、零 toast', async () => {
    behaviors.notification_channel_get = () => Promise.reject(new Error('全局库不可用'));
    const { result } = await mountLoaded();

    expect(result.current.loadError).toContain('全局库不可用');
    expect(result.current.draft).toBeNull();
    expect(toastCount()).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// Channel 构造与 openUrl 唯一处（源码自证）
// ---------------------------------------------------------------------------

describe('useNotificationChannel：Channel 构造与 openUrl 唯一处（源码自证）', () => {
  it('new Channel 恰一处（authorize 内）；openUrl 调用恰一处且 .catch(() => {})；零定时轮询、不解析错误码', () => {
    const code = codeOf(sourceOf('views/settings/hooks/use-notification-channel.ts'));

    expect(code.match(/new Channel\b/g) ?? []).toHaveLength(1);
    expect(code.match(/openUrl\(/g) ?? []).toHaveLength(1);
    expect(code).toContain('.catch(() => {})');
    expect(code).not.toContain('setInterval');
    expect(code).not.toContain('setTimeout');
    for (const errorCode of [
      'invalid_client',
      'invalid_scope',
      'ErrPrivileges',
      'no valid receiver',
      '400000003',
      '403000001',
    ]) {
      expect(code).not.toContain(errorCode);
    }
  });

  it('opener 调用点登记：全前端产品源码仅 blocks.tsx 与设置页 hook 两处', () => {
    const hits = productSources(resolve(process.cwd(), 'src'))
      .filter((file) => {
        const source = readFileSync(file, 'utf8');
        return source.includes('@tauri-apps/plugin-opener') || source.includes('openUrl(');
      })
      .map((file) => file.replace(/\\/g, '/'))
      .sort();

    expect(hits).toHaveLength(2);
    expect(hits[0].endsWith('src/components/agent/message-cards/blocks.tsx')).toBe(true);
    expect(hits[1].endsWith('src/views/settings/hooks/use-notification-channel.ts')).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// save / test / authorize 动作面
// ---------------------------------------------------------------------------

describe('useNotificationChannel：save 入参与状态面', () => {
  it('save 入参取当前草稿三字段（enabled 切换后逐值一致）', async () => {
    behaviors.notification_channel_get = () =>
      Promise.resolve(view({ enabled: false, receiverId: 'open-1', receiverName: '张三' }));
    const { result } = await mountLoaded();

    act(() => result.current.setEnabled(true));
    await act(async () => {
      await result.current.save();
    });

    expect(callsOf('notification_channel_save')).toHaveLength(1);
    expect(lastParamsOf('notification_channel_save')).toEqual({
      enabled: true,
      receiverId: 'open-1',
      receiverName: '张三',
    });
  });

  it('receiverName 为 null 时 save 入参传 null（Option 线面）', async () => {
    behaviors.notification_channel_get = () =>
      Promise.resolve(view({ enabled: false, receiverId: 'open-1', receiverName: null }));
    const { result } = await mountLoaded();

    await act(async () => {
      await result.current.save();
    });

    expect(lastParamsOf('notification_channel_save')).toEqual({
      enabled: false,
      receiverId: 'open-1',
      receiverName: null,
    });
  });

  it('save 成功：置 actionNotice 且 actionError 清空、零 toast', async () => {
    const { result } = await mountLoaded();

    await act(async () => {
      await result.current.save();
    });

    expect(result.current.actionNotice).toBe('渠道配置已保存');
    expect(result.current.actionError).toBeNull();
    expect(toastCount()).toBe(0);
  });

  it('save 失败：置 actionError（inline 文案）且 actionNotice 清空、零 toast', async () => {
    behaviors.notification_channel_save = () =>
      Promise.reject(new Error('启用渠道前请先授权获取接收人'));
    const { result } = await mountLoaded();

    await act(async () => {
      await result.current.save();
    });

    expect(result.current.actionError).toContain('启用渠道前请先授权获取接收人');
    expect(result.current.actionNotice).toBeNull();
    expect(toastCount()).toBe(0);
  });
});

describe('useNotificationChannel：test / authorize 状态面', () => {
  it('test 成功置 notice、失败置 error（inline），全程零 toast', async () => {
    const { result } = await mountLoaded();

    await act(async () => {
      await result.current.test();
    });
    expect(result.current.actionNotice).toContain('测试消息已发送');
    expect(result.current.actionError).toBeNull();

    behaviors.notification_channel_test = () =>
      Promise.reject(new Error('接收人不在应用可用范围内：��在开放平台把当前用户加入可用范围'));
    await act(async () => {
      await result.current.test();
    });
    expect(result.current.actionError).toContain('可用范围');
    expect(result.current.actionNotice).toBeNull();
    expect(toastCount()).toBe(0);
  });

  it('authorize 成功回填 draft 接收人（不调 save）、authorizing 复位', async () => {
    const { result } = await mountLoaded();

    await act(async () => {
      await result.current.authorize();
    });

    expect(result.current.draft).toEqual({
      enabled: false,
      receiverId: 'open-1',
      receiverName: '张三',
    });
    expect(result.current.actionNotice).toContain('授权成功');
    expect(result.current.authorizing).toBe(false);
    expect(callsOf('notification_channel_save')).toHaveLength(0);
    expect(callsOf('notification_channel_authorize')).toHaveLength(1);
    expect(callsOf('notification_channel_authorize')[0][1]).toHaveProperty('onEvent');
  });

  it('authorize 事件到达：authPrompt 落事件并自动打开验证链接恰一次', async () => {
    behaviors.notification_channel_authorize = () => new Promise<unknown>(() => {});
    const { result } = await mountLoaded();

    act(() => {
      void result.current.authorize();
    });
    const event: DeviceAuthEvent = {
      verificationUriComplete: 'https://openapi.wps.cn/verify?code=dc-1',
      userCode: 'ABCD-EFGH',
      expiresIn: 600,
    };
    act(() => channel().deliver(event));

    expect(result.current.authPrompt).toEqual(event);
    expect(result.current.authorizing).toBe(true);
    expect(openUrlMock).toHaveBeenCalledTimes(1);
    expect(openUrlMock).toHaveBeenCalledWith(event.verificationUriComplete);
  });

  it('authorize 失败：置 actionError、authorizing 复位、零 toast', async () => {
    behaviors.notification_channel_authorize = () =>
      Promise.reject(new Error('未内置 WPS 应用凭证：请设 env 后重新构建，或安装正式版'));
    const { result } = await mountLoaded();

    await act(async () => {
      await result.current.authorize();
    });

    expect(result.current.actionError).toContain('未内置 WPS 应用凭证');
    expect(result.current.authorizing).toBe(false);
    expect(toastCount()).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// NotificationChannelState 类型面
// ---------------------------------------------------------------------------

describe('NotificationChannelState：类型面与 design 类型定义一致', () => {
  it('字段面与动作签名逐项等价', () => {
    expectTypeOf<NotificationChannelState['loading']>().toEqualTypeOf<boolean>();
    expectTypeOf<NotificationChannelState['loadError']>().toEqualTypeOf<string | null>();
    expectTypeOf<NotificationChannelState['credentialsBuiltin']>().toEqualTypeOf<boolean>();
    expectTypeOf<NotificationChannelState['draft']>().toEqualTypeOf<ChannelDraft | null>();
    expectTypeOf<NotificationChannelState['actionError']>().toEqualTypeOf<string | null>();
    expectTypeOf<NotificationChannelState['actionNotice']>().toEqualTypeOf<string | null>();
    expectTypeOf<NotificationChannelState['authorizing']>().toEqualTypeOf<boolean>();
    expectTypeOf<NotificationChannelState['authPrompt']>().toEqualTypeOf<DeviceAuthEvent | null>();
    expectTypeOf<NotificationChannelState['setEnabled']>().toEqualTypeOf<
      (enabled: boolean) => void
    >();
    expectTypeOf<NotificationChannelState['save']>().toEqualTypeOf<() => Promise<void>>();
    expectTypeOf<NotificationChannelState['test']>().toEqualTypeOf<() => Promise<void>>();
    expectTypeOf<NotificationChannelState['authorize']>().toEqualTypeOf<() => Promise<void>>();
  });

  it('ChannelDraft 三字段类型面', () => {
    expectTypeOf<ChannelDraft['enabled']>().toEqualTypeOf<boolean>();
    expectTypeOf<ChannelDraft['receiverId']>().toEqualTypeOf<string>();
    expectTypeOf<ChannelDraft['receiverName']>().toEqualTypeOf<string | null>();
  });
});
