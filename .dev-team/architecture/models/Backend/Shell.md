# Backend.Shell

## 职能

Tauri 2 桌面应用的壳层 crate（`packages/desktop/src-tauri/src/`，lib `dev-team` + 同名 bin）：把
`core/` 与 `infra/` 的域能力装进一个进程，并把这套能力以 IPC 命令面交给前端。五块同居这个 crate：

- **IPC 命令面**（`commands/`）：79 条 Tauri 命令薄包装，按域分轨（changes / archi / exec /
  change_flow / explores / agents / workspaces / db / notifications / config / env / fs / stats /
  updater / watch）；`all_commands!` 宏是命令清单的**唯一登记面**——specta builder 与
  `generate_handler` 同源消费它。
- **绑定导出**（`bindings/`）：specta builder 组装 + 幂等导出两份产物到
  `packages/desktop/src/types/generated/`：`bindings.ts`（唯一类型源）与 `bindings.zod.ts`（纯 zod
  schema，运行期校验用）。
- **构建模式与数据根**（`env`）：`cfg!(debug_assertions)` 是唯一判别源；数据根三分优先级与五校验。
- **自检**（`selfcheck`）：`--self-check` 零窗口自检契约（固定十键 `key=value` 摘要 + 退出码）。
- **退出关库**（`shutdown`）：`RunEvent::Exit` 主动关库。

`main.rs` 是壳入口：插件注册、数据根解析与 `manage`、`setup` 装配（打开双库 / 挂托管态）、事件循环。

**边界**：壳不拥有任何域规则——判定、投影、写面、相位表全在 core / infra 的 crate 里；命令层只做三件
事（参数转换 → 调用 → 错误映射）。反过来，core / infra 一律禁 Tauri（依赖方向单向：infra → core），
只有本 crate 认识 Tauri 运行时。

## 承载理由

- **命令面在 lib 而不是 bin**：`export-bindings` 工具 crate 以 `dev_team` 为依赖、只调 lib 的导出入口
  重导出绑定（`cargo run -p export-bindings`）。命令清单只能有一份，bin 里的清单既不能被复用也不能
  被导出工具直接调用；lib + 薄 bin 的同源形态（Tauri 2 上游模板）让 `main.rs` 只剩装配。
- **命令清单是宏而不是两份表**：`all_commands!` 同时喂运行时 handler 与 specta 收集器——新增命令只
  改一处，两条清单不可能分叉。
- **命令按域分轨**：一个轨道一个目录 + 一个 `mod.rs`；错误约定、blank root 口径、线程纪律按轨道统一，
  同域读 / 写同组（避免「读在查询轨、写在变更轨」的跨目录拼盘）。
- **薄包装 + `*_inner` 纯函数 + `*_with` 泛型缝**：领域组装面离 Tauri 运行时可测；泛型缝（对
  `Runtime` 泛型）让 MockRuntime 走同一条链；首 poll 判据（`assert_offloaded`）用来验证命令体确已投递
  阻塞池。
- **阻塞操作一律走阻塞池**：命令在 IPC 线程内联执行会冻结窗口。批量读子系统 / 冷开 workspace 库
  （可能触发 redb 修复扫描）的命令一律 `async` + `spawn_blocking`（或 `store_task` 的等值端口），
  窗口不随取数冻结。
- **错误面 `Result<T, String>` + `ErrorHandlingMode::Throw`**：生成绑定为 `Promise<T>` reject 语义，
  与前端既有 `.catch → error 态` 接线逐字兼容。events 面不引入：应用流式全景为全 `Channel`、零
  emit / listen。
- **serde 相位关闭（`disable_serde_phases`）**：本仓纪律是「线格式单一形态」——DTO 不裂成
  `_Serialize` / `_Deserialize` 伴生类型，两份产物语义等价。`serde_json::Value` 出线为 TS `unknown`；
  i64 / u64 时间戳与 id 经 `dangerously_cast_bigints_to_number` 出线为 `number`（值域远低于 2^53）。
- **第二产物是 zod schema**：前端拿两份产物做「参数面 strict / 结果面与信封面 soft-report」分级校验；
  zod 产物只出 schema（零 `export type`、零 `z.infer`），生成期硬约束（禁用 default / transform /
  refine / z.object 等）fail-closed，降级清单打 stderr（不静默）。
- **数据根解析收在壳的单点（`env`）**：`cfg!(debug_assertions)` 是唯一判别表达式；prod 不读
  `DEV_TEAM_DATA_ROOT` 由**签名不接收 env** 保证（结构而非纪律）；dev 的 env 覆盖五项校验（空白 /
  相对 / 等于 prod 根 / prod 根严格祖先 / 已存在是普通文件）全过才接受，硬失败不降级。
- **`--self-check` 早于事件循环**：放 setup 会闪窗；prod 构建识别后显式拒绝（exit 2）——MUST NOT 用
  `#[cfg]` 把拒绝分支整块删掉，否则 prod 传参会静默起 GUI。该路径也不注册 devtools 插件（其 init 会
  向 stdout 打印横幅，污染 `key=value` 机器可读流）。
- **退出要主动关库**：Windows 上 Tauri 以 `std::process::exit` 结束进程，不跑 App / managed state 的
  析构；不显式关库则 redb 文件头 `recovery_required` 永远留脏，下次启动必做全库修复扫描。有界等待
  （`CLOSE_WAIT`）兜住卡住的事务，超时即放弃（本次退出留脏，下次修复）。

## 模块内共识

- **错误约定（全轨模板）**：命令返回 `Result<T, String>`，`Err` 由 Tauri 转为前端 reject；MUST NOT
  静默吞掉失败。具名错误类型（如 store 的错误）不进命令签名，`.to_string()` 是唯一映射点。
- **读 / 写双口径（blank root）**：读命令走**空结果语义**（空清单 / null，不 panic、不进入查询链
  路）；写命令走**显式 `Err`**（写无空结果语义）。两组口径 MUST NOT 互换。
- **参数显式格式检查**：blank root（`trim` 后为空）在进入库解析 / 注册表链路前拦截——各轨道内聚一
  份，避免跨命令组暴露私有件。
- **取数命令的 root 有效性口径**：archi / code_stats / workspace_config 等对缺失 / 不可读 / 非目录
  root 一律 `Err`（静默空结果会与「模型为空」的冷启动合法态不可辨）。
- **命令层零领域规则**：参数转换 → 调用 → 错误映射三件事；判定、投影、diff、相位表、校验规则全在
  core / infra，命令层 MUST NOT 自建第二套。
- **状态由 `setup_hook` 单点托管**：workspace 库句柄集合、通知扇出点（全局库实例）、watch 订阅注册
  表、agent 的五张会话级表（stop / stream / ask / steer + 运行中会话排队表 `PromptQueue`，`Arc` 跨内核实例共享）、change 流程的
  run 控制注册表、更新会话——全部在 setup 一次 `manage`。数据根由 `main` 解析后 `manage`（setup 与
  自检共用同一份值，MUST NOT 二次解析）。
- **双 root 拆分**：workspace root（store 半边 / 主仓锚）与 exec root（会话 cwd / 工作根）分离——
  worktree 路径 MUST NOT 进 `for_root`（否则铸出第二份 workspace 库）。
- **命令线程纪律**：阻塞性 I/O 与冷开库落阻塞池；命令 future 首 poll 必须 `Pending`（已投递阻塞池，
  未在 IPC 线程内联执行）。
- **通知是旁路**：落库与广播都经同一个扇出点；事件通道只承载 `kind = Event` 的实时增量，权威读数
  是收件箱列表的补拉；反馈轨只落库、不广播。广播溢出（lagged）丢弃即丢增量，MUST NOT 让通道成为
  未读的唯一真相源。扇出点恒装三条 sink（落库 → in-app → 外部 IM 渠道）：渠道 sink 只在装配时
  建队列入队（不阻塞前两条），worker 由壳侧异步运行时起、随通道关闭退出；渠道配置读写与设备码
  授权 / 测试发送落 notifications 轨的渠道四命令（不携带凭证入参）。

## 关键状态 / 取值口径

- **构建模式线值**：`dev` | `prod`（`cfg!(debug_assertions)` 单点）。
- **数据根三档**：prod `<home>/.dev-team`；dev 未设 env `<home>/.dev-team/dev`；dev 设 env
  `DEV_TEAM_DATA_ROOT`（五项校验全过才接受）。线值 `prod` | `dev-default` | `env`（`wire()` 单点，
  自检摘要与 IPC 同名同形）。
- **退出码**：`--self-check` 全通 0 / 首错 1；用法或环境非法（env 校验失败 / prod 拒绝自检）2。
- **自检摘要**：十键固定键序，未知值渲染空串，`error=` 有值才追加末行；末尾恰一个换行，MUST NOT 另
  加横幅 / 缩进 / 空行（agent 逐行解析）。
- **更新会话**：check → download → install 三命令共享一个托管态，busy 闸互斥（锁只在 clone 出入的
  短临界区持有，MUST NOT 跨 await）；`hook_ran` 记录关库钩子是否已执行——库一旦关闭即不可重开，仅供
  install 失败文案判定。
- **重试 / 等待常量**：退出关库等待上限 3 秒；通知广播通道容量 128（溢出即丢增量）；渠道队列容量
  64（满则丢弃留痕，容量由渠道 crate 单点创建）。

## 特殊场景

- **Q：prod 构建设了 `DEV_TEAM_DATA_ROOT` 会怎样？** 不读它（prod 数据根函数签名不接收 env），但会
  往 `<home>/.dev-team/logs/ignored-env.log` 留一行痕——陈旧变量不该让安装版打不开，「设了 env 却误
  跑 build:prod」必须留痕（否则数据无声写进真实生产库）。启动期环境校验失败同样双写
  `<home>/.dev-team/logs/boot-error.log`（自建父目录、append-only、IO 失败静默）。
- **Q：dev 数据根 env 给了非法值？** 五项校验任一不过即硬失败（`Err`），`main` 渲染自然语言提示（三
  要素：指名环境变量、回显收到的原值、给可照抄的下一步）→ 双写 → 退出码 2；MUST NOT 降级到默认根。
- **Q：怎么判断「此刻是否有 run 在跑」？** 只经 change 流程的 run 控制注册表（`(root, change id)`
  复合键）——`active_phase` 之类字段可能是中断残留；删除变更命令的运行中拒绝判定也因此驻命令层
  （core 不得依赖编排 crate）。
- **Q：`archi_api_generate` 写盘失败会回滚吗？** 不会：写盘非原子、单份失败即 `Err` 且已写部分不回
  滚（文案如实）；结构错则零写盘（应生成集不可得）；孤儿生成物只报告不删。
- **Q：Windows 上装完更新进程就没了？** 更新插件在拉起安装器后直接 `process::exit(0)`（不经
  `RunEvent::Exit`）——因此 updater 由命令面构建并注入关库钩子，安装器接管前 redb 已完成
  quick-repair commit。mac / linux 插件不触发钩子，install 返回 Ok（用户手动重启）。
- **Q：为什么自检要走零窗口路径而不是 setup 之后？** 放 setup 会闪窗；且 `--self-check` 路径不注册
  devtools（横幅污染摘要流）。自检真开库（与 GUI 首次启动同源同副作用，不做 dry-run 变体）。
- **Q：watch 的同一路径订阅两次会怎样？** 幂等：命中既有订阅原样返回 id，不新建、不产生重复信号；
  目标缺失不报错（信号流就绪，目标出现后生效）。退订即 drop 句柄：停流 + 桥接线程随通道关闭退出。

## 契约面

唯一凭据是同目录 `Shell.schema.json`：

- **`$defs` 覆盖本 crate 全部 external 导出类型**——IPC 线面 DTO（相位图活面 / 统计三面 / 配置信封 /
  文件切片 / 订阅与更新托管态 / 数据根与自检事实 …）。形状能给的给形状（字段名按 wire 名，serde
  camelCase 的照 serde 形态写）；契约词汇表达不了的类型（私有状态的托管态、带载荷的变体枚举）只占
  导出名，只写描述与 `$comment`、不写形状断言——形状声明错了比留白更坏。
- **`properties` 的 op 面 = IPC 命令面（`all_commands!` 单点登记）+ 绑定导出入口**（工具 crate 的
  唯一依赖面）。命令参数里的 Tauri 运行时类型与跨 crate 类型在契约词汇里没有落点，以 `x-common`
  注记留白；参数名与形参序照实。
- **三处可调用面留白，成因各不相同**：
  - 环境查询命令不声明为 op——它的函数伴生类型别名（`<F>` 派生名）与同元素的同名导出类型撞名，伴生
    名冲突是契约写闸拒收的硬错（`<F>` / `<C>Protocol` / `<C>Constructor` 派生名 MUST NOT 与声明名
    重名）；该命令的语义与线面由同名类型条目承载。
  - `*_inner` / `*_with` 测试缝与 `env` / `selfcheck` / `shutdown` 的库面只被同元素代码（`main.rs`
    与同 crate 命令）消费，不作跨元素导出面声明。
  - 跨 crate 具名返回类型（workflow / orchestration / archi / store 等）以注记留白：跨 crate 类型无
    `$ref` 落点。
- **生成物接线尚未完成（独立一轮）**：生成物按契约落在入口同级（`lib.i.rs`），但入口 `lib.rs` 还没有
  `#[path]` 接线，手写类型定义仍在各 `commands/*` 模块里。接线是「删手写类型段 + 入口接线 + 生成物
  入库」的原子动作，与写资产分开走。

## 不归它管

- 相位表、变更读写、状态缝、产物信封归 `Backend.Core.Workflow`；编排 run 的推进与运行史归
  `Backend.Core.Orchestration`；架构投影 / 判定 / 契约判据归 `Backend.Core.Archi`；通知词表与扇出
  归 `Backend.Core.Notification`；工作区布局与取消信号归 `Backend.Core.Foundation`；会话词表与 agent
  类型归 `Backend.Core.Agent`；配置 schema 与校验词表归 `Backend.Core.Config`；检查域归
  `Backend.Core.Checks`。
- 落库、模型与记录信封归 `Backend.Infra.Store`；子进程执行归 `Backend.Infra.Exec`；git / worktree
  操作归 `Backend.Infra.VcsRuntime`；文件监视订阅归 `Backend.Infra.Watch`；agent 运行时归
  `Backend.Infra.AgentRuntime`。
- 生成产物 `packages/desktop/src/types/generated/` 的文件由前端 `Desktop.GeneratedBindings` 持有——
  本元素只负责生成动作（导出绑定）；前端呈现与运行期校验口径归 Desktop 侧。
