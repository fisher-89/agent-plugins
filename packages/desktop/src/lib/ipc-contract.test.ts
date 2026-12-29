import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import type { Channel } from '@tauri-apps/api/core';
import { afterEach, beforeEach, describe, expect, expectTypeOf, it, vi } from 'vite-plus/test';
import { ZodLazy, ZodObject, ZodType, type z } from 'zod';

import {
  type AgentEngineKind,
  type AgentEvent,
  type ArchiApiCheck,
  type ArchiApiFindingKind,
  type ArchiApiMeta,
  type ArchiApiRef,
  type ArchiApiWriteOutcome,
  type ArchiElement,
  type ArchiInterfaceAsset,
  type ArchiModuleDetail,
  type ArchiModulePage,
  type ArchiResolvedEntry,
  type ArchiReexportAlias,
  type ArchiRollupGroup,
  type AgentPermissionMode,
  type AgentProviderProtocol,
  type AgentRunMessage,
  type ChangeList,
  type CodeStatsReport,
  type DirNode,
  type ElementKind,
  type EntryAbsence,
  type ExecOutputChunk,
  type FileSlice,
  type FileWatchEvent,
  type RunNotice,
  type SessionSummary,
  type SessionToolInfo,
  type TreeEntry,
  type TurnSummary,
  commands,
} from '../types/generated/bindings';
import {
  ArchiApiCheckSchema,
  type ArchiApiFindingKindSchema,
  ArchiApiRefSchema,
  ArchiElementSchema,
  ArchiGraphSchema,
  ArchiInterfaceAssetSchema,
  ArchiModuleDetailSchema,
  ArchiModulePageSchema,
  ArchiResolvedEntrySchema,
  ArchiRollupGroupSchema,
  ArchiReexportAliasSchema,
  ElementKindSchema,
  type DirNodeSchema,
  TreeEntrySchema,
  argsSchemas,
  channelArgs,
  resultSchemas,
} from '../types/generated/bindings.zod';
import { ipc } from './ipc';
import { driftCount, resetDrift } from './ipc-drift';

// 进程边界替身（只替 Tauri IPC）：`bindings.ts` 在模块装载时就解构
// `invoke` / `Channel`，故两个名字都必须导出。soft-report 分级链路的断言需要
// 真实 `ipc` 代理走一遍 `invoke` 往返——替身化 `ipc.ts` / `ipc-drift.ts` 会让
// 「零漂移 / 恰 1 条」自证。
const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
  Channel: class {
    public onmessage: ((message: unknown) => void) | null = null;
  },
}));

// ---------------------------------------------------------------------------
// 契约等价面：生成物三表（`bindings.zod.ts`）与类型唯一源（`bindings.ts`）的
// 逐命令等价断言。全部**真实 import**（不 mock zod、不 mock 生成物）——运行期
// zod 单实例是 `.meta()` / `instanceof` 可观测的前提，替身化会让等价断言失去
// 判据效力。
//
// 类型断言由 `vp check` 的 typeCheck 执行；运行期断言由 `vp test` 执行。等价
// 断言的另一端类型只从 `bindings.ts` 取（类型主权不转移）。
// ---------------------------------------------------------------------------

const commandKeys = Object.keys(commands) as Array<keyof typeof commands>;

/** 有 `Channel` 形参的命令（信封面表项应恰为 `onEvent`）。 */
const channelCommands = [
  'agentStart',
  'agentSessionWatch',
  'changeFlowStart',
  'changeFlowWatch',
  'createChange',
  'promoteExplore',
  'watchSubscribe',
  'notificationSubscribe',
  'updateDownload',
  'notificationChannelAuthorize',
] as const;

/** 互相可赋值面等价判据：`zod` 的 `.and()` 推面会把交叉联合展平（成员补可选位），
 *  与 `bindings.ts` 的 `A & (B | C)` 表示不构成内部同构，但仍应互相可赋值。 */
type MutualAssignable<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;

/** 逐命令结果面不等价的命令名集合（断言为 `never` 即全量等价）。 */
type ResultMismatchKeys = {
  [K in keyof typeof commands]: MutualAssignable<
    z.infer<(typeof resultSchemas)[K]>,
    Awaited<ReturnType<(typeof commands)[K]>>
  > extends true
    ? never
    : K;
}[keyof typeof commands];

/** 参数面推导是否落在对象类型（不塌成 `unknown` / `any`）的不合格命令名集合。 */
type ArgsKeyMismatchKeys = {
  [K in keyof typeof commands]: z.infer<(typeof argsSchemas)[K]> extends Record<string, unknown>
    ? never
    : K;
}[keyof typeof commands];

/** 逐命令形参元组是否与 `ipc` 侧同名命令等价的不合格命令名集合（断言为 `never` 即全量等价）。 */
type ParamsMismatchKeys = {
  [K in keyof typeof commands]: MutualAssignable<
    Parameters<(typeof commands)[K]>,
    Parameters<(typeof ipc)[K]>
  > extends true
    ? never
    : K;
}[keyof typeof commands];

/** `readArtifact` 结果为 `ArtifactEnvelope | null`，取非空臂做字段面断言。 */
type ArtifactEnvelopeView = NonNullable<z.infer<typeof resultSchemas.readArtifact>>;

/** 取形参元组首位的 `Channel<T>` 载荷类型。 */
type ChannelPayload<T> = T extends Channel<infer U> ? U : never;

// ---------------------------------------------------------------------------
// 三表 runtime 面
// ---------------------------------------------------------------------------

describe('三表 runtime 面：键集与 commands 逐一对应', () => {
  it('argsSchemas / resultSchemas / channelArgs 的键集与 commands 完全一致', () => {
    expect(Object.keys(argsSchemas)).toEqual(Object.keys(commands));
    expect(Object.keys(resultSchemas)).toEqual(Object.keys(commands));
    expect(Object.keys(channelArgs)).toEqual(Object.keys(commands));
  });

  it.each(commandKeys)('%s 的三表表项均为 getter（零初始化成本、无 TDZ）', (key) => {
    for (const table of [argsSchemas, resultSchemas, channelArgs]) {
      const descriptor = Object.getOwnPropertyDescriptor(table, key);
      expect(descriptor).toBeDefined();
      expect(typeof descriptor?.get).toBe('function');
    }
  });

  // 名称无关面（类型层取不到形参名，design R-4）：键数 == `commands[k].length`。
  // 逐命令的**名字**面判据在 `ipc.test.ts` 的「payload 键集 == argsSchemas.shape
  // 键集」臂（`invoke` 第二实参键集是唯一逐命令名称源）。
  it.each(commandKeys)('%s 的参数表键数与 commands 的形参个数一致', (key) => {
    const schema = Reflect.get(argsSchemas, key) as ZodObject;
    expect(schema).toBeInstanceOf(ZodObject);
    expect(Object.keys(schema.shape)).toHaveLength(commands[key].length);
  });

  // 名称形态面（逐命令）：lowerCamelCase、无重名，且信封面键名必落在参数面键集内
  // （`channelArgs` 是 `argsSchemas` 的形参名子集——两表独立生成，名字必须对得上）。
  it.each(commandKeys)('%s 的形参名为唯一 lowerCamelCase 且信封面键名在参数面键集内', (key) => {
    const schema = Reflect.get(argsSchemas, key) as ZodObject;
    const shapeKeys = Object.keys(schema.shape);
    expect(new Set(shapeKeys).size).toBe(shapeKeys.length);
    for (const name of shapeKeys) expect(name).toMatch(/^[a-z][A-Za-z0-9]*$/);
    for (const name of Object.keys(Reflect.get(channelArgs, key) as object)) {
      expect(shapeKeys).toContain(name);
    }
  });

  it.each([['listWorkspaces'], ['appEnvironment']])(
    '零形参命令 %s 推导为空 strictObject（strictObject({}) 形态）',
    (key) => {
      const schema = Reflect.get(argsSchemas, key) as ZodObject;
      expect(Object.keys(schema.shape)).toEqual([]);
      expect(schema.safeParse({}).success).toBe(true);
      expect(schema.safeParse(undefined).success).toBe(false);
    },
  );

  it('参数键名为 lowerCamelCase 且键序为 Rust 形参序（since_seq → sinceSeq）', () => {
    expect(Object.keys((argsSchemas.agentSessionWatch as ZodObject).shape)).toEqual([
      'onEvent',
      'root',
      'sessionId',
      'sinceSeq',
    ]);
    expect(Object.keys((argsSchemas.saveAgentProvider as ZodObject).shape)).toEqual([
      'id',
      'name',
      'protocol',
      'baseUrl',
      'apiKey',
      'models',
      'tuning',
    ]);
  });

  it('降级哨兵的 meta 可回读（运行期 zod 单实例 + 4.x `.meta()` 面）', () => {
    const sentinel = (argsSchemas.agentStart as ZodObject).shape.onEvent;
    expect(sentinel).toBeInstanceOf(ZodType);
    expect((sentinel as ZodType).meta()).toMatchObject({
      degraded: expect.stringContaining('channel'),
    });
  });

  it('信封面：全部 Channel 命令表项恰为 onEvent 且值为 ZodType', () => {
    for (const key of channelCommands) {
      const table = Reflect.get(channelArgs, key) as Record<string, unknown>;
      expect(Object.keys(table)).toEqual(['onEvent']);
      expect(table.onEvent).toBeInstanceOf(ZodType);
    }
  });

  it('通知渠道四命令：仅 authorize 有 onEvent 信封面，其余三命令无键', () => {
    const authorize = Reflect.get(channelArgs, 'notificationChannelAuthorize') as Record<
      string,
      unknown
    >;
    expect(Object.keys(authorize)).toEqual(['onEvent']);
    expect(authorize.onEvent).toBeInstanceOf(ZodType);

    for (const key of [
      'notificationChannelGet',
      'notificationChannelSave',
      'notificationChannelTest',
    ]) {
      expect(Object.keys(Reflect.get(channelArgs, key) as object)).toEqual([]);
    }
  });

  it('非 Channel 命令在 channelArgs 中无键（表只含 Channel 形参）', () => {
    const withChannel = commandKeys.filter(
      (key) => Object.keys(Reflect.get(channelArgs, key) as object).length > 0,
    );
    expect([...withChannel].sort()).toEqual([...channelCommands].sort());
    expect(Object.keys(Reflect.get(channelArgs, 'listChanges') as object)).toEqual([]);
    expect(Object.keys(Reflect.get(channelArgs, 'dbRecords') as object)).toEqual([]);
  });
});

// ---------------------------------------------------------------------------
// 命令调用面：`ipc` 的形参元组逐命令与 `commands` 等价（`commands.` → `ipc.` 机械
// 替换零形态漂移）。类型层的形参**名**不可得（design R-4：`Parameters<…>` 只给位置
// 元组），故名称面的逐命令判据落在 `ipc.test.ts` 的「payload 键集 == shape 键集」臂
// 与本节下方的「键数 == 形参个数」臂。
// ---------------------------------------------------------------------------

describe('命令调用面：ipc 与 commands 的形参元组逐命令 Equal', () => {
  it('逐命令 Parameters<commands[K]> 与 Parameters<ipc[K]> Equal（全命令键）', () => {
    expectTypeOf<ParamsMismatchKeys>().toEqualTypeOf<never>();
  });

  it('反例校准：ipc 侧形参元组不等于放宽的 unknown[] 形态（Equal 恒真性被排除）', () => {
    expectTypeOf<Parameters<typeof ipc.listChanges>>().not.toEqualTypeOf<unknown[]>();
    expectTypeOf<Parameters<typeof ipc.watchSubscribe>>().not.toEqualTypeOf<unknown[]>();
  });
});

// ---------------------------------------------------------------------------
// resultSchemas 类型面（逐命令全量 Equal）
// ---------------------------------------------------------------------------

describe('resultSchemas 类型面：与 bindings.ts 逐命令等价', () => {
  it('逐命令 z.infer 与 Awaited<ReturnType<typeof commands[K]>> 全量 Equal', () => {
    expectTypeOf<ResultMismatchKeys>().toEqualTypeOf<never>();
  });

  it('逐命令参数面推导为对象类型（不塌成 unknown / any）', () => {
    expectTypeOf<ArgsKeyMismatchKeys>().toEqualTypeOf<never>();
  });

  it('Option 面 ⇒ 含 | null（sessionDetail 的「未找到」）', () => {
    expectTypeOf<
      z.infer<typeof resultSchemas.sessionDetail>
    >().toEqualTypeOf<SessionSummary | null>();
  });

  it('f64 面 ⇒ number（非 bigint / 非 string）', () => {
    expectTypeOf<z.infer<typeof resultSchemas.codeStats>>().toEqualTypeOf<CodeStatsReport>();
    expectTypeOf<
      z.infer<typeof resultSchemas.codeStats>['totals']['files']
    >().toEqualTypeOf<number>();
  });

  it('整数面（i64 / u64 映射位）⇒ number，非 bigint', () => {
    expectTypeOf<
      z.infer<typeof argsSchemas.agentSessionWatch>['sinceSeq']
    >().toEqualTypeOf<number>();
    expectTypeOf<z.infer<typeof argsSchemas.agentSessions>['offset']>().toEqualTypeOf<number>();
    expectTypeOf<ArtifactEnvelopeView['version']>().toEqualTypeOf<number>();
  });

  it('字符串面 ⇒ string（ChangeList 具名 DTO 逐字段对齐）', () => {
    expectTypeOf<z.infer<typeof resultSchemas.listChanges>>().toEqualTypeOf<ChangeList>();
  });

  it('literal 枚举面 AgentEngineKind 与具名联合类型 Equal', () => {
    expectTypeOf<
      z.infer<typeof resultSchemas.saveAgentInstance>['engine']
    >().toEqualTypeOf<AgentEngineKind>();
  });

  it('literal 枚举面 AgentPermissionMode 与具名联合类型 Equal', () => {
    expectTypeOf<
      z.infer<typeof argsSchemas.agentStart>['permissionMode']
    >().toEqualTypeOf<AgentPermissionMode>();
  });

  it('literal 枚举面 AgentProviderProtocol 与具名联合类型 Equal', () => {
    expectTypeOf<
      z.infer<typeof argsSchemas.saveAgentProvider>['protocol']
    >().toEqualTypeOf<AgentProviderProtocol>();
  });

  it('Intersection 面（AgentEvent 的 flatten 变体联合）互相可赋值', () => {
    expectTypeOf<
      MutualAssignable<z.infer<typeof resultSchemas.agentSessionTranscript>, AgentEvent[]>
    >().toEqualTypeOf<true>();
    expectTypeOf<z.infer<typeof resultSchemas.agentSessionTranscript>>().not.toBeAny();
  });

  it('unknown 面（ArtifactEnvelope.payload 等 serde_json::Value 出线字段）为 unknown 且非 any', () => {
    expectTypeOf<ArtifactEnvelopeView['payload']>().toEqualTypeOf<unknown>();
    expectTypeOf<ArtifactEnvelopeView['payload']>().not.toBeAny();
    expectTypeOf<
      z.infer<typeof resultSchemas.dbRecords>['records'][0]['value']
    >().toEqualTypeOf<unknown>();
  });

  it('agentStart 结果面与 TurnSummary Equal（record 信封承载同一类型）', () => {
    expectTypeOf<z.infer<typeof resultSchemas.agentStart>>().toEqualTypeOf<TurnSummary>();
  });

  it('反例校准：去掉 nullable 的窄类型必须不等价（Equal 恒真性被排除）', () => {
    expectTypeOf<z.infer<typeof resultSchemas.sessionDetail>>().not.toEqualTypeOf<SessionSummary>();
    expectTypeOf<z.infer<typeof argsSchemas.agentStart>['sessionId']>().not.toEqualTypeOf<string>();
  });
});

// ---------------------------------------------------------------------------
// argsSchemas 类型面
// ---------------------------------------------------------------------------

describe('argsSchemas 类型面：必填键 + null 可过（未用 .optional() 放宽）', () => {
  it('Option<number> 面 ⇒ number | null 且键必填（非 Partial）', () => {
    expectTypeOf<z.infer<typeof argsSchemas.saveAgentProvider>['id']>().toEqualTypeOf<
      number | null
    >();
    expectTypeOf<z.infer<typeof argsSchemas.saveAgentProvider>>().not.toEqualTypeOf<
      Partial<z.infer<typeof argsSchemas.saveAgentProvider>>
    >();
  });

  it('Option<string> 面 ⇒ string | null（createExploreRecord 的第二形参）', () => {
    expectTypeOf<z.infer<typeof argsSchemas.createExploreRecord>['name']>().toEqualTypeOf<
      string | null
    >();
  });

  it('嵌套 strict 面在运行期拒绝多余子键（models 深层）', () => {
    const base = {
      id: null,
      name: 'prov',
      protocol: 'openai',
      baseUrl: 'https://api.example.com',
      apiKey: 'sk-1',
      tuning: {
        contextLength: null,
        maxTokens: null,
        webSearch: false,
        efforts: { high: '', low: '' },
      },
    };

    const valid = argsSchemas.saveAgentProvider.safeParse({
      ...base,
      models: { high: 'h', medium: 'm', low: 'l' },
    });
    expect(valid.success).toBe(true);

    const surplus = argsSchemas.saveAgentProvider.safeParse({
      ...base,
      models: { high: 'h', medium: 'm', low: 'l', surplus: 'x' },
    });
    expect(surplus.success).toBe(false);
  });
});

// ---------------------------------------------------------------------------
// channelArgs 类型面
// ---------------------------------------------------------------------------

describe('channelArgs 类型面：信封 T 与 bindings.ts 首参 Channel<T> 一致', () => {
  it.each([['agentStart'], ['agentSessionWatch']] as const)(
    '%s 的信封 schema 与首参 Channel<T> 的 T 等价（AgentRunMessage）',
    (key) => {
      expectTypeOf<
        MutualAssignable<z.infer<(typeof channelArgs)[typeof key]['onEvent']>, AgentRunMessage>
      >().toEqualTypeOf<true>();
      expectTypeOf<
        MutualAssignable<
          z.infer<(typeof channelArgs)[typeof key]['onEvent']>,
          ChannelPayload<Parameters<(typeof commands)[typeof key]>[0]>
        >
      >().toEqualTypeOf<true>();
    },
  );

  it.each([['changeFlowStart'], ['changeFlowWatch']] as const)(
    '%s 的信封 schema 与首参 Channel<T> 的 T Equal（RunNotice）',
    (key) => {
      expectTypeOf<
        z.infer<(typeof channelArgs)[typeof key]['onEvent']>
      >().toEqualTypeOf<RunNotice>();
      expectTypeOf<z.infer<(typeof channelArgs)[typeof key]['onEvent']>>().toEqualTypeOf<
        ChannelPayload<Parameters<(typeof commands)[typeof key]>[0]>
      >();
    },
  );

  it('watchSubscribe 的信封 schema 与首参 Channel<T> 的 T Equal（FileWatchEvent）', () => {
    expectTypeOf<
      z.infer<typeof channelArgs.watchSubscribe.onEvent>
    >().toEqualTypeOf<FileWatchEvent>();
    expectTypeOf<z.infer<typeof channelArgs.watchSubscribe.onEvent>>().toEqualTypeOf<
      ChannelPayload<Parameters<typeof commands.watchSubscribe>[0]>
    >();
  });

  it('反例校准：信封 schema 不等于整个 Channel 实例类型（只描述载荷）', () => {
    expectTypeOf<z.infer<typeof channelArgs.agentStart.onEvent>>().not.toEqualTypeOf<
      Channel<AgentRunMessage>
    >();
  });
});

// ---------------------------------------------------------------------------
// 具名类型 schema 段：递归与降级面
// ---------------------------------------------------------------------------

describe('具名类型 schema 段：递归与降级面', () => {
  it('递归类型 TreeEntry ↔ DirNode 不塌 any（getter 化后自引用可解）', () => {
    expectTypeOf<z.infer<typeof TreeEntrySchema>>().toEqualTypeOf<TreeEntry>();
    expectTypeOf<z.infer<typeof TreeEntrySchema>>().not.toBeAny();
    expectTypeOf<z.infer<typeof DirNodeSchema>>().toEqualTypeOf<DirNode>();
    expectTypeOf<z.infer<typeof DirNodeSchema>>().not.toBeAny();
  });

  it('降级面哨兵 z.infer 为 unknown（不冒充具体类型）', () => {
    expectTypeOf<z.infer<typeof argsSchemas.watchSubscribe>['onEvent']>().toEqualTypeOf<unknown>();
    expectTypeOf<z.infer<typeof argsSchemas.changeFlowStart>['onEvent']>().toEqualTypeOf<unknown>();
    expectTypeOf<z.infer<typeof argsSchemas.changeFlowWatch>['onEvent']>().toEqualTypeOf<unknown>();
  });

  it('递归 schema 在运行期可解析嵌套树（自引用初值不抛 TDZ）', () => {
    const parsed = TreeEntrySchema.safeParse({
      kind: 'dir',
      node: {
        name: 'src',
        path: '/src',
        files: 1,
        code: 10,
        comments: 2,
        blanks: 3,
        children: [
          {
            kind: 'file',
            node: { name: 'a.ts', path: '/src/a.ts', code: 10, comments: 2, blanks: 3 },
          },
        ],
      },
    });

    expect(parsed.success).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// 三新命令（change-detail-live-stdout / AC-14）：`execOutputPath` /
// `readExecCommand` / `readExecOutputDelta` 与出线 DTO `ExecOutputChunk`。
//
// 等价断言两端都在真实 import 上：类型主权端是 `bindings.ts`（`commands` 与
// `ExecOutputChunk`），schema 端是 `bindings.zod.ts`（`argsSchemas` /
// `resultSchemas`）。运行期「脏结果只上报」行经真实 `ipc` 代理（只替 `invoke`
// 进程边界），soft-report 分级与漂移聚合均为真实实现。
// ---------------------------------------------------------------------------

/** 三新命令键（登记序与 `all_commands!` 同序）。 */
const execCommandKeys = ['execOutputPath', 'readExecCommand', 'readExecOutputDelta'] as const;

/** `readExecOutputDelta` 的出线面：类型端非空臂。 */
type DeltaChunk = NonNullable<Awaited<ReturnType<typeof commands.readExecOutputDelta>>>;

/** `readExecOutputDelta` 的出线面：schema 端非空臂。 */
type DeltaSchemaChunk = NonNullable<z.infer<typeof resultSchemas.readExecOutputDelta>>;

// DEV 汇总告警的观测面静音（告警本身由 `ipc.test.ts` 断言；本节只断漂移计数）
let warnSpy: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  invokeMock.mockReset();
  resetDrift();
  warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
});

afterEach(() => {
  warnSpy.mockRestore();
});

describe('三新命令：键集与形参元组', () => {
  it('commands 含三新命令且各恰 1 次（无重复登记）', () => {
    for (const key of execCommandKeys) {
      expect(commandKeys.filter((candidate) => candidate === key)).toHaveLength(1);
    }
  });

  it.each([
    ['execOutputPath', 3],
    ['readExecCommand', 3],
    ['readExecOutputDelta', 4],
  ] as const)('%s 的形参个数与 argsSchemas 键数同为 %i', (key, arity) => {
    expect(commands[key]).toHaveLength(arity);
    expect(Object.keys((argsSchemas[key] as ZodObject).shape)).toHaveLength(arity);
  });

  it('三新命令的形参元组与三/四元字符串元组互相可赋值', () => {
    expectTypeOf<
      MutualAssignable<Parameters<typeof commands.execOutputPath>, [string, string, string]>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<Parameters<typeof commands.readExecCommand>, [string, string, string]>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<
        Parameters<typeof commands.readExecOutputDelta>,
        [string, string, string, number]
      >
    >().toEqualTypeOf<true>();
    // 反例校准：末位 `fromOffset` 不是字符串（四参形态非「四个 string」）
    expectTypeOf<
      MutualAssignable<
        Parameters<typeof commands.readExecOutputDelta>,
        [string, string, string, string]
      >
    >().toEqualTypeOf<false>();
  });

  it('三新命令的 argsSchemas 形参名逐字为 lowerCamelCase（含 fromOffset）', () => {
    expect(Object.keys((argsSchemas.execOutputPath as ZodObject).shape)).toEqual([
      'root',
      'changeName',
      'execId',
    ]);
    expect(Object.keys((argsSchemas.readExecCommand as ZodObject).shape)).toEqual([
      'root',
      'changeName',
      'execId',
    ]);
    expect(Object.keys((argsSchemas.readExecOutputDelta as ZodObject).shape)).toEqual([
      'root',
      'changeName',
      'execId',
      'fromOffset',
    ]);
  });
});

describe('ExecOutputChunk 出线形态：MutualAssignable 正反例与 nullable', () => {
  it('类型端与 schema 端互相可赋值（两端都是 { text: string; nextOffset: number }）', () => {
    expectTypeOf<MutualAssignable<DeltaChunk, DeltaSchemaChunk>>().toEqualTypeOf<true>();
    expectTypeOf<MutualAssignable<DeltaChunk, ExecOutputChunk>>().toEqualTypeOf<true>();
    expectTypeOf<MutualAssignable<DeltaSchemaChunk, ExecOutputChunk>>().toEqualTypeOf<true>();
    expectTypeOf<DeltaChunk>().not.toBeAny();
  });

  it('反例校准：异型字段形态不互相可赋值（等价断言非恒真、any 不静默通过）', () => {
    expectTypeOf<
      MutualAssignable<DeltaChunk, { text: number; nextOffset: number }>
    >().toEqualTypeOf<false>();
    expectTypeOf<
      MutualAssignable<DeltaChunk, { text: string; nextOffset: string }>
    >().toEqualTypeOf<false>();
    expectTypeOf<MutualAssignable<DeltaChunk, { text: string }>>().toEqualTypeOf<false>();
    expectTypeOf<MutualAssignable<DeltaChunk, string>>().toEqualTypeOf<false>();
  });

  it('Option 出线为 nullable：三新命令返回类型均含 | null', () => {
    expectTypeOf<Awaited<ReturnType<typeof commands.execOutputPath>>>().toEqualTypeOf<
      string | null
    >();
    expectTypeOf<Awaited<ReturnType<typeof commands.readExecCommand>>>().toEqualTypeOf<
      string | null
    >();
    expectTypeOf<
      Awaited<ReturnType<typeof commands.readExecOutputDelta>>
    >().toEqualTypeOf<ExecOutputChunk | null>();
    // 反例校准：丢掉 null 臂即不等价（nullable 未被压成非空类型）
    expectTypeOf<
      Awaited<ReturnType<typeof commands.readExecCommand>>
    >().not.toEqualTypeOf<string>();
    expectTypeOf<
      Awaited<ReturnType<typeof commands.readExecOutputDelta>>
    >().not.toEqualTypeOf<ExecOutputChunk>();
  });

  it('nextOffset 为 number（非 bigint）：类型面持衡、schema 面对 bigint 拒绝', () => {
    expectTypeOf<ExecOutputChunk['nextOffset']>().toEqualTypeOf<number>();
    expectTypeOf<DeltaSchemaChunk['nextOffset']>().toEqualTypeOf<number>();
    expectTypeOf<MutualAssignable<ExecOutputChunk['nextOffset'], bigint>>().toEqualTypeOf<false>();
    expect(
      (resultSchemas.readExecOutputDelta as ZodType).safeParse({ text: 'a', nextOffset: 7n })
        .success,
    ).toBe(false);
  });

  it('空面类型零窄化：text 接受空串、nextOffset 接受 0（空记录形态可表达）', () => {
    const emptyRun: ExecOutputChunk = { text: '', nextOffset: 0 };
    expect(emptyRun.text).toBe('');
    expect(emptyRun.nextOffset).toBe(0);
    expect(
      (resultSchemas.readExecOutputDelta as ZodType).safeParse({ text: '', nextOffset: 0 }).success,
    ).toBe(true);
  });

  it('miss 形态：schema 接受 null（Option 出线 nullable），非对象形态被拒', () => {
    const schema = resultSchemas.readExecOutputDelta as ZodType;
    expect(schema.safeParse(null).success).toBe(true);
    expect(schema.safeParse({ text: '', nextOffset: 0 }).success).toBe(true);
    expect(schema.safeParse(undefined).success).toBe(false);
    expect(schema.safeParse('text').success).toBe(false);
  });
});

describe('fromOffset 入线：必填 number（零 optional 放宽）', () => {
  const base = { root: '/ws', changeName: 'add-feature', execId: 'exec-1' };

  it('类型面：fromOffset 为必填 number（非 optional / 非 string）', () => {
    expectTypeOf<
      z.infer<typeof argsSchemas.readExecOutputDelta>['fromOffset']
    >().toEqualTypeOf<number>();
    expectTypeOf<z.infer<typeof argsSchemas.readExecOutputDelta>>().not.toEqualTypeOf<
      Partial<z.infer<typeof argsSchemas.readExecOutputDelta>>
    >();
    expectTypeOf<
      MutualAssignable<
        z.infer<typeof argsSchemas.readExecOutputDelta>['fromOffset'],
        number | undefined
      >
    >().toEqualTypeOf<false>();
  });

  it.each([
    ['四参齐全（0）', { ...base, fromOffset: 0 }, true],
    ['四参齐全（极大值）', { ...base, fromOffset: Number.MAX_SAFE_INTEGER }, true],
    ['缺 fromOffset', base, false],
    ['fromOffset 为字符串', { ...base, fromOffset: '0' }, false],
    ['多余键', { ...base, fromOffset: 0, surplus: 1 }, false],
  ] as const)('运行期 schema 面：%s → success=%s', (_label, payload, expected) => {
    expect((argsSchemas.readExecOutputDelta as ZodType).safeParse(payload).success).toBe(expected);
  });
});

describe('三新命令结果面：脏结果只 soft-report 恰 1 条漂移', () => {
  const args = ['/ws', 'add-feature', 'exec-1', 0] as const;

  it('合法结果 → 零漂移、原引用透传', async () => {
    const clean: ExecOutputChunk = { text: 'ok\n', nextOffset: 3 };
    invokeMock.mockResolvedValue(clean);

    const result = await ipc.readExecOutputDelta(...args);

    expect(result).toBe(clean);
    expect(driftCount()).toBe(0);
  });

  it('null（miss）→ 零漂移（Option 出线 nullable 合法形态）', async () => {
    invokeMock.mockResolvedValue(null);

    const result = await ipc.readExecOutputDelta(...args);

    expect(result).toBeNull();
    expect(driftCount()).toBe(0);
  });

  it.each([
    ['text 给数字', { text: 42, nextOffset: 7 }],
    ['缺 nextOffset', { text: 'a' }],
  ] as const)('脏结果（%s）→ 恰 1 条漂移、原值透传不 throw', async (_label, dirty) => {
    invokeMock.mockResolvedValue(dirty);

    const result = await ipc.readExecOutputDelta(...args);

    expect(result).toBe(dirty);
    expect(driftCount()).toBe(1);
  });

  it('同一命令两次脏结果 → 仍 1 条去重键（count 累计不膨胀）', async () => {
    invokeMock.mockResolvedValue({ text: 42, nextOffset: 7 });

    await ipc.readExecOutputDelta(...args);
    await ipc.readExecOutputDelta(...args);

    expect(driftCount()).toBe(1);
  });

  it('execOutputPath / readExecCommand 的脏结果同样恰 1 条漂移', async () => {
    invokeMock.mockResolvedValue(42);
    expect(await ipc.execOutputPath('/ws', 'add-feature', 'exec-1')).toBe(42);
    expect(driftCount()).toBe(1);

    resetDrift();
    invokeMock.mockResolvedValue(42);
    expect(await ipc.readExecCommand('/ws', 'add-feature', 'exec-1')).toBe(42);
    expect(driftCount()).toBe(1);
  });
});

// ---------------------------------------------------------------------------
// 通用读命令（`readFile`）的类型面：形参三元组（path / offset / limit）与
// `FileSlice | null` 结果类型逐字持衡；退役命令（`readExecOutput` / `readExplore`
// / `archiReadDoc`）已不在 `commands` 面（键集由上方 `commandKeys` 全量断言覆盖）。
// ---------------------------------------------------------------------------

describe('通用读命令：readFile 类型面与空态可分辨', () => {
  it('正向：形参元组与返回类型逐字相等（`[string, number | null, number | null]` / `FileSlice | null`）', () => {
    expectTypeOf<
      MutualAssignable<Parameters<typeof commands.readFile>, [string, number | null, number | null]>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<Awaited<ReturnType<typeof commands.readFile>>, FileSlice | null>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<z.infer<typeof resultSchemas.readFile>, FileSlice | null>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<
        z.infer<typeof argsSchemas.readFile>,
        { path: string; offset: number | null; limit: number | null }
      >
    >().toEqualTypeOf<true>();
    expect(Object.keys((argsSchemas.readFile as ZodObject).shape)).toEqual([
      'path',
      'offset',
      'limit',
    ]);
  });

  it('异常：反例校准 —— 丢掉 `| null` 或改宽形参元组即判不等价（断言非恒真）', () => {
    expectTypeOf<
      MutualAssignable<Awaited<ReturnType<typeof commands.readFile>>, FileSlice>
    >().toEqualTypeOf<false>();
    expectTypeOf<
      MutualAssignable<Parameters<typeof commands.readFile>, [string]>
    >().toEqualTypeOf<false>();
    expectTypeOf<
      MutualAssignable<Parameters<typeof commands.readFile>, [string, number, number]>
    >().toEqualTypeOf<false>();
  });

  it('边界：空态（null）与脏结果在运行期可分辨（null 合法零漂移，异型 soft-report 原值透传）', async () => {
    invokeMock.mockResolvedValue(null);
    expect(await ipc.readFile('/ws/a.md', null, null)).toBeNull();
    expect(driftCount()).toBe(0);

    // 非 FileSlice / null 的脏结果只 soft-report，原值透传不 throw
    invokeMock.mockResolvedValue(42);
    expect(await ipc.readFile('/ws/a.md', null, null)).toBe(42);
    expect(driftCount()).toBe(1);

    // schema 面：null 合法、异型被拒
    const schema = resultSchemas.readFile as ZodType;
    expect(schema.safeParse(null).success).toBe(true);
    expect(schema.safeParse(42).success).toBe(false);
    // 游标与 stat 数值字段的 number 口径
    expectTypeOf<NonNullable<FileSlice>['nextOffset']>().toEqualTypeOf<number>();
    expectTypeOf<NonNullable<FileSlice>['stat']['size']>().toEqualTypeOf<number>();
  });
});

// ---------------------------------------------------------------------------
// `ArchiElement.entry` 出线形态（模型 `entry` 指针的投影拷贝）
//
// 类型主权在 `bindings.ts`（生成物），schema 与类型同源由本组逐面钉住：键存在、
// 类型为 `string | null`、两态均可解析、`strictObject` 的严格性不因新增字段放宽。
// ---------------------------------------------------------------------------

/** 一份最小的合法 `ArchiElement`（`entry` 由各用例按需覆盖）。 */
function archiElement(overrides: Partial<ArchiElement> = {}): ArchiElement {
  return {
    fqn: 'App.Auth',
    kind: 'composite',
    path: ['packages/desktop/src/auth'],
    summary: null,
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 1,
    mark: 'none',
    api: null,
    entry: null,
    doc: null,
    ...overrides,
  };
}

describe('ArchiElement.entry 出线形态', () => {
  it('类型面：entry 为 string | null（类型与 schema 两端同源）', () => {
    expectTypeOf<ArchiElement['entry']>().toEqualTypeOf<string | null>();
    expectTypeOf<z.infer<typeof ArchiElementSchema>['entry']>().toEqualTypeOf<string | null>();
    expectTypeOf<
      MutualAssignable<ArchiElement, z.infer<typeof ArchiElementSchema>>
    >().toEqualTypeOf<true>();
  });

  it('schema 面：shape 含 entry 键且两态（null / repo 相对串）均可解析', () => {
    expect(Object.keys(ArchiElementSchema.shape)).toContain('entry');

    for (const entry of [null, 'packages/desktop/src-tauri/src/lib.rs']) {
      const parsed = ArchiElementSchema.parse(archiElement({ entry }));
      expect(parsed.entry).toBe(entry);
    }
  });

  it('schema 单实例：Graph 的 elements 与 ModuleDetail 的 element 引用同一个 ArchiElementSchema', () => {
    expect(ArchiGraphSchema.shape.elements.element).toBe(ArchiElementSchema);
    expect(ArchiModuleDetailSchema.shape.element).toBe(ArchiElementSchema);
    expect(ArchiModulePageSchema.shape.detail).toBe(ArchiModuleDetailSchema);
  });

  it('语料面：ArchiRollupGroup 五字段可解析，缺字段 / 异型 / 多余键被拒', () => {
    const group = {
      target: 'App.Billing',
      description: '[App.Auth -> App.Billing]\n 认证调用计费\n',
      apis: ['alpha'],
      types: ['Token'],
      edges: [{ from: 'App.Auth', to: 'App.Billing' }],
    };
    expect(Object.keys(ArchiRollupGroupSchema.shape)).toEqual([
      'target',
      'description',
      'apis',
      'types',
      'edges',
    ]);
    expect(ArchiRollupGroupSchema.parse(group)).toEqual(group);
    for (const bad of [
      null,
      {},
      { ...group, edges: [{ from: 'App.Auth' }] },
      { ...group, apis: 'alpha' },
      { ...group, extra: 1 },
    ]) {
      expect(ArchiRollupGroupSchema.safeParse(bad).success).toBe(false);
    }
  });

  it('返回页三段嵌套：顶键恰 detail / slice / rollup，`slice` / `rollup` 为内联形状', () => {
    expect(Object.keys(ArchiModulePageSchema.shape)).toEqual(['detail', 'slice', 'rollup']);
    const page = ArchiModulePageSchema.shape;
    expect(Object.keys(page.slice.shape)).toEqual(['elements', 'relations']);
    expect(page.slice.shape.elements.element).toBe(ArchiElementSchema);
    expect(Object.keys(page.rollup.shape)).toEqual(['outgoing', 'incoming']);
    expect(page.rollup.shape.outgoing.element).toBe(ArchiRollupGroupSchema);
  });

  it('严格性：缺 entry 键与多余字段（entryPath）都被 strictObject 拒', () => {
    const { entry, ...withoutEntry } = archiElement();
    expect(entry).toBeNull();
    expect(ArchiElementSchema.safeParse(withoutEntry).success).toBe(false);
    expect(
      ArchiElementSchema.safeParse({ ...archiElement(), entryPath: 'src/lib.rs' }).success,
    ).toBe(false);
    // 多余键的反例只针对新增字段面：合法对象仍可解析
    expect(ArchiElementSchema.safeParse(archiElement()).success).toBe(true);
  });
});

describe('doc 单值面的产物词面', () => {
  it('应在 bindings.ts 里零 `docs` 词、单值 `doc` 在 ArchiModuleDetail 内', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    expect(source).not.toContain('docs');
    const detail = source.slice(source.indexOf('export type ArchiModuleDetail'));
    const section = detail.slice(0, detail.indexOf('\nexport '));
    expect(section).toContain('doc: string | null');
    expect(section).not.toContain('warnings');
  });

  it('应在 zod 产物里同名换面（ArchiModuleDetail 无 docs / warnings 键）', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.zod.ts'), 'utf8');
    expect(source).not.toContain('docs:');
    expect(source).not.toContain('warnings:');
  });
});

// ---------------------------------------------------------------------------
// 词汇三值化与入口投影的 schema 面（`bindings.zod.ts` 与 `bindings.ts` 同源）
//
// 三组断言各守一面：`ElementKind` 封闭三值（`domain` 退役）、`ArchiResolvedEntry`
// 三字段投影（`absence` 两值 + `null`，`via` 退役）、`ArchiInterfaceAsset.categories`
// 的 `Record<string, number>` 面。类型主权仍在 `bindings.ts`。
// ---------------------------------------------------------------------------

/** 一份最小的合法 `ArchiResolvedEntry`（三字段恒在场，`null` 不省键）。 */
function resolvedEntry(
  overrides: Partial<z.infer<typeof ArchiResolvedEntrySchema>> = {},
): z.infer<typeof ArchiResolvedEntrySchema> {
  return { path: null, absence: null, problem: null, ...overrides };
}

/** 一份最小的合法 `ArchiInterfaceAsset`（`present = false` 的三数组空形态）。 */
function interfaceAsset(
  overrides: Partial<z.infer<typeof ArchiInterfaceAssetSchema>> = {},
): z.infer<typeof ArchiInterfaceAssetSchema> {
  return {
    path: null,
    present: false,
    bytes: 0,
    ops: [],
    classes: [],
    types: [],
    reexports: [],
    abstract: '',
    reexportedAs: [],
    ...overrides,
  };
}

describe('ElementKind 封闭三值', () => {
  it('类型面：schema 推导与 bindings.ts 的 union 同源', () => {
    expectTypeOf<z.infer<typeof ElementKindSchema>>().toEqualTypeOf<ElementKind>();
  });

  it.each(['package', 'module', 'composite'] as const)('schema 面：接受合法词 %s', (kind) => {
    expect(ElementKindSchema.parse(kind)).toBe(kind);
    expect(ElementKindSchema.safeParse(kind).success).toBe(true);
  });

  it('异常：拒绝 `domain`，合法值清单仍只在生成 schema 一份', () => {
    expect(ElementKindSchema.safeParse('domain').success).toBe(false);
    expect(ElementKindSchema.safeParse('Domain').success).toBe(false);
    expect(ElementKindSchema.safeParse('').success).toBe(false);

    // zod 的错误措辞随版本漂移，故合法值清单的判据取生成 schema 文本本身
    const source = readFileSync(resolve('src/types/generated/bindings.zod.ts'), 'utf8');
    const fromDeclaration = source.slice(source.indexOf('export const ElementKindSchema'));
    const declaration = fromDeclaration.slice(0, fromDeclaration.indexOf('\n'));
    for (const kind of ['package', 'module', 'composite']) {
      expect(declaration, `合法值清单含 ${kind}`).toContain(`z.literal("${kind}")`);
    }
    expect(declaration).not.toContain('domain');
  });
});

describe('ArchiResolvedEntry 三字段投影', () => {
  it('应三字段恒在场且键序为定义序（`null` 不省键）', () => {
    expectTypeOf<
      MutualAssignable<z.infer<typeof ArchiResolvedEntrySchema>, ArchiResolvedEntry>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<z.infer<typeof ArchiResolvedEntrySchema>['absence'], EntryAbsence | null>
    >().toEqualTypeOf<true>();
    expect(Object.keys(ArchiResolvedEntrySchema.shape)).toEqual(['path', 'absence', 'problem']);
    const entry = resolvedEntry({ path: 'crates/x/src/lib.rs' });
    expect(ArchiResolvedEntrySchema.parse(entry)).toEqual(entry);
  });

  it.each([
    ['undeclared', 'undeclared'],
    ['disabled', 'disabled'],
    ['null', null],
  ] as const)('边界：absence 接受 %s', (_label, absence) => {
    expect(ArchiResolvedEntrySchema.parse(resolvedEntry({ absence })).absence).toBe(absence);
  });

  it('异常：absence 词外值逐个拒绝（含 `via` 退役词与大小写变体）', () => {
    for (const bad of ['via', 'explicit', 'convention', 'UNDECLARED', 'none', '']) {
      expect(
        ArchiResolvedEntrySchema.safeParse({ ...resolvedEntry(), absence: bad }).success,
        `absence = ${JSON.stringify(bad)} 应被拒`,
      ).toBe(false);
    }
  });

  it('异常：缺任一字段与多余 `via` 键都被 strictObject 拒', () => {
    const entry = { path: 'crates/x/src/lib.rs', absence: null, problem: null };
    for (const key of ['path', 'absence', 'problem'] as const) {
      const without: Record<string, unknown> = { ...entry };
      delete without[key];
      expect(ArchiResolvedEntrySchema.safeParse(without).success, `缺 ${key} 应被拒`).toBe(false);
    }
    expect(ArchiResolvedEntrySchema.safeParse({ ...entry, via: 'explicit' }).success).toBe(false);
  });
});

// ---------------------------------------------------------------------------
// 本变更：`sessionToolSurface` 的契约面（AC-8：`SessionToolInfo` 出线类型 + 三表
// 表项；`ResultMismatchKeys` / `ParamsMismatchKeys` / `ArgsKeyMismatchKeys` 遍历
// `Object.keys(commands)`，新命令自动纳入断言面）
// ---------------------------------------------------------------------------

describe('sessionToolSurface：工具面单查命令的契约面', () => {
  it('SessionToolInfo.parameters 出线为 unknown（不是 any）', () => {
    expectTypeOf<SessionToolInfo['parameters']>().toEqualTypeOf<unknown>();
    expectTypeOf<SessionToolInfo['parameters']>().not.toBeAny();
  });

  it('resultSchemas.sessionToolSurface 推导为 SessionToolInfo[]', () => {
    expectTypeOf<z.infer<typeof resultSchemas.sessionToolSurface>>().toEqualTypeOf<
      SessionToolInfo[]
    >();
  });

  it('argsSchemas.sessionToolSurface 形参键为 root / sessionId 且均为 string', () => {
    const schema = argsSchemas.sessionToolSurface as ZodObject;
    expect(Object.keys(schema.shape)).toEqual(['root', 'sessionId']);
    expectTypeOf<z.infer<typeof argsSchemas.sessionToolSurface>>().toEqualTypeOf<{
      root: string;
      sessionId: string;
    }>();
    expect(schema.safeParse({ root: 'C:\\ws', sessionId: 'ses-1' }).success).toBe(true);
    expect(schema.safeParse({ root: 1, sessionId: 'ses-1' }).success).toBe(false);
  });

  it('三表表项与 commands 键集一致且新命令无 Channel 形参', () => {
    expect(Object.keys(argsSchemas)).toEqual(Object.keys(commands));
    expect(Object.keys(resultSchemas)).toEqual(Object.keys(commands));
    expect(Object.keys(channelArgs)).toEqual(Object.keys(commands));
    expect(Object.keys(Reflect.get(channelArgs, 'sessionToolSurface') as object)).toEqual([]);
    expect(argsSchemas.sessionToolSurface).toBeInstanceOf(ZodObject);
    expect(resultSchemas.sessionToolSurface).toBeInstanceOf(ZodType);
  });
});

// ---------------------------------------------------------------------------
// 本变更：`ArchiReexportAlias` 新出线类型与 `ArchiInterfaceAsset.reexportedAs`
// 字段（生成物观察面；AC-8）
// ---------------------------------------------------------------------------

describe('ArchiReexportAlias 与 ArchiInterfaceAsset.reexportedAs', () => {
  it('bindings.ts 应含 ArchiReexportAlias 三字段与 reexportedAs 字段（序在 abstract 之后）', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    const aliasStart = source.indexOf('export type ArchiReexportAlias = {');
    expect(aliasStart).toBeGreaterThan(-1);
    const aliasBody = source.slice(aliasStart, source.indexOf('\n};', aliasStart));
    for (const field of ['name: string', 'element: string', 'alias: string']) {
      expect(aliasBody, `ArchiReexportAlias 含 ${field}`).toContain(field);
    }

    const interfaceStart = source.indexOf('export type ArchiInterfaceAsset = {');
    const interfaceBody = source.slice(interfaceStart, source.indexOf('\n};', interfaceStart));
    expect(interfaceBody).toContain('reexportedAs: ArchiReexportAlias[]');
    expect(interfaceBody.indexOf('reexportedAs: ArchiReexportAlias[]')).toBeGreaterThan(
      interfaceBody.indexOf('abstract: string'),
    );
    for (const field of [
      'path: string | null',
      'present: boolean',
      'bytes: number',
      'ops: string[]',
      'classes: string[]',
      'types: string[]',
      'reexports: string[]',
      'abstract: string',
    ]) {
      expect(interfaceBody, `既有九字段逐字不变：${field}`).toContain(field);
    }
  });

  it('类型面：schema 推导与 bindings.ts 互恰可赋值（字段必填）', () => {
    expectTypeOf<
      MutualAssignable<z.infer<typeof ArchiInterfaceAssetSchema>, ArchiInterfaceAsset>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<z.infer<typeof ArchiReexportAliasSchema>, ArchiReexportAlias>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<z.infer<typeof ArchiReexportAliasSchema>, { name: string; element: string }>
    >().toEqualTypeOf<false>();
  });

  it('ArchiReexportAliasSchema 应三字段齐备且拒绝缺字段 / 多余字段 / 非 string', () => {
    expect(Object.keys(ArchiReexportAliasSchema.shape)).toEqual(['name', 'element', 'alias']);
    const alias = {
      name: 'validate',
      element: 'Backend.Core.Orchestration',
      alias: 'ask_validate',
    };
    expect(ArchiReexportAliasSchema.parse(alias)).toEqual(alias);
    for (const bad of [
      { name: 'x', element: 'y' },
      { ...alias, extra: 1 },
      { ...alias, name: 1 },
      { ...alias, alias: null },
    ]) {
      expect(
        ArchiReexportAliasSchema.safeParse(bad).success,
        `ArchiReexportAlias = ${JSON.stringify(bad)} 应被拒`,
      ).toBe(false);
    }
  });

  it('reexportedAs 字段面：空数组与多元素合法，缺键 / 非数组 / 元素缺字段 / 元素多余字段 / 非 string 均被拒', () => {
    expect(ArchiInterfaceAssetSchema.parse(interfaceAsset()).reexportedAs).toEqual([]);
    const aliases = [
      { name: 'validate', element: 'Backend.Core.Orchestration', alias: 'ask_validate' },
    ];
    expect(
      ArchiInterfaceAssetSchema.parse(interfaceAsset({ reexportedAs: aliases })).reexportedAs,
    ).toEqual(aliases);

    const withoutField: Record<string, unknown> = { ...interfaceAsset() };
    delete withoutField.reexportedAs;
    expect(ArchiInterfaceAssetSchema.safeParse(withoutField).success).toBe(false);

    for (const bad of [
      null,
      {},
      'x',
      [{ name: 'validate' }],
      [{ ...aliases[0]!, extra: 1 }],
      [{ ...aliases[0]!, alias: 1 }],
    ]) {
      expect(
        ArchiInterfaceAssetSchema.safeParse({ ...interfaceAsset(), reexportedAs: bad }).success,
        `reexportedAs = ${JSON.stringify(bad)} 应被拒`,
      ).toBe(false);
    }
  });

  it('resultSchemas 可达链应含 reexportedAs 字段 schema', () => {
    // `resultSchemas.archiModule` 是 `z.lazy(() => ArchiModuleDetailSchema)`：惰性包装自身
    // 没有 `shape`，先解包再顺着 `assets` → `interface` 取字段面
    const unwrapLazy = (schema: unknown): unknown => {
      let current = schema;
      while (current instanceof ZodLazy) {
        current = current.unwrap();
      }
      return current;
    };
    const pageShape = (
      unwrapLazy(resultSchemas.archiModule) as unknown as { shape: Record<string, unknown> }
    ).shape;
    expect(Object.keys(pageShape)).toEqual(['detail', 'slice', 'rollup']);
    const moduleDetailShape = (pageShape.detail as unknown as { shape: Record<string, unknown> })
      .shape;
    const assetSetShape = (
      moduleDetailShape.assets as unknown as { shape: Record<string, unknown> }
    ).shape;
    const interfaceShape = (
      assetSetShape.interface as unknown as { shape: Record<string, unknown> }
    ).shape;
    expect(Object.keys(interfaceShape)).toContain('reexportedAs');
    expect(Object.keys(interfaceShape)).not.toContain('categories');
    expect(Object.keys(interfaceShape)).toHaveLength(9);
  });

  it('既有导出面零变化：命令清单与三表键集不因新类型新增命令', () => {
    expect(Object.keys(resultSchemas)).toEqual(Object.keys(commands));
    expect(Object.keys(commands)).not.toContain('archiReexportAlias');
    expect(readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8')).toContain(
      'This file has been generated by Tauri Specta',
    );
  });
});

// ---------------------------------------------------------------------------
// 本变更：`archi_module` 返回页（`ArchiModulePage` / `ArchiRollupGroup`）与
// `archiRelation` / `ArchiRelationDetail` 退役（生成物观察面；AC-5 / AC-6）
// ---------------------------------------------------------------------------

/** 一份最小的合法 `ArchiModuleDetail`（十字段齐备；三路径全 null、三资产均不在盘）。 */
function moduleDetail(overrides: Partial<ArchiModuleDetail> = {}): ArchiModuleDetail {
  return {
    element: archiElement(),
    dependsOn: [],
    dependedBy: [],
    children: [],
    doc: null,
    api: { contractPath: null, apiPath: null },
    resolvedEntry: resolvedEntry(),
    fileHash: `sha256:${'0'.repeat(64)}`,
    assets: {
      topology: {
        file: '.dev-team/architecture/graph/model/01-core.toml',
        line: 1,
        out: 0,
        in: 0,
      },
      interface: interfaceAsset(),
      doc: { path: null, present: false, bytes: 0, lines: 0, headings: [] },
    },
    reading: 'none',
    ...overrides,
  };
}

/** 一份最小的合法 `ArchiRollupGroup`（五字段齐备，`edges` 项内联 `{from, to}`）。 */
function rollupGroup(overrides: Partial<ArchiRollupGroup> = {}): ArchiRollupGroup {
  return {
    target: 'App.Billing',
    description: '[App.Auth -> App.Billing]\n 认证调用计费\n',
    apis: ['alpha'],
    types: ['Token'],
    edges: [{ from: 'App.Auth', to: 'App.Billing' }],
    ...overrides,
  };
}

/** 解包 `z.lazy(...)` 壳（`resultSchemas.archiModule` 惰性包装自身没有 `shape`）。 */
function unwrapLazySchema(schema: unknown): unknown {
  let current = schema;
  while (current instanceof ZodLazy) {
    current = current.unwrap();
  }
  return current;
}

describe('ArchiModulePage / ArchiRollupGroup 与关系详情退役（生成物观察面）', () => {
  it('bindings.ts 应含 ArchiModulePage 三段嵌套声明且零 counts / truncated 键', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    const pageStart = source.indexOf('export type ArchiModulePage = {');
    expect(pageStart).toBeGreaterThan(-1);
    const pageBody = source.slice(pageStart, source.indexOf('\n};', pageStart));
    expect(pageBody).toContain('detail: ArchiModuleDetail,');
    // 嵌套不平铺：`slice` / `rollup` 为内联对象块
    expect(pageBody).toContain('slice: {');
    expect(pageBody).toContain('elements: ArchiElement[],');
    expect(pageBody).toContain('relations: ArchiRelation[],');
    expect(pageBody).toContain('rollup: {');
    expect(pageBody).toContain('outgoing: ArchiRollupGroup[],');
    expect(pageBody).toContain('incoming: ArchiRollupGroup[],');
    expect(pageBody).not.toContain('counts');
    expect(pageBody).not.toContain('truncated');
  });

  it('bindings.ts 应含 ArchiRollupGroup 五字段声明且 edges 项内联 {from, to}', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    const groupStart = source.indexOf('export type ArchiRollupGroup = {');
    expect(groupStart).toBeGreaterThan(-1);
    const groupBody = source.slice(groupStart, source.indexOf('\n};', groupStart));
    for (const field of [
      'target: string,',
      'description: string,',
      'apis: string[],',
      'types: string[],',
    ]) {
      expect(groupBody, `ArchiRollupGroup 含字段 ${field}`).toContain(field);
    }
    expect(groupBody).toContain('edges: {');
    expect(groupBody).toContain('from: string,');
    expect(groupBody).toContain('to: string,');
  });

  it('bindings.ts 包装面：archiModule 返回 ArchiModulePage，退役名（archiRelation / archi_relation / ArchiRelationDetail）零命中', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    expect(source).toContain(
      'archiModule: (root: string, element: string) => __TAURI_INVOKE<ArchiModulePage>("archi_module", { root, element })',
    );
    for (const retired of ['archiRelation', 'archi_relation', 'ArchiRelationDetail']) {
      expect(source, `bindings.ts 零命中退役名 ${retired}`).not.toContain(retired);
    }
  });

  it('bindings.zod.ts schema 面：新 schema 在场、退役 schema 与两表表项零命中、degraded 标记面零新增', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.zod.ts'), 'utf8');
    expect(source).toContain('export const ArchiModulePageSchema = ');
    expect(source).toContain('export const ArchiRollupGroupSchema = ');
    for (const retired of [
      'archiRelation',
      'archi_relation',
      'ArchiRelationDetail',
      'ArchiRelationDetailSchema',
    ]) {
      expect(source, `bindings.zod.ts 零命中退役名 ${retired}`).not.toContain(retired);
    }
    // `degraded(...)` 标记面恰 10 处（全部为 Channel 形参位）
    expect(source.match(/degraded\(/g) ?? []).toHaveLength(10);
    // 两表键集随命令面收缩（无退役命令表项）
    expect(Object.keys(resultSchemas)).not.toContain('archiRelation');
    expect(Object.keys(argsSchemas)).not.toContain('archiRelation');
    expect(Object.keys(resultSchemas)).toEqual(Object.keys(commands));
    expect(Object.keys(argsSchemas)).toEqual(Object.keys(commands));
  });

  it('resultSchemas.archiModule 解包后顶键恰 detail / slice / rollup 且三段形状同源', () => {
    const pageShape = (
      unwrapLazySchema(resultSchemas.archiModule) as unknown as {
        shape: Record<string, unknown>;
      }
    ).shape;
    expect(Object.keys(pageShape)).toEqual(['detail', 'slice', 'rollup']);
    expect(pageShape.detail).toBe(ArchiModuleDetailSchema);
    const sliceShape = (pageShape.slice as unknown as { shape: Record<string, unknown> }).shape;
    expect(Object.keys(sliceShape)).toEqual(['elements', 'relations']);
    const rollupShape = (pageShape.rollup as unknown as { shape: Record<string, unknown> }).shape;
    expect(Object.keys(rollupShape)).toEqual(['outgoing', 'incoming']);
    expect((rollupShape.outgoing as unknown as { element: unknown }).element).toBe(
      ArchiRollupGroupSchema,
    );
    expect((rollupShape.incoming as unknown as { element: unknown }).element).toBe(
      ArchiRollupGroupSchema,
    );
  });

  it('运行期解析：最小合法页通过，缺 detail / 多 counts / 多 truncated 被 strictObject 拒', () => {
    const page: ArchiModulePage = {
      detail: moduleDetail(),
      slice: { elements: [], relations: [] },
      rollup: { outgoing: [rollupGroup()], incoming: [] },
    };
    expect(ArchiModulePageSchema.parse(page)).toEqual(page);

    const { detail, ...withoutDetail } = page;
    expect(detail.element.fqn).toBe('App.Auth');
    expect(ArchiModulePageSchema.safeParse(withoutDetail).success).toBe(false);
    expect(ArchiModulePageSchema.safeParse({ ...page, counts: { nodes: 1 } }).success).toBe(false);
    expect(ArchiModulePageSchema.safeParse({ ...page, truncated: false }).success).toBe(false);
  });

  it('ArchiRollupGroupSchema 五键必填且 edges 项 {from, to} 严格', () => {
    const group = rollupGroup();
    expect(Object.keys(ArchiRollupGroupSchema.shape)).toEqual([
      'target',
      'description',
      'apis',
      'types',
      'edges',
    ]);
    expect(ArchiRollupGroupSchema.parse(group)).toEqual(group);
    for (const bad of [
      { ...group, edges: [{ from: 'App.Auth', to: 'App.Billing', extra: 1 }] },
      { ...group, edges: [{ to: 'App.Billing' }] },
      { ...group, edges: null },
    ]) {
      expect(
        ArchiRollupGroupSchema.safeParse(bad).success,
        `ArchiRollupGroup = ${JSON.stringify(bad)} 应被拒`,
      ).toBe(false);
    }
  });

  it('类型面：schema 推导与 bindings.ts 互相可赋值（嵌套页 + 汇总组）', () => {
    expectTypeOf<
      MutualAssignable<ArchiModulePage, z.infer<typeof ArchiModulePageSchema>>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<ArchiRollupGroup, z.infer<typeof ArchiRollupGroupSchema>>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<z.infer<typeof ArchiModulePageSchema>, { detail: ArchiModuleDetail }>
    >().toEqualTypeOf<false>();
    expectTypeOf<MutualAssignable<ArchiModulePage, { counts: unknown }>>().toEqualTypeOf<false>();
  });
});

// ---------------------------------------------------------------------------
// 本变更：协议载体换面（bindings.ts / bindings.zod.ts 观察面）——`archiApiFormat`
// 进场、`archiApiCheck` 三键、`ArchiApiRef` 两字段、`api` 可空串、12 值判据词
// ---------------------------------------------------------------------------

/** 一份最小的合法 `ArchiApiCheck`（三键；两列各一条）。 */
function apiCheckPayload(overrides: Partial<ArchiApiCheck> = {}): ArchiApiCheck {
  return {
    meta: { toolVersion: '0.9.0', commonDigest: `sha256:${'a'.repeat(64)}` },
    unformatted: ['crates/core/archi/src/lib.i.rs'],
    orphaned: ['crates/loose/ghost.i.ts'],
    ...overrides,
  };
}

const API_FINDING_KINDS = [
  'apiEntryMissing',
  'apiUnfulfilled',
  'apiUndeclared',
  'apiUnexpected',
  'apiShadowing',
  'apiNestedCrossCrate',
  'apiRelationMismatch',
  'docMissing',
  'apiMissing',
  'protocolForeignDep',
  'protocolUndeclaredDep',
  'protocolUnlinked',
] as const;

describe('bindings.ts 命令与 DTO 换面（生成物观察面）', () => {
  it('archiApiFormat 包装进场、archiApiGenerate 零命中', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    expect(source).toContain(
      'archiApiFormat: (root: string) => __TAURI_INVOKE<ArchiApiWriteOutcome>("archi_api_format", { root })',
    );
    for (const retired of ['archiApiGenerate', 'archi_api_generate']) {
      expect(source, `bindings.ts 零 ${retired}`).not.toContain(retired);
    }
    expect(Object.keys(commands)).toContain('archiApiFormat');
    expect(Object.keys(commands)).not.toContain('archiApiGenerate');
  });

  it('ArchiElement.api 为可空字符串（三态），ArchiInterfaceAsset 无 categories', () => {
    const source = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    const elementStart = source.indexOf('export type ArchiElement = {');
    expect(elementStart).toBeGreaterThan(-1);
    const elementBody = source.slice(elementStart, source.indexOf('\n};', elementStart));
    expect(elementBody).toContain('api: string | null');

    const assetStart = source.indexOf('export type ArchiInterfaceAsset = {');
    expect(assetStart).toBeGreaterThan(-1);
    const assetBody = source.slice(assetStart, source.indexOf('\n};', assetStart));
    expect(assetBody).not.toContain('categories');
    expect(assetBody).toContain('reexportedAs: ArchiReexportAlias[]');
  });

  it('ArchiApiCheck 三键 / ArchiApiRef 两字段：类型与 schema 同源', () => {
    expectTypeOf<
      MutualAssignable<ArchiApiCheck, z.infer<typeof ArchiApiCheckSchema>>
    >().toEqualTypeOf<true>();
    expectTypeOf<
      MutualAssignable<ArchiApiRef, z.infer<typeof ArchiApiRefSchema>>
    >().toEqualTypeOf<true>();
    expectTypeOf<ArchiApiMeta>().toEqualTypeOf<{ toolVersion: string; commonDigest: string }>();
    expect(Object.keys(ArchiApiCheckSchema.shape)).toEqual(['meta', 'unformatted', 'orphaned']);
    expect(Object.keys(ArchiApiRefSchema.shape)).toEqual(['contractPath', 'apiPath']);

    for (const payload of [apiCheckPayload(), apiCheckPayload({ unformatted: [], orphaned: [] })]) {
      expect(ArchiApiCheckSchema.parse(payload)).toEqual(payload);
    }
    for (const ref of [
      { contractPath: null, apiPath: null },
      {
        contractPath: '.dev-team/architecture/models/App/Auth.md',
        apiPath: 'src/auth/src/lib.i.rs',
      },
    ]) {
      expect(ArchiApiRefSchema.parse(ref)).toEqual(ref);
    }
  });

  it('ArchiElement.api 三态 schema：null / "none" / 路径均过，异型被拒', () => {
    for (const api of [null, 'none', 'src/auth/src/lib.i.rs']) {
      expect(ArchiElementSchema.parse(archiElement({ api })).api).toBe(api);
    }
    expect(ArchiElementSchema.safeParse({ ...archiElement(), api: 1 }).success).toBe(false);
  });

  it('ArchiApiFindingKind 恰 12 值，旧两值零命中', () => {
    const zodSource = readFileSync(resolve('src/types/generated/bindings.zod.ts'), 'utf8');
    const marker = 'export const ArchiApiFindingKindSchema = z.union([';
    const start = zodSource.indexOf(marker);
    expect(start).toBeGreaterThan(-1);
    const block = zodSource.slice(start, zodSource.indexOf(']);', start));
    const literals = [...block.matchAll(/z\.literal\("([^"]+)"\)/g)].map((match) => match[1]!);
    expect(literals).toEqual([...API_FINDING_KINDS]);
    expectTypeOf<z.infer<typeof ArchiApiFindingKindSchema>>().toEqualTypeOf<ArchiApiFindingKind>();
    expectTypeOf<ArchiApiFindingKind>().toEqualTypeOf<(typeof API_FINDING_KINDS)[number]>();

    const typesSource = readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8');
    for (const kind of API_FINDING_KINDS) {
      expect(typesSource, `bindings.ts 含判据值 ${kind}`).toContain(`"${kind}"`);
    }
    for (const retired of ['apiConstructorDeclared', 'apiRefMissing', 'schemaMissing']) {
      expect(typesSource, `bindings.ts 零 ${retired}`).not.toContain(retired);
      expect(zodSource, `bindings.zod.ts 零 ${retired}`).not.toContain(retired);
    }
  });

  it('退役项离场与旧载荷负向：生成物零旧字段、strictObject 拒旧键', () => {
    for (const relative of [
      'src/types/generated/bindings.ts',
      'src/types/generated/bindings.zod.ts',
    ]) {
      const source = readFileSync(resolve(relative), 'utf8');
      for (const retired of [
        'schemaPath',
        'generatedPath',
        'ApiStatus',
        'mismatched',
        'apiConstructorDeclared',
        'apiRefMissing',
        'categories',
        'archiApiGenerate',
        'archi_api_generate',
      ]) {
        expect(source, `${relative} 零 ${retired}`).not.toContain(retired);
      }
      // 旧 `ArchiApiCheck` 的 `missing` 键不在生成物（`missingField` / `missingArtifacts` 不误伤）
      expect(source, `${relative} 零旧键 missing`).not.toMatch(/(^|[^A-Za-z])missing:/);
    }

    for (const bad of [
      { ...apiCheckPayload(), mismatched: [] },
      { ...apiCheckPayload(), missing: [] },
      { ...apiCheckPayload(), extra: 1 },
    ]) {
      expect(
        ArchiApiCheckSchema.safeParse(bad).success,
        `旧载荷 ${JSON.stringify(bad)} 应被 strictObject 拒`,
      ).toBe(false);
    }
    for (const bad of [
      { contractPath: null, apiPath: null, status: 'declared' },
      { contractPath: null, apiPath: null, schemaPath: 'x' },
      { contractPath: null, apiPath: null, generatedPath: 'x' },
    ]) {
      expect(
        ArchiApiRefSchema.safeParse(bad).success,
        `ArchiApiRef 旧字段 ${JSON.stringify(bad)} 应被拒`,
      ).toBe(false);
    }
    expect(
      ArchiInterfaceAssetSchema.safeParse({ ...interfaceAsset(), categories: {} }).success,
    ).toBe(false);
  });
});

describe('bindings.zod.ts schema 换面（生成物观察面）', () => {
  it('resultSchemas.archiApiCheck 三键 / argsSchemas.archiApiFormat 形参 { root }', () => {
    const checkShape = (
      unwrapLazySchema(resultSchemas.archiApiCheck) as unknown as {
        shape: Record<string, unknown>;
      }
    ).shape;
    expect(Object.keys(checkShape)).toEqual(['meta', 'unformatted', 'orphaned']);

    const args = Reflect.get(argsSchemas, 'archiApiFormat') as ZodObject;
    expect(Object.keys(args.shape)).toEqual(['root']);
    expect(args.safeParse({ root: '/repo' }).success).toBe(true);
    expect(args.safeParse({}).success).toBe(false);
    expect(Object.keys(argsSchemas)).not.toContain('archiApiGenerate');
    expect(Object.keys(resultSchemas)).not.toContain('archiApiGenerate');
    expectTypeOf<
      z.infer<(typeof resultSchemas)['archiApiFormat']>
    >().toEqualTypeOf<ArchiApiWriteOutcome>();
  });

  it('DTO schema 随换：ArchiApiRef 两字段 / ArchiElement.api 可空串 / ArchiInterfaceAsset 无 categories', () => {
    expect(ArchiApiRefSchema.parse({ contractPath: null, apiPath: null })).toEqual({
      contractPath: null,
      apiPath: null,
    });
    expect(ArchiElementSchema.parse(archiElement()).api).toBeNull();
    for (const api of ['none', 'src/x/index.i.ts']) {
      expect(ArchiElementSchema.parse(archiElement({ api })).api).toBe(api);
    }
    expect(Object.keys(ArchiInterfaceAssetSchema.shape)).toHaveLength(9);
    expect(Object.keys(ArchiInterfaceAssetSchema.shape)).not.toContain('categories');
    expect(Object.keys(interfaceAsset())).toHaveLength(9);
  });

  it('resultSchemas.archiApiCheck 两列空数组 / 非空数组均合法，缺键 / 异型被拒', () => {
    for (const payload of [apiCheckPayload({ unformatted: [], orphaned: [] }), apiCheckPayload()]) {
      expect(ArchiApiCheckSchema.safeParse(payload).success).toBe(true);
    }
    const { meta, ...withoutMeta } = apiCheckPayload();
    expect(meta.toolVersion.length).toBeGreaterThan(0);
    expect(ArchiApiCheckSchema.safeParse(withoutMeta).success).toBe(false);
    expect(ArchiApiCheckSchema.safeParse({ ...apiCheckPayload(), unformatted: [42] }).success).toBe(
      false,
    );
    expect(ArchiApiCheckSchema.safeParse({ ...apiCheckPayload(), orphaned: 'x' }).success).toBe(
      false,
    );
  });

  it('重导出幂等锚：生成物带生成头、自检桩在场（生成物不得手改）', () => {
    // Stryker 沙箱（disableTypeChecks）会在所有 TS 文件前置 `// @ts-nocheck`，先剥离该行走原生成头语义
    const stripNocheck = (source: string) =>
      source.replace(/^(?:[ \t]*\/\/[ \t]*@ts-nocheck[^\n]*\n)+/, '');
    const zodSource = stripNocheck(
      readFileSync(resolve('src/types/generated/bindings.zod.ts'), 'utf8'),
    );
    expect(zodSource.startsWith('// 本文件由 `cargo run -p export-bindings` 生成')).toBe(true);
    const tsSource = stripNocheck(readFileSync(resolve('src/types/generated/bindings.ts'), 'utf8'));
    expect(tsSource.startsWith('// This file has been generated by Tauri Specta.')).toBe(true);
    const stub = readFileSync(resolve('src/types/generated/bindings.zod.check.ts'), 'utf8');
    expect(stub).toContain("import * as zodSchemas from './bindings.zod';");
  });
});
