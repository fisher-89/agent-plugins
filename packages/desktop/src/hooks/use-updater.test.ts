import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type { UpdateInfo } from '../types/generated/bindings';
import type { BuildMode } from './use-app-environment';
import { useUpdater } from './use-updater';

const { ChannelMock, getVersionMock, invokeMock, notifyMock } = vi.hoisted(() => {
  // 与真实 Channel 同构的最小替身（原型 accessor + 私有字段）：ipc 的 Channel
  // 守卫经原型 setter 装 forwarder，投递走 deliver → 守卫 → 调用方 handler。
  class ChannelMock {
    public static instances: ChannelMock[] = [];
    #onmessage: ((event: unknown) => void) | null = () => {};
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

  return {
    ChannelMock,
    getVersionMock: vi.fn(),
    invokeMock: vi.fn(),
    notifyMock: vi.fn(),
  };
});

vi.mock('@tauri-apps/api/app', () => ({
  getVersion: getVersionMock,
}));

vi.mock('@tauri-apps/api/core', () => ({
  Channel: ChannelMock,
  invoke: invokeMock,
}));

vi.mock('../lib/notify', () => ({
  notify: notifyMock,
}));

// 判据为严格相等 `mode === 'prod'`（大小写敏感、无真值判断）：`BuildMode` 收窄后
// 非法值编译期不可表达，运行时 `'PROD'` / `''` 形态由类型面排除——测试侧不以
// `as` 断言构造（`no-unsafe-type-assertion` 门禁）。

/** 更新 brief fixture（Rust `UpdateInfo` 线面）。 */
function info(version = '0.2.0'): UpdateInfo {
  return { version, body: '修复若干问题' };
}

type Behavior = (params?: Record<string, unknown>) => Promise<unknown>;
type Behaviors = Record<string, Behavior>;

/** 按 invoke 命令名路由 behaviors；未登记命令回 null（壳层固有取数零副作用）。 */
function route(next: Behaviors): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) =>
    next[command] !== undefined ? next[command](params) : Promise.resolve(null),
  );
}

function countOf(command: string): number {
  return invokeMock.mock.calls.filter(([name]) => name === command).length;
}

/** 带可重渲染 mode 入参的 hook 装置（`rerender` 驱动判据切换）。 */
function renderUpdater(initialMode: BuildMode | null) {
  return renderHook(({ mode }: { mode: BuildMode | null }) => useUpdater(mode), {
    initialProps: { mode: initialMode },
  });
}

beforeEach(() => {
  ChannelMock.instances = [];
  getVersionMock.mockReset();
  invokeMock.mockReset();
  notifyMock.mockReset();
  getVersionMock.mockResolvedValue('0.1.0');
  route({ update_check: () => Promise.resolve(null) });
});

describe('useUpdater：mode 判据（prod 才检查）+ 启动检查静默收口', () => {
  it("mode='prod' 挂载检查无更新：available 保持 null 且不置 error、不弹提示", async () => {
    const { result } = renderUpdater('prod');

    await waitFor(() => expect(countOf('update_check')).toBe(1));
    await act(async () => {});
    expect(result.current.available).toBeNull();
    expect(result.current.error).toBeNull();
    expect(result.current.status).toBe('idle');
    expect(result.current.currentVersion).toBe('0.1.0');
    expect(notifyMock).not.toHaveBeenCalled();
  });

  it("mode='prod' 发现新版本：available 填充版本与说明（启动检查不弹提示）", async () => {
    route({ update_check: () => Promise.resolve(info('0.2.0')) });
    const { result } = renderUpdater('prod');

    await waitFor(() => expect(result.current.available?.version).toBe('0.2.0'));
    expect(result.current.available?.body).toBe('修复若干问题');
    expect(notifyMock).not.toHaveBeenCalled();
    expect(result.current.error).toBeNull();
  });

  it("mode='dev' 零检查但版本号照拉：无错误态", async () => {
    const { result } = renderUpdater('dev');

    await waitFor(() => expect(result.current.currentVersion).toBe('0.1.0'));
    await act(async () => {});
    expect(countOf('update_check')).toBe(0);
    expect(result.current.available).toBeNull();
    expect(result.current.error).toBeNull();
    expect(result.current.status).toBe('idle');
  });

  it('mode=null 不判定：check 零调用（MUST NOT 回落成照常检查），版本号仍拉一次', async () => {
    const { result } = renderUpdater(null);

    await waitFor(() => expect(result.current.currentVersion).toBe('0.1.0'));
    await act(async () => {});
    expect(countOf('update_check')).toBe(0);
    expect(getVersionMock).toHaveBeenCalledTimes(1);
    expect(result.current.available).toBeNull();
    expect(result.current.error).toBeNull();
    expect(result.current.status).toBe('idle');
    expect(result.current.progress).toBeNull();
  });

  it('就绪后补一次检查：null → prod 补 check 一次，版本号 effect 不重跑', async () => {
    route({ update_check: () => Promise.resolve(info('0.3.0')) });
    const { result, rerender } = renderUpdater(null);

    await waitFor(() => expect(result.current.currentVersion).toBe('0.1.0'));
    expect(countOf('update_check')).toBe(0);

    await act(async () => {
      rerender({ mode: 'prod' });
    });

    await waitFor(() => expect(result.current.available?.version).toBe('0.3.0'));
    expect(countOf('update_check')).toBe(1);
    expect(getVersionMock).toHaveBeenCalledTimes(1);
  });

  it('mode 回退不撤销不重复：prod → dev 调用数不增', async () => {
    const { result, rerender } = renderUpdater('prod');

    await waitFor(() => expect(countOf('update_check')).toBe(1));
    await act(async () => {
      rerender({ mode: 'dev' });
    });
    await act(async () => {});

    expect(countOf('update_check')).toBe(1);
    expect(result.current.available).toBeNull();
    expect(result.current.error).toBeNull();
  });

  it('同值重渲染不重复检查：dev → prod → prod 仍恰一次', async () => {
    const { result, rerender } = renderUpdater('dev');

    await waitFor(() => expect(result.current.currentVersion).toBe('0.1.0'));
    await act(async () => {
      rerender({ mode: 'prod' });
    });
    await waitFor(() => expect(countOf('update_check')).toBe(1));
    await act(async () => {
      rerender({ mode: 'prod' });
    });
    await act(async () => {});

    expect(countOf('update_check')).toBe(1);
  });

  it("mode='prod' 启动检查失败静默：不置 error、不弹提示、不显示更新入口", async () => {
    route({ update_check: () => Promise.reject(new Error('network down')) });
    const { result } = renderUpdater('prod');

    await waitFor(() => expect(countOf('update_check')).toBe(1));
    await act(async () => {});
    expect(result.current.available).toBeNull();
    expect(result.current.error).toBeNull();
    expect(result.current.status).toBe('idle');
    expect(notifyMock).not.toHaveBeenCalled();
  });

  it("mode='prod' getVersion 失败：版本号保持 null，检查仍发起且不报错", async () => {
    getVersionMock.mockRejectedValue(new Error('nope'));
    const { result } = renderUpdater('prod');

    await waitFor(() => expect(countOf('update_check')).toBe(1));
    await act(async () => {});
    expect(result.current.currentVersion).toBeNull();
    expect(result.current.error).toBeNull();
  });

  it('初值面（mode=null + getVersion reject）：五字段全初值、无异常冒出', async () => {
    getVersionMock.mockRejectedValue(new Error('version: 不可用'));
    const { result } = renderUpdater(null);

    await act(async () => {});
    expect(result.current.currentVersion).toBeNull();
    expect(result.current.available).toBeNull();
    expect(result.current.status).toBe('idle');
    expect(result.current.progress).toBeNull();
    expect(result.current.error).toBeNull();
    expect(typeof result.current.start).toBe('function');
    expect(typeof result.current.check).toBe('function');
  });
});

describe('useUpdater：主动检查更新（prod 动作反馈经 notify）', () => {
  it('发现新版本：available 填充、回 idle、不弹提示', async () => {
    const results: Array<UpdateInfo | null> = [null, info('0.3.0')];
    route({ update_check: () => Promise.resolve(results.shift() ?? null) });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(countOf('update_check')).toBe(1));

    await act(async () => {
      result.current.check();
    });

    await waitFor(() => expect(result.current.available?.version).toBe('0.3.0'));
    expect(result.current.status).toBe('idle');
    expect(notifyMock).not.toHaveBeenCalled();
  });

  it('无更新：清 available、回 up-to-date、notify info「已是最新版本」', async () => {
    const results: Array<UpdateInfo | null> = [info('0.2.0'), null];
    route({ update_check: () => Promise.resolve(results.shift() ?? null) });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(result.current.available?.version).toBe('0.2.0'));

    await act(async () => {
      result.current.check();
    });

    await waitFor(() => expect(result.current.status).toBe('up-to-date'));
    expect(result.current.available).toBeNull();
    expect(notifyMock).toHaveBeenCalledWith('info', '已是最新版本');
  });

  it('检查失败：回 idle、不置 error 态、notify error 携错误信息', async () => {
    let fail = false;
    route({
      update_check: () => (fail ? Promise.reject(new Error('offline')) : Promise.resolve(null)),
    });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(countOf('update_check')).toBe(1));

    fail = true;
    await act(async () => {
      result.current.check();
    });

    await waitFor(() => expect(countOf('update_check')).toBe(2));
    expect(result.current.status).toBe('idle');
    expect(result.current.error).toBeNull();
    expect(notifyMock).toHaveBeenCalledTimes(1);
    expect(notifyMock.mock.calls[0]?.[0]).toBe('error');
    expect(String(notifyMock.mock.calls[0]?.[1])).toContain('检查更新失败');
    expect(String(notifyMock.mock.calls[0]?.[1])).toContain('offline');
  });

  it("mode='dev' 主动检查 no-op：零 update_check、零提示", async () => {
    const { result } = renderUpdater('dev');

    await waitFor(() => expect(result.current.currentVersion).toBe('0.1.0'));
    await act(async () => {
      result.current.check();
    });

    expect(countOf('update_check')).toBe(0);
    expect(notifyMock).not.toHaveBeenCalled();
  });
});

describe('useUpdater：用户触发更新流（check → download → install）', () => {
  it('start 更新：进度按累计字节换算百分比，finished/命令返回转 installing 并调 install', async () => {
    route({
      update_check: () => Promise.resolve(info()),
      update_download: (params) => {
        const channel = params?.onEvent as InstanceType<typeof ChannelMock>;
        channel.deliver({ event: 'started', contentLength: 200 });
        channel.deliver({ event: 'progress', chunkLength: 100 });
        channel.deliver({ event: 'progress', chunkLength: 60 });
        channel.deliver({ event: 'finished' });
        return Promise.resolve(null);
      },
      update_install: () => Promise.resolve(null),
    });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(result.current.available).not.toBeNull());

    await act(async () => {
      result.current.start();
    });

    await waitFor(() => expect(result.current.status).toBe('installing'));
    expect(result.current.progress).toBe(80); // (100+60)/200
    expect(result.current.error).toBeNull();
    expect(countOf('update_install')).toBe(1);
  });

  it('start 失败置 error；重试重新 check 并再次走安装流', async () => {
    let failDownload = true;
    route({
      update_check: () => Promise.resolve(info()),
      update_download: () =>
        failDownload ? Promise.reject(new Error('checksum mismatch')) : Promise.resolve(null),
      update_install: () => Promise.resolve(null),
    });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(result.current.available).not.toBeNull());

    await act(async () => {
      result.current.start();
    });
    await waitFor(() => expect(result.current.status).toBe('error'));
    expect(result.current.error).toContain('checksum mismatch');
    expect(countOf('update_check')).toBe(2); // 挂载 + start 重取

    failDownload = false;
    await act(async () => {
      result.current.start();
    });
    await waitFor(() => expect(result.current.status).toBe('installing'));
    expect(countOf('update_check')).toBe(3); // 重试又重取
    expect(countOf('update_install')).toBe(1);
  });

  it('start 时更新已被撤下（check null）：收起入口回 idle 并提示已是最新', async () => {
    const results: Array<UpdateInfo | null> = [info(), null];
    route({
      update_check: () => Promise.resolve(results.shift() ?? null),
      update_download: () => Promise.resolve(null),
      update_install: () => Promise.resolve(null),
    });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(result.current.available?.version).toBe('0.2.0'));

    await act(async () => {
      result.current.start();
    });

    await waitFor(() => expect(result.current.available).toBeNull());
    expect(result.current.status).toBe('idle');
    expect(result.current.error).toBeNull();
    expect(notifyMock).toHaveBeenCalledWith('info', '已是最新版本');
    expect(countOf('update_download')).toBe(0);
  });

  it('下载进行中重复 start / 主动 check 被 busy 守卫拦下', async () => {
    let finish: () => void = () => {};
    route({
      update_check: () => Promise.resolve(info()),
      update_download: (params) => {
        const channel = params?.onEvent as InstanceType<typeof ChannelMock>;
        channel.deliver({ event: 'started', contentLength: 100 });
        channel.deliver({ event: 'progress', chunkLength: 40 });
        return new Promise<unknown>((resolve) => {
          finish = () => resolve(null);
        });
      },
      update_install: () => Promise.resolve(null),
    });
    const { result } = renderUpdater('prod');
    await waitFor(() => expect(result.current.available).not.toBeNull());

    await act(async () => {
      result.current.start();
    });
    await waitFor(() => expect(result.current.progress).toBe(40));
    await act(async () => {
      result.current.start(); // 下载中重复点击：no-op
      result.current.check(); // 下载中主动检查：no-op
    });
    expect(countOf('update_check')).toBe(2); // 挂载 + 首次 start
    expect(countOf('update_download')).toBe(1);

    await act(async () => {
      finish();
    });
  });

  it("mode='dev' 下 start no-op：不得检查生产 release", async () => {
    const { result } = renderUpdater('dev');

    await waitFor(() => expect(result.current.currentVersion).toBe('0.1.0'));
    await act(async () => {
      result.current.start();
    });

    expect(countOf('update_check')).toBe(0);
    expect(countOf('update_download')).toBe(0);
    expect(countOf('update_install')).toBe(0);
    expect(result.current.status).toBe('idle');
  });
});
