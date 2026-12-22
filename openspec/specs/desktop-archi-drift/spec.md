# desktop-archi-drift Specification

## Purpose

定义架构漂移的**判定域**：扫哪些文件（默认排除与测试 scope 正交、配置可追加）、怎么归属（元素 `path` 最长前缀单点，同根 / 同入口在装载期停摆故无歧义第三态）、什么算漂移（声明未兑现 / 未声明依赖 / path 失效三类，定级只看引入方）、什么时候豁免（两层、元素对粒度封闭、留痕可审计）、两模式观察根（判定域零写盘、落盘归消费面——命令面不落盘 / 门禁面两模式均落盘，变更集经唯一入口）、报告唯一形状（`status` 五值、`occurrences` 聚合、`observations` 与 `warnings` 分界、`modelHash`、并列槽位 `apiFindings` 的纳管子集与 `error` 档进 `passed`）、架构域看护配置（`<archi_dir>/config.json`，缺失即空、未知键拒绝）、判定单源（命令面与门禁面同一纯函数）与运行期预算（release p95 ≤ 3 s、语料对拍、依赖成本回退序）。判定只读盘：零写盘、零 spawn、零 Tauri、零 store、零 `workflow`、零 `config`；`desktop-archi-model` 的模型语义（`kind` / `api` / `entry` / `path` 形状）由该能力定义，本能力只**消费** `ModelGraph`。

## Requirements

### Requirement: 扫描范围与测试文件排除正交

架构漂移扫描的源文件范围 SHALL 由 `desktop-archi-drift` 自身定义，MUST NOT 复用工作区 `config.json` 的 `tests[].excludes`（那是**测试执行 scope**——可因 e2e 慢而排除、因 fixture 需要而包含，与架构扫描范围正交；两者混用会让调测试范围意外改变架构判定面）。

- **默认排除约定**（可被架构域配置的 `exclude` 覆盖，见「架构域看护配置」）：`**/*.test.{ts,tsx,js,jsx}` / `**/*.spec.{ts,tsx,js,jsx}` / `**/__tests__/**` / `**/*_test.rs` / `**/tests/**` / `**/fixtures/**` / `**/__mocks__/**`。
- **排除的语义理由**：测试文件天然跨元素引用被测代码，纳入扫描会让每个 `foo.test.ts` 对 `foo.ts` 产生一条「未声明依赖」——这不是架构问题，是测试的固有形状。
- **排除留痕**：被排除的文件 SHALL 逐条记入报告的 `scan.excluded[]`（`{ file, rule }`），MUST NOT 静默丢弃。
- **遍历面**：文件枚举 SHALL 经 gitignore 感知的目录遍历（跳过构建 / 依赖产物树），MUST NOT 逐目录 `read_dir` 自建遍历。

#### Scenario: 测试文件跨元素 import 不产生违例

- **WHEN** `src/auth/auth.test.ts` import 了 `src/billing/x.ts`（两文件分属不同元素，模型无该关系）后执行检查
- **THEN** 该文件被排除、报告 `errors` 为空；`scan.excluded[]` 含 `{ file: "src/auth/auth.test.ts", rule: "**/*.test.ts" }`

#### Scenario: 调整测试 scope 不改变架构扫描范围

- **WHEN** 在工作区 `config.json` 的 `tests[].excludes` 中新增一个源码目录（即把它排除出测试执行），随后执行架构检查
- **THEN** 架构扫描范围与该修改前逐条相同（该目录下源文件照常进扫描），两份排除面互不影响

#### Scenario: 配置 exclude 覆盖默认约定

- **WHEN** 架构域配置声明 `exclude: ["src/legacy/**"]`
- **THEN** 该目录下文件不进扫描、`scan.excluded[]` 记录规则 `src/legacy/**`；默认测试文件排除仍照常生效（覆盖是追加，不是替换）

### Requirement: 文件归属与两套解析器一套归属逻辑

检查 SHALL 把每个扫描文件归属到架构元素，判据 SHALL 为**元素 `path` 的最长前缀匹配**（`path` 可指目录、crate 目录、子目录或单文件，目录以 `/` 结尾；语言无关）。归属规则：

- 命中唯一最长前缀即归属该元素。**归属没有「不确定」态（本变更）**：同一归一路径被两个元素声明（I7）与跨元素同一入口（I8）都在**装载期停摆**（`DiagnosticKind::duplicatePath`），扫描面根本拿不到那样的图 ⇒ `Owner` SHALL 恰两值（`Element { fqn }` / `None`），MUST NOT 有 `Ambiguous(fqns)` 分支，MUST NOT 有「不任选其一」的候选集聚合。
- **归属只看 `path`**：命中唯一最长前缀即归属该元素，与元素其他字段无关。
- 无元素认领的文件 SHALL 计入 `scan.unmatchedFiles[]`；元素未声明 `path` 时 SHALL **按 `kind`** 决定是否记 `noPath` warning，且一律不参与归属：`package` / `module` 空 `path` SHALL 记 `noPath`（包应有包根、模块必填）；`composite` 空 `path` 是选填容器的标准形态，MUST NOT 产 `noPath`。`package` 空 `path` 的告警语义 SHALL 被读作「`kind` 可能用错了」——真·纯分组应声明 `composite`（parse 期放行 0 条，drift 期提醒）；该语义 MUST NOT 被抬进 `errors`（不属定级面）。
- 归属结果 SHALL 按元素聚合出线到 `scan.matched[]`（`{ element, files[] }`），供门禁诊断与视图复用。
- **生成物归属 = entry-keyed（本变更）**：`.i.<ext>` 生成物（`ext ∈ {rs, ts, tsx, js, jsx}`）SHALL 由 `OwnerIndex` 的**入口索引**直接命中——生成物路径恒为「某元素 `entry` 的同目录、同主干、后缀 `.i.<ext>`」，故归属与生成是同一纯字符串映射的两个方向（判据定义与断言面见 `desktop-archi-api`「生成物落点与入口查找」）。MUST NOT 保留「三候选并集」（整组剥离 / 替换扩展名 / 主干对齐），MUST NOT 在漂移侧另写一份剥离规则。归属判据 MUST NOT 在漂移侧另写一份：`scan` 的两处 `owner_of` 调用点（源文件归属与 `target_rel` 目标归属）自动获得同一判据。
  - **对报告的语义影响**：已声明元素对应的生成物 SHALL 由 `scan.unmatchedFiles[]` 移入 `scan.matched[]`。
  - **目标侧同等受益**：生成物被 import 时 SHALL 可作为合法 `to` 归属。

依赖提取 SHALL 由**两套解析器**承担、归属判定**只一套**：

- **TS / JS**：静态 `import` 声明（含 `import type`）与 `export … from` re-export；模块解析 SHALL 走 tsconfig / jsconfig 的 `baseUrl` + `paths`（自被解析文件向上取最近配置）与 node 解析规则，产出磁盘路径；解析失败、动态 `import()` / `require()`、宏式无法静态判定者 SHALL 记入 `scan.unresolved[]`（`{ file, specifier, message }`），**MUST NOT 冒充违例**。
- **Rust**：先建 crate 清单（解析 workspace 清单与各 member 的 `Cargo.toml`，得 crate 名与 `src/lib.rs` / `src/main.rs` 位置——MUST NOT 经 `cargo metadata` 一类子进程取数），再逐 crate 建**模块树**（`mod x;` 外部文件、`mod x { … }` 内联、`#[path = "…"]` 优先覆盖默认推导、`cfg` 条件编译两臂都进树且同模块路径不报重），最后解析 `use` 树并做**模块路径最长前缀匹配**落到文件：`crate::` / `self::` / `super::` 取当前文件模块路径上溯；无前导 `::` 的 uniform path 首段**先查当前模块的子模块**（本地 `mod` 与同名 workspace crate 并存时解析到本地），未命中再查 workspace crate 表；前导 `::` 的显式 crate 引用只查 crate 表。宏生成的 `mod`、`include!`、无 `mod` 声明的孤儿文件 SHALL 记 `scan.unresolved[]`；外部 crate（`std` / 第三方）SHALL 不进归属（无元素覆盖，不算违例）。
- **不做的面**：模块树只用于路径前缀匹配，MUST NOT 做类型检查、MUST NOT 展开宏、MUST NOT 做完整 name resolution；`pub use` re-export 只算「声明了依赖」，MUST NOT 穿透追源。
- **同元素内不报**：同一元素内部文件之间的 import SHALL NOT 产生违例（跨元素边界才是判定对象）。

#### Scenario: 同一元素内 import 与跨元素 import 分辨

- **WHEN** `src/billing/x.ts` 既 import 同元素内 `src/billing/y.ts`，又 import `src/auth/token.ts`（模型无 `App.Billing → App.Auth` 声明）
- **THEN** 前者零记录；后者记一条 `undeclaredDependency`（`from = App.Billing`、`to = App.Auth`）

#### Scenario: TS 别名与 tsconfig paths 解析

- **WHEN** 以 tsconfig `paths` 声明 `@/* → src/*`，某文件写 `import { x } from '@/auth/token'`
- **THEN** specifier 解析到磁盘路径并归属到其元素（不因别名记 unresolved）

#### Scenario: Rust 模块树四种形态

- **WHEN** 分别以 `src/lib.rs` 的 `mod foo;` + `src/foo.rs`、`src/foo/mod.rs` + `src/foo/bar.rs`、`#[path = "custom/x.rs"] mod x;`、`#[cfg(unix)] mod a;` + `#[cfg(windows)] mod a;` 构造 crate
- **THEN** 模块路径分别落到 `src/foo.rs`、`src/foo/bar.rs`、`src/custom/x.rs`、两臂同模块路径且不报重复；对应 `use` 均可解析到文件

#### Scenario: 本地同名模块与 workspace crate 的消歧

- **WHEN** 文件声明 `mod agent;`，同时 workspace 存在名为 `agent` 的 crate，并分别写 `use agent::Local;` 与 `use ::agent::External;`
- **THEN** 前者落本地模块文件（`agent.rs`），后者落 crate 入口（`crates/agent/src/lib.rs`）——本地同名模块 MUST NOT 让无前导 `::` 的引用被算成对外部 crate 的跨元素依赖

#### Scenario: 无法静态判定的形态只留痕不冒充违例

- **WHEN** 扫描遇到宏生成的 `mod`、`include!`、无 `mod` 声明的孤儿 `.rs`，或动态 `import()` / `require()`
- **THEN** 逐条记入 `scan.unresolved[]`（含 file 与 message），`errors` 为空

#### Scenario: 外部 crate 不进归属

- **WHEN** 某文件写 `use serde::Deserialize`
- **THEN** 该 `use` 不产生任何归属、不进 `errors` / `warnings` / `scan.unresolved[]`

#### Scenario: 同根 / 同入口在装载期即停摆（本变更）

- **WHEN** 两个元素声明同一个 `path`（`./src/aa/` 与 `src/aa`），或父 / 子元素声明同一 `entry`
- **THEN** `archi_drift` 不产出 `ambiguousOwner`（该 kind 已删）；模型在装载期返回 `duplicatePath` 诊断、`structuralErrors` 非空 ⇒ `status = errors`、`passed = false`；`scan.unmatchedFiles[]` 不因该形态增长（扫描面不启动或按停摆处置）

#### Scenario: 生成物按 entry-keyed 归元素并进入 matched

- **WHEN** 元素 `App.X` 声明 `path = ["./src/x/"]` 与 `entry = "src/x/src/lib.rs"`，盘上存在入口同级生成物 `src/x/src/lib.i.ts`
- **THEN** 该文件归属 `App.X` 并出现在 `scan.matched[]` 对应条目下，MUST NOT 出现在 `scan.unmatchedFiles[]`

#### Scenario: noPath 按 kind 分档

- **WHEN** 模型含三个空 `path` 元素：一个 `package`、一个 `module`、一个 `composite`
- **THEN** `model.warnings` 恰两条 `noPath`（`package` 与 `module` 各一），`composite` 零条目；`errors` / 顶层 `warnings` 为空——三个元素都不认领任何文件

#### Scenario: package 空 path 的提示可经 composite 消解

- **WHEN** 对同一份纯分组模型分两次运行：第一次该元素 `kind = "package"`、第二次改为 `kind = "composite"`，其余字段逐字相同
- **THEN** 前者 `model.warnings` 恰一条 `noPath`（提示「`kind` 可能用错了」），后者为空；两种形态都在 parse 期合法（0 条 `path`），差异只出现在漂移读数上，MUST NOT 有 parse 期诊断

### Requirement: 三类漂移与定级只看引入方

检查 SHALL 判定下列判据族，并 SHALL 把「模型自身不自洽的结构错」作为独立门禁判据（结构错 **11 类**归 P1，恒 `error`，定义见 `desktop-archi-model`）。**档位 SHALL 由「判据语义类别（四原则）× 元素事实」派生**：

| # | 漂移 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ① | 声明未兑现（`unfulfilledDeclaration`） | 模型声明 `A -> B`，代码中无任何 `A -> B` 的 import | **P3**：`A` 有代码 ∧ `A` 有 ≥1 条跨元素 import 事实 → `errors[]`；`A` 无代码 → `warnings[]`（「未激活」）；`A` 的引用方文件命中 `scan.unresolved` → `warnings[]`（「不可判」）；**`A` 零跨元素 import 事实 → `warnings[]`（「依赖事实取不到」）** |
| ② | 未声明依赖（`undeclaredDependency`） | 代码存在跨元素 import，模型未声明该关系 | **P2**：恒 `warnings[]`（MUST NOT 进 `errors[]`） |
| ④ | path 失效（`pathNotFound`） | 元素 `path` 指向不存在的目录 / 文件 | **P4**：恒 `warnings[]` + `model.warnings[]` |
| ⑤ | 同级范围交叉（`siblingOverlap`，本变更新增） | 同一父元素下两元素的 `path` 范围互不包含（含相等），**不分型态** | **P2**：恒 `warnings[]`；可按检查项屏蔽（成对锚点 `ignore` 条目的 `checks` 含该值，见「豁免两层与留痕」） |
| ⑥ | 父子范围不包含（`ancestorContainment`，本变更新增） | 子元素的某条 `path` 不落在「最近持 `path` 祖先」的范围内（I6） | **P2**：恒 `warnings[]`；可按检查项屏蔽（同 ⑤） |
| ⑦ | 声明不完整（`noPath`） | `package` / `module` 空 `path` | 恒 `model.warnings[]` + `warnings[]` |

- **`ambiguousOwner` 退役（本变更）**：原 ⑤ 的两条成因（重复 `path` / 目录型根与同主干文件型根共存）分别改由装载期 `duplicatePath` 与「entry-keyed 归属的恒等映射」处置——前者模型错误、后者不再产生歧义（生成物由入口直接命中）。`ArchiDriftKind` 因此 **−1 +2**，底座五值不动、三新值末位追加（`siblingOverlap` / `ancestorContainment` 在当前 8 值中的位置按 `as_str` 字典序无关的声明序排列，`ALL` 与 `as_str` 双向对拍）。
- **两条新判据是纯字符串运算**：范围关系由 `desktop-archi-model`「`path` 范围判定」的同一口径给出（`normalize_root` / 文件型 / 目录型 / 包含 / 交叉），漂移侧 MUST NOT 另写 trim / 前缀比较，MUST NOT 读盘（`pathNotFound` 才是读盘判据）。
- ① 与 ② 各有一个**名字级对偶**（粒度更细、前提是关系已声明且写了 `apis` 或 `types`）：

| # | 名字级对偶 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ②ᵃ | 用了没声明（`undeclaredApi`） | 关系写了 `apis` / `types`，而代码对该元素对用了两张清单之外的名字 | **P2**：恒 `warnings[]` |
| ①ᵃ | 声明没用（`unusedDeclaration`） | 关系写的名字（`apis` 与 `types` 并集）在扫描事实里没出现 | **P3**：同 ①（有代码 → `errors[]`；无代码 / 不可判 → `warnings[]`） |

- **①/①ᵃ 升格（逐字保留）**：「声明了必须兑现」——假阳防线四条：① 元素无代码 ⇒ `warn`「未激活」；② 引用方文件命中 `scan.unresolved[]` ⇒ `warn`「不可判」；③ 引入方元素零跨元素 import 事实 ⇒ `warn`「依赖事实取不到」；④ `apis` 与 `types` 皆省略 ⇒ ①ᵃ / ②ᵃ 两桶皆空。
- **第三条降级必须是机械判据**：判「引入方零跨元素 import 事实」SHALL 只读本次扫描的 import 事实集，MUST NOT 按语言 / 目录 / 元素 `kind` / 模型来源做启发式。
- **②/②ᵃ 永不进 `errors`（逐字保留）**：「有实现无声明」是读数而非欠债。
- **两条新判据同属 P2（读数）**：范围交叉是「半成品 / 存量」，归属仍能给出唯一答案（最长前缀）⇒ 不进 `passed`；按检查项屏蔽只关报告、不改判定（归属仍按最长前缀）。
- **处置层的派生单点**：每条判据的**处置落点层**（拓扑 / 登记）SHALL 由 `drift/report.rs` 的 `FixScope` 九值 + `layer()` 单点派生（`drift_fix_scope` / `api_fix_scope` 两张薄壳）。两条 MUST NOT：**MUST NOT 按报告的桶推断落点**；**MUST NOT 在本能力新增相位名或写权表述**。`siblingOverlap` / `ancestorContainment` 的 scope 均为 `Path`（登记层）。
- **元素事实的判据 SHALL 与契约判据同源**：`element_has_code` = 元素 `path` 下存在至少一个源文件（单点函数）。本能力 MUST NOT 另写一份（不读 `entry`、不编译、不按 `matched[]` 是否非空推断）。
- **「判不了」的降级信号 SHALL 单点取自 `scan.unresolved[]`**。
- **前置机制：归属面覆盖全部 `path` 非空元素**：命中唯一最长前缀即归属该元素；`scan.matched[]` 因此非空、`unmatchedFiles[]` 只剩真正无元素认领的文件。
- **元素 `gate` 字段已退役**：报告条目不再带 `gate`，`model` 段不再带 `byGate`；档位恒由判据类别 × 元素事实派生。
- **层级逆向并入 ②**：「声明了就合法」是唯一自洽规则；`A -> anc(A)` 由结构校验判。
- **type-only 算架构依赖**：`import type` 与普通 import 同权；`apis` / `types` 的取数同理。
- **目标未建模**：跨元素 import 的 `to` 元素名不在模型内时 SHALL 记 `warnings[]`（P2），MUST NOT 记 `errors[]`。
- **结构错**：模型 `structuralErrors` 非空时检查结论 SHALL 为不通过；三类策略分工不变——读取照常（返回结构化错误、绝不 panic）、渲染停摆（画布）、门禁判 fail。

#### Scenario: 按元素对聚合不按行铺开

- **WHEN** 同一 `(App.Billing, App.Auth)` 元素对在 3 个文件各命中 1 处
- **THEN** `warnings[]` 恰 1 条（`kind = undeclaredDependency`），其 `occurrences[]` 含 3 项（各带 `file` / `line` / `specifier` / `typeOnly`），MUST NOT 铺开成 3 条

#### Scenario: 关系缺失时不出 undeclaredApi

- **WHEN** 代码存在 `A → B` 的 import 而模型完全无该关系（因此也无 `apis`）
- **THEN** 只产元素对级结论（一条 `undeclaredDependency`），MUST NOT 产出 `undeclaredApi`

#### Scenario: 结构错即不通过

- **WHEN** 模型含一条 `dependsOnAncestor` 结构错，代码侧零违例
- **THEN** 报告 `model.structuralErrors[]` 记录该错，检查结论为不通过（`passed = false`），且检查过程零 panic

#### Scenario: ① 的一档三降

- **WHEN** 同一份模型里四条声明各自零 import：① `from` 元素有代码且有其他跨元素 import 事实、② `from` 元素 `path` 空、③ `from` 元素的引用方文件命中 `scan.unresolved`、④ `from` 元素有代码但全仓零跨元素 import 事实
- **THEN** 第一条进 `errors[]`（`status = errors`、`passed = false`）；后三条进 `warnings[]`；四条 `kind` 均为 `unfulfilledDeclaration`

#### Scenario: ② 恒 warn 不进 errors

- **WHEN** 同一 `A 引入 B` 的未声明依赖在 `A` 的 `path` 有源文件（即元素有代码）时检查
- **THEN** 产出 1 条 `warnings[]`（`kind = undeclaredDependency`）——元素有代码不影响它的档位（P2 恒 `warn`），`passed` 不因它变假

#### Scenario: 归属面覆盖全部元素（前置机制）

- **WHEN** 模型含两个元素：`A`（`path` 覆盖 `src/a/`）与 `B`（`path` 覆盖 `src/b/`），`src/a/x.ts` import 了 `src/b/y.ts` 且模型无 `A -> B`
- **THEN** `scan.matched[]` 含 `A` 与 `B` 两项；恰好产出 1 条 `undeclaredDependency`；把该关系补进模型后该条消失、① 读数零

#### Scenario: 名字级对偶的两档

- **WHEN** 模型某关系写 `apis = ["A"]`：一次代码对该元素对只用了 `A`、一次代码用了 `A` 与 `B`、一次代码对该元素对零 import 且 `from` 元素有代码
- **THEN** 第一次零读数；第二次 1 条 `warnings[]`（`kind = undeclaredApi`，`message` 点名 `B`）；第三次 `errors[]` 内 2 条（`unfulfilledDeclaration` + `unusedDeclaration`，各有 `message`，MUST NOT 合并）

#### Scenario: path 失效与档位无关

- **WHEN** 两个元素的 `path` 各指向不存在的目录（一为 `package`、一为 `module`）
- **THEN** 两者都记 `pathNotFound` 且都落 `warnings[]`（P4 恒 `warn`）+ `model.warnings[]`；`errors[]` 不因它们产生

#### Scenario: 两条范围判据各一正反例（本变更）

- **WHEN** ① 同父下 `X = ["./src/aa/"]` 与 `Y = ["./src/aa/bb/"]`（模型声明序 X 在左）；② 父 `P = ["./src/aa/"]` 与子 `Q = ["./src/bb/x.rs"]`；③ 构造与 ① 相同但 `config.json` 的 `ignore` 成对条目（`from` = `X`、`to` = `Y`、`checks: ["siblingOverlap"]`、`reason` 非空白）屏蔽了 `siblingOverlap`
- **THEN** ① 产一条 `siblingOverlap`（warn，`occurrences` 承载两条范围）；② 产一条 `ancestorContainment`（warn，点名子元素与最近持 `path` 祖先）；③ 零 `siblingOverlap`、`suppressed[]` 含一条 `{ kind: "siblingOverlap", from: "X", to: "Y", element: null, reason }`，且三条用例的归属结果与 `matched[]` 逐字相同（屏蔽只关报告）

#### Scenario: ambiguousOwner 已退役

- **WHEN** 在任一模型上跑全量检查并审查源码
- **THEN** `kind = ambiguousOwner` 零命中（报告与源码两处）；`ArchiDriftKind::ALL` 恰九值且不含它；把两元素写成同根 ⇒ 模型在装载期停摆（`duplicatePath`），MUST NOT 落成 drift 条目

### Requirement: 豁免两层与留痕

豁免 SHALL 分两层，且 MUST NOT 支持 glob 粒度：

- **第 1 层 声明即豁免（零配置）**：模型写了 `A -> B`，该边即合法——「这条依赖是对的」的正确动作是补声明，不是加豁免。
- **第 2 层 忽略规则**（仅用于「不能 / 不该声明」的临时面）：**仅**架构域配置的 `ignore` 条目（见「架构域看护配置」）。**行内注释 `// archi-ignore-next-line:` 已下线**：扫描面 MUST NOT 识别该前缀（`INLINE_IGNORE_PREFIX` / `inline_ignore()` 删除），`DependencyEdge` MUST NOT 带 `inline_ignore` 字段，`ArchiSuppressVia` 枚举随内联下线退役（`via` / `file` / `line` 三字段一并删除）；写该注释无任何抑制效果，按普通注释处理。
- **两级锚点形态并存，且 MUST NOT 支持 glob**：
  - **单元素锚点**（条目写 `element`）——适用于无 `to` 的单元素检查（**10 值**：`pathNotFound` / `noPath` / `apiWithoutPath` / `apiEntryMissing` / `apiMissing` / `apiUndeclared` / `apiUnexpected` / `apiConstructorDeclared` / `docMissing` / `schemaMissing`）。匹配 SHALL 只认 `element`（不做任一侧模糊匹配）：元素级漂移条目的 `from == element`；契约判据的 `finding.element == element`（这 7 值的 `target` 或为 null、或为该元素内的符号名 / 名字清单——不是元素 FQN，不参与匹配）。
  - **元素对锚点**（条目写 `from` + `to`）——适用于成对检查（**11 值**：`undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration` / `undeclaredApi` / `globImport` / `siblingOverlap` / `ancestorContainment` / `apiShadowing` / `apiNestedCrossCrate` / `apiRefMissing` / `apiRelationMismatch`）。匹配 SHALL 按 `(from, to)` 精确成对匹配：`from` = 引入方 / 定级依据侧、`to` = 被引入方 / 目标侧（语义保持现状）；`siblingOverlap` 的 `from` / `to` 取模型声明序的左 / 右；契约判据的映射为「条目 `from` = `finding.element`，条目 `to` = `finding.target`」（`apiShadowing` / `apiNestedCrossCrate` 的 `element` = 父、`target` = 子；`apiRefMissing` 的 `element` = 引用方、`target` = 目标 FQN；`apiRelationMismatch` 的 `element` = `relation.from`、`target` = `relation.to`）。
  - **粒度封闭**：忽略规则 SHALL 只允许上面两种元素锚点；MUST NOT 支持 `src/legacy/**` 一类 glob 豁免——glob 豁免等于永久后门，ratchet 语义失效。
  - **锚点须为模型内元素 FQN**：`element` / `from` / `to` SHALL 经 `known` 校验（见「架构域看护配置」）。`apiRefMissing` 的「模型里没有该元素」子形态其 `target` 由 `$ref` 前缀解出、不是模型内 FQN ⇒ 成对条目无法表达（配置 `Err`）——该子形态无配置豁免通道，修复动作是改 `$ref` 或把目标元素补进模型；其余 target 为模型内 FQN 的 `apiRefMissing` 形态照常可配。
- **按检查项（`checks`）屏蔽，禁止隐式全抑**：每条 `ignore` 条目 MUST 携**非空** `checks` 数组（缺 `checks` 或 `[]` 即配置非法，不是「全免」）；一条检查只有「锚点命中 ∧ `kind` ∈ 该条目的 `checks`」时才被抑制，未列出的检查项照常报出。`checks` 词表 = 报告两组封闭词汇之和（漂移 `ArchiDriftKind` 十值 + 契约 `ArchiApiFindingKind` 十一值 = **21 值**、无重名），值域由两组 `ALL` 拼出（MUST NOT 另造第二份枚举）；锚点形态与检查项 arity 必须匹配（单元素检查配单元素锚点、成对检查配元素对锚点，不匹配即配置 `Err`，见「架构域看护配置」）。结构诊断 `DiagnosticKind`（11 值，无元素锚点）**不进词表**。
- **抑制生效点（八处；被抑条目逐条进 `suppressed[]`，MUST NOT 出现在 `errors[]` / `warnings[]` / `model.warnings[]` / `apiFindings[]`）**：
  1. ④ 元素级（无 `to`）：`noPath` / `apiWithoutPath` → `model.warnings`；`pathNotFound` → `model.warnings` + `warnings`——新挂点（此前无豁免通道，单元素锚点条目）；
  2. ④ᵃ 范围判据（成对）：`siblingOverlap` / `ancestorContainment` → `warnings`——从 `pathRules` 迁到 `checks`（成对锚点条目）；
  3. ② 未声明依赖（成对）：`undeclaredDependency` → `warnings`——既有查表点改为带 `kind` 过滤；
  4. ① 声明未兑现（成对）：`unfulfilledDeclaration` → `errors` / `warnings`——既有查表点改为带 `kind` 过滤；
  5. ①ᵃ 名字两桶（成对）：`unusedDeclaration` → `errors` / `warnings`——既有查表点改为带 `kind` 过滤；`undeclaredApi` / `globImport` → `warnings`——新建通道（此前不吃旧豁免）；
  6. ⑧ 契约判据（11 值）：`api::check` 产出后过滤——`api::check` **保持零配置**；过滤在 `drift::check` 装配 `api_findings` 之后、`derive_status` 之前（单元素锚点匹配 `finding.element` 的 7 值；元素对锚点匹配 `element` + `target` 的 4 值）。
- **被抑的 error 档不进 `passed` / `status`**：过滤 SHALL 发生在 `derive_status` 之前 ⇒ 被抑制的 `errors[]` / `error` 档 `apiFindings` 不参与 `passed` 与 `status` 推导（`status == errors ⟺ passed == false` 不变量保持）。
- **留痕**：被抑制的违例 SHALL 逐条进 `suppressed[]`，条目形状 `{ kind, element?, from?, to?, reason }`：`kind` 为被抑制检查项的线格式词（21 值，`String` 开放值集）；锚点恰有一种形态——单元素条目 `element` 有值、`from` / `to` 为 null；元素对条目 `from` / `to` 有值、`element` 为 null；`reason` 必填（缺失即配置非法，见「架构域看护配置」）。`via` / `file` / `line` 已删除。
- **未命中的配置不报**：配置了 `checks` 但该检查未产出违例（死豁免）——不产出 `suppressed` 条目、不报错（现状口径逐字不变）。

#### Scenario: 内联豁免已下线

- **WHEN** 某处 `import` 的上一行写 `// archi-ignore-next-line: 迁移期临时直连，见 ADR-0007`，而该 import 构成一条未声明依赖
- **THEN** 该依赖照常进 `warnings[]`（`kind = undeclaredDependency`）；`suppressed[]` 零条目；源码零 `INLINE_IGNORE_PREFIX` / `inline_ignore` / `ArchiSuppressVia`

#### Scenario: 配置按检查项豁免不报且留痕

- **WHEN** 模型声明 `App.Billing -> App.Legacy`、代码零该 import（本会产 `unfulfilledDeclaration`），配置含 `{ from: "App.Billing", to: "App.Legacy", checks: ["unfulfilledDeclaration"], reason: "迁移期临时直连" }`
- **THEN** 该声明不产生 `errors` / `warnings`；`suppressed[]` 含一条 `{ kind: "unfulfilledDeclaration", element: null, from: "App.Billing", to: "App.Legacy", reason: "迁移期临时直连" }`

#### Scenario: 只免列出的检查项（核心新能力）

- **WHEN** 模型关系 `App.Billing -> App.Auth` 写 `apis = ["A"]`；代码对该元素对只用了 `B`（`undeclaredApi` 会报）且 `A` 未出现（`unusedDeclaration` 会报）；配置成对条目 `checks: ["undeclaredApi"]`
- **THEN** `undeclaredApi` 不进 `warnings[]`、`suppressed[]` 含一条 `{ kind: "undeclaredApi", from: "App.Billing", to: "App.Auth", reason }`；`unusedDeclaration` 照常进 `errors[]`、`status = errors`、`passed = false`（未列出的检查项不被抑制）

#### Scenario: 元素级检查的新抑制通道

- **WHEN** 元素 `App.Ghost`（`module`、`api = declared`、`path` 为空）本会产 `noPath` 与 `apiWithoutPath` 两条 `model.warnings`，配置 `{ element: "App.Ghost", checks: ["apiWithoutPath"], reason: "存量" }`
- **THEN** `model.warnings` 只剩 `noPath`；`suppressed[]` 含一条 `{ kind: "apiWithoutPath", element: "App.Ghost", from: null, to: null, reason: "存量" }`；`passed` / `status` 不受影响

#### Scenario: 契约判据按检查项屏蔽（新通道，两种锚点）

- **WHEN** 报告本含同一元素的 `docMissing`（warn）与 `apiMissing`（error），配置单元素条目 `{ element: "X", checks: ["apiMissing"], reason }`；另一元素对 `(A, B)` 本含一条 `apiRefMissing`（element = A、target = B，error 档），配置成对条目 `{ from: "A", to: "B", checks: ["apiRefMissing"], reason }`
- **THEN** 前者的 `apiFindings` 只剩 `docMissing`（`suppressed[]` 含 `{ kind: "apiMissing", element: "X", from: null, to: null, reason }`），`passed = true`、`status = warnings`；后者零 `apiRefMissing`（`suppressed[]` 含 `{ kind: "apiRefMissing", element: null, from: "A", to: "B", reason }`）；`api::check` 源码零 config 读取

#### Scenario: 补声明即消除而非加豁免

- **WHEN** 在模型补上 `App.Billing -> App.Auth` 关系后重跑（此前该对为未声明依赖）
- **THEN** 该对不再出现在 `errors` / `suppressed`，改为正常声明关系；无豁免条目残留

#### Scenario: apiRefMissing 的非模型目标无法写条目

- **WHEN** 跨模块 `$ref` 指向模型内不存在的元素（产 `apiRefMissing`，`finding.element = "A"`、`finding.target = "Ghost"`），配置试图以 `{ from: "A", to: "Ghost", checks: ["apiRefMissing"], reason: "x" }` 屏蔽
- **THEN** 配置解析显式 `Err`（`to` 不是模型内元素 FQN），检查不执行且不产出报告；该子形态无配置豁免通道——`target` 为模型内 FQN 的 `apiRefMissing` 形态仍可写成对条目

#### Scenario: glob 粒度豁免被拒

- **WHEN** 架构域配置试图以 `{ element: "src/legacy/**" }` 或 `{ from: "src/legacy/**", to: "A.B", checks: ["undeclaredDependency"], reason: "x" }` 一类非元素 FQN 表达豁免
- **THEN** 配置解析显式 `Err`（文案指明该字段须为模型内元素 FQN），检查不执行且不产出报告

### Requirement: 全量与增量两模式与观察根

检查 SHALL 只有**一种模式：全仓**（工作区级、幂等）。基线「`full` / `incremental` 两模式」与 `ArchiCheckMode` 一并退役；理由是判据的成立性已由**元素事实**绑定（`desktop-archi-api-check`「判据级档位」），检查点与相位名解绑后「跑哪些文件」不再需要第二个轴——增量口径的收益（省扫描）远小于它带来的两个失败面（变更集取数失败即步失败、模式间级别一致性需人工守）。

```text
全仓模式（唯一）
  基准 = 无（当前工作区就是全部）
  扫描 = 整个观察根的源文件（遍历 + 排除约定）
  产出 = ①②④⑤⑥ + ①ᵃ②ᵃ 全部
  落盘 = 由消费面决定：命令面（archi_drift）不落盘（一次可重算的观测）；
         门禁面（三处挂载）落盘 reports/archi/<timestamp>.json（审计面）
```

- **零模式入参**：判定纯函数 MUST NOT 收模式；报告 MUST NOT 有 `mode` / `base` / `changedFiles` 三键（字段面见「报告结构与 status 五值」）。
- **零变更集取数**：检查步 MUST NOT 触碰 vcs 缝（零 `change_edit_set`、零 git 调用）——「变更集取数失败即步失败」这一失败面随之消失。
- **落盘者恒为调用方**：判定域本身（`crates/core/archi`）**零写盘**——报告是否落盘不是判定语义，而是消费面的审计需要；落盘实现单点驻 `crates/infra/archi`。
- **观察根显式**：命令签名 SHALL 带 `root`，由调用方给定（workspace 级 = 主仓根、change 级 = `detail.worktree`，归档 change 回落主仓根）；MUST NOT 引入「当前选中 change」一类隐式上下文。
- **模型与源码同根**：模型 SHALL 从同一 `root` 派生读盘（架构域路径经 `foundation::layout`），MUST NOT 出现「模型读主仓、源码读 worktree」的混根。
- **幂等**：同一 root 连跑两次，报告除 `timestamp` 外逐字段相同（这是「检查退化为位置无关快照」的可验证形式）。
- **成本锚**：全量扫描 release 构建 p95 ≤ 3 s（本仓 432 可扫文件）；门禁步在三处挂载上各跑一次，反馈边预算与执行体分派见 `desktop-archi-gate`。
- **零改代码面**：检查 MUST NOT 写源码或模型（判定域零写盘；唯一写动作是消费面对报告的落盘）。

#### Scenario: 零模式与零 vcs

- **WHEN** 在某 change 的 worktree 上跑任一门禁步的架构检查
- **THEN** `change_edit_set` 零调用、`git` 零调用；报告无 `mode` / `base` / `changedFiles` 三键；`scan.scannedFiles` 等于观察根内通过排除约定的源文件数

#### Scenario: 幂等两跑

- **WHEN** 同一 root 连续跑两次全仓检查（间隔内零文件变化）
- **THEN** 两份报告除 `timestamp` 外逐字段相同（含 `errors` / `warnings` / `suppressed` / `apiFindings` / `scan` / `status`）

#### Scenario: 命令面与门禁面同源

- **WHEN** 以同一 root 分别触发一次命令面检查（`archi_drift(root)`）与一次门禁步检查
- **THEN** 两次判定结果逐字段相同（除 `timestamp` / `change`）；命令面零写盘，门禁面在 `reports/archi/` 落一份报告

#### Scenario: 无模型与无文件仍可分

- **WHEN** 观察根下无架构模型；另一根有模型但源文件全被排除约定排除
- **THEN** 前者 `status = skipped`、后者 `status = noChanges`；两者都 MUST NOT 被呈现为「检查通过」（口径见下条）

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 5,                        // suppressed 条目字段面增删 ⇒ 版本递增
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-model-path-entry",   // 无 change 上下文（命令面）时为 null
  "modelHash": "sha256:…",             // graph/model/*.toml 聚合哈希

  "model": {
    "elements": 54, "relations": 127,
    "structuralErrors": [ … ],        // 读存量模型遇错也照录（含 entryOutsidePath / duplicatePath）
    "warnings": [ … ]                 // pathNotFound / noPath / apiWithoutPath
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", "from": …, "to": …,
                  "occurrences": [ … ] } ],   // P1（结构诊断）与 P3 的 Err 档
  "warnings": [ { "kind": "undeclaredDependency", … } ],     // P2 / P4 / 判不了 / noPath / 两条范围判据
  "suppressed": [ { "kind": "undeclaredDependency", "element": null,
                    "from": …, "to": …, "reason": … } ],     // 被抑制的检查项（锚点恰一种形态）
  "apiFindings": [ { "kind": "schemaMissing", "category": "schema", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"                 // clean | errors | warnings | noChanges | skipped
}
```

- **`status` 五值封闭**：`clean`（有扫描、`errors` / `warnings` / `apiFindings` 全空）、`errors`（`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档）、`warnings`（零 `errors`，且 `warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档）、`noChanges`（无文件可判）、`skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为「通过」。
- **推导序不变**：`skipped` → `errors` → `noChanges` → `warnings` → `clean`；按此序 `status == errors ⟺ passed == false` SHALL 恒成立。
- **`passed` 判据**：`errors` 空 ∧ `model.structuralErrors` 空 ∧ `error` 档 `apiFindings` 空（三合取形状不变）。`warn` 档的任何条目 MUST NOT 影响 `passed`；两条范围判据（`siblingOverlap` / `ancestorContainment`）恒 `warn`、永不进 `passed`。被配置按检查项抑制的条目在 `derive_status` 之前已移出桶 ⇒ 不进 `passed` / `status`。
- **`occurrences` 聚合**：同元素对的全部命中点聚合在一条记录内（按 `(from, to)` 聚合，逐条带 `file` / `line` / `specifier` / `typeOnly`），不按行铺开。**无元素对的条目**，其聚合粒度按判据自身的事实单位：`noPath` 按元素、`pathNotFound` 按单条 `path`、`siblingOverlap` / `ancestorContainment` 按**元素对**（每条带双方 FQN 与两条范围）——MUST NOT 退化成按文件铺开。原 `ambiguousOwner` 的「按候选集聚合」口径随该 kind 退役，MUST NOT 保留空壳。
- **`suppressed` 必留痕**：豁免不等于不存在——保留被抑制条目（`kind` + 锚点 + 理由），豁免了哪种检查才可审计。`suppressed[]` 条目字段面 = `kind` / `element` / `from` / `to` / `reason`（五键恒在场）：锚点恰一种形态——单元素条目 `element` 有值、`from` / `to` 为 null；元素对条目 `from` / `to` 有值、`element` 为 null；`via` / `file` / `line` 与 `ArchiSuppressVia` 枚举已随内联豁免下线退役。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希（文件名 + 字节累加，不含父目录），取数面与用途**沿用基线**；本批**零模型字节改动**（零元素、零边、零 `kind` / `entry` / `path` 改动）⇒ 未改模型时两次运行的 `modelHash` 相同，MUST NOT 把「随本批必变」写成验收口径。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**十值**：`undeclaredDependency` / `undeclaredApi` / `pathNotFound` / `noPath` / `unfulfilledDeclaration` / `unusedDeclaration` / `siblingOverlap` / `ancestorContainment` / **`apiWithoutPath`** / **`globImport`**；`ALL` 十值，四类新值与既有值序逐位不变、`ambiguousOwner` 净删除）、契约判据 `kind`（`ArchiApiFindingKind` **十一值**）。报告词汇 MUST NOT 复用既有 DTO 词汇：`DiagnosticKind`（结构诊断十一类）与 `EdgeMark` / `NodeMark`（画布标记）语义面各不相同。`checks` 的 21 值词表 = 上述两组之并（由两组 `ALL` 拼出），本身不是第四组词汇。
- **`version`**：报告结构版本号 SHALL 走显式兼容说明（`1` 无 `apiFindings`；`2` 有该字段但 `status` 不读它；`3` 纳管口径进 `status`；`4` 移除 `observations` 并将 `ArchiObservationKind` 并入漂移词汇组；**`5` `suppressed` 条目重做：+`kind` / +`element`（可选锚点）/ −`via` / −`file` / −`line`，`ArchiSuppressVia` 退役**）。消费方只读本次调用返回的报告；历史版本报告按目录自然淘汰，MUST NOT 回放、MUST NOT 补默认值。**绑定面后果**：`ArchiDriftSuppressedEntry` 派生 `specta::Type` 且经报告出线 ⇒ `bindings.ts` / `bindings.zod.ts` 的该结构与 `ArchiSuppressVia` 随动（生成物经 `bindings:export`、MUST NOT 手编）；`ArchiDriftKind` 十值与 `ArchiApiFindingKind` 十一值逐字不变，零新增 DTO 类型、零新增命令。
- **处置层是进程内派生态，不进报告**：`FixScope`（**九值**：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`——枚举本身零增删，删的是映射行）类型本体 SHALL 由契约 `$defs.FixScope` 生成、`FixTarget`（二值）仍手写落 `drift/report.rs`；`drift/report.rs` 只再导出 `FixScope` 并补进程内面（`ALL` / `as_str` / `layer`）——两者**零绑定、零报告 JSON 键、不进任何报告字段**（`FixScope` 的生成枚举虽带 wire 面派生，不出现在任何 IPC 命令签名 / DTO 字段 ⇒ 绑定产物零出现）。派生 SHALL 走两张薄壳 `drift_fix_scope(ArchiDriftKind)`（**十行**：`siblingOverlap` / `ancestorContainment` / `apiWithoutPath` 归 `Path`，`globImport` 归 `Relation`）与 `api_fix_scope(ArchiApiFindingKind)`（十一行），两薄壳 SHALL 是契约 `properties` 声明的 op（关系名单的名字面）。**本枚举 MUST NOT 表达相位**。
- **`scan` 三面按条目级账目验收**（逐字沿用）：`scan.scannedFiles` / `scan.unmatchedFiles[]` / `scan.excluded[]` 是事实面的直接投影；归属面（含 `.i` 生成物的 entry-keyed 归属）**沿用基线口径**、本批零改动 ⇒ 本批若断「判定面零变化」，仍 SHALL 按**条目级账目**（三面逐条对拍）给出，MUST NOT 用计数相等充当证据。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P3 / P1 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 报告词汇与 DTO 词汇互不混用

- **WHEN** 审查报告 `kind` 词汇与 `desktop-archi-model` 的 `DiagnosticKind` / `EdgeMark` / `NodeMark`
- **THEN** 各词汇组各自单点定义、互不复用；报告结构模块为 `status`、漂移条目与契约判据各持一份 `ALL` 常量；`ambiguousOwner` 在漂移组零命中（**十值**）

#### Scenario: suppressed 新形状与 version 5

- **WHEN** 审阅一份含配置抑制条目的报告 JSON 与 `REPORT_VERSION`
- **THEN** `version = 5`；`suppressed[]` 条目键集恰为 `kind` / `element` / `from` / `to` / `reason`（五键恒在场，另一种锚点形态字段为 null）；零 `via` / `file` / `line` 键；`ArchiSuppressVia` 在 crate / bindings / 前端三处零命中

#### Scenario: 处置层零线面

- **WHEN** 审查 `drift/report.rs` 的 `FixScope` / `FixTarget` 与报告 JSON
- **THEN** `FixScope` 类型本体为契约 `$defs.FixScope` 的生成枚举（`drift/report.rs` 只再导出并补 `ALL` / `as_str` / `layer`，零手写 `pub enum`）、`FixTarget` 手写且派生面恰五项；两者在 `src/types/generated/**` 与绑定注册表零命中、在任何报告 JSON 里零键；`FixTarget::ALL` 恰二值并与 `as_str` 双向对拍；`drift_fix_scope` 的十行与 `ArchiDriftKind::ALL` 十值逐值相等（新增 kind 未补映射即编译期红；`globImport` → `Relation`）

#### Scenario: modelHash 随模型变化

- **WHEN** 修改任一 `graph/model/*.toml` 字节后重跑（本批零模型字节改动，故以临时改动构造这一例）
- **THEN** `modelHash` 变化；未修改模型时两次运行的 `modelHash` 相同（本批的常态即此分句：模型未改，两跑逐字相同）

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`，且这些元素均无派生文档）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响；两类条目不互相出现

#### Scenario: 依赖 API 面不新增报告字段

- **WHEN** 审查含 `undeclaredApi` 与 `unusedDeclaration` 的报告 JSON
- **THEN** `errors[]` / `warnings[]` 的条目键集与不含二者时逐字相同（`kind` / `from` / `to` / `message` / `occurrences`）；多出的名字只出现在 `message` 内；`version` 为 5

#### Scenario: schema 在案的判据按档位抬 status

- **WHEN** 报告 `errors` 为空、`warnings` 为空，`apiFindings` 含一条属于「schema 在案、元素有代码」元素的 `apiMissing`（`error` 档）
- **THEN** `status = errors`、`passed = false`；而同元素只含一条 `apiEntryMissing`（`warn` 档）时 `status = warnings`、`passed = true`

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 5` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 **10**

#### Scenario: 两份资产的读书与状态词的互动

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`、零 `errors`、零结构错
- **THEN** `status = warnings`、`passed = true`；把其中任一元素补全两份资产后两条各减一，`status` 仍 `warnings`

#### Scenario: 词汇面扩一值带动绑定恰一值

- **WHEN** 执行 `bindings:export` 并比对 `bindings.ts` / `bindings.zod.ts` 与前端断言
- **THEN** `ArchiDriftKind` 的 union 与 `ArchiDriftKindSchema` 恰为十值：`"apiWithoutPath"` 与 `"globImport"` 追加在两条范围判据之后（前八值序逐字不变）；`ArchiDriftSuppressedEntry` 的绑定形态为 `kind` / `element?` / `from?` / `to?` / `reason` 且 `ArchiSuppressVia` 消失；`src/lib/ipc.test.ts` 的 `ARCHI_DRIFT_KINDS` 与「十值」断言同批随动；`bindings.zod.check.ts` 与命令清单零 diff、零新增 DTO 类型、`PairFacts` / `EdgeReport` 零绑定键（工具线面不进 IPC）；生成物 MUST NOT 手编

### Requirement: 无 `path` 的声明接口面诊断（`apiWithoutPath`）

`archi::drift` 的模型诊断段 SHALL 新增一类条目 `apiWithoutPath`，与 `noPath` 并列产出于 `model.warnings[]`：

- **判据恰两条**：`element.api == Declared` **且** `element.path.is_empty()`。MUST NOT 引入第三条判据（不判 `kind`、不判 schema 是否在盘作门槛——`message` 里点名 schema 路径的盘面事实即可）。
- **对所有 `kind` 一致产出**：`package` / `module` 的该组合此前只有 `noPath`（只说「缺 `path`」，没说「接口面无人验」），`composite` 的该组合此前**零告警**——新条目 MUST NOT 被 `noPath` 的 kind 分档继承。
- **落点与档位**：条目 SHALL 落在 `model.warnings[]`（`drift/mod.rs` 的 `model_warnings` 构造段），档位恒 `warn`——MUST NOT 进 `errors[]`、MUST NOT 进 `apiFindings[]`、MUST NOT 影响 `passed` 与 `status`（`passed` 的三合取形状逐字不变）。
- **`occurrences` 粒度按元素**：恰一条——`file` 为该元素的 schema 派生落点（`api::paths::schema_rel`），`line = 0`（该判据无具体行可指）。`noPath` 的 `occurrences` 为空数组（无命中点），两者的聚合粒度都停在元素级、MUST NOT 铺开到逐行。
- **`message` 三要素**：① 点名元素 FQN 与 `kind`；② 说明「接口面不在任何判据射程」（`load_contracts` / `check` / `render` 都以 `path` 非空为前提）；③ 说明「`schema` 在盘但从未被读取」（带该元素的 schema 派生路径）。
- **报告 `version` 零递增**：`model.warnings` 是既有字段，新增的是**条目类别**而非字段面 ⇒ `version` 仍为 `4`；消费方对未知 `kind` 沿用开放词表纪律。
- **工具面出口**：该条目随 `archi_check` 的 `modelWarnings[]` 原样出线（含 `kind` / `from` / `message` / `occurrences`）——工具面 MUST NOT 为它单开字段或计数位。

#### Scenario: composite 的无声组合被点名

- **WHEN** 构造一个 `kind = composite`、`api = declared`、`path` 为空、`<叶段>.schema.json` 在盘的元素并跑一次检查
- **THEN** `model.warnings` 含一条 `kind = "apiWithoutPath"` 条目：`from` 为该 FQN、`message` 点名「接口面不在判据射程」与「schema 在盘但从未被读取」、`occurrences` 为该元素一条；`noPath` **不**产出（`composite` 豁免）；`passed` 与 `status` 不受影响

#### Scenario: 与 noPath 并列而不互相顶替

- **WHEN** 构造一个 `kind = module`、`api = declared`、`path` 为空、schema 在盘的元素并跑一次检查
- **THEN** `model.warnings` 同时含 `noPath` 与 `apiWithoutPath` 两条，各带自己的 `message`（前者只说缺 `path`，后者说接口面无人验）；`apiWithoutPath` 的 `occurrences` 恰一条（schema 派生落点 + `line = 0`）、`noPath` 的为空数组，两者都停在元素级；删掉任一条即测试红

#### Scenario: 不进 passed 与判据面

- **WHEN** 一份报告除该条目外零 `errors`、零结构错、零 error 档 `apiFindings`
- **THEN** `passed = true`、`status = warnings`；条目不出现在 `errors[]` 与 `apiFindings[]`；`ArchiApiFindingKind` 的十一值集逐字不变；漂移词表侧 `ArchiDriftKind` 由 master 的九值（含消费侧种类对账带入的 `globImport`）扩为**十值**（`apiWithoutPath` 插在 `globImport` 之前、`globImport` 恒末位）、`drift_fix_scope` 由九行扩为**十行**（`apiWithoutPath` → `FixScope::Path`），`FixScope` 仍九值（见「报告结构与 status 五值」）

### Requirement: 架构域看护配置（豁免与扫描排除）

架构域配置 SHALL 落 `<archi_dir>/config.json`（路径经 `foundation::layout` 派生，MUST NOT 行内字面量），字段面封闭为**两项**：

```jsonc
{
  "ignore": [
    // 元素对条目（成对检查）
    { "from": "App.Billing", "to": "App.Auth",
      "checks": ["unfulfilledDeclaration", "unusedDeclaration"],
      "reason": "迁移期临时直连，见 ADR-0007" },
    // 单元素条目（无 to 的检查）
    { "element": "App.Billing",
      "checks": ["pathNotFound", "noPath"],
      "reason": "存量：path 待补" }
  ],
  "exclude": [ "src/legacy/**" ]
}
```

- **归属面写死**：工作区 `.dev-team/config.json` 管**执行**（命令 / scope / 阈值 / 保护），本文件管**看护策略**（豁免 / 扫描排除）；MUST NOT 出现第三个配置文件，MUST NOT 把 `architecture` 键塞进工作区 `config.json`（其 `KNOWN_KEYS` 七项零变化）。
- **缺失即空配置**：文件不存在 SHALL 视为 `{ ignore: [], exclude: [] }`（冷启动合法起点），MUST NOT 报错。
- **`pathRules` 第三键已删除**：`deny_unknown_fields` 保留 ⇒ 旧配置写 `pathRules` 即显式 `Err`（未知字段）；范围判据的开关改由 `ignore` 成对条目的 `checks` 按元素对承担（见「豁免两层与留痕」）。
- **`ignore` 条目形态（两级锚点互斥）**：每条恰是「单元素条目」（`element`）或「元素对条目」（`from` + `to`）之一；`{ element, from }` / `{ element, to }` 混写、`{ from }` 缺 `to`、`{ to }` 缺 `from` SHALL 显式 `Err`（形态不完整 / 混写）。
- **严格性**：未知键 SHALL 被拒绝（`deny_unknown_fields`，防拼错静默失效）；`ignore[].reason` 必填且非空白；`ignore[].element` / `from` / `to` SHALL 为模型内存在的元素 FQN（不存在即显式 `Err`）；`ignore[].checks` SHALL 必填、非空（缺 `checks` 或 `[]` 即 `Err`），取值 SHALL 为封闭 21 值（漂移 `ArchiDriftKind` 十值 + 契约 `ArchiApiFindingKind` 十一值）之一，未知值 `Err` 并列全合法值；`checks` 与锚点形态 arity 不匹配 SHALL `Err` 并列「本形态可用检查项」（单元素 10 值 / 成对 11 值）；`exclude[]` SHALL 为文件级 glob（目录以 `/**` 收尾）。
- **语法错与语义错可辨**：配置文件 JSON 语法错（含 EOF 截断）SHALL 归 `ConfigError::Syntax` → `CheckError::Syntax`（文案含 repo 相对路径与解析器行列）；未知键 / `reason` 缺失 / 非法条目 / 顶层非对象 / 读取失败 SHALL 归 `ConfigError::Invalid` → `CheckError::Config`。
- **粒度封闭**：`ignore` MUST NOT 接受 glob 或元素 FQN 以外的形态；MUST NOT 接受空 `checks` / 空 `reason`。
- **零读取面扩张**：本文件 MUST NOT 被工作区配置 crate 读取；`desktop-workspace-config` 的 `KNOWN_KEYS` / schema 镜像 / 前端 config 页零变化。

#### Scenario: 配置文件缺失零豁免

- **WHEN** `<archi_dir>/config.json` 不存在而代码存在未声明依赖
- **THEN** 检查照常执行并按档位报出（零豁免生效），零报错、零 warning 关于配置文件缺失

#### Scenario: checks 必填与非空

- **WHEN** 配置某条 `ignore` 缺 `checks`（如旧 pair 条目 `{ from, to, reason }`），或 `checks = []`
- **THEN** 两次均显式 `Err`（文案分别指明缺 `checks` / `checks` 不得为空），检查不执行、不落报告（**不是「全免」**）

#### Scenario: 未知检查项与 arity 不匹配

- **WHEN** 配置 `checks = ["siblingOverlapp"]`（未知值），或单元素条目写 `checks = ["undeclaredDependency"]`（成对检查），或成对条目写 `checks = ["noPath"]`（单元素检查）
- **THEN** 三者均显式 `Err`：未知值并列 21 个合法值；后两者并列「本形态可用检查项」（单元素 10 值 / 成对 11 值）；检查不执行、不落报告

#### Scenario: 锚点形态互斥与补全

- **WHEN** 配置 `{ element: "App.Billing", from: "App.Billing", to: "App.Auth", checks: ["noPath"], reason: "x" }`（混写）、`{ from: "App.Billing", checks: ["undeclaredDependency"], reason: "x" }`（缺 `to`）、或 `{ to: "App.Auth", checks: ["undeclaredDependency"], reason: "x" }`（缺 `from`）
- **THEN** 三次均显式 `Err`（文案指明形态混写 / 缺 `to` / 缺 `from`），检查不执行、不落报告

#### Scenario: reason 必填与元素存在性

- **WHEN** 配置写 `{ element: "App.Billing", checks: ["noPath"] }`（缺 reason），或 `element = "App.Ghost"`（模型内不存在）
- **THEN** 两次均显式 `Err`（文案分别指明缺 reason / 未知元素），检查不执行、不落报告

#### Scenario: 未知键被拒

- **WHEN** 配置文件写 `{ ignores: [ … ] }`（拼错键），或写旧第三键 `pathRules`
- **THEN** 解析显式 `Err`（指明未知字段），MUST NOT 静默忽略而让用户以为豁免生效

#### Scenario: 工作区配置零影响

- **WHEN** 审查工作区 `config.json` 的 `KNOWN_KEYS`、`config.schema.json` 镜像与前端 config 页
- **THEN** 三者零变化（本文件不在其读取面内）

### Requirement: 判定单源与消费面同源

架构漂移的判定 SHALL 只有一处实现（`crates/core/archi` 的漂移判定纯函数：输入 = 观察根 + 模式 + 变更集 + 配置 + 模型，输出 = 报告）。消费面 SHALL 为**五处**调用点——IPC 命令面（`archi_drift(root, mode)`）、implement 相位门禁 runner（增量）、initialize 基线门禁 runner（全量）、**引擎工具面（`archi_drift` 只读工具的恒全量调用）**、**引擎收口自检（archi 会话自然收敛前的恒全量调用）**——后两者为同一入参形态（全量 + 空变更集 + 无 change 上下文），前两者为**同一 runner 的两次挂载**（见 desktop-archi-gate「门禁挂载点」），MUST NOT 各写一份归属 / 定级 / 状态推导；报告结构体 SHALL 为全部消费面共用的唯一形状（命令面出线经同一 DTO 投影，门禁面从同一结构派生 `passed` / 诊断文本，引擎面从同一结构经`drift_summary` 投影出工具响应与 notice 载荷）。

- **引擎两面的入参恒定**：`mode = Full`、`changed = &[]`、`change = None`、`root = 会话执行根`；MUST NOT 传 `Incremental`（`infra/agent` 不依赖 `vcs`，取不到 `change_edit_set`；而 archi 臂与相位会话的 root 皆无 change 基准语义）、MUST NOT 由消费面自行拼报告。
- **引擎面零写盘**：调用方 MUST NOT 落盘报告（命令面同款裁定）；落盘者恒为门禁 runner（`reports/archi/<timestamp>.json`）。
- **取消除外**：引擎工具面与收口自检 SHALL 以 `CancelFlag::never()` 调用（不为几十毫秒扩取消通道）；`CheckError::Stopped` 对其不可达，出现即按失败面处置（`is_error` / `skipped` notice）。命令面同款：`CancelFlag::never()`，**无取消 ⇒ 无 in-flight 去重、无节流**（下文「并发扫描」条）。
- **错误面四值封闭**：`CheckError` 为 `Stopped` / `Config` / `Scan` / `Syntax`。`Syntax` 承接输入架构资产语法错（看护配置 JSON / 契约 schema JSON / `Cargo.toml` TOML，文案含文件相对路径与解析器行列）；`Config` 仍承接语义非法（看护配置条目 / 契约语义校验）；`Scan` 仍承接扫描硬失败（排除规则 / 清单缺项 / 读取失败）。命令面与引擎两面对 `Syntax` 均按 `CheckError::message()` 透传为 `Err` / `is_error`；门禁 runner 将 `Syntax` 转为失败结论（见 desktop-archi-gate「输入资产语法错臂」）。
- **并发扫描（已知限制，零代码护栏）**：命令面在阻塞池执行后窗口可交互，重复触发 SHALL 产生**并行的全仓扫描**——连点刷新（`refreshTick` 变 ⇒ `<ArchitecturePanel key>` 整块重挂 ⇒ 三个 hook 全重取）、反复切页、重挂载各起一条，每条各扫同一批文件并各产完整报告。本能力 MUST NOT 因此新增取消通道、MUST NOT 引入 in-flight 去重或节流、MUST NOT 为此调整 blocking 池配置；此类治理（取消 / 去重 / 增量触发）SHALL 归独立变更。并发扫描 MUST NOT 被读作回归：单次成本改造前后等同，变化只发生在「窗口挡不挡住第二次触发」。

#### Scenario: 命令面与门禁面逐字段同源

- **WHEN** 以同一 root、同一模式（增量）与同一变更集分别经 `archi_drift` 命令与门禁 runner 触发检查
- **THEN** 两份报告除 `timestamp` / `change`（命令面无 change 上下文）与落盘路径外逐字段相等（`model` / `scan` / `errors` / `warnings` / `suppressed` / `observations` / `status` 全等）

#### Scenario: 全量面同源

- **WHEN** 以同一 root 分别经 `archi_drift(root, "full")` 与 initialize 基线门禁、引擎工具面、引擎收口自检触发全量检查
- **THEN** 四份报告除 `timestamp` / `change` / 落盘与否外逐字段相等；`passed` 派生面（`errors.is_empty() && model.structuralErrors.is_empty()` + `error` 档判据）四处一致——MUST NOT 出现「工具面 clean 而门禁面红」的同根分歧

#### Scenario: 零第二套判定

- **WHEN** 审查命令面、infra runner、`sdk/archi_tool.rs` 的 `archi_drift` 分支与 `sdk/preclose.rs` 的源码
- **THEN** 五处调用点均只做「取输入 → 调判定纯函数 → 投影 / 落盘」，无归属匹配、无定级分支、无 status 推导的第二份实现；模式差异只体现为入参，不体现为实现分支；引擎两面的投影共用 `drift_summary` 单点

#### Scenario: 重复触发产生并行扫描（已知限制）

- **WHEN** 在命令面一次全量检查未完成时连点刷新两次，使两次检查的扫描窗口重叠
- **THEN** 两次检查各自完整执行并各产出一份逐字段等价（除 `timestamp`）的报告；命令面零取消（`CancelFlag::never()` 不变）、零去重、零节流；该形态在案为已知限制，MUST NOT 驱动出「为命令面加取消 / 去重」的顺带改动

### Requirement: 运行期预算与语料

检查的运行期成本 SHALL 有明确预算与语料守护：

- **预算**：单次检查（300 元素模型 + 1000 源文件语料）SHALL 在 release 构建下 p95 ≤ 3 s（软线 1.5 s）；计时 SHALL 用 `std::time::Instant`，MUST NOT 引入统计框架依赖。
- **语料**：`crates/core/archi/tests/corpus/` SHALL 覆盖判定面用例（归属 / 定级 / 豁免 / 未解析 / 模式一致性 / 结构错 / 空模型 / 无变更），逐 case 以 `expected/<case>.json` 断言；Rust 模块树 SHALL 另有独立语料集（`#[path]` / `cfg` 两臂 / 内联模块 / 孤儿文件 / 外部 crate / 宏生成）。
- **基准规模**：1000 文件是设计基准（本仓约 250 非测试源文件，1000 约为其 4 倍，覆盖中型单体 / 小型 monorepo）；超出该量级时先看模式选择（改用增量），MUST NOT 直接放宽硬线。
- **回退序**：依赖成本（安装包 / 主二进制 / 锁内包数 / 编译用时）超标时 SHALL 按「减 oxc 特性 → 自算路径替代 resolver → 正则 import 替代 parser」的代价递增序回退并重测；走到第三步（放弃 `oxc_parser`）属设计裁决变更，MUST NOT 在实现层自行决定。

#### Scenario: 基准语料 p95 在预算内

- **WHEN** 以 release 构建跑 `crates/core/archi/tests/perf.rs`（1000 源文件 + 300 元素，10 次取 p95）
- **THEN** p95 ≤ 3 s；结果与基线一并记入 `crates/core/archi/tests/README.md` 的实测表

#### Scenario: 判定面语料逐 case 对拍

- **WHEN** 运行语料回归（含未声明依赖三档 / 聚合 occurrences / type-only / 配置按检查项豁免（元素级与成对锚点） / 解析失败 / 结构错 / 空模型 / 无变更 / 全量与增量一致性）
- **THEN** 每 case 的报告结构（`status` / 计数 / 关键条目）与其 `expected/<case>.json` 一致；golden 变更经显式重写留痕

### Requirement: 看护与门禁不读 specs（迁移边界）

架构看护（结构校验 / 图诊断）与门禁结论 SHALL NOT 读取 `openspec/specs/`，SHALL NOT 依赖 `spec ↔ element` 映射：

| # | 边界 | 理由 |
|---|---|---|
| 1 | 结构校验 / 图诊断不读 `specs` | 否则「模块入口文档替代 `specs`」完成那天，看护逻辑要整体改写 |
| 2 | 门禁结论（`passed` / `status`）不依赖 `specs ↔ element` 映射 | 该映射将来由「入口文档 ↔ element」承担，不由 `specs` 承担 |
| 3 | `specs` 不参与扫描语料与判据语料 | 扫描面由 `ExcludeSet` 与源扩展名界定，判据语料只取模型 + 盘上载体 |

- **零读取路径**：产品源码 MUST NOT 出现 `openspec` 路径拼接（路径一律经 `foundation::layout`），看护链 MUST NOT 新增 `specs` 读取、解析或哈希。
- **零映射预铺**：MUST NOT 引入 `spec ↔ element` 映射、MUST NOT 让 `specs` 参与 `apiFindings` / `errors` / `warnings` 的任一条。
- **零替代**：本能力 MUST NOT 为 `specs` 提供第四条读取来源以「顺便保住检索」——ADR 与文档面的替代路径见 `desktop-archi-agent`「检索面纪律与迁移边界」。
- **迁移归独立变更**：「模块入口文档替代 `specs`」的迁移（含 acceptance 可断言结构与归档 `SpecSync` 增量合并语义的对应物缺失问题）需独立变更裁决，本能力零预铺。

#### Scenario: 扫描与判据语料不含 specs

- **WHEN** 以本仓根跑全量检查并审查 `scan.matched` / `scan.unmatchedFiles` / `apiFindings`
- **THEN** `openspec/` 前缀的条目只出现在 `scan.excluded[]`（`rule = "openspec/**"`，见 `repo-archi-model` 的架构域看护配置）；`apiFindings` 内零条目的成因是 `specs` 内容

#### Scenario: 门禁结论与 specs 无关

- **WHEN** 增 / 删 / 改 `openspec/specs/` 下任意文件后重跑
- **THEN** `modelHash` / `errors` / `warnings` / `apiFindings` / `status` / `passed` 逐字段不变（除 `timestamp`）

### Requirement: 资产哈希（assets_hash）与报告 modelHash 的分工

判定域 SHALL 另提供一份**资产哈希** `assets_hash(root) -> String`（`archi::drift` 公开面），用于回答「本轮会话前后架构资产有没有变」这类消费侧问题（当前唯一消费者 = 引擎收口自检）：

- **覆盖面 SHALL 为三类架构资产（本变更）**：模型声明（`graph/model/*.toml`）、契约资产（`models/**/*.md`）、契约 schema（`models/**/*.schema.json`）。路径 SHALL 经 `foundation::layout` 派生，MUST NOT 行内字面量。**第四类「契约索引 `graph/INDEX.toml`」随索引删除退出覆盖面**。
- **累加口径 SHALL 与 `model_hash` 同构**：按**相对路径排序**后逐文件累加「文件名 + 字节」，输出 `sha256:` 前缀的十六进制摘要——同一份盘面必得同一值，与文件遍历顺序 / 文件系统时间戳无关。
- **与 `modelHash` 的分工封闭**：报告字段 `modelHash` SHALL 继续只覆盖 `graph/model/*.toml`（口径逐字不变）；`assets_hash` MUST NOT 被写进报告、MUST NOT 取代 `modelHash`、MUST NOT 被用作缓存失效依据（本期零缓存）。
- **零写盘、零 spawn**：本函数只读盘，不落盘、不触发 git。
- **稳定与容错**：目录 / 文件缺失 SHALL 按「不参与累加」收敛（冷启动合法，MUST NOT 报错）；单文件读取失败 SHALL 以空字节参与。

#### Scenario: 三类资产各改一处即变

- **WHEN** 在固定盘面上依次①改任一 `graph/model/*.toml` 一个字节、②改任一 `models/**/*.md`、③改任一同级 `*.schema.json`
- **THEN** 三种改动各自使 `assets_hash` 变化；未改动时连续两次调用（含跨进程重启）返回值逐字相同；**盘上新增 / 删除一份 `graph/INDEX.toml` 不改变 `assets_hash`**（该面已退出覆盖面）

#### Scenario: 与 modelHash 面不同

- **WHEN** 只改契约 md（`models/**/*.md`）而不动任何模型 toml，分别取报告 `modelHash` 与 `assets_hash`
- **THEN** `modelHash` 逐字不变（既有口径），`assets_hash` 变化——两者覆盖面差异即本条的存在理由

#### Scenario: 空域与缺目录

- **WHEN** 在无 `graph/`、无 `models/` 的空观察根上调用
- **THEN** 返回确定的摘要串（缺失按不参与累加），零错误、零 panic

### Requirement: 依赖 API 两桶对账与求差单点

判定域 SHALL 提供**逐名种类**的对账纯函数，供两处消费面共用（漂移对账与 agent 面 `archi_trace(edge)` 的 `edge_facts` 装配；IPC 命令 `archi_relation` 与其 `relation_detail` 已退役），MUST NOT 存在第二份求差实现：

```text
api_buckets(declared: &[String], used: &[String]) -> (Vec<String>, Vec<String>)
  → (used ∖ declared, declared ∖ used)        两侧各自去重 + 字典序
api_buckets_by_kind(declared_apis, declared_types, used_apis, used_types) -> KindBuckets
  → 两种类各调一次 api_buckets，装成「值未声明 / 类型未声明 / apis 未用 / types 未用」四桶
```

- **输入口径**：`declared_apis` / `declared_types` = 关系的两张清单；`used_apis` / `used_types` = 该元素对的**消费侧种类事实**（`edge_used_for` 单点：逐 edge 的 `type_names` + `reexport` + 伴生名映射，值优先聚合）。比对 SHALL **逐字符**（MUST NOT 大小写折叠、MUST NOT 驼峰归一）。
- **值 / 类型是消费侧种类**：TS 读逐名 `type` 标记（`import type` / specifier `type` / `export type`）；Rust 的导入名出现在**值命名空间**（表达式路径首段 `f()` / `C::assoc()` / `C::CONST` / `E::Variant`、tuple / unit 构造器；含宏调用实参内按表达式重解析的路径，模式宏只取首参表达式）即值依赖，否则类型依赖。**提供方 symbol 类别不参与**：公共 class 可进任一清单，`x-class` / `x-function` 不再是 `apis` 的独占者。
- **伴生名映射（`<C>Protocol` / `<C>Constructor` / `<F>` → 声明名，单点）**：种类在归一**之前**判定——`<F>` 是类型；`pub use` / `export` 的伴生类型名仍是类型，普通重导出按值（Rust 临时约定）。`.i.*` 生成文件不产 import 事实（scan 排除其作为源文）；消费方 import `.i` 的事实保留，`to` 归属由 generated 索引命中元素。
- **严格匹配**：`used_apis ∖ declared_apis` 与 `used_types ∖ declared_types` **各**产一条 `undeclaredApi`（文案点名「值依赖 / 类型依赖」与清单）；`declared_apis ∖ used_apis` 与 `declared_types ∖ used_types` **各**产一条 `unusedDeclaration`（文案点名「apis 中 / types 中」）。种类错位（类型名写进 `apis`）会同时产「apis 未用」与「类型未声明」两条——这是严格匹配的预期代价，MUST NOT 用并集求差掩盖。
- **值优先**：同一名字在任一事实里被值使用 ⇒ 归 `apis`，从 `types` 移除；关系清单是二选一（跨清单同名解析期已拒收）。
- **名字不可枚举**：`use foo::*` / `import * as` / `export *` 产零名事实并标 `name_blind`；该元素对**抑制** `declared ∖ used` 两桶，并产一条 `globImport` warning（导引改写具名 import），MUST NOT 把目标全部导出名当作 used 制造假阳。
- **零噪声边界**：关系省略 `apis` 与 `types` ⇒ 零新增条目；至少一张清单非空但该元素对零事实 ⇒ 只有 `declared ∖ used`。
- **`used` 是 under-approx（已知上限四条）**：① Rust 宏**体展开**生成的值引用不可见（宏调用实参里的表达式路径已按表达式重解析，非求值宏与模式位不计）；② 内联限定路径（未写 `use`）不产名；③ 观察根无 workspace 清单时 Rust 事实为零；④ 名字不可枚举的 import 不逐名对账（`globImport` 单列）。四条只影响「看得见多少」，MUST NOT 被读成「依赖不存在」。
- **`declared ∖ used` 的文案 SHALL 并列两种成因**（「可能已不再依赖」/「名字写错或该依赖以宏展开 / 内联限定路径等扫描看不见的形态存在」），MUST NOT 只写「没用」；档位仍按元素是否有代码派生（有代码 ⇒ `errors`，降级 ⇒ `warnings`）。
- **不缓存、不落盘、不进报告字段**：本函数是纯计算；`used` 的取样成本由消费面自负（`archi_trace(edge)` 按需、drift 面复用既有一次扫描），MUST NOT 引入跨调用缓存。

#### Scenario: 求差逐例

- **WHEN** 依次以 `(declared, used)` = `([] , [])` / `(["A","B"], ["A","B"])` / `(["A","B"], ["A"])` / `(["A"], ["A","B"])` / `(["B","A","A"], ["B","A"])` 调用 `api_buckets`
- **THEN** 依次得 `([] , [])` / `([] , [])` / `([] , ["B"])` / `(["B"], [])` / `([] , [])`；输出两侧恒字典序、重复项恒合并

#### Scenario: 两消费面同源

- **WHEN** 对同一 `(root, from, to)` 分别经 `drift::check` 的对账与 agent 工具 `archi_trace(action = "edge")` 取两桶
- **THEN** 两侧的逐名种类事实与四个严格桶逐名相同；源码审查显示两处都只调 `edge_used_for` 与 `api_buckets_by_kind`，无第二份 `contains` / 集合差实现；`archi_relation` 命令与 `relation_detail` 在命令面 / 出口面零命中（`edge_facts` 保留并供 `archi_trace(edge)` 消费）；`api/naming.rs` 与 `drift/mod.rs` 的「两消费面」措辞改 `edge_facts`

#### Scenario: 种类严格匹配（值 / 类型各进各桶）

- **WHEN** 某关系写 `apis = ["A"]`、`types = ["T"]`，代码对 `A` 与 `B` 做值 import、对 `T` 做 `import type`
- **THEN** 产出恰一条 `undeclaredApi`（值依赖，点名 `B`）且零 `unusedDeclaration`；`T` 不落未声明桶。把 `T` 改成普通值 import ⇒ 同时产「值依赖 `T` 未在 apis 声明」与「types 中 `T` 未用」两条

#### Scenario: 名字不可枚举产 globImport 并抑制声明没用

- **WHEN** 关系写 `apis = ["A", "B"]`，代码用 `import * as ns from '…'`（或 Rust `use …::*`）
- **THEN** 产出恰一条 `globImport` warning（`warnings[]`、P2），该元素对零 `unusedDeclaration`；把 `import * as` 改成具名 import 后本 finding 消失、按具名事实严格对账

#### Scenario: 两清单皆省略零噪声

- **WHEN** 模型所有关系的 `apis` 与 `types` 均省略，跑一次全量检查
- **THEN** `errors` / `warnings` 与不加本能力时逐字段相同（零 `undeclaredApi`、零 `unusedDeclaration`、零 `globImport`）

#### Scenario: 事实面为零时声明没用落降级档且文案并列两种成因

- **WHEN** 某后端关系写了 `apis = ["SystemCommand"]`，而观察根无 workspace 清单（Rust 事实面为零）
- **THEN** 报告产出恰一条 `unusedDeclaration`（`warnings[]`，P3 降级档；`status` / `passed` 不被它阻断）；其 `message` 同时含「可能已不再依赖」与「名字写错或扫描看不见」两种可能，MUST NOT 只写「没用」

### Requirement: 单文件哈希（写面乐观锁粒度）

判定域 SHALL 另提供两个**单文件粒度**哈希函数（`archi::drift` 公开面）：`file_hash(path) -> String`（读盘后累加）与 `file_hash_of(path, content) -> String`（字节由调用方给出）。用途单一是写面乐观锁——`plan_*` 以 `file_hash` 校验 `expect`、以 `file_hash_of` 填 `ModelWrite.hash`（写面语义归 `desktop-archi-model`）：

- **零第二份实现**：两者 SHALL 经既有私有 `hash_files` 累加 helper（按给定序逐文件累加「相对路径 + 空字节 + 字节 + 空字节」，输出 `sha256:` 前缀的十六进制摘要）；MUST NOT 另写一份 Sha256 拼装，`hash_files` 的**可见性不放宽**（仍是私有 helper）。
- **覆盖面封闭**：本组只覆盖**单个文件**；报告字段 `modelHash` SHALL 继续只覆盖 `graph/model/*.toml`，`assets_hash` SHALL 继续覆盖四类架构资产，两者口径逐字不变。两个新函数 MUST NOT 被写进报告、MUST NOT 取代 `modelHash` / `assets_hash`、MUST NOT 被用作缓存失效依据（本期零缓存）。
- **可比性边界**：文件名参与累加 ⇒ 单文件值**与目录粒度值（`modelHash` / `assets_hash`）数值不可比**（异名同内容两文件得不同值，同内容不同路径亦然）。唯一可比对象是「同一路径的前后取值」；消费面 MUST NOT 断言本组值与 `modelHash` / `assets_hash` 相等，文档与测试口径都按此写明。
- **写后等价锚**：`file_hash_of(file, content)` SHALL 逐字等于「把 `content` 落盘到 `file` 后 `file_hash(file)`」的返回值——写面把该值作为 `ModelWrite.hash` 交付，使调用方能把它直接作为下一次 `expect`（TOCTOU 闭环的前提）。
- **稳定与容错（沿用资产哈希条）**：同一份字节必得同一值，与文件系统时间戳无关；单文件读取失败 SHALL 以空字节参与累加（宁可哈希变化，MUST NOT 让消费侧因 IO 抖动失败）。纯读盘、零写盘、零 spawn。

#### Scenario: 形态与同盘稳定

- **WHEN** 对同一模型文件连续两次调用 `file_hash`，随后改动该文件一个字节再调一次
- **THEN** 前两次返回值逐字相等且形态为 `sha256:` + 64 位小写十六进制；第三次取值变化——同一路径上「值 != 上次值」即「文件已变」的判据成立

#### Scenario: 写后等价锚成立

- **WHEN** 取任一 `plan_*` 产出的 `content` 与 `hash`，用 `file_hash_of(file, content)` 独立重算，再把 `content` 落盘到 `file` 后调 `file_hash(file)`
- **THEN** 三次取值逐字相等（`hash` == `file_hash_of` == 落盘后的 `file_hash`）；把该值作 `expect` 再调一次 `plan_*` 返回 `Ok`——「写后新值 → 下一次乐观锁」闭环成立

#### Scenario: 不可与目录粒度哈希互比

- **WHEN** 对同一文件分别取 `file_hash`、含它的 `assets_hash(root)` 与报告 `modelHash`；另对两个异名同内容的文件各取 `file_hash`
- **THEN** 三者只共享 `sha256:` 前缀，数值 MUST NOT 被判等；两个异名同内容文件的 `file_hash` 亦不相等（文件名参与累加）——可比性边界由该条钉住

#### Scenario: 零独立拼装

- **WHEN** 审查 `crates/core/archi/src/drift/mod.rs` 与写面消费者 `crates/core/archi/src/edit/`
- **THEN** 全仓只有一处累加实现（`drift::hash_files`，仍为私有）；`edit/` 内零 `Sha256` / `sha2` 字面；`model_hash` / `assets_hash` / `check` 的实现逐字不变

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/scan/exclude.rs` | 排除矩阵 | 默认约定常量 + 配置 `exclude` 覆盖匹配（globset）；产出 `excluded[{ file, rule }]`；与工作区 `tests[].excludes` 零耦合 |
| `crates/core/archi/src/scan/ts.rs` | TS / JS 提取 | 静态 `import` / `export … from` 的 specifier + `typeOnly` + 行号；tsconfig / jsconfig `baseUrl` + `paths` 解析；不可判定 → `unresolved` |
| `crates/core/archi/src/scan/rust.rs` | Rust 提取 | workspace 清单解析（`Cargo.toml` + member glob，零子进程）→ crate 清单；模块树（`mod` 外部 / 内联 / `#[path]` / `cfg` 两臂）；`use` 树最长前缀匹配；孤儿与宏生成 → `unresolved` |
| `crates/core/archi/src/scan/owner.rs` | 归属单点（判据修正） | `owner_of(path) -> Option<fqn>`：元素 `path` 最长前缀；同长多命中 → `ambiguousOwner` + unmatched；`off` 元素覆盖 → unmatched。生成物候选集为**三候选**（整组剥离 `<name>.i.<ext> → <name>` ∪ 替换扩展名 `<stem>.i.<ext> → <stem>.<ext>` ∪ 主干对齐 = 与文件型 `path` 的去扩展名形态全等），对每候选各跑一遍最长前缀并合并定档；`normalize` / `prefix_matches` / `OwnerIndex::build` 语义零变化；同长多命中仍 `Ambiguous` |
| `crates/core/archi/src/scan/mod.rs` | 扫描编排（零判据改动） | `scan(root, mode, changed, config) -> ScanOutcome`：遍历 + 排除 + 归属 + 逐文件依赖收集；纯读盘、零写盘、零 spawn。两处 `owner_of` 调用点（源文件归属、`target_rel` 目标归属）自动获得并集判据，`gate = off` 分支语义逐字不变；`walk_source_files` / `is_source_file` 提为 `pub(crate)` 供文件树复用 |
| `crates/core/archi/src/scan/owner_test.rs` | 判据断言面（修正） | 三候选各正例（`crates/infra/archi/src/lib.i.rs` / `views/welcome-view.i.ts` / `components/agent/index.i.ts` / `src/dir.i.ts` 对 `src/dir.ts` 根）；`src/a.ts` 与 `src/a.tsx` 同场 ⇒ `Ambiguous`；白名单外后缀四条反例与 `src/dir.i.ts` 并集定档用例保持绿 |
| `.dev-team/architecture/config.json`（新增，见 `repo-archi-model`） | 扫描排除配置 | `{ "exclude": ["openspec/**"] }`（不带 `$schema`）；生效后 `openspec/` 下源文件由 `unmatchedFiles[]` 移入 `scan.excluded[]`，判定规则零变化 |
| `crates/core/archi/src/drift/mod.rs` | 判定单点 + 报告装配单点 | `check(CheckInput) -> Report`：事实 vs 声明对账、三档定级、豁免抑制、`status` 推导；`check()` 内调 `api::check` 装配 `api_findings`（与模型面并列）并经 `api::gating_findings` 取纳管子集参与 `status` 推导（口径：入口文档承诺已成立；子集内任一 `Error` 档 ⇒ `errors`，否则至少 `warnings`）；`passed` 判据追加「error 档 `apiFindings` 空」；命令面与门禁面唯一入口 |
| `crates/core/archi/src/drift/report.rs` | 报告结构与四组词汇单点 | `ArchiDriftReport` 既有 14 字段零改动 + 新增 `api_findings: Vec<ArchiApiFinding>`（线格式 `apiFindings`）；`REPORT_VERSION` = 3（1 无字段 / 2 有字段但 `status` 不读判据 / 3 纳管口径入 `status` 推导；本变更不递增）；四组 `ALL`（`ArchiCheckStatus` / `ArchiDriftKind` / `ArchiObservationKind` / `ArchiApiFindingKind`）；`ArchiApiFindingKind`（**十三值** + `ALL` + `as_str` + `severity()`）、`ApiFindingSeverity`（三值 `Off` / `Warn` / `Error`）、`ArchiApiFinding { kind, category, element, target, message, occurrences }`；`serde_json` 序列化 + `ArchiCheckStatus` 五值封闭；`WarningKind` 相关表述删除 |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | `load_config(root) -> Result<CheckConfig, String>`：读 `<archi_dir>/config.json`（经 `foundation::layout` 派生）；缺失即空；`deny_unknown_fields`；`ignore` 元素对 + reason 必填 + FQN 存在性校验 |
| `crates/core/archi/src/drift/report_test.rs` | 报告面测试 | `apiFindings` 空 / 非空两态、`version = 3`、纳管子集三条臂（契约在案 `error` 档 ⇒ `errors` / 契约在案 `warn` 档 ⇒ `warnings` / 承诺未成立 ⇒ 结论不变）、既有 14 字段逐字不变、JSON 往返、稳定序 |
| `crates/core/archi/tests/corpus/drift/expected/*.json` | 既有金样 | 十六份随「首错短路 + 纳管分档」显式重录并逐份留痕成因；`api-mismatch` case 保持非空 `apiFindings`；沿 `DESKTOP_GOLDEN_REWRITE=1` 显式重写 |
| `crates/core/archi/Cargo.toml` | 依赖扩展 | 新增外部依赖 `oxc_parser` / `oxc_allocator` / `oxc_resolver` / `syn`（+ `globset` 提为直接依赖）；仍零 Tauri / 零 store / 零 spawn / 零 `workflow` / 零 `config` 依赖 |
| `src-tauri/src/commands/archi/mod.rs`（`archi_drift`） | 命令面薄包装 | `archi_drift(root: String, mode: ArchiDriftMode) -> Result<ArchiDriftReport, String>`（`ArchiDriftMode` = `full` \| `incremental`，serde 小写词、specta `Type` 出线）：增量模式经 vcs 缝取 `change_edit_set(root, "HEAD")` 后调判定纯函数；全量模式直接调；命令层零判定规则。命令形态自 archi-file-tree-lazy-load 起为 `pub async fn` + `spawn_blocking`（执行线程纪律的唯一持有者是 `desktop-app-shell`「命令执行线程纪律」）；`archi_drift_inner` 的入参（`mode` / `&dyn ArchiveVcsPort` / `CancelFlag::never()`）与错误文案零改动；命令面零取消、零去重、零节流（并发扫描为在案已知限制） |
| `crates/core/archi/tests/` | 语料与预算 | `corpus/<case>/` + `expected/<case>.json` + `golden_test.rs` + Rust 模块树语料集 + `perf.rs`（release p95）；`tests/README.md` 记实测表 |

### API: `crates/core/archi/src/drift/{mod,report}.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `REPORT_VERSION` | 保持 3 | 本变更不递增：字段面无增删，变的只是判据取值 / 档位 / 纳管口径；兼容说明三点（1 无字段 / 2 有字段但 `status` 不读判据 / 3 纳管进 `status`）逐字保留 |
| `derive_status` | 改 | 纳管子集入参保留；新增 `errors` 分支（子集含 `error` 档）；`warnings` 分支收为「子集非空且无 `error` 档」；`passed` 派生面追加「error 档 `apiFindings` 空」；其余四值序不变 |
| `drift::check` | 改 | `api_findings` 与纳管子集各自装配，子集口径换为「入口文档承诺已成立」；报告字段 / 排序 / 语料面零改动 |
| 扫描 / 归属 / 定级 / 豁免 / 配置 / 单源 / 预算 | 零改动 | 七条既有 requirement 逐字不变 |

### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `tests/corpus/drift/expected/*.json` | 16 份重写 | `version` 2 → 3；`api-mismatch.full.json` 的 `status` 由 `clean` 变 `warnings`（契约在案判据纳管），其余 15 份除 `version` 外逐字不变 |
| `tests/corpus/drift/api-mismatch/models/01-app.toml` | 注释随动 | 文件头「契约面 MUST NOT 进 `status` 推导 …… `status = clean`」改为纳管口径（`status = warnings`） |

### 模块增量：纳管口径换面（module-doc-field-docs-retirement）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `crates/core/archi/src/drift/report.rs` | 报告结构与词汇 | `ArchiApiFindingKind` **十三值** + `ALL` + `as_str` + `severity()`（三值档位）；`ArchiDriftReport.api_findings`；`REPORT_VERSION = 3` 不递增；`WarningKind` 相关表述删除 |
| `crates/core/archi/src/drift/mod.rs` | 状态推导 | `check()` 装配 `api_findings` 并取纳管子集；`derive_status` 增加 `errors` 分支（纳管子集含 `error` 档）；`warnings` 分支条件调整为「纳管子集非空且无 `error` 档」；`passed` 判据追加「error 档 `apiFindings` 空」 |
| `crates/infra/archi/src/runner.rs`（`LocalArchiCheck`） | 门禁执行体 | 结论只取报告既有字段；`passed` 的口径变化经 `drift::check` 单点传导，执行体 MUST NOT 自行改写（本文件零逻辑改动，只随同源语义变化） |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | 零改动：`ignore` / `exclude` 两键封闭 + `deny_unknown_fields`；求值顺序写死在 `check.rs`，MUST NOT 引入配置键 |
| `crates/core/archi/tests/golden_test.rs` + `corpus/drift/**` | 报告面语料 | 十六份金样随「首错短路 + 纳管分档」显式重录并逐份留痕成因；`DESKTOP_GOLDEN_REWRITE=1` 显式重写 |

### 模块增量：initialize 基线架构检查（init-check-archi）

| 模块 | 职责 | 关键契约（Function / API） |
|------|------|------|
| `crates/core/archi/src/drift/mod.rs` | 判定单点（零逻辑改动） | `check(CheckInput) -> Result<Report, CheckError>`：`mode` 为入参、`changed` 全量模式忽略；`derive_status` 与模式无关；零写盘、零 spawn |
| `crates/core/archi/src/drift/report.rs` | 报告形状（零改动） | `ArchiDriftMode { Full, Incremental }`（`as_str` → `full` / `incremental`）、`ArchiDriftReport.mode` / `.change` / `.base` 字段面与 `version = 3` 不变 |
| `crates/core/archi/src/scan/**` | 扫描与归属（零改动） | 全量 / 增量共用同一遍历、排除矩阵与 `OwnerIndex` |
| `crates/infra/archi/src/runner.rs` | 落盘消费面 | port `ArchiCheckMode` → `ArchiDriftMode` 唯一映射；全量 / 增量同树落 `reports/archi/<timestamp>.json`（目录经 `foundation::layout::change_reports(root, name, ReportSlot::Archi)`） |
| `src-tauri/src/commands/archi/mod.rs` | 命令面（零改动） | `archi_drift(root, mode)` 两模式语义不变：`full` → 空变更集、进程内返回、零写盘 |

### 模块增量：资产哈希与引擎调用面（archi-rule-agent-prompt-sync）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/mod.rs` | 资产哈希（新增公开面） | `pub fn assets_hash(root: &Path) -> String`：覆盖面 = `graph/model/*.toml` + `models/**/*.md` + `models/**/*.schema.json` + `graph/INDEX.toml`（路径经 `foundation::layout` 派生）；稳定序「相对路径 + 字节」累加、`sha256:` 前缀；缺失目录 / 文件按不参与累加收敛、读失败按空字节参与；纯读盘、零写盘、零 spawn |
| `crates/core/archi/src/drift/mod.rs`（既有面零改动） | 判定单点 | `check(CheckInput) -> Result<Report, CheckError>` 与 `model_hash` 语义逐字不变；`modelHash` 仍只覆盖 `graph/model/*.toml`；新增调用面只改「谁调」，不改判定 |
| `crates/infra/agent/src/sdk/archi_drift_view.rs`（新，归属 infra） | 引擎侧投影单点 | `drift_summary` / `drift_entries` / `drift_files`：从同一 `Report` 逐级加字段；工具响应与收口 notice 共用 `summary`（notice 另加 `changedAssets`） |
| `crates/infra/agent/src/sdk/archi_tool.rs` / `sdk/preclose.rs` | 引擎两调用面 | 恒 `Full` + `changed: &[]` + `change: None` + `CancelFlag::never()`；零写盘（不落 `reports/archi/**`） |
| `crates/infra/archi/src/runner.rs` / `src-tauri/src/commands/archi/mod.rs` | 零改动 | 门禁 runner 两模式与命令面两模式语义逐字不变（本变更加的是引擎侧两处调用面，不减既有面） |

### Function: `crates/core/archi/src/drift/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `assets_hash` | 新增 | 四类资产聚合哈希；与 `model_hash` 共享累加 helper，覆盖面不同 |
| `model_hash` | 零改动 | 仍只覆盖 `graph/model/*.toml`；报告 `modelHash` 口径不变 |
| `check` / `derive_status` / `Report` | 零改动 | 判定、定级、`status` 推导与报告字段面逐字不变 |

### API: 引擎两调用面

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_drift` 工具分支 | 新增（详见 `desktop-archi-agent`） | `scope` 三值；恒全量；`cap_result` 收口 |
| `preclose`（`BeforeDoneHook` 实现） | 新增（详见 `desktop-archi-agent`） | 自然收敛前一次全量判定；装配由 `SessionInjections.before_done = ArchiPreclose` 档位表达；失败面 `archi_preclose_skipped` |

### 模块增量：依赖 API 两桶对账（relation-api-dependency-check）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/scan/mod.rs` | 扫描事实面（名字通道） | `ImportFact` / `DependencyEdge` 各增 `names: Vec<String>`（去重 + 字典序单点；空 = 取不到名字）；既有字段与归属 / 排除 / 定级语义逐字不变；`gate = off` 分支零改动 |
| `crates/core/archi/src/scan/rust.rs` | Rust 取数 | `use` 树同时产出「路径」（供前缀匹配）与「尾段」（供名字）；`Rename` 取被引入名、`Glob` / `self` 不产名；`resolve` 签名与语义零改动（名字不走前缀匹配） |
| `crates/core/archi/src/scan/ts.rs` | TS / JS 取数 | `ImportDeclaration` 的具名 specifier 与 `ExportFromDeclaration` 的具名清单产名（`type` 前缀剥除）；default / namespace / `export *` 不产名；specifier 解析与 `unresolved` 面零改动 |
| `crates/core/archi/src/drift/mod.rs` | 两桶对账 + 求差单点 | `pub fn api_buckets(declared: &[String], used: &[String]) -> (Vec<String>, Vec<String>)`；对账后按关系 `apis` / `types` 至少一张非空产出两桶（对账清单为并集；`used ∖ declared` 按 `from.gate` 落 `errors` / `warnings`，`declared ∖ used` 落 `observations`），`message` 并列两种成因；既有三类漂移与豁免 / `status` 推导零改动 |
| `crates/core/archi/src/drift/report.rs` | 报告结构与词汇 | `ArchiDriftKind` 增 `UndeclaredApi`（`ALL: [Self; 5]` + `as_str` 线格式 `undeclaredApi`）；`ArchiObservationKind::UnusedDeclaration` 注释由「本期不产出」改为「`declared ∖ used` 时产出」（`ALL` 仍二值）；`ArchiDriftReport` 字段集与 `REPORT_VERSION = 3` 逐字不变 |
| `crates/core/archi/src/drift/report_test.rs` | 报告面测试 | `ArchiDriftKind::ALL.len()` 4 → 5、`as_str` 逐值对拍随动；新增「`unusedDeclaration` 不进 `status` / `passed`」与「条目键集不变」用例 |
| `crates/core/archi/tests/corpus/drift/**` | 报告面语料 | 16 份既有金样零变化；**新增 case**（`api-declared-exact` 双桶皆空 / `api-used-not-declared` 缺一项 / `api-declared-not-used` 多一项 / `api-absent` 两清单皆省略零噪声；`types-reconciliation` 并集对账），各自登记进 `DRIFT_CASES`；golden 只经 `DESKTOP_GOLDEN_REWRITE=1` 显式重写 |
| `crates/core/archi/src/relation.rs`（新，消费面） | 求差第二消费面 | `relation_detail` 调 `api_buckets`（MUST NOT 自写集合差）；本能力只出「求差口径与不缓存」这两条约束，DTO / 命令形状归 `desktop-archi-model` |

### Function: `crates/core/archi/src/drift/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `api_buckets` | 新增 | 纯函数求差，两侧去重 + 字典序；`used ∖ declared` / `declared ∖ used` |
| `check` | 改 | 对账后追加两桶装配（两清单至少一张非空的关系；对账清单为 `apis ∪ types`）；其余判定 / 豁免 / `status` 推导逐字不变 |
| `derive_status` / `Report` / `passed` | 零改动 | 结论面不吃 `unusedDeclaration`；`undeclaredApi` 只经 `errors` / `warnings` 既有通道 |

### API: 词汇与报告

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiDriftKind` | 4 → 5 值 | 新增 `UndeclaredApi`（线格式 `undeclaredApi`）；`ALL` 长度断言随动 |
| `ArchiObservationKind` | 零扩张（二值） | `UnusedDeclaration` 由空位转产出；值集与 `ALL` 不变 |
| `REPORT_VERSION` | 保持 3 | 字段面零增删（名字进 `message`），不足以为版本递增提供理由 |

### 模块增量：noPath 按 kind 分档（archi-model-path-and-silent-trap）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/mod.rs` | 模型警告单点（本变更收窄一处） | `path.is_empty()` 分支改为 `matches!(element.kind, ElementKind::Package \| ElementKind::Module)` 才 push `NoPath`；`domain` / `composite` 空 `path` 不产条目；`message` 字符串逐字不变；`model_warnings.push(` 仍两处、`errors.push(` 仍三处；`use crate::dto::{self, ElementKind, GateTier};` |
| `crates/core/archi/src/drift/report.rs` | 词汇单点（只改 doc） | `ArchiDriftKind` 仍五值、`ALL` 序不变、`as_str` 不变；`NoPath` 变体 doc 与枚举级总述的 `noPath` 括注同批改写（两处都经 specta 落到 `bindings.ts` 的 JSDoc） |
| `crates/core/archi/src/drift/mod_test.rs` | 判据断言面 | 既有 `noPath警告`（`Ghost` = `module`）逐字不动；新增 `composite` / `domain` 空 `path` 零警告与 `package` 空 `path` 仍报三条 |
| `packages/desktop/src/types/generated/bindings.ts` | 生成物（勿手改） | `bindings:export` 重导；预期 diff = `NoPath` 两处 JSDoc，`bindings.zod.ts` 零 diff |

### Function: `crates/core/archi/src/drift/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `check(CheckInput) -> Result<Report, CheckError>` | 改（仅 ④ 分支） | `noPath` 的入面从「所有空 path 元素」收窄为「`package` / `module` 空 path」；`pathNotFound` / 归属 / 定级 / 豁免 / `status` 推导 / `passed` 逐字不变 |
| `derive_status` / `Report` | 零改动 | 五值 `status`、纳管子集、`apiFindings` 装配与排序不变 |

### API: 报告线格式（零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiDriftKind::NoPath` | 语义收窄、词面不变 | 线格式词仍 `noPath`；五值 `ALL`、`as_str` 与金样匹配面不变 |
| `model.warnings` 结构 | 零改动 | 条目字段仍 `kind` / `from` / `to` / `message` / `occurrences`；本变更只减少条目，不新增字段 |

### CLI: `archi_drift` / 门禁

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_drift(root, mode)` | 读数变化 | 本仓 `model.warnings` 由 6 条变 0 条；其余字段逐字不变 |
| 语料金样 | 零改动 | 20 份 `expected/*.json`（17 full + 3 incremental）逐字节不变（唯一含 `noPath` 的两份其 `App` 是 `package`） |

### 模块增量：判据词汇十值与纳管换锚（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 报告结构与四组词汇单点（**本变更只随判据词汇收缩**） | `ArchiDriftReport` 既有 14 字段零改动 + `api_findings: Vec<ArchiApiFinding>`（线格式 `apiFindings`）；`REPORT_VERSION` = 3 不递增；四组 `ALL` 常量（`ArchiCheckStatus` / `ArchiDriftKind` / `ArchiObservationKind` / `ArchiApiFindingKind`）；**`ArchiApiFindingKind`（十值 + `ALL` + `as_str` + `severity()`）**、`ApiFindingSeverity`（三值）、`ArchiApiFinding { kind, category, element, target, message, occurrences }`；`ArchiCheckStatus` 五值封闭；`WarningKind` 相关表述删除 |
| `crates/core/archi/src/drift/mod.rs` | 判据装配与 `status` 推导 | `api_findings` 经 `api::findings` 单点；`derive_status` 五值分档逐字不变；纳管子集口径换锚（`declared` ∧ schema 在盘）归 `desktop-archi-api-check`，本能力只保证「纳管子集非空 ⇒ 至少 `warnings`；含 `Error` ⇒ `errors`」的推导不变 |
| `crates/core/archi/src/drift/{report,mod}_test.rs` | 语料 | 十三值断言改十值；`status` / `passed` 的五值分档语料逐字保留；新增「`api = none` 带 schema 不纳管」一例 |

### 零改动面（同批断言）

| 对象 | 理由 |
|---|---|
| 扫描 / 归属 / 三桶 / 豁免 / 配置（`scan` / `owner` / `config`） | 本变更不动代码与模型面 |
| `message` 之外的报告字段与形状 | 只有 `docMissing` 的 `message` 文案随口径换面改写（38 条），字段面零增删 |
| `reports/archi/**` 运行产物 | 门禁运行产物，不入库、不作判红面 |

### 模块增量：归属面放开与观察项退役（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 报告结构单点 | `REPORT_VERSION = 4`；`observations` 字段删除；`ArchiObservationKind` 删除；`ArchiDriftKind` 七值（`ALL: [Self; 7]`，两新值末位）；`model.byGate` 与条目 `gate` 保留（注释标明零定级语义） |
| `crates/core/archi/src/drift/mod.rs` | 判定与装配单点 | `derive_status` 收成一条（P1/P3 → `errors`、P2/P4/判不了 → `warnings`）；`passed` 三合取；`check()` 去掉模式入参与纳管子集 |
| `crates/core/archi/src/drift/fact.rs`（新） | 元素事实单点 | `element_has_code(root, element) -> bool`：`walk_source_files` + 既有归属，判「`path` 下存在至少一个源文件」；零 `entry` 读、零编译 |
| `crates/core/archi/src/scan/**` | 归属面 | `Owner` 去档位分支（`gate = off` 不再排除匹配）；`matched[]` 非空；排除规则（默认 13 条 + 配置追加）零改动 |
| `crates/core/archi/src/relation.rs` | 定向取样消费面（`ScanInput` 换面的第二处调用点） | 构造改 `files: Some(&from_side_sources(..))`；删 `ArchiDriftMode::Incremental` 引用；`relation_detail` 的返回面与求差逻辑零变化 |
| `crates/core/archi/src/drift/mod_test.rs` | 判定语料（**①/①ᵃ 档位语料的单点归属**） | ①/①ᵃ 两档（元素有代码 ⇒ `errors[]`；无代码 ⇒「未激活」`warnings[]`）与三条降级（`path` 下无源文件 / 引用方命中 `scan.unresolved` / 引入方零跨元素 import 事实）、②/②ᵃ 恒 `warn`、`derive_status` 单条；同语料 MUST NOT 在 `api/check_test.rs` 重复（判据族单点） |
| `crates/core/archi/src/drift/report_test.rs` | 词汇与版本语料（drift 侧） | `version = 4`、`ALL` 长度 7 且五值旧序不变、`observations` 反向断言、`ArchiObservationKind` 零定义；drift 侧的 ①/①ᵃ 档位用例归上行（MUST NOT 两处各写一份）；同一文件的**契约侧**档位派生用例归 `desktop-archi-api-check` 的 Module Contract（两侧互不重复） |
| `crates/core/archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 报告面语料 | 金样按 `version 4` / 七值 / 无 `observations` 重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`DRIFT_CASES` 登记面零改动 |

主基线既有行逐字沿用；本变更受影响模块与**被取代的原文 clause** 如下：

| 项 | 变化 | 描述 |
|---|---|---|
| 「文件归属与两套解析器一套归属逻辑」的 off clause | **取代** | 原文「只被 `gate = off` 元素覆盖的文件 SHALL 计入 `scan.unmatchedFiles[]`（不产生任何违例；off 的语义是「本模块不参与判定」）」由本 delta 的「归属面覆盖全部 `path` 非空元素」取代；`Owner` 枚举的档位分量删除，其余归属判据（最长前缀 / 不确定不任选 / 生成物三候选并集 / 无主文件 / `noPath` 按 `kind` 分档）逐字保留 |
| 「豁免两层与留痕」 | 零改动 | `ignore` 元素对 + 行内注释、reason 必填、glob 粒度拒收、`suppressed` 留痕逐字不变（**存量 ① 清理的合法出口就是它**：不能补声明的边用 `ignore` + reason，MUST NOT 用 `exclude` 掩盖判定面） |
| 「扫描范围与测试文件排除正交」 | 零改动 | 默认排除 13 条与「测试文件跨元素引用不产生违例」的理由逐字不变 |
| 「架构域看护配置（豁免与扫描排除）」 | 零改动 | `config.json` 两键（`ignore` / `exclude`）与非法条目的 `Err` 面逐字不变 |
| 「判定单源与消费面同源」 | 语义随动 | 命令面与门禁面仍逐字段相等（除 `timestamp` / `change`）；「模式」这一维从对照面移除 |
| 「运行期预算与语料」 | 语义随动 | 预算锚改按**全仓**（本仓 432 可扫文件）测；p95 ≤ 3 s 口径写进 `desktop-archi-gate` 的 delta |
| 「资产哈希（assets_hash）与报告 modelHash 的分工」 | 零改动 | 两项哈希的取数面与用途逐字不变（本变更零模型字节改动 ⇒ `modelHash` 两次运行相同） |
| 「依赖 API 两桶对账与求差单点」 | 零改动（档位随动） | 两桶口径、`unusedDeclaration` 的双成因 `message`、「同一个值不承载两种缺口」的唯一豁免点逐字保留；变的只是两桶落 `errors` / `warnings` 的档位（由 P3 派生） |
| 「单文件哈希（写面乐观锁粒度）」 | 零改动 | `archi_module` 的 `fileHash` 取数面与用途逐字不变 |

### 模块增量：ambiguousOwner 由 P2 改判 P1 与处置层派生单点（element-root-uniqueness）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `drift_severity` | 换一行 | `ArchiDriftKind::AmbiguousOwner` 的类别由 `ImplementationUndeclared`（P2）改 `Contradiction`（P1）——恒 `Error`，与 `element_has_code` 无关。`severity` / `tier` 与其余六个 `kind` 的类别映射逐字不变 |
| `FixScope` | 新增 | 封闭九值 `ElementExists` / `Kind` / `Hierarchy` / `Relation` / `RelationApis` / `Path` / `Entry` / `Schema` / `Doc` + `ALL: [Self; 9]` + `as_str()`（`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`）；`pub enum`，**零 `Serialize` / 零 `specta::Type`**（进程内派生态） |
| `FixTarget` | 新增 | 封闭二值 `Topology` / `Registry` + `ALL` + `as_str()`（`topology` / `registry`）；同上零线面 |
| `FixScope::layer` | 新增 | `fn layer(self) -> FixTarget`——唯一的层派生点（四拓扑 / 五登记）；MUST NOT 表达相位 |
| `drift_fix_scope` / `api_fix_scope` | 新增 | `fn drift_fix_scope(ArchiDriftKind) -> FixScope`（七行）/ `fn api_fix_scope(ArchiApiFindingKind) -> FixScope`（十一行）；与 `severity` / `drift_severity` 同形，MUST NOT 做成 `kind` 的方法；`match` 穷尽 ⇒ 新增 `kind` 编译期红 |
| `ArchiDriftKind` / `ArchiApiFindingKind` / `ApiFindingSeverity` / `tier` / `Principle` | 零改动 | 词汇长度（七 / 十一 / 二）、`ALL` 字面量、`tier` 的档位规则、私有 `Principle` 五值逐字不变 |

#### API: 处置层派生单点（`FixScope` 全表，18 行）

| `ArchiDriftKind`（七值） | scope | `ArchiApiFindingKind`（十一值） | scope |
|---|---|---|---|
| `undeclaredDependency` | `Relation` | `apiEntryMissing` | `Entry` |
| `unfulfilledDeclaration` | `Relation` | `apiMissing` | `Schema` |
| `unusedDeclaration` | `RelationApis` | `apiUndeclared` | `Schema` |
| `undeclaredApi` | `RelationApis` | `apiSignatureMismatch` | `Schema` |
| `pathNotFound` | `Path` | `apiUnexpected` | `Schema` |
| `noPath` | `Path` | `apiShadowing` | `Schema` |
| `ambiguousOwner` | `Path` | `apiRefMissing` | `Schema` |
| — | — | `apiNestedCrossCrate` | `Hierarchy` |
| — | — | `apiConstructorDeclared` | `Schema` |
| — | — | `docMissing` | `Doc` |
| — | — | `schemaMissing` | `Schema` |

由 `RelationApis → Registry`、`Hierarchy / Relation / ElementExists / Kind → Topology` 即得两段结论，**不需要第三段**。两处判据值得记（都按字段归属定档，不按桶）：`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两段（前者「关系存在、代码没有」、后者「`apis` 名字没出现」）；`apiMissing` / `apiSignatureMismatch` 的事实虽在代码里，处置却可能只是补资产（登记段原文已含「或补资产」）。

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| findings 分桶 | 换面 | `let mut warnings = outcome.findings.clone()` 改为逐条 `push_by_tier(&mut errors, &mut warnings, report::drift_severity(entry.kind, false), entry)`——`findings` 目前只含 `ambiguousOwner` 一种，但接法是面向未来的通用式（MUST NOT 写 `match entry.kind` 的临时分支，那会成为档位表的第二份） |
| `push_by_tier` / `derive_status` / `passed` 三合取 | 零改动 | 既有助手与推导序逐字保留；`error` 档含义不变，只是 `ambiguousOwner` 现在也进 `errors` |
| `model_section` / `model_warnings` | 零改动 | 模型面警告仍只含 `noPath` / `pathNotFound`（`ambiguousOwner` 从不在模型面装配里） |

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| 归属循环的 `Owner::Ambiguous` 分支 | 换面 | 由「每个文件 push 一条 `ambiguousOwner`」改为「按候选集（排序后 join）聚组，循环结束逐组 push 一条」：`occurrences` 承载该组全部文件（不截断）、`message` 点名候选与文件计数；`unmatched_files` 仍逐文件 push（事实面不聚合） |
| `scan/owner.rs` 的 `Owner` / `normalize` / `strip_candidates` | 零改动 | 归一边界、三候选并集、`Ambiguous` 分支逐字不变（本变更不碰归属判据，只改结论的聚合粒度） |
| `scan/exclude.rs` 与 `drift/config.rs` 的排除 / 豁免规则 | 零改动 | 默认约定 + `config.exclude` + 豁免两层逐字不变 |

#### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../archi/src/drift/mod_test.rs` | 语料（新增） | findings 分桶：`ambiguousOwner` 落 `errors[]`、`status = errors`、`passed = false`；既有五值推导语料逐字保留 |
| `.../archi/src/scan/mod_test.rs` | 语料（新增） | 同候选集 N 文件 → 1 条 + N 个 `occurrences`、`unmatchedFiles[]` 长度 N；两个不同候选集 → 两条 |
| `.../archi/src/drift/report_test.rs` | 语料（新增） | `drift_severity(AmbiguousOwner, _)` 两档均 `Error`；`FixScope::ALL` 九值、`FixTarget::ALL` 二值、`layer()` 四 / 五分组、两张映射表逐行对表（上表即用例）；零 serde / 零报告键（反向断言） |
| `.../archi/tests/vocabulary_test.rs` | 零改动 | 三组词汇长度与词面逐字不变（`ambiguousOwner` 换桶不改词汇） |
| `.../archi/tests/corpus/**` + `tests/golden_test.rs` | 零改动 | 金样只随词汇 / 字段面变化；本变更两者皆不动。本仓重复根 0 处 ⇒ 金样不触发换桶（若夹具含 `ambiguousOwner`，按「进 `errors`」重跑并人工确认 diff 范围） |

### 模块增量：归属两态、范围判据与资产哈希（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/scan/owner.rs` | 归属（两态 + entry 索引） | `Owner::Ambiguous` / `strip_candidates` / `OwnerEntry.stem` 删除；`Owner` 两值；entry 索引（见 `desktop-archi-api`） |
| `crates/core/archi/src/scan/mod.rs` | 事实产出 | `ambiguousOwner` 产出点删除；`unmatchedFiles[]` 逐文件留痕逐字保留 |
| `crates/core/archi/src/scan/mod_test.rs` | 事实产出测试面 | `ambiguousOwner` / `Owner::Ambiguous` / `FileTreeMark::ambiguous` 断言面 9 处收敛：`归属不确定零成因特判` 改两态 + 四值；同根扫描场景改判「装载期停摆、扫描面不构造该形态」 |
| `crates/core/archi/src/drift/mod.rs` | 判据产出 | `siblingOverlap` / `ancestorContainment` 新产出（纯字符串，零读盘）；`noPath` 的 `kind` 判据只留 `package` / `module`；`collect_assets` 三类；`AmbiguousOwner` 引用零命中 |
| `crates/core/archi/src/drift/config.rs` | 配置面（两键 → 三键） | `pathRules.disabled[] { rule, reason }`；`rule` 封闭二值、`reason` 必填非空白；`deny_unknown_fields` 保留；缺省全开 |
| `crates/core/archi/src/drift/report.rs` | 词汇与处置层 | `ArchiDriftKind::ALL` 8 值（−`ambiguousOwner`，+`siblingOverlap` / `ancestorContainment`）；`drift_fix_scope` 八行（两新 kind → `Path`）；`FixScope` / `FixTarget` 仍零 serde |
| `crates/core/archi/src/drift/report_test.rs` | 词汇断言 | `ArchiDriftKind::ALL` 7 → 8、`DiagnosticKind::ALL` 9 → 11；`drift_severity` 逐值表与 `drift_fix_scope` 八行随 `ALL` 对拍（长度即红灯） |
| `crates/core/archi/src/drift/mod.rs`（`assets_hash`） | 资产哈希 | 覆盖面四类 → 三类（删 `graph/INDEX.toml`） |

### API: 报告面（零字段增删）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiDriftKind` | 7 → 8 | `ambiguousOwner` 删；`siblingOverlap` / `ancestorContainment` 末位追加；`as_str` 与 `ALL` 双向对拍 |
| `status` / `passed` | 零改动 | 三合取与五值推导逐字不变；两条新判据恒 warn |
| `version` | 零改动 | 仍为 4（字段面零变化） |
| `assets_hash` | 覆盖面变化 | 三类资产；签名与累加口径不变 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 前端漂移标记 | `main` / `errors` / `warnings` 三态呈现零改动；`ambiguous` 徽章归文件树能力（见其 delta） |
| 门禁 | `ArchiCheck` 步的 `status` / `passed` 语义零改动；反馈取段随 `drift_fix_scope` 八行对表（见 `desktop-archi-gate`） |
| 报告落盘 | 号 / 目录 / 淘汰纪律零改动 |


### 模块增量：消费侧依赖种类与严格对账（relation-consumer-kind）

关系的 `apis` / `types` 从「提供方 symbol 类别」改为**消费侧依赖种类**：值依赖进 `apis`，类型依赖进 `types`；公共 class 可进任一清单，`x-class` / `x-function` 不再独占 `apis`。扫描事实带逐名种类，漂移对账按两张清单**严格匹配**。

- **扫描事实**：`ImportFact` / `DependencyEdge` 增 `type_names`（`names` 的类型子集）、`name_blind`（glob / namespace / `export *`）、`reexport`（Rust `pub use` / TS `export … from`）。TS 逐名读 `import_kind` / `export_kind`；Rust 以表达式路径首段判值引用（方法调用 receiver 不追类型、结构体字面量算类型；宏调用实参内表达式路径按表达式重解析，模式宏只取首参表达式，非求值宏与 `macro_rules!` 模板不计），别名按本地名回溯。
- **`.i.*` 排除**：`scan` 的源文件枚举用 `is_generated_file_name`（与孤儿扫描同一谓词）跳过生成物；消费方 `import` 生成物的事实保留。
- **严格对账**：`edge_used_for` 先判种类再套 `companion_map`，值优先聚合；`api_buckets_by_kind` 各调一次 `api_buckets` 产出四桶。`undeclaredApi` 与 `unusedDeclaration` 各按种类出条目，文案点名「值依赖 / 类型依赖」与来源清单。`globImport` 为新增 P2 warning，`drift_fix_scope` → `Relation`。
- **检查面**：`apiMissing` 按 `kind + name` 判存在，不按 `face` 分叉（type-only 面收窄后同 kind 仍算实现）；`apiUndeclared` 排除 `type_only` 来源符号；`relation_mismatches` 判关系名字是否在目标 `public_surface`（`properties` 键），不在即报；公共导出名进 `types` 合法。**已知缺口**：TS 无编译期见证，脚本不再保证实现存在性，由基于接口定义的契约单测兜底（Rust 仍有 `const _: <F> = super::<f>` 见证）。
- **生成物**：Rust 模块 function 增 `pub type <F> = fn(…) -> …;` 伴生类型别名，见证行引用别名（与 `.i.ts` 的 `export type <F>` 同构）；消费方类型依赖可 import `<F>`，`companion_map` 归回函数键。
- **呈现**：API 面板的依赖角标经 `callersOf` 按名字合并 `apis` 与 `types`（同一 `from` 去重 + `localeCompare`），不再按目标符号组固定查一张表。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/scan/mod.rs` | 事实模型与枚举 | `ImportFact` / `DependencyEdge` 四新字段；`.i.*` 源文件排除；`is_generated_file_name` 谓词迁入 scan |
| `crates/core/archi/src/scan/ts.rs` | TS 逐名种类 | 逐名 `type` 标记进 `type_names`；namespace / `export *` 标 `name_blind`；`export … from` 标 `reexport` |
| `crates/core/archi/src/scan/rust.rs` | Rust 值引用判据 | `ValueRefs` 访客（syn `visit`）；别名按本地名回溯；`pub use` 按值（reexport 标记）；glob 标 `name_blind` |
| `crates/core/archi/src/drift/mod.rs` | 种类装配与严格对账 | `UsedKinds` / `edge_used_for` / `KindBuckets` / `api_buckets_by_kind`；`globImport` finding；declared ∖ used 在两桶各出一条 |
| `crates/core/archi/src/drift/report.rs` | 词汇 | `ArchiDriftKind::GlobImport`（末位，`ALL` 九值）；`drift_severity` P2 warn；`drift_fix_scope` → `Relation` |
| `crates/core/archi/src/relation.rs` | 详情面 | 四严格桶的并集进既有 `usedNotDeclared` / `declaredNotUsed` 字段（字段面零扩张） |
| `crates/core/archi/src/api/extract/mod.rs` | 面收窄 | `SymbolFace::type_only` → 恒 `Type`；`ApiSymbol.type_only` 来源标记；成员与继承随类型面入集 |
| `crates/core/archi/src/api/check.rs` | 检查面 | `apiMissing` 去掉 face 过滤；`apiUndeclared` 排除 type-only 来源；`relation_mismatches` 允许公共导出名进 `types`，判据射程扩到 `public_surface` 全名面 |
| `crates/core/archi/src/api/emit/rust.rs` | 生成物 | `op_function_type` 单点；`pub type <F>` + 见证引用；`constructible` 见证不变 |
| `packages/desktop/src/views/architecture/lib/surface-usage.ts` | 入向反查 | `callersOf` 合并两张清单；`surfaceUsage` 两表保留 |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 面板 | 查表改 `callersOf`，组别不再决定查哪张表 |
| `crates/core/archi/tests/corpus/drift/types-reconciliation/**` | 金样 | 消费方改 `import type` 后按严格种类重写；`api-declared-not-used` 文案随动 |
| `crates/core/archi/tests/corpus/emit/**` | 金样 | Rust function 别名 + 见证引用形态 |

### 模块增量：ignore 按检查项屏蔽与 suppressed 五键换面（archi-config-ignore-check-scope）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Core.Archi`（`packages/desktop/src-tauri/crates/core/archi/`） | 看护配置两键 + 双形态 `ignore`；抑制八处生效点；报告形状与版本；内联豁免与 `pathRules` 下线 | `drift/config.rs`：`CheckConfig { ignore, exclude }`（`path_rules` 删除）、`IgnoreRule` 两形态锚点 + `checks` + `reason`（互斥校验）、`RawIgnoreRule` 形态补全 / 混写 `Err`、`checks` 必填非空 + 21 值由两组 `ALL` 拼出 + 未知值 / arity 不匹配 `Err` 并列合法值、`RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` 全删、`deny_unknown_fields` 保留；`drift/mod.rs`：查表带 `kind`（单点）、元素级三值新挂点、`path_range_entries` 去 `rules` 参数接 checks 过滤、`undeclaredApi` / `globImport` 新建通道、`api::check` 产出后按锚点过滤（`api::check` 零配置）、过滤在 `derive_status` 前、第 3 层内联分支删除；`drift/report.rs`：`REPORT_VERSION` 4 → **5**、`ArchiDriftSuppressedEntry { kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }`、`ArchiSuppressVia` 删除；`scan/mod.rs`：`INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` 删除；语料：`drift/{config,mod,report,fact}_test.rs` + `scan/mod_test.rs` + `tests/vocabulary_test.rs` + `tests/corpus/drift/**`（`inline-suppressed` 摘除、`config-suppressed` 改新形、余 22 份金样 `version` 4 → 5 重录，`DESKTOP_GOLDEN_REWRITE=1`） |
| `Backend.Infra.ArchiRuntime`（`packages/desktop/src-tauri/crates/infra/archi/`） | 门禁夹具随动 | `runner_test.rs` 的跨 crate 嵌套夹具由 `pathRules.disabled` 改新形态 `ignore` 成对条目（`checks: ["ancestorContainment"]`）；runner 本体零逻辑改动 |
| `Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/`） | 生成物投影 | `bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`：`ArchiDriftSuppressedEntry` 新五键、`ArchiSuppressVia` 消失；零新增 DTO 类型、零新增命令；MUST NOT 手改 |
| `Desktop`（`packages/desktop/src/`） | 测试面绑定断言随动 | 绑定面词汇 / 结构断言随动（`ARCHI_DRIFT_KINDS` 与 suppressed 形状）；产品代码零改动 |
| `Backend.Shell`（`packages/desktop/src-tauri/src/`） | 绑定面 DTO 清单与变更流报告版本断言的窄例外随动（Q-1 裁决） | 仅两份测试文件：`bindings/mod_test.rs` 删 `"ArchiSuppressVia"` 两处名单项并改计数（`DTO_TYPES` 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`）；`commands/change_flow/mod_test.rs` 两处 `report["version"] == 4` 断言 → 5；命令面、`all_commands!` 注册表与其余文件零改动 |

### Function: `crates/core/archi/src/drift/config.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `load_config` | 改 | 两键封闭；`ignore` 双形态校验（互斥 / 补全 / 模型内 FQN / `checks` 必填非空 / 21 值 / arity 匹配 / `reason` 非空白）；`pathRules` 走未知键废弃 |
| `IgnoreRule` | 形状换面 | 两形态锚点（`element` 或 `from` + `to`）+ `checks` + `reason` |
| `PathRules` / `PathRule` / `parse_path_rules` | 删除 | `pathRules` 第三键下线 |

### API: 报告线格式（`crates/core/archi/src/drift/report.rs`）

| 项 | 变化 | 描述 |
|---|---|---|
| `REPORT_VERSION` | 4 → 5 | `suppressed` 条目字段面增删 |
| `ArchiDriftSuppressedEntry` | 换面 | `{ kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }` |
| `ArchiSuppressVia` | 删除 | 内联下线后无二值来源 |
| `ArchiDriftKind` / `ArchiApiFindingKind` | 零改动 | 十值 / 十一值逐字不变（21 值 `checks` 词表是二者之并，不新增枚举） |

### CLI: `archi_drift` / 门禁

| 项 | 变化 | 描述 |
|---|---|---|
| 报告 `version` | 读数变化 | 5；`suppressed[]` 新形状；本仓 `.dev-team/architecture/config.json` 不迁移、零改动（D9 环境约束：变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败）⇒ 新严格解析下读本仓根配置非法属预期残余（本仓 `archi_check` 出 `CheckError::Config`，待迁移延后另办后恢复）；既有 4 个读本仓根配置的 `resolve_test` 改读夹具根（临时根语料副本 + 新形态 `config.json`，断言面逐条保留） |

### 模块增量：两消费面收窄至 edge_facts（archi-detail-vs-relation-graph-data）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/drift/mod.rs`（`Backend.Core.Archi`） | 对账判定单点（语义零改动） | `api_buckets` / `api_buckets_by_kind` / `edge_used_for` 的签名与语义逐字不变；仅「两消费面」doc 措辞改「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」；判据词汇（`ArchiDriftKind` 十值 / `ArchiApiFindingKind` 十一值）与 `severity` 零改动 |
| `crates/core/archi/src/relation.rs`（`Backend.Core.Archi`） | 求差第二消费面收窄 | `relation_detail` 删除；`edge_facts` 保留（`archi_trace(edge)` 消费，仍调 `api_buckets_by_kind`，零第二份实现）；`relation.rs` 头只余 `edge_facts` |
| `crates/core/archi/src/api/naming.rs`（`Backend.Core.Archi`） | 同措辞改口 | 「两消费面：漂移对账与 relation_detail」→ 「两消费面：漂移对账与 `archi_trace(edge)` 的 `edge_facts`」 |
