// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import App from './app';
import type { CodeStatsReport, WorkspaceConfigReport } from './types/generated/bindings';

// ---------------------------------------------------------------------------
// 进程边界 Mock：`invoke` 按命令名分派（设置页 / 既有路由视图挂载取数）+
// `Channel` 与真实件同构的替身 + opener `openUrl` 替身 + 版本号固定 resolve。
// `AppRoutes` / `AppSidebar` / `SettingsView` 真实组合（零 mock）。
// ---------------------------------------------------------------------------

const { ChannelMock, getVersionMock, invokeMock, openMock, openUrlMock } = vi.hoisted(() => {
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

  return {
    ChannelMock,
    getVersionMock: vi.fn(),
    invokeMock: vi.fn(),
    openMock: vi.fn(),
    openUrlMock: vi.fn(),
  };
});

vi.mock('@tauri-apps/api/app', () => ({ getVersion: getVersionMock }));
vi.mock('@tauri-apps/api/core', () => ({ Channel: ChannelMock, invoke: invokeMock }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: openMock }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: openUrlMock }));

// ---------------------------------------------------------------------------
// fixture
// ---------------------------------------------------------------------------

const FIRST = { root: 'C:\\demo\\alpha', name: 'alpha', addedAt: 1 };

const DEFAULT_CHANNEL = {
  id: 'wpsCollaboration',
  kind: 'wpsCollaboration',
  enabled: false,
  receiverType: 'user',
  receiverId: '',
  receiverName: null,
  updatedAt: 0,
};

const CODE_STATS: CodeStatsReport = {
  totals: { files: 0, code: 0, comments: 0, blanks: 0 },
  languages: [],
  tree: [],
};

const WORKSPACE_CONFIG: WorkspaceConfigReport = {
  config: {
    $schema: null,
    schema: 'spec-driven',
    context: null,
    rules: { proposal: [], tasks: null },
    staticAnalysis: 'clippy',
    projects: [],
    tests: [],
    writeProtection: null,
    extra: [],
  },
  diagnostics: [],
};

const ARCHI_ELEMENTS = [
  {
    fqn: 'App',
    kind: 'package' as const,
    api: null,
    path: [],
    summary: null,
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 2,
    entry: null,
    doc: null,
    mark: 'none' as const,
  },
];

// ---------------------------------------------------------------------------
// 可编程 IPC
// ---------------------------------------------------------------------------

let workspaces: Array<typeof FIRST>;

function mockIpc(): void {
  ChannelMock.instances.length = 0;
  workspaces = [{ ...FIRST }];
  invokeMock.mockImplementation((command: string, params?: { root?: string }) => {
    switch (command) {
      case 'list_workspaces':
        return Promise.resolve(workspaces.map((record) => ({ ...record })));
      case 'app_environment':
        return Promise.resolve({
          mode: 'dev',
          dataRoot: 'C:\\u\\.dev-team\\dev',
          source: 'dev-default',
        });
      case 'notification_subscribe':
        return Promise.resolve(0);
      case 'notification_channel_get':
        return Promise.resolve({
          channel: { ...DEFAULT_CHANNEL },
          credentialsBuiltin: false,
        });
      case 'list_changes':
        return Promise.resolve({ active: [], archiveGroups: [] });
      case 'code_stats':
        return Promise.resolve({ ...CODE_STATS });
      case 'workspace_config': {
        const report = JSON.parse(JSON.stringify(WORKSPACE_CONFIG)) as WorkspaceConfigReport;
        report.config.context = params?.root ?? null;
        return Promise.resolve(report);
      }
      case 'archi_graph':
        return Promise.resolve({ elements: [...ARCHI_ELEMENTS], relations: [], diagnostics: [] });
      case 'list_agent_instances':
        return Promise.resolve([]);
      case 'list_agent_providers':
        return Promise.resolve([]);
      case 'list_explore_records':
        return Promise.resolve([]);
      default:
        return Promise.resolve(null);
    }
  });
}

function callsOf(command: string): unknown[][] {
  return invokeMock.mock.calls.filter(([name]) => name === command);
}

function routesSource(): string {
  return readFileSync(resolve(process.cwd(), 'src/routes.tsx'), 'utf8');
}

beforeEach(() => {
  window.location.hash = '';
  getVersionMock.mockReset();
  invokeMock.mockReset();
  openMock.mockReset();
  openUrlMock.mockReset();
  getVersionMock.mockResolvedValue('0.8.24');
  openUrlMock.mockResolvedValue(undefined);
  mockIpc();
});

// ---------------------------------------------------------------------------
// AppRoutes：/settings 路由可达与欢迎态隔离
// ---------------------------------------------------------------------------

describe('AppRoutes：/settings 路由可达（壳态）', () => {
  it('壳态 + hash #/settings：SettingsView 真实挂载、nav-settings 激活、取数不带 workspace root', async () => {
    window.location.hash = '#/settings';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('settings-view')).toBeTruthy());
    await waitFor(() => expect(callsOf('notification_channel_get')).toHaveLength(1));

    expect(window.location.hash).toBe('#/settings');
    expect(screen.getByTestId('nav-settings').hasAttribute('data-active')).toBe(true);
    const [call] = callsOf('notification_channel_get');
    expect(call).toHaveLength(1);
    expect(call[0]).toBe('notification_channel_get');
  });

  it('欢迎态（root = null）+ hash #/settings：渲染欢迎屏、settings-view 不在场、渠道取数零发起', async () => {
    workspaces = [];
    window.location.hash = '#/settings';
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹')).toBeTruthy());

    expect(screen.queryByTestId('settings-view')).toBeNull();
    expect(screen.queryByTestId('nav-settings')).toBeNull();
    expect(callsOf('notification_channel_get')).toHaveLength(0);
  });
});

// ---------------------------------------------------------------------------
// AppRoutes：路由兜底回归
// ---------------------------------------------------------------------------

describe('AppRoutes：路由兜底回归', () => {
  it('#/settings/xyz（路由表无子段）：兜底重定向 #/changes，不渲染设置页、不发起渠道取数', async () => {
    window.location.hash = '#/settings/xyz';
    render(<App />);

    await waitFor(() => expect(window.location.hash).toBe('#/changes'));
    await waitFor(() => expect(screen.getByTestId('refresh-changes')).toBeTruthy());

    expect(screen.queryByTestId('settings-view')).toBeNull();
    expect(callsOf('notification_channel_get')).toHaveLength(0);
  });

  it('#/bogus：兜底重定向 #/changes，不渲染设置页、不发起渠道取数', async () => {
    window.location.hash = '#/bogus';
    render(<App />);

    await waitFor(() => expect(window.location.hash).toBe('#/changes'));
    await waitFor(() => expect(screen.getByTestId('refresh-changes')).toBeTruthy());

    expect(screen.queryByTestId('settings-view')).toBeNull();
    expect(callsOf('notification_channel_get')).toHaveLength(0);
  });
});

// ---------------------------------------------------------------------------
// AppRoutes：既有路由回归（/settings 插入不破既有路由与 active 语义）
// ---------------------------------------------------------------------------

describe('AppRoutes：既有路由回归', () => {
  it.each([
    ['#/changes', 'nav-changes', 'refresh-changes'],
    ['#/architecture', 'nav-architecture', 'archi-refresh'],
    ['#/config', 'nav-config', 'config-view'],
    ['#/info', 'nav-info', 'info-refresh'],
    ['#/agents', 'nav-agents', 'agents-view'],
    ['#/explores', 'nav-explores', 'explore-list-empty'],
  ])('hash %s：视图照常渲染且 %s 激活（nav-settings 不激活）', async (hash, nav, marker) => {
    window.location.hash = hash;
    const view = render(<App />);

    await waitFor(() => expect(screen.getByTestId(marker)).toBeTruthy());

    expect(window.location.hash).toBe(hash);
    expect(screen.getByTestId(nav).hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-settings').hasAttribute('data-active')).toBe(false);
    expect(screen.queryByTestId('settings-view')).toBeNull();
    view.unmount();
  });
});

// ---------------------------------------------------------------------------
// AppRoutes：源码自证
// ---------------------------------------------------------------------------

describe('AppRoutes：源码自证', () => {
  it('路由表含 /settings 项（位于 /architecture 之后、兜底 * 之前）、不传 root prop、签名不变', () => {
    const source = routesSource();

    expect(source).toContain("import { SettingsView } from './views/settings';");
    expect(source).toContain('<Route path="/settings" element={<SettingsView />} />');
    expect(source).toContain('export function AppRoutes({ root }: { root: string })');
    expect(source).not.toContain('<SettingsView root');

    const settingsAt = source.indexOf('path="/settings"');
    const archAt = source.indexOf('path="/architecture"');
    const fallbackAt = source.indexOf('path="*"');
    expect(archAt).toBeGreaterThan(-1);
    expect(fallbackAt).toBeGreaterThan(-1);
    expect(settingsAt).toBeGreaterThan(archAt);
    expect(settingsAt).toBeLessThan(fallbackAt);
  });
});
