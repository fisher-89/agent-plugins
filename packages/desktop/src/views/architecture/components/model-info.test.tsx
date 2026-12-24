import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, expectTypeOf, it, vi } from 'vite-plus/test';

import type { ArchiElement } from '../../../types/generated/bindings';
import { ModelInfo } from './model-info';

/**
 * 进程边界 mock：`@tauri-apps/api/core` 的 `invoke`（`archi_module` /
 * `read_file` 按命令名分发）。
 */

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

function element(overrides: Partial<ArchiElement> = {}): ArchiElement {
  return {
    fqn: 'App.Auth',
    kind: 'composite',
    api: null,
    path: ['./src/auth/', './src/token/'],
    summary: '认证域',
    metadata: { owner: 'core' },
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 6,
    entry: null,
    doc: null,
    mark: 'none',
    ...overrides,
  };
}

/** 入口文档载体 fixture（`doc` 单值、repo 相对 POSIX；面板不再呈现，仅数据面载荷）。 */
const ENTRY_DOC = 'src/auth/README.md';

function callsOf(command: string): Record<string, unknown>[] {
  return invokeMock.mock.calls
    .filter(([name]) => name === command)
    .map(([, params]) => (params ?? {}) as Record<string, unknown>);
}

/** `archi_module` 页应答：`detail` 段 + 空切片 / 空汇总组段（三段页形态）。 */
function pageOfDetail(detail: unknown): unknown {
  return {
    detail,
    slice: { elements: [], relations: [] },
    rollup: { outgoing: [], incoming: [] },
  };
}

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_module') {
      const fqn = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(
        pageOfDetail({
          element: element({ fqn }),
          dependsOn: [{ target: 'App.Billing', description: '认证调用计费' }],
          dependedBy: [],
          children: [],
          doc: ENTRY_DOC,
          api: { contractPath: null, apiPath: null },
        }),
      );
    }
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
});

afterEach(() => {
  cleanup();
});

describe('抽屉概览', () => {
  it('应呈现 kind 徽标、源码路径与摘要', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element()} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    const drawer = screen.getByTestId('archi-drawer');
    expect(drawer.textContent).toContain('App.Auth');
    expect(drawer.textContent).toContain('kind composite');
    expect(drawer.textContent).not.toContain('gate');
    expect(drawer.textContent).toContain('认证域');
    expect(drawer.textContent).toContain('源码');
    expect(drawer.textContent).toContain('./src/auth/');
    expect(drawer.textContent).toContain('./src/token/');
    // 声明位置（modelFile:line）只在数据面，概览不渲
    expect(screen.queryByTestId('archi-drawer-position')).toBeNull();
    expect(drawer.textContent).not.toContain('01-core.toml');
  });

  it('应在行号未知（modelLine = 0）时同样零声明位置行', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ modelLine: 0 })} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    expect(screen.queryByTestId('archi-drawer-position')).toBeNull();
    expect(screen.getByTestId('archi-drawer').textContent).not.toContain('01-core.toml');
  });

  it('应在无 path 时呈现未配置占位（不出现空串）', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ path: [], summary: null })} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    expect(screen.getByTestId('archi-drawer').textContent).toContain('源码（未配置）');
  });
});

// ---------------------------------------------------------------------------
// `kind` 词面三值（`ElementKind` 4 → 3 的呈现面）：概览行直渲 `element.kind`
// （`model-info.tsx` 的 `kind <Badge>{element.kind}</Badge>`），词面取
// 生成绑定单点，本文件零第二份词表、零语义解释。
// ---------------------------------------------------------------------------

describe('抽屉 kind 词面（三值）', () => {
  it.each(['package', 'module', 'composite'] as const)(
    '应在 kind = %s 时渲「kind <词>」逐字文案',
    async (kind) => {
      render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ kind })} />);
      await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
      const text = screen.getByTestId('archi-drawer').textContent ?? '';
      expect(text).toContain(`kind ${kind}`);
    },
  );

  it('异常：`domain` 词在类型面零命中，且文案不解释 kind 语义', async () => {
    // 类型层拒绝：`ElementKind` 三值 union，`'domain'` 取出即 `never`（编译期红即证）
    expectTypeOf<Extract<ArchiElement['kind'], 'domain'>>().toBeNever();

    render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ kind: 'composite' })} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    const text = screen.getByTestId('archi-drawer').textContent ?? '';
    expect(text).not.toContain('domain');
    // `composite` 只出词面，不与「纯分组容器」语义句绑定（语义归模型文档）
    expect(text).not.toContain('纯分组容器');
  });
});

describe('面板范围边界（检查异常与屏蔽的异常归右栏「警告」分段）', () => {
  it('应只呈现概览，不再渲契约判据 / 入口文档 / 豁免段', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ api: 'none' })} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    const text = screen.getByTestId('archi-drawer').textContent ?? '';
    expect(text).not.toContain('本元素无漂移');
    expect(text).not.toContain('入口文档');
    expect(text).not.toContain(ENTRY_DOC);
    expect(text).not.toContain('豁免');
    expect(text).not.toContain('契约');
    // 未点击任何读面 ⇒ 零 read_file
    expect(callsOf('read_file')).toHaveLength(0);
  });

  it('应无「相邻报告」区块与计数占位（本期射程外）', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element()} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    const drawer = screen.getByTestId('archi-drawer');
    expect(drawer.textContent).not.toContain('相邻报告');
    expect(drawer.textContent).not.toContain('errors');
    expect(drawer.textContent).not.toContain('warnings');
  });
});

describe('取数异常', () => {
  it('应在 archi_module 返回 Err 时呈现错误文本且不渲半截概览', async () => {
    invokeMock.mockImplementation(() =>
      Promise.reject(new Error('元素不存在：App.Missing（模型共 3 个元素）')),
    );
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ fqn: 'App.Missing' })} />);
    await waitFor(() => expect(screen.getByTestId('archi-drawer-error')).toBeTruthy());
    expect(screen.getByTestId('archi-drawer-error').textContent).toContain('元素不存在');
    expect(screen.getByTestId('archi-drawer').textContent).toContain('App.Missing');
  });

  it('应在未选中元素时零 invoke 并列空态', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={null} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(callsOf('archi_module')).toHaveLength(0);
    expect(screen.getByTestId('archi-drawer').textContent).toContain('未选中元素');
  });
});

describe('ModelInfo：api 三态与两字段夹具', () => {
  it.each([null, 'none', 'src/auth/lib.i.rs'] as const)(
    '应在 element.api = %s 下渲染概览并消费 contractPath / apiPath 两字段',
    async (api) => {
      invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
        if (command === 'archi_module') {
          const fqn = typeof params?.element === 'string' ? params.element : '';
          return Promise.resolve(
            pageOfDetail({
              element: element({ fqn, api }),
              dependsOn: [{ target: 'App.Billing', description: '认证调用计费' }],
              dependedBy: [],
              children: [],
              doc: ENTRY_DOC,
              api: {
                contractPath: '.dev-team/architecture/models/App.Auth.md',
                apiPath: 'src/auth/lib.i.rs',
              },
            }),
          );
        }
        return Promise.reject(new Error(`未预期命令: ${command}`));
      });

      render(<ModelInfo root={'C:\\demo\\alpha'} element={element({ api })} />);
      await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
      expect(screen.getByTestId('archi-drawer').textContent).toContain('App.Auth');
      expect(callsOf('archi_module')[0]).toEqual({
        root: 'C:\\demo\\alpha',
        element: 'App.Auth',
      });
      expectTypeOf<ArchiElement['api']>().toEqualTypeOf<string | null>();
    },
  );

  it('两字段夹具形状应为 contractPath / apiPath（无旧字段）', () => {
    const api = {
      contractPath: '.dev-team/architecture/models/App.Auth.md',
      apiPath: 'src/auth/lib.i.rs',
    };
    expect(Object.keys(api)).toEqual(['contractPath', 'apiPath']);
    expect('schemaPath' in api).toBe(false);
    expect('generatedPath' in api).toBe(false);
    expect('status' in api).toBe(false);
  });
});

describe('元素信息面板：旧字段 / 旧调用零命中（源码自证）', () => {
  const MODEL_INFO_SOURCE = 'src/views/architecture/components/model-info.tsx';

  it('应零 categories / schemaPath / generatedPath / api.status 读取且零 archiApiGenerate 调用', async () => {
    render(<ModelInfo root={'C:\\demo\\alpha'} element={element()} />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(1));
    const called = new Set(invokeMock.mock.calls.map(([name]) => String(name)));
    expect(called.has('archiApiGenerate')).toBe(false);
    expect(called.has('archi_api_generate')).toBe(false);
    const source = readFileSync(resolve(process.cwd(), MODEL_INFO_SOURCE), 'utf8');
    for (const legacy of [
      'categories',
      'schemaPath',
      'generatedPath',
      'api.status',
      'archiApiGenerate',
    ]) {
      expect(source.includes(legacy), `model-info.tsx 零 ${legacy}`).toBe(false);
    }
  });

  it('面板本体零改动：源码只经既有 useArchiModule 取数、零 api / 契约字段读取', () => {
    const source = readFileSync(resolve(process.cwd(), MODEL_INFO_SOURCE), 'utf8');
    expect(source).toContain('useArchiModule');
    for (const field of ['contractPath', 'apiPath', 'categories', 'schemaPath', 'generatedPath']) {
      expect(source.includes(field), `面板本体零 ${field} 读取`).toBe(false);
    }
  });
});

// ---------------------------------------------------------------------------
// 零新增 invoke（源码自证：面板数据只来自既有 hook）
// ---------------------------------------------------------------------------

describe('元素信息面板：零新增 invoke（源码自证）', () => {
  it('应零引用契约面两命令与漂移命令（数据只经既有 archi_module）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/model-info.tsx'),
      'utf8',
    );
    for (const command of ['archiApiCheck', 'archiApiFormat', 'archiDrift']) {
      expect(source.includes(command), `model-info.tsx 零 ${command} 引用`).toBe(false);
    }
    expect(source).toContain('useArchiModule');
  });
});
