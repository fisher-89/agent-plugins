# desktop-archi-drift Specification（delta: element-root-uniqueness）

## Purpose

漂移侧换的是一条判据的档位，但落在三个 requirement 上：**归属不确定（重复的元素根）从「有实现无声明」改判「结构 / 自相矛盾」**。依据是定义本身——重复 `path` 是两个元素对同一条根**各自声称真值**，与代码无关（「有实现无声明」的成立条件是「代码有、声明无」，那里两个元素都声明了）。同批三件配平：① 归属不确定的出口从 `warnings[]` 改 `errors[]`；② 条目按候选集聚合（一次笔误不再产 N 条，`occurrences` 承载命中文件）；③ 处置层（拓扑 / 登记）从「按桶猜」改为按判据类别派生的单点 `FixScope`。

- **不变面**：归属判据（最长前缀 + 不确定不任选）、三候选并集、排除约定、豁免两层、`occurrences` 聚合纪律、`status` 五值与其推导序、`passed` 三合取、三组封闭词汇的长度（七 / 十一 / 五）、`assets_hash` 与 `modelHash` 分工、判定单源、运行期预算——全部逐字保留。
- **一条刻意保留的分支**：重复根只是归属不确定的**成因之一**；目录型根与同主干文件型元素共存（模型合法，只在其生成物上可达）仍走 `Ambiguous`，与重复根**同档**——判据不识别成因。`Owner::Ambiguous` / `FileTreeMark::ambiguous` 与归因分支**零改动**。
- **一条进程内派生态**：`FixScope` / `FixTarget` 与两个 `*_fix_scope` 函数落在 `drift/report.rs`，与私有 `Principle` / `tier` 同类——零 serde、零 specta、零绑定、零报告键，故 `desktop-archi-drift` 的「三组封闭词汇」仍是三组。

## MODIFIED Requirements

### Requirement: 文件归属与两套解析器一套归属逻辑

检查 SHALL 把每个扫描文件归属到架构元素，判据 SHALL 为**元素 `path` 的最长前缀匹配**（`path` 可指目录、crate 目录、子目录或单文件，目录以 `/` 结尾；语言无关）。归属规则：

- 命中唯一最长前缀即归属该元素；同一最长长度命中多个元素 SHALL 判为归属不确定——文件计入 `scan.unmatchedFiles[]`，并产 `ambiguousOwner` 条目，MUST NOT 任选其一。**档位（本变更换面）**：该条目归 P1「结构 / 自相矛盾」、恒落 `errors[]`（见「三类漂移与定级只看引入方」）。**聚合粒度是候选集，不是文件**：同一候选集下的 N 个文件 SHALL 聚成**一条**条目、`occurrences` 承载 N 个命中文件（MUST NOT 一次笔误产 N 条 `errors`，那会冲爆反馈文本）；`scan.unmatchedFiles[]` 仍逐文件留痕——它是事实投影，MUST NOT 跟着聚合。
- **`gate` 不参与归属**：命中唯一最长前缀即归属该元素，与元素档位无关——只被 `gate = off` 元素覆盖的文件照常进 `matched[]`（「不参与判定」指的是该元素不产生违例读数，不是把文件踢出归属面；成立性理由见「三类漂移与定级只看引入方」的「前置机制」条）。
- 无元素认领的文件 SHALL 计入 `scan.unmatchedFiles[]`；元素未声明 `path` 时 SHALL **按 `kind`** 决定是否记 `noPath` warning，且一律不参与归属：`package` / `module` 空 `path` SHALL 记 `noPath`（包应有包根、模块必填）；`domain` / `composite` 空 `path` 是选填容器的标准形态，MUST NOT 产 `noPath`。`package` 空 `path` 的告警语义 SHALL 被读作「`kind` 可能用错了」——真·纯分组应声明 `composite`（parse 期放行 0 条，drift 期提醒）；该语义 MUST NOT 被抬进 `errors`（不属定级面，`gate` 档位不改变它）。
- 归属结果 SHALL 按元素聚合出线到 `scan.matched[]`（`{ element, files[] }`），供门禁诊断与视图复用。
- **生成物归属按三候选并集判据**：`.i.<ext>` 生成物（`ext ∈ {rs, ts, tsx, js, jsx}`）SHALL 由 `OwnerIndex` 的「整组剥离 `<name>.i.<ext>` → `<name>` ∪ 替换扩展名 `<stem>.i.<ext>` → `<stem>.<ext>` ∪ 主干对齐 `<name>.i.<ext>` → `<name>` 与**文件型 `path` 的去扩展名形态**全等」并集判据归属（判据定义与断言面见 `desktop-archi-api`「生成物落点与入口查找」）——生成器产出的是**入口同级**形态：目录型根的落点仍在元素根之内（`crates/infra/archi/src/lib.i.rs`，整组剥离即命中），**文件型根**的落点是根的兄弟文件（`views/welcome-view.i.ts`），与 `path` 全名 `views/welcome-view.tsx` 既不相等也不互为前缀，只有第三候选能命中。归属判据 MUST NOT 在漂移侧另写一份：`scan` 的两处 `owner_of` 调用点（源文件归属与 `target_rel` 目标归属）自动获得同一判据。
  - **对报告的语义影响**：`gate != off` 的已声明元素，其生成物 SHALL 由 `scan.unmatchedFiles[]` 移入 `scan.matched[]`（这是判定面的一次语义修正：生成物本就属于该元素）；`gate = off` 元素下的生成物仍落 `unmatchedFiles[]`（与改动前同分支，报告零变化）。本仓 `gate` 全 `off` ⇒ 既有报告逐字段、逐序不变。
  - **目标侧同等受益**：生成物被 import 时 SHALL 可作为合法 `to` 归属（本仓生成物零 `use` 语句、无人 import，故同样零变化）。

依赖提取 SHALL 由**两套解析器**承担、归属判定**只一套**：

- **TS / JS**：静态 `import` 声明（含 `import type`）与 `export … from` re-export；模块解析 SHALL 走 tsconfig / jsconfig 的 `baseUrl` + `paths`（自被解析文件向上取最近配置）与 node 解析规则，产出磁盘路径；解析失败、动态 `import()` / `require()`、宏式无法静态判定者 SHALL 记入 `scan.unresolved[]`（`{ file, specifier, message }`），**MUST NOT 冒充违例**。
- **Rust**：先建 crate 清单（解析 workspace 清单与各 member 的 `Cargo.toml`，得 crate 名与 `src/lib.rs` / `src/main.rs` 位置——MUST NOT 经 `cargo metadata` 一类子进程取数），再逐 crate 建**模块树**（`mod x;` 外部文件、`mod x { … }` 内联、`#[path = "…"]` 优先覆盖默认推导、`cfg` 条件编译两臂都进树且同模块路径不报重），最后解析 `use` 树（`crate::` / `self::` / `super::` 取当前文件模块路径上溯，其它 crate 名查 workspace crate 表）并做**模块路径最长前缀匹配**落到文件。宏生成的 `mod`、`include!`、无 `mod` 声明的孤儿文件 SHALL 记 `scan.unresolved[]`；外部 crate（`std` / 第三方）SHALL 不进归属（无元素覆盖，不算违例）。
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

#### Scenario: 无法静态判定的形态只留痕不冒充违例

- **WHEN** 扫描遇到宏生成的 `mod`、`include!`、无 `mod` 声明的孤儿 `.rs`，或动态 `import()` / `require()`
- **THEN** 逐条记入 `scan.unresolved[]`（含 file 与 message），`errors` 为空

#### Scenario: 外部 crate 不进归属

- **WHEN** 某文件写 `use serde::Deserialize`
- **THEN** 该 `use` 不产生任何归属、不进 `errors` / `warnings` / `scan.unresolved[]`

#### Scenario: 归属不确定不任选

- **WHEN** 两个不同元素各声明同一长度的 `path` 前缀同时覆盖某文件
- **THEN** 该文件计入 `scan.unmatchedFiles[]`，并产一条 `ambiguousOwner`（**P1，落 `errors[]`**、`status = errors`、`passed = false`），MUST NOT 任选其一

#### Scenario: 同候选集聚合为一条

- **WHEN** 两个元素的根归一后相同（`A` 声明 `./src/aa/`、`B` 声明 `src/aa`），该根下盘上存在 5 个源文件
- **THEN** `errors[]` 恰 **1** 条 `kind = ambiguousOwner` 且 `occurrences` 长度 5（逐条带 `file`）；`scan.unmatchedFiles[]` 长度 5（事实面不聚合）；把 `B` 的 `path` 改走另一目录后该条消失

#### Scenario: 生成物按三候选并集归元素并进入 matched

- **WHEN** 分三组：① 元素 `App.X` 声明 `path = ["./src/x/"]` 且 `gate = "warn"`，盘上存在入口同级生成物 `src/x/src/lib.i.ts`；② 元素 `App.W` 声明 `path = ["./views/welcome-view.tsx"]`，盘上存在入口同级生成物 `views/welcome-view.i.ts`；③ 元素 `App.Mod` 声明 `path = ["./src/mod/"]`，盘上存在目录内形态 `src/mod/mod.i.rs`
- **THEN** 三者均归属各自元素并出现在 `scan.matched[]` 对应条目下，MUST NOT 出现在 `scan.unmatchedFiles[]`；把 ① 的 `gate` 改为 `off` 后该文件回到 `unmatchedFiles[]`（与改动前同分支），报告其余字段不变

#### Scenario: gate 全 off 时归属判据改动不移动报告字段

- **WHEN** 在 `gate` 全为 `off` 的真仓上，**保持排除配置不变**（`exclude` 条目不在本对照内，避免两个变量混在一条断言里）分别以并集判据改动前 / 改动后执行全量检查
- **THEN** 两份报告的 `unmatchedFiles[]` 集合与序、`matched[]`、`errors` / `warnings` / `excluded[]` 逐字段相同——唯一生成物 `crates/infra/archi/src/lib.i.rs` 所属元素 `gate = off`，`Owner::None` 与 `Owner::Element{off}` 同落 `unmatchedFiles[]`

#### Scenario: noPath 按 kind 分档

- **WHEN** 模型含四个空 `path` 元素：一个 `package`、一个 `module`、一个 `domain`、一个 `composite`
- **THEN** `model.warnings` 恰两条 `noPath`（`package` 与 `module` 各一），`domain` / `composite` 零条目；`errors` / 顶层 `warnings` 为空——四个元素都不认领任何文件

#### Scenario: package 空 path 的提示可经 composite 消解

- **WHEN** 对同一份纯分组模型分两次运行：第一次该元素 `kind = "package"`、第二次改为 `kind = "composite"`，其余字段逐字相同
- **THEN** 前者 `model.warnings` 恰一条 `noPath`（提示「`kind` 可能用错了」），后者为空；两种形态都在 parse 期合法（0 条 `path`），差异只出现在漂移读数上，MUST NOT 有 parse 期诊断

### Requirement: 三类漂移与定级只看引入方

检查 SHALL 判定下列判据族，并 SHALL 把「模型自身不自洽的结构错」作为独立门禁判据（结构错 9 类归 P1，恒 `error`，定义见 `desktop-archi-model`）。**档位 SHALL 由「判据语义类别（四原则）× 元素事实」派生**，MUST NOT 读元素的 `gate`：

| # | 漂移 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ① | 声明未兑现（`unfulfilledDeclaration`） | 模型声明 `A -> B`，代码中无任何 `A -> B` 的 import | **P3**：`A` 有代码 ∧ `A` 有 ≥1 条跨元素 import 事实 → `errors[]`；`A` 无代码 → `warnings[]`（「未激活」）；`A` 的引用方文件命中 `scan.unresolved` → `warnings[]`（「不可判」）；**`A` 零跨元素 import 事实 → `warnings[]`（「依赖事实取不到」）** |
| ② | 未声明依赖（`undeclaredDependency`） | 代码存在跨元素 import，模型未声明该关系 | **P2**：恒 `warnings[]`（MUST NOT 进 `errors[]`） |
| ④ | path 失效（`pathNotFound`） | 元素 `path` 指向不存在的目录 / 文件 | **P4**：恒 `warnings[]` + `model.warnings[]` |
| ⑤ | 归属不确定（`ambiguousOwner`） | 同一最长长度命中多个元素（两条成因见下） | **P1（本变更换面：原 P2）**：恒 `errors[]` |
| ⑥ | 声明不完整（`noPath`） | `package` / `module` 空 `path` | 恒 `model.warnings[]` + `warnings[]` |

① 与 ② 各有一个**名字级对偶**（粒度更细、前置条件是关系已声明且写了 `apis`）：

| # | 名字级对偶 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ②ᵃ | 用了没声明（`undeclaredApi`） | 关系写了 `apis`，而代码对该元素对用了 `apis` 之外的名字 | **P2**：恒 `warnings[]` |
| ①ᵃ | 声明没用（`unusedDeclaration`） | 关系写的名字在扫描事实里没出现 | **P3**：同 ①（有代码 → `errors[]`；无代码 / 不可判 → `warnings[]`） |

- **①/①ᵃ 升格（上一轮的档位收紧，逐字保留）**：「声明了必须兑现」——它们不再是观察项。**假阳防线四条**：① 元素无代码 ⇒ `warn`「未激活」（契约先行的新模块不背这个债）；② 引用方文件命中 `scan.unresolved[]` ⇒ `warn`「不可判」（取数面是 under-approx，「代码里没有」是缺席证据而非反证：宏 / 动态 import / glob / 内联限定路径 / 泛型 bound / 间接装配）；③ **引入方元素零跨元素 import 事实 ⇒ `warn`「依赖事实取不到」**（该元素的依赖事实在这条判据上取不到，如由 Cargo 清单派生边的后端元素——判据 MUST NOT 把「取不到」读成「没有」）；④ `apis` 省略 ⇒ ①ᵃ / ②ᵃ 两桶皆空（既有口径逐字保留）。
- **第三条降级必须是机械判据**：判「引入方零跨元素 import 事实」SHALL 只读本次扫描的 import 事实集（`from` 元素名下事实数为 0），MUST NOT 按语言 / 目录 / 元素 `kind` / 模型来源做启发式——那会成为第二份「这条边算不算数」的规则。
- **②/②ᵃ 永不进 `errors`（既有档位放宽，逐字保留）**：「有实现无声明」是**读数**而非欠债——它天然在冷启动期爆炸（代码全在、模型为空），把它设成 `error` 会让每个 brownfield 工作区首日无法推进。故 `gate` 退出定级后它们恒 `warn`。
- **⑤ 由 P2 改判 P1（本变更唯一的档位收紧）**：重复的 `path` 是**两个元素对同一条根各自声称真值**——模型自相矛盾，与代码无关。「有实现无声明」的成立条件是「代码有、声明无」；重复根里两个元素都声明了，冲突就在声明本身。该判据因此与元素事实无关（`element_has_code` 不参与），**没有降级档**，也**没有假阳防线**——它就是模型错误。档位落点 SHALL 是档位表单点 `drift_severity`（MUST NOT 在分桶处 `match entry.kind` 另判一次）。
- **⑤ 的两条成因同档，判据不识别成因（本变更）**：① **重复 `path`**（两个元素归一后同根 = 模型错误）；② **目录型根与同主干文件型元素共存**（`views/welcome-view` 与 `views/welcome-view.tsx`，模型本身合法，但其 `.i.<ext>` 生成物的归属不确定）。两者同落 `errors[]`——那正是 `Ambiguous` 的定义：归属无可用真值，任何消费方（归属、生成物、视图）拿到的都是「不任选」。**MUST NOT 在归属面或定级面新增「按成因分档」的特判**：识别成因是第二份判定，且成因与档位的关系不是「合法 / 非法」，而是「能不能改模型」——两条成因的处置出口一致（改一侧根，或给元素显式声明 `entry`）。写面提示只覆盖成因 ①（`desktop-archi-model`「写面反馈判据」）：成因 ② 不产生模型错误，本就不该在写面拦截。
- **处置层的派生单点（本变更新增）**：每条判据的**处置落点层**（拓扑 / 登记）SHALL 由 `drift/report.rs` 的 `FixScope` 九值 + `layer()` 单点派生（`drift_fix_scope` / `api_fix_scope` 两张薄壳，与 `severity` / `drift_severity` 同形），消费方 SHALL 是 `infra/archi` 的反馈装配（取段判据见 `desktop-archi-gate`「ArchiCheck 步结论语义与反馈边」）。两条 MUST NOT：**MUST NOT 按报告的桶（`errors` / `warnings` / `apiFindings`）推断落点**（`pathNotFound` 只落 `warnings` 却属登记层、`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两层）；**MUST NOT 在本能力新增相位名或写权表述**——本枚举只表达「改哪个对象」，不表达「哪个相位能改」。
- **元素事实的判据 SHALL 与契约判据同源**：`element_has_code` = 元素 `path` 下存在至少一个源文件（单点函数，`desktop-archi-api-check`「判据级档位」定义）；本能力 MUST NOT 另写一份（不读 `entry`、不编译、不按 `matched[]` 是否非空推断——`matched` 是归属结果，不是代码存在性的权威）。
- **「判不了」的降级信号 SHALL 单点取自 `scan.unresolved[]`**：①/①ᵃ 的降级判据 = 该判据的引用方文件在 `unresolved` 里出现过；`message` SHALL 点名命中的 file / message。该规则 MUST NOT 被用于 ②/②ᵃ（它们本身已是 `warn`）。
- **前置机制：归属面覆盖全部 `path` 非空元素**（上一轮新增，取代基线「只被 `gate = off` 元素覆盖的文件 SHALL 计入 `scan.unmatchedFiles[]`」那一 clause）：命中唯一最长前缀即归属该元素，与元素档位无关；`scan.matched[]` 因此非空、`unmatchedFiles[]` 只剩真正无元素认领的文件。理由是判据成立性——`gate = off` 的排除语义会让 ①/② 在「全 `off` 的仓」上退化为「零证据 ⇒ 全 ① 未兑现」。
- **`gate` 字段退出定级（上一轮起）**：报告条目里的 `gate` 与 `model.byGate` 保留为**事实投影**（呈现模型里写了什么），MUST NOT 参与任何档位判定；`gate` 的退役随 `archi-model-field-shrink`。
- **层级逆向并入 ②**：kind 层级是**包含**层级不是约束层级，「允许的依赖方向」无权威来源；「声明了就合法」是唯一自洽规则。`A -> anc(A)` 一类图结构自相矛盾由结构校验判（`desktop-archi-model`），MUST NOT 在此另立方向规则。
- **type-only 算架构依赖**：`import type` 与普通 import 同权（只记 `typeOnly: true`）；`apis` 的取数同理（`type` 前缀剥除）。
- **目标未建模**：跨元素 import 的 `to` 元素名不在模型内时 SHALL 记 `warnings[]`（P2，归因不明），MUST NOT 记 `errors[]`。
- **结构错**：模型 `structuralErrors` 非空时检查结论 SHALL 为不通过（见「报告结构与 status 五值」的 `passed` 定义），三类策略分工不变——读取照常（返回结构化错误、绝不 panic）、渲染停摆（画布）、门禁判 fail。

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

- **WHEN** 同一份模型里四条声明各自零 import：① `from` 元素有代码且有其他跨元素 import 事实、② `from` 元素 `path` 空、③ `from` 元素的引用方文件命中 `scan.unresolved`、④ `from` 元素有代码但全仓零跨元素 import 事实（Cargo 派生边形态）
- **THEN** 第一条进 `errors[]`（`status = errors`、`passed = false`）；后三条进 `warnings[]`（`message` 分别点名「未激活」/ `unresolved` 的 file / 「依赖事实取不到」）；四条 `kind` 均为 `unfulfilledDeclaration`

#### Scenario: ② 恒 warn 不进 errors

- **WHEN** 同一 `A 引入 B` 的未声明依赖在 `A` 的 `path` 有源文件（即元素有代码）时检查
- **THEN** 产出 1 条 `warnings[]`（`kind = undeclaredDependency`）——元素有代码不影响它的档位（P2 恒 `warn`），`passed` 不因它变假

#### Scenario: 归属面覆盖全部元素（前置机制）

- **WHEN** 模型含两个元素：`A`（`path` 覆盖 `src/a/`，`gate` 省略即 `off`）与 `B`（`path` 覆盖 `src/b/`），`src/a/x.ts` import 了 `src/b/y.ts` 且模型无 `A -> B`
- **THEN** `scan.matched[]` 含 `A` 与 `B` 两项（`A` 不再因 `gate = off` 落 `unmatchedFiles[]`）；恰好产出 1 条 `undeclaredDependency`；把该关系补进模型后该条消失、① 读数零

#### Scenario: 名字级对偶的两档

- **WHEN** 模型某关系写 `apis = ["A"]`：一次代码对该元素对只用了 `A`（①ᵃ 不成立）、一次代码用了 `A` 与 `B`（②ᵃ 成立）、一次代码对该元素对零 import 且 `from` 元素有代码（① 与 ①ᵃ 并存）
- **THEN** 第一次零读数；第二次 1 条 `warnings[]`（`kind = undeclaredApi`，`message` 点名 `B`）；第三次 `errors[]` 内 2 条（`unfulfilledDeclaration` + `unusedDeclaration`，各有 `message`，MUST NOT 合并）

#### Scenario: path 失效与档位无关

- **WHEN** 两个元素的 `path` 各指向不存在的目录（一为 `package`、一为 `module`）
- **THEN** 两者都记 `pathNotFound` 且都落 `warnings[]`（P4 恒 `warn`）+ `model.warnings[]`；`errors[]` 不因它们产生

#### Scenario: ⑤ 升档按 kind 整类生效

- **WHEN** 第一次运行：两元素归一后同根（`A` 声明 `./src/aa/`、`B` 声明 `src/aa`），该根下有源文件；第二次运行：把 `B` 改成文件型根 `views/welcome-view.tsx`、另有一元素是目录型根 `views/welcome-view`（成因 ② 形态）
- **THEN** 两次都产 `kind = ambiguousOwner` 且都落 `errors[]`（`status = errors`、`passed = false`）——判据不识别成因，档位只由 `kind` 决定；可观测的差异只在 `occurrences` 的文件与 `message` 点名的候选，MUST NOT 出现「按成因分档」的第二条判据

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 4,                        // 3 → 4：observations 字段移除
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-assets-phase-responsibility",  // 无 change 上下文（命令面）时为 null
  "modelHash": "sha256:…",             // graph/model/*.toml 聚合哈希

  "model": {
    "elements": 54, "relations": 127,
    "byGate": { "strict": 0, "warn": 0, "off": 54 },   // 事实投影，零定级语义
    "structuralErrors": [ … ],        // 读存量模型遇错也照录
    "warnings": [ … ]                 // pathNotFound / noPath（**本变更移除 ambiguousOwner**：
                                      //   它不在模型面装配里，档位换面后归 errors[]）
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", "from": …, "to": …,
                  "gate": "off", "occurrences": [ … ] } ],   // P1（含 ambiguousOwner）与 P3 的 Err 档
  "warnings": [ { "kind": "undeclaredDependency", … } ],     // P2 / P4 / 判不了 / noPath
  "suppressed": [ { "from": …, "to": …, "via": "config|inline", "reason": …, "file": …, "line": … } ],
  "apiFindings": [ { "kind": "schemaMissing", "category": "schema", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"                 // clean | errors | warnings | noChanges | skipped
}
```

- **`observations` 字段移除（上一轮的字段净删除，逐字保留）**：① / ①ᵃ 迁入 P3 后该桶空置；`ArchiObservationKind`（两值）并入 `ArchiDriftKind`。基线「`observations` 与 `warnings` 分界」「观察项的两种成因不对称（唯一豁免点）」两段随之作废——「设计态陈述」不再有独立桶：**能兑现而没兑现的进 `errors`（有代码）或 `warnings`（无代码 / 不可判），有实现没声明的进 `warnings`**。
- **`status` 五值封闭**：`clean`（有扫描、`errors` / `warnings` / `apiFindings` 全空）、`errors`（`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档）、`warnings`（零 `errors`，且 `warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档）、`noChanges`（无文件可判）、`skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为「通过」——UI 与门禁日志 SHALL 显式区分。
- **推导序不变**：`skipped` → `errors` → `noChanges` → `warnings` → `clean`；按此序 `status == errors ⟺ passed == false` SHALL 恒成立。
- **`passed` 判据**：`errors` 空 ∧ `model.structuralErrors` 空 ∧ `error` 档 `apiFindings` 空（三合取形状不变；`error` 档成员见 `desktop-archi-api-check`）。`warn` 档的任何条目 MUST NOT 影响 `passed`。
- **`occurrences` 聚合**：同元素对的全部命中点聚合在一条记录内（按 `(from, to)` 聚合，逐条带 `file` / `line` / `specifier` / `typeOnly`），不按行铺开。**无元素对的条目（本变更补口径）**，其聚合粒度按判据自身的事实单位：`ambiguousOwner` 按**候选集**（同候选集下 N 个文件 → 1 条条目 + N 个 `occurrences`，与上条要求同源）、`noPath` 按元素、`pathNotFound` 按单条 `path`——三者 MUST NOT 退化成按文件铺开。
- **`suppressed` 必留痕**：豁免不等于不存在——保留被抑制条目 + 理由 + 来源，豁免了什么才可审计。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希（文件名 + 字节累加，不含父目录）；本变更**零模型字节改动**（54 元素 / 127 关系、六个文件段计数逐字不动）⇒ 变更前后两次运行的 `modelHash` 逐字相同。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**七值**：`undeclaredDependency` / `undeclaredApi` / `pathNotFound` / `ambiguousOwner` / `noPath` / **`unfulfilledDeclaration`** / **`unusedDeclaration`**；`ALL` 由五值扩为七值，两新值**末位追加**）、契约判据 `kind`（`ArchiApiFindingKind` **十一值**，见 `desktop-archi-api-check`）。**观察项 `kind` 组随 `observations` 字段退役**（`ArchiObservationKind` 删除，其两值已入漂移组）。报告词汇 MUST NOT 复用既有 DTO 词汇：`DiagnosticKind`（结构诊断九类）与 `EdgeMark` / `NodeMark`（画布标记）语义面各不相同。
- **`version`**：报告结构版本号 SHALL 走显式兼容说明（`1` 无 `apiFindings`；`2` 有该字段但 `status` 不读它；`3` 纳管口径进 `status`；**`4` 移除 `observations` 并将 `ArchiObservationKind` 并入漂移词汇组**）。`version = 4` 是**字段面净删除**触发的递增（与 `3` 的「语义收紧但字段不变」不同类）；消费方 MUST NOT 对 `version < 4` 的报告做回放（`reports/archi/` 按目录自然淘汰，不入库、不作判红面）。**本变更零版本递增**：`ambiguousOwner` 换桶只改条目的落位，报告字段面与词汇长度逐字不变 ⇒ `version` 仍为 `4`。
- **处置层是进程内派生态，不进报告（本变更新增）**：`FixScope`（九值：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`）与 `FixTarget`（二值：`topology` / `registry`）SHALL 落在 `drift/report.rs`，与私有 `Principle` / `tier` 同类——**零 `Serialize`、零 `specta::Type`、零绑定、零报告 JSON 键**，因此「三组封闭词汇」**仍是三组**（MUST NOT 登记为第四组）。派生 SHALL 走两张薄壳 `drift_fix_scope(ArchiDriftKind)`（七行）与 `api_fix_scope(ArchiApiFindingKind)`（十一行），与 `severity` / `drift_severity` 同形；`layer()` 是唯一的层派生点，MUST NOT 造 `ArchiDriftKind::severity()` 一类方法（档位是「类别 × 元素事实」的函数值，做成方法会让读者以为每条 `kind` 有固定档位）。**本枚举 MUST NOT 表达相位**（只有两层、零相位名）——写权矩阵是 prose，它的两列的**判据对象名** MUST ⊆ 本枚举名字集（见 `desktop-phase-prompts`）；`desc` / `summary` / `metadata` 三个自由文本字段**刻意不入枚举**（零判据对象、不计入判据对象名；当前无任何 `kind` 因它们产出；将来某条判据点名它们时，与「新增 `kind` ⇒ `match` 编译期红」同批扩）。
- **`scan` 三面按条目级账目验收**（口径逐字沿用）：`scan.scannedFiles` / `scan.unmatchedFiles[]` / `scan.excluded[]` 是事实面的直接投影；上一轮改动归属面 ⇒ `unmatchedFiles[]` 曾大幅减少（`gate = off` 元素的文件迁入 `matched[]`），该变化 SHALL 作为「归属面放开」的验收证据逐条留痕，MUST NOT 用计数相等充当「判定面零变化」的证据。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P3 / P1 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 报告词汇与 DTO 词汇互不混用

- **WHEN** 审查报告 `kind` 词汇与 `desktop-archi-model` 的 `DiagnosticKind` / `EdgeMark` / `NodeMark`
- **THEN** 各词汇组各自单点定义、互不复用；报告结构模块为 `status`、漂移条目与**契约判据**各持一份 `ALL` 常量（`ArchiCheckStatus` / `ArchiDriftKind` / `ArchiApiFindingKind`）——观察项组随 `observations` 字段退役，语料对拍覆盖全部取值；`WarningKind` 不在任何一组内（已删除）

#### Scenario: 处置层零线面

- **WHEN** 审查 `drift/report.rs` 的 `FixScope` / `FixTarget` 与报告 JSON
- **THEN** 两者无 `Serialize` / `specta::Type` 派生、在 `src/types/generated/**` 与绑定注册表零命中、在任何报告 JSON 里零键；`FixScope::ALL` 恰九值、`FixTarget::ALL` 恰二值并与 `as_str` 双向对拍；「三组封闭词汇」的计数与长度逐字不变

#### Scenario: modelHash 随模型变化

- **WHEN** 修改任一 `graph/model/*.toml` 字节后重跑（历史实证：更早变更在 `06` 新增一个元素表头、改 12 条关系的 `to` / `desc` 与 `06` 表头注释，即属此列；本变更零模型字节改动，不触发本场景的 WHEN）
- **THEN** `modelHash` 变化；未修改模型时两次运行的 `modelHash` 相同（零模型字节改动的前后两次运行即属此列）

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`，且这些元素均无派生文档）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响（`warn` 档判据只抬状态词、不进 `passed`）；两类条目不互相出现

#### Scenario: schema 在案的判据按档位抬 status

- **WHEN** 报告 `errors` 为空、`warnings` 为空，`apiFindings` 含一条属于「schema 在案」元素的 `apiSignatureMismatch`（`error` 档）
- **THEN** `status = errors`、`passed = false`；而同元素只含一条 `apiEntryMissing`（`warn` 档）时 `status = warnings`、`passed = true`；把**前一例**元素的 schema 移走后该元素只剩一条 `schemaMissing`（`warn` 档；接口未写不再是零判据）⇒ `status = warnings`、`passed = true`（`apiEntryMissing` 与 schema 无关，后一例移走 schema 后仍成立）

#### Scenario: 依赖 API 面不新增报告字段

- **WHEN** 审查含 `undeclaredApi` 与 `unusedDeclaration` 的报告 JSON
- **THEN** `errors[]` / `warnings[]` 的条目键集与不含二者时逐字相同（`kind` / `from` / `to` / `gate` / `message` / `occurrences`）；多出的名字只出现在 `message` 内；`version` 为 4

#### Scenario: 无模型与零可判文件两态可辨

- **WHEN** 分别以「模型目录缺席」与「模型在但零源文件通过排除约定」的观察根执行全量检查
- **THEN** 前者 `status = skipped`、后者 `status = noChanges`；两者 `errors` 皆空但 MUST NOT 呈 `clean`，消费方（门禁 / UI）按各自文案分列「未检查（无模型）」与「未检查（无可判文件）」

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 4` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 7 且前五值逐字与序不变

#### Scenario: 两份资产的读书与状态词的互动

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`、零 `errors`、零结构错
- **THEN** `status = warnings`、`passed = true`；把其中任一元素补全两份资产后两条各减一，`status` 仍 `warnings`（其余债在）

#### Scenario: 存量报告与版本

- **WHEN** 同一 root 在改动前后各跑一次全量检查
- **THEN** 后者 `version = 4`、无 `observations`；`modelHash` 逐字相同（零模型字节改动）；`scan.matched[]` 由空变非空（归属面放开）且 `unmatchedFiles[]` 相应减少

## Module Contract

### Function: `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `drift_severity` | 换一行 | `ArchiDriftKind::AmbiguousOwner` 的类别由 `ImplementationUndeclared`（P2）改 `Contradiction`（P1）——恒 `Error`，与 `element_has_code` 无关。`severity` / `tier` 与其余六个 `kind` 的类别映射逐字不变 |
| `FixScope` | 新增 | 封闭九值 `ElementExists` / `Kind` / `Hierarchy` / `Relation` / `RelationApis` / `Path` / `Entry` / `Schema` / `Doc` + `ALL: [Self; 9]` + `as_str()`（`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`）；`pub enum`，**零 `Serialize` / 零 `specta::Type`**（进程内派生态） |
| `FixTarget` | 新增 | 封闭二值 `Topology` / `Registry` + `ALL` + `as_str()`（`topology` / `registry`）；同上零线面 |
| `FixScope::layer` | 新增 | `fn layer(self) -> FixTarget`——唯一的层派生点（四拓扑 / 五登记）；MUST NOT 表达相位 |
| `drift_fix_scope` / `api_fix_scope` | 新增 | `fn drift_fix_scope(ArchiDriftKind) -> FixScope`（七行）/ `fn api_fix_scope(ArchiApiFindingKind) -> FixScope`（十一行）；与 `severity` / `drift_severity` 同形，MUST NOT 做成 `kind` 的方法；`match` 穷尽 ⇒ 新增 `kind` 编译期红 |
| `ArchiDriftKind` / `ArchiApiFindingKind` / `ApiFindingSeverity` / `tier` / `Principle` | 零改动 | 词汇长度（七 / 十一 / 二）、`ALL` 字面量、`tier` 的档位规则、私有 `Principle` 五值逐字不变 |

### API: 处置层派生单点（`FixScope` 全表，18 行）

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

### Function: `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| findings 分桶 | 换面 | `let mut warnings = outcome.findings.clone()` 改为逐条 `push_by_tier(&mut errors, &mut warnings, report::drift_severity(entry.kind, false), entry)`——`findings` 目前只含 `ambiguousOwner` 一种，但接法是面向未来的通用式（MUST NOT 写 `match entry.kind` 的临时分支，那会成为档位表的第二份） |
| `push_by_tier` / `derive_status` / `passed` 三合取 | 零改动 | 既有助手与推导序逐字保留；`error` 档含义不变，只是 `ambiguousOwner` 现在也进 `errors` |
| `model_section` / `model_warnings` | 零改动 | 模型面警告仍只含 `noPath` / `pathNotFound`（`ambiguousOwner` 从不在模型面装配里） |

### Function: `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| 归属循环的 `Owner::Ambiguous` 分支 | 换面 | 由「每个文件 push 一条 `ambiguousOwner`」改为「按候选集（排序后 join）聚组，循环结束逐组 push 一条」：`occurrences` 承载该组全部文件（不截断）、`message` 点名候选与文件计数；`unmatched_files` 仍逐文件 push（事实面不聚合） |
| `scan/owner.rs` 的 `Owner` / `normalize` / `strip_candidates` | 零改动 | 归一边界、三候选并集、`Ambiguous` 分支逐字不变（本变更不碰归属判据，只改结论的聚合粒度） |
| `scan/exclude.rs` 与 `drift/config.rs` 的排除 / 豁免规则 | 零改动 | 默认约定 + `config.exclude` + 豁免两层逐字不变 |

### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../archi/src/drift/mod_test.rs` | 语料（新增） | findings 分桶：`ambiguousOwner` 落 `errors[]`、`status = errors`、`passed = false`；既有五值推导语料逐字保留 |
| `.../archi/src/scan/mod_test.rs` | 语料（新增） | 同候选集 N 文件 → 1 条 + N 个 `occurrences`、`unmatchedFiles[]` 长度 N；两个不同候选集 → 两条 |
| `.../archi/src/drift/report_test.rs` | 语料（新增） | `drift_severity(AmbiguousOwner, _)` 两档均 `Error`；`FixScope::ALL` 九值、`FixTarget::ALL` 二值、`layer()` 四 / 五分组、两张映射表逐行对表（上表即用例）；零 serde / 零报告键（反向断言） |
| `.../archi/tests/vocabulary_test.rs` | 零改动 | 三组词汇长度与词面逐字不变（`ambiguousOwner` 换桶不改词汇） |
| `.../archi/tests/corpus/**` + `tests/golden_test.rs` | 零改动 | 金样只随词汇 / 字段面变化；本变更两者皆不动。本仓重复根 0 处 ⇒ 金样不触发换桶（若夹具含 `ambiguousOwner`，按「进 `errors`」重跑并人工确认 diff 范围） |
