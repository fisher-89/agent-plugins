# desktop-archi-drift Specification（delta: archi-model-path-entry）

## Purpose

判定面随 `path` / `entry` 定义重塑做三件事：① **归属不再有「歧义」第三态**——同根 / 同入口在装载期即停摆（`DiagnosticKind::duplicatePath`），`Owner::Ambiguous` 与 `ambiguousOwner` 条目退役；② **新增两条范围治理判据**（同级交叉 `siblingOverlap` / 父子不包含 `ancestorContainment`，warn + `config.json` 第三键 `pathRules` 开关）；③ **资产哈希由四类收为三类**（`graph/INDEX.toml` 删除）。`domain` 退役后 `noPath` 只对 `package` / `module`。

## MODIFIED Requirements

### Requirement: 文件归属与两套解析器一套归属逻辑

检查 SHALL 把每个扫描文件归属到架构元素，判据 SHALL 为**元素 `path` 的最长前缀匹配**（`path` 可指目录、crate 目录、子目录或单文件，目录以 `/` 结尾；语言无关）。归属规则：

- 命中唯一最长前缀即归属该元素。**归属没有「不确定」态（本变更）**：同一归一路径被两个元素声明（I7）与跨元素同一入口（I8）都在**装载期停摆**（`DiagnosticKind::duplicatePath`），扫描面根本拿不到那样的图 ⇒ `Owner` SHALL 恰两值（`Element { fqn }` / `None`），MUST NOT 有 `Ambiguous(fqns)` 分支，MUST NOT 有「不任选其一」的候选集聚合。
- **`gate` 不参与归属**：命中唯一最长前缀即归属该元素，与元素档位无关——只被 `gate = off` 元素覆盖的文件照常进 `matched[]`（「不参与判定」指的是该元素不产生违例读数，不是把文件踢出归属面）。
- 无元素认领的文件 SHALL 计入 `scan.unmatchedFiles[]`；元素未声明 `path` 时 SHALL **按 `kind`** 决定是否记 `noPath` warning，且一律不参与归属：`package` / `module` 空 `path` SHALL 记 `noPath`（包应有包根、模块必填）；`composite` 空 `path` 是选填容器的标准形态，MUST NOT 产 `noPath`。`package` 空 `path` 的告警语义 SHALL 被读作「`kind` 可能用错了」——真·纯分组应声明 `composite`（parse 期放行 0 条，drift 期提醒）；该语义 MUST NOT 被抬进 `errors`（不属定级面，`gate` 档位不改变它）。
- 归属结果 SHALL 按元素聚合出线到 `scan.matched[]`（`{ element, files[] }`），供门禁诊断与视图复用。
- **生成物归属 = entry-keyed（本变更）**：`.i.<ext>` 生成物（`ext ∈ {rs, ts, tsx, js, jsx}`）SHALL 由 `OwnerIndex` 的**入口索引**直接命中——生成物路径恒为「某元素 `entry` 的同目录、同主干、后缀 `.i.<ext>`」，故归属与生成是同一纯字符串映射的两个方向（判据定义与断言面见 `desktop-archi-api`「生成物落点与入口查找」）。MUST NOT 保留「三候选并集」（整组剥离 / 替换扩展名 / 主干对齐），MUST NOT 在漂移侧另写一份剥离规则。归属判据 MUST NOT 在漂移侧另写一份：`scan` 的两处 `owner_of` 调用点（源文件归属与 `target_rel` 目标归属）自动获得同一判据。
  - **对报告的语义影响**：`gate != off` 的已声明元素，其生成物 SHALL 由 `scan.unmatchedFiles[]` 移入 `scan.matched[]`；`gate = off` 元素下的生成物仍落 `unmatchedFiles[]`（与改动前同分支，报告零变化）。本仓 `gate` 全 `off` ⇒ 既有报告逐字段、逐序不变。
  - **目标侧同等受益**：生成物被 import 时 SHALL 可作为合法 `to` 归属。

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

#### Scenario: 同根 / 同入口在装载期即停摆（本变更）

- **WHEN** 两个元素声明同一个 `path`（`./src/aa/` 与 `src/aa`），或父 / 子元素声明同一 `entry`
- **THEN** `archi_drift` 不产出 `ambiguousOwner`（该 kind 已删）；模型在装载期返回 `duplicatePath` 诊断、`structuralErrors` 非空 ⇒ `status = errors`、`passed = false`；`scan.unmatchedFiles[]` 不因该形态增长（扫描面不启动或按停摆处置）

#### Scenario: 生成物按 entry-keyed 归元素并进入 matched

- **WHEN** 元素 `App.X` 声明 `path = ["./src/x/"]` 与 `entry = "src/x/src/lib.rs"` 且 `gate = "warn"`，盘上存在入口同级生成物 `src/x/src/lib.i.ts`
- **THEN** 该文件归属 `App.X` 并出现在 `scan.matched[]` 对应条目下，MUST NOT 出现在 `scan.unmatchedFiles[]`；把 `gate` 改为 `off` 后该文件回到 `unmatchedFiles[]`（与改动前同分支），报告其余字段不变

#### Scenario: gate 全 off 时归属判据改动不移动报告字段

- **WHEN** 在 `gate` 全为 `off` 的真仓上，**保持排除配置不变**分别以旧 / 新归属判据执行全量检查
- **THEN** 两份报告的 `unmatchedFiles[]` 集合与序、`matched[]`、`errors` / `warnings` / `excluded[]` 逐字段相同——唯一生成物 `crates/infra/archi/src/lib.i.rs` 所属元素 `gate = off`，`Owner::None` 与 `Owner::Element{off}` 同落 `unmatchedFiles[]`

#### Scenario: noPath 按 kind 分档

- **WHEN** 模型含三个空 `path` 元素：一个 `package`、一个 `module`、一个 `composite`
- **THEN** `model.warnings` 恰两条 `noPath`（`package` 与 `module` 各一），`composite` 零条目；`errors` / 顶层 `warnings` 为空——三个元素都不认领任何文件

#### Scenario: package 空 path 的提示可经 composite 消解

- **WHEN** 对同一份纯分组模型分两次运行：第一次该元素 `kind = "package"`、第二次改为 `kind = "composite"`，其余字段逐字相同
- **THEN** 前者 `model.warnings` 恰一条 `noPath`（提示「`kind` 可能用错了」），后者为空；两种形态都在 parse 期合法（0 条 `path`），差异只出现在漂移读数上，MUST NOT 有 parse 期诊断

### Requirement: 三类漂移与定级只看引入方

检查 SHALL 判定下列判据族，并 SHALL 把「模型自身不自洽的结构错」作为独立门禁判据（结构错 **11 类**归 P1，恒 `error`，定义见 `desktop-archi-model`）。**档位 SHALL 由「判据语义类别（四原则）× 元素事实」派生**，MUST NOT 读元素的 `gate`：

| # | 漂移 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ① | 声明未兑现（`unfulfilledDeclaration`） | 模型声明 `A -> B`，代码中无任何 `A -> B` 的 import | **P3**：`A` 有代码 ∧ `A` 有 ≥1 条跨元素 import 事实 → `errors[]`；`A` 无代码 → `warnings[]`（「未激活」）；`A` 的引用方文件命中 `scan.unresolved` → `warnings[]`（「不可判」）；**`A` 零跨元素 import 事实 → `warnings[]`（「依赖事实取不到」）** |
| ② | 未声明依赖（`undeclaredDependency`） | 代码存在跨元素 import，模型未声明该关系 | **P2**：恒 `warnings[]`（MUST NOT 进 `errors[]`） |
| ④ | path 失效（`pathNotFound`） | 元素 `path` 指向不存在的目录 / 文件 | **P4**：恒 `warnings[]` + `model.warnings[]` |
| ⑤ | 同级范围交叉（`siblingOverlap`，本变更新增） | 同一父元素下两元素的 `path` 范围互不包含（含相等），**不分型态** | **P2**：恒 `warnings[]`；受 `pathRules` 开关 |
| ⑥ | 父子范围不包含（`ancestorContainment`，本变更新增） | 子元素的某条 `path` 不落在「最近持 `path` 祖先」的范围内（I6） | **P2**：恒 `warnings[]`；受 `pathRules` 开关 |
| ⑦ | 声明不完整（`noPath`） | `package` / `module` 空 `path` | 恒 `model.warnings[]` + `warnings[]` |

- **`ambiguousOwner` 退役（本变更）**：原 ⑤ 的两条成因（重复 `path` / 目录型根与同主干文件型根共存）分别改由装载期 `duplicatePath` 与「entry-keyed 归属的恒等映射」处置——前者模型错误、后者不再产生歧义（生成物由入口直接命中）。`ArchiDriftKind` 因此 **−1 +2**，底座五值不动、三新值末位追加（`siblingOverlap` / `ancestorContainment` 在当前 8 值中的位置按 `as_str` 字典序无关的声明序排列，`ALL` 与 `as_str` 双向对拍）。
- **两条新判据是纯字符串运算**：范围关系由 `desktop-archi-model`「`path` 范围判定」的同一口径给出（`normalize_root` / 文件型 / 目录型 / 包含 / 交叉），漂移侧 MUST NOT 另写 trim / 前缀比较，MUST NOT 读盘（`pathNotFound` 才是读盘判据）。
- ① 与 ② 各有一个**名字级对偶**（粒度更细、前置条件是关系已声明且写了 `apis`）：

| # | 名字级对偶 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ②ᵃ | 用了没声明（`undeclaredApi`） | 关系写了 `apis`，而代码对该元素对用了 `apis` 之外的名字 | **P2**：恒 `warnings[]` |
| ①ᵃ | 声明没用（`unusedDeclaration`） | 关系写的名字在扫描事实里没出现 | **P3**：同 ①（有代码 → `errors[]`；无代码 / 不可判 → `warnings[]`） |

- **①/①ᵃ 升格（逐字保留）**：「声明了必须兑现」——假阳防线四条：① 元素无代码 ⇒ `warn`「未激活」；② 引用方文件命中 `scan.unresolved[]` ⇒ `warn`「不可判」；③ 引入方元素零跨元素 import 事实 ⇒ `warn`「依赖事实取不到」；④ `apis` 省略 ⇒ ①ᵃ / ②ᵃ 两桶皆空。
- **第三条降级必须是机械判据**：判「引入方零跨元素 import 事实」SHALL 只读本次扫描的 import 事实集，MUST NOT 按语言 / 目录 / 元素 `kind` / 模型来源做启发式。
- **②/②ᵃ 永不进 `errors`（逐字保留）**：「有实现无声明」是读数而非欠债。
- **两条新判据同属 P2（读数）**：范围交叉是「半成品 / 存量」，归属仍能给出唯一答案（最长前缀）⇒ 不进 `passed`；`pathRules` 的 `off` 只关报告、不改判定（归属仍按最长前缀）。
- **处置层的派生单点**：每条判据的**处置落点层**（拓扑 / 登记）SHALL 由 `drift/report.rs` 的 `FixScope` 八值 + `layer()` 单点派生（`drift_fix_scope` / `api_fix_scope` 两张薄壳）。两条 MUST NOT：**MUST NOT 按报告的桶推断落点**；**MUST NOT 在本能力新增相位名或写权表述**。`siblingOverlap` / `ancestorContainment` 的 scope 均为 `Path`（登记层）。
- **元素事实的判据 SHALL 与契约判据同源**：`element_has_code` = 元素 `path` 下存在至少一个源文件（单点函数）。本能力 MUST NOT 另写一份（不读 `entry`、不编译、不按 `matched[]` 是否非空推断）。
- **「判不了」的降级信号 SHALL 单点取自 `scan.unresolved[]`**。
- **前置机制：归属面覆盖全部 `path` 非空元素**（逐字保留）：命中唯一最长前缀即归属该元素，与元素档位无关；`scan.matched[]` 因此非空、`unmatchedFiles[]` 只剩真正无元素认领的文件。
- **`gate` 字段退出定级（逐字保留）**：报告条目里的 `gate` 与 `model.byGate` 保留为事实投影，MUST NOT 参与任何档位判定。
- **层级逆向并入 ②**：「声明了就合法」是唯一自洽规则；`A -> anc(A)` 由结构校验判。
- **type-only 算架构依赖**：`import type` 与普通 import 同权；`apis` 的取数同理。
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

- **WHEN** 模型含两个元素：`A`（`path` 覆盖 `src/a/`，`gate` 省略即 `off`）与 `B`（`path` 覆盖 `src/b/`），`src/a/x.ts` import 了 `src/b/y.ts` 且模型无 `A -> B`
- **THEN** `scan.matched[]` 含 `A` 与 `B` 两项；恰好产出 1 条 `undeclaredDependency`；把该关系补进模型后该条消失、① 读数零

#### Scenario: 名字级对偶的两档

- **WHEN** 模型某关系写 `apis = ["A"]`：一次代码对该元素对只用了 `A`、一次代码用了 `A` 与 `B`、一次代码对该元素对零 import 且 `from` 元素有代码
- **THEN** 第一次零读数；第二次 1 条 `warnings[]`（`kind = undeclaredApi`，`message` 点名 `B`）；第三次 `errors[]` 内 2 条（`unfulfilledDeclaration` + `unusedDeclaration`，各有 `message`，MUST NOT 合并）

#### Scenario: path 失效与档位无关

- **WHEN** 两个元素的 `path` 各指向不存在的目录（一为 `package`、一为 `module`）
- **THEN** 两者都记 `pathNotFound` 且都落 `warnings[]`（P4 恒 `warn`）+ `model.warnings[]`；`errors[]` 不因它们产生

#### Scenario: 两条范围判据各一正反例（本变更）

- **WHEN** ① 同父下 `X = ["./src/aa/"]` 与 `Y = ["./src/aa/bb/"]`；② 父 `P = ["./src/aa/"]` 与子 `Q = ["./src/bb/x.rs"]`；③ 构造与 ① 相同但 `config.json` 的 `pathRules.disabled` 关了 `siblingOverlap`
- **THEN** ① 产一条 `siblingOverlap`（warn，`occurrences` 承载两条范围）；② 产一条 `ancestorContainment`（warn，点名子元素与最近持 `path` 祖先）；③ 零 `siblingOverlap`，且三条用例的归属结果与 `matched[]` 逐字相同（`off` 只关报告）

#### Scenario: ambiguousOwner 已退役

- **WHEN** 在任一模型上跑全量检查并审查源码
- **THEN** `kind = ambiguousOwner` 零命中（报告与源码两处）；`ArchiDriftKind::ALL` 恰八值且不含它；把两元素写成同根 ⇒ 模型在装载期停摆（`duplicatePath`），MUST NOT 落成 drift 条目

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 4,                        // 字段面零变化 ⇒ 版本不动
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-model-path-entry",   // 无 change 上下文（命令面）时为 null
  "modelHash": "sha256:…",             // graph/model/*.toml 聚合哈希

  "model": {
    "elements": 54, "relations": 127,
    "byGate": { "strict": 0, "warn": 0, "off": 54 },   // 事实投影，零定级语义
    "structuralErrors": [ … ],        // 读存量模型遇错也照录（含 entryOutsidePath / duplicatePath）
    "warnings": [ … ]                 // pathNotFound / noPath
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", "from": …, "to": …,
                  "gate": "off", "occurrences": [ … ] } ],   // P1（结构诊断）与 P3 的 Err 档
  "warnings": [ { "kind": "undeclaredDependency", … } ],     // P2 / P4 / 判不了 / noPath / 两条范围判据
  "suppressed": [ { "from": …, "to": …, "via": "config|inline", "reason": …, "file": …, "line": … } ],
  "apiFindings": [ { "kind": "schemaMissing", "category": "schema", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"                 // clean | errors | warnings | noChanges | skipped
}
```

- **`status` 五值封闭**：`clean`（有扫描、`errors` / `warnings` / `apiFindings` 全空）、`errors`（`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档）、`warnings`（零 `errors`，且 `warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档）、`noChanges`（无文件可判）、`skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为「通过」。
- **推导序不变**：`skipped` → `errors` → `noChanges` → `warnings` → `clean`；按此序 `status == errors ⟺ passed == false` SHALL 恒成立。
- **`passed` 判据**：`errors` 空 ∧ `model.structuralErrors` 空 ∧ `error` 档 `apiFindings` 空（三合取形状不变）。`warn` 档的任何条目 MUST NOT 影响 `passed`；两条范围判据（`siblingOverlap` / `ancestorContainment`）恒 `warn`、永不进 `passed`。
- **`occurrences` 聚合**：同元素对的全部命中点聚合在一条记录内（按 `(from, to)` 聚合，逐条带 `file` / `line` / `specifier` / `typeOnly`），不按行铺开。**无元素对的条目**，其聚合粒度按判据自身的事实单位：`noPath` 按元素、`pathNotFound` 按单条 `path`、`siblingOverlap` / `ancestorContainment` 按**元素对**（每条带双方 FQN 与两条范围）——MUST NOT 退化成按文件铺开。原 `ambiguousOwner` 的「按候选集聚合」口径随该 kind 退役，MUST NOT 保留空壳。
- **`suppressed` 必留痕**：豁免不等于不存在——保留被抑制条目 + 理由 + 来源，豁免了什么才可审计。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希（文件名 + 字节累加，不含父目录）；本变更**六行模型字节改动**（`kind` / `entry`）⇒ `modelHash` 必变，MUST NOT 写成「逐字不变」。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**八值**：`undeclaredDependency` / `undeclaredApi` / `pathNotFound` / `noPath` / `unfulfilledDeclaration` / `unusedDeclaration` / **`siblingOverlap`** / **`ancestorContainment`**；`ALL` 八值，两新值末位追加、`ambiguousOwner` 净删除）、契约判据 `kind`（`ArchiApiFindingKind` **十一值**）。报告词汇 MUST NOT 复用既有 DTO 词汇：`DiagnosticKind`（结构诊断十一类）与 `EdgeMark` / `NodeMark`（画布标记）语义面各不相同。
- **`version`**：报告结构版本号 SHALL 走显式兼容说明（`1` 无 `apiFindings`；`2` 有该字段但 `status` 不读它；`3` 纳管口径进 `status`；`4` 移除 `observations` 并将 `ArchiObservationKind` 并入漂移词汇组）。**本变更零版本递增**：漂移 `kind` 的增删是**词汇面**变化（八值），报告字段面逐字不变 ⇒ `version` 仍为 `4`；消费方对未知 `kind` 的处理沿用开放词表纪律（前端 chip 由数据聚合、空组不渲）。
- **处置层是进程内派生态，不进报告**：`FixScope`（**九值**：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`——枚举本身零增删，删的是映射行）与 `FixTarget`（二值）SHALL 落在 `drift/report.rs`——**零 `Serialize`、零 `specta::Type`、零绑定、零报告 JSON 键**。派生 SHALL 走两张薄壳 `drift_fix_scope(ArchiDriftKind)`（**八行**：删 `ambiguousOwner` 一行，`siblingOverlap` / `ancestorContainment` 各加一行 `Path`）与 `api_fix_scope(ArchiApiFindingKind)`（十一行）。**本枚举 MUST NOT 表达相位**。
- **`scan` 三面按条目级账目验收**（逐字沿用）：`scan.scannedFiles` / `scan.unmatchedFiles[]` / `scan.excluded[]` 是事实面的直接投影；本变更的归属面变化（`.i` entry-keyed）SHALL 作为验收证据留痕，MUST NOT 用计数相等充当「判定面零变化」的证据。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P3 / P1 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 报告词汇与 DTO 词汇互不混用

- **WHEN** 审查报告 `kind` 词汇与 `desktop-archi-model` 的 `DiagnosticKind` / `EdgeMark` / `NodeMark`
- **THEN** 各词汇组各自单点定义、互不复用；报告结构模块为 `status`、漂移条目与契约判据各持一份 `ALL` 常量；`ambiguousOwner` 在漂移组零命中（八值）

#### Scenario: 处置层零线面

- **WHEN** 审查 `drift/report.rs` 的 `FixScope` / `FixTarget` 与报告 JSON
- **THEN** 两者无 `Serialize` / `specta::Type` 派生、在 `src/types/generated/**` 与绑定注册表零命中、在任何报告 JSON 里零键；`FixTarget::ALL` 恰二值并与 `as_str` 双向对拍；`drift_fix_scope` 的八行与 `ArchiDriftKind::ALL` 八值逐值相等（新增 kind 未补映射即编译期红）

#### Scenario: modelHash 随模型变化

- **WHEN** 修改任一 `graph/model/*.toml` 字节后重跑（本变更加六行 `kind` / `entry` 即属此列）
- **THEN** `modelHash` 变化；未修改模型时两次运行的 `modelHash` 相同

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`，且这些元素均无派生文档）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响；两类条目不互相出现

#### Scenario: schema 在案的判据按档位抬 status

- **WHEN** 报告 `errors` 为空、`warnings` 为空，`apiFindings` 含一条属于「schema 在案」元素的 `apiSignatureMismatch`（`error` 档）
- **THEN** `status = errors`、`passed = false`；而同元素只含一条 `apiEntryMissing`（`warn` 档）时 `status = warnings`、`passed = true`

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 4` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 8

#### Scenario: 两份资产的读书与状态词的互动

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`、零 `errors`、零结构错
- **THEN** `status = warnings`、`passed = true`；把其中任一元素补全两份资产后两条各减一，`status` 仍 `warnings`

### Requirement: 架构域看护配置（豁免与扫描排除）

架构域配置 SHALL 落 `<archi_dir>/config.json`（路径经 `foundation::layout` 派生，MUST NOT 行内字面量），字段面封闭为**三项**：

```jsonc
{
  "ignore":  [ { "from": "App.Billing", "to": "App.Legacy", "reason": "迁移期临时直连，见 ADR-0007" } ],
  "exclude": [ "src/legacy/**" ],
  "pathRules": {
    "disabled": [
      { "rule": "siblingOverlap", "reason": "存量：views/ 与 components/ 的历史划分待整改" }
    ]
  }
}
```

- **归属面写死**：工作区 `.dev-team/config.json` 管**执行**（命令 / scope / 阈值 / 保护），本文件管**看护策略**（豁免 / 扫描排除 / 范围判据开关）；MUST NOT 出现第三个配置文件，MUST NOT 把 `architecture` 键塞进工作区 `config.json`（其 `KNOWN_KEYS` 七项零变化）。
- **缺失即空配置**：文件不存在 SHALL 视为 `{ ignore: [], exclude: [], pathRules: { disabled: [] } }`（冷启动合法起点），MUST NOT 报错。
- **严格性**：未知键 SHALL 被拒绝（`deny_unknown_fields`，防拼错静默失效）；`ignore[].reason` 必填且非空白；`ignore[].from` / `to` SHALL 为模型内存在的元素 FQN（不存在即显式 `Err`）；`exclude[]` SHALL 为文件级 glob（目录以 `/**` 收尾）；`pathRules.disabled[].rule` SHALL 为封闭二值（`siblingOverlap` / `ancestorContainment`），非法值 `Err` 并列全合法值；`pathRules.disabled[].reason` 必填且非空白。
- **`pathRules` 是第三键（本变更）**：形状与 `ignore` 同族（带 `reason` 的条目数组），不是字符串枚举——本仓既有豁免写法已经是「带理由的条目数组」，用字符串枚举会造出第二种豁免写法。`disabled` 是**减项**（关掉什么），空数组 = 全开 ⇒ 零配置即可工作。
- **粒度封闭**：`ignore` MUST NOT 接受 glob 或元素名以外的形态；`pathRules` MUST NOT 接受除两个规则名以外的形态、MUST NOT 接受空 `reason`。
- **零读取面扩张**：本文件 MUST NOT 被工作区配置 crate 读取；`desktop-workspace-config` 的 `KNOWN_KEYS` / schema 镜像 / 前端 config 页零变化。

#### Scenario: 配置文件缺失零豁免

- **WHEN** `<archi_dir>/config.json` 不存在而代码存在未声明依赖
- **THEN** 检查照常执行并按档位报出（零豁免生效、`pathRules` 全开），零报错、零 warning 关于配置文件缺失

#### Scenario: reason 必填与元素存在性

- **WHEN** 配置写 `{ from: "App.Billing", to: "App.Legacy" }`（缺 reason），或 `to = "App.Ghost"`（模型内不存在）
- **THEN** 两次均显式 `Err`（文案分别指明缺 reason / 未知元素），检查不执行、不落报告

#### Scenario: 未知键被拒

- **WHEN** 配置文件写 `{ ignores: [ … ] }`（拼错键）
- **THEN** 解析显式 `Err`（指明未知字段），MUST NOT 静默忽略而让用户以为豁免生效

#### Scenario: 第三键的封闭值域

- **WHEN** 配置写 `pathRules.disabled = [ { rule: "siblingOverlapp", reason: "x" } ]`，或 `{ rule: "siblingOverlap", reason: "  " }`
- **THEN** 两次均显式 `Err`（前者并列 `siblingOverlap` / `ancestorContainment` 两值，后者点名 reason 不得为空白）；`pathRules` 为 `{}` 或省略时按全开处理

#### Scenario: 工作区配置零影响

- **WHEN** 审查工作区 `config.json` 的 `KNOWN_KEYS`、`config.schema.json` 镜像与前端 config 页
- **THEN** 三者零变化（本文件不在其读取面内）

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

## ADDED Requirements

### Requirement: `path` 范围治理开关

`path` 的两条范围判据（I5 同级交叉 / I6 父子不包含）SHALL 缺省开启、可**按规则名**关闭，且关闭 MUST NOT 改变任何判定：

- **开关形状**：`config.json` 的 `pathRules.disabled[]`，每项 `{ rule, reason }`；`rule` 封闭二值（`siblingOverlap` / `ancestorContainment`），`reason` 必填非空白。缺省 `disabled = []` ⇒ 全开。
- **`off` 只关报告**：被关闭的规则 MUST NOT 出现在报告的 `errors[]` / `warnings[]`；归属仍按最长前缀、`pathNotFound` / `noPath` 照常、`.i` 归属照常。MUST NOT 因为 `off` 而改变 `scan.matched[]` / `unmatchedFiles[]` 的任何一个文件。
- **`reason` 的语义**：关闭是**可审计的减项**，不是静默开关——`reason` 缺失或 blank 即 `Err`，「关掉就不响了」不能变成永久豁免。
- **不新增第三条规则名**：`pathRules.disabled[].rule` 的值域与 `ArchiDriftKind` 的两个新值逐字同名；新增范围判据 MUST 改本 requirement（与「判据词表封闭」同一条纪律）。

#### Scenario: 缺省全开与关闭可辨

- **WHEN** 同一份含同级交叉的模型跑两次：第一次无 `pathRules`，第二次 `disabled = [{ rule: "siblingOverlap", reason: "存量待整改" }]`
- **THEN** 第一次报告含 `siblingOverlap`（warn）；第二次零 `siblingOverlap`，且 `scan` 三面与归属结果逐字段相同

#### Scenario: 非法规则名与缺理由

- **WHEN** 配置写 `rule = "sibling"` 或 `reason = ""`
- **THEN** 两次均显式 `Err`（前者并列两合法值，后者点名 reason 必填非空白），检查不执行

#### Scenario: 关闭不改变判定

- **WHEN** 关闭 `ancestorContainment` 后跑一次全量检查
- **THEN** `status` / `passed` 与开启时相同（该判据恒 warn）；`matched[]` / `unmatchedFiles[]` / `.i` 归属逐字段相同——差别只在 `warnings[]` 少这一条

## Module Contract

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

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-archi-drift:39` / `:99` / `:100` / `:675` / `:677` | `domain` 参与 `noPath` 分档 | 只按 `package` / `module` 分档（`composite` 零条目） |
| `desktop-archi-drift:469` / `:477` | 四类资产含 `graph/INDEX.toml` | 三类资产 |
| `desktop-archi-drift:619` | `assets_hash` 覆盖面四类 | 三类 |
| `desktop-archi-drift:216` 等 Module Contract 历史行 | `observations` / `ambiguousOwner` 历史读数 | 历史增量留档 |
| `desktop-archi-drift` 全文 30 处 `Ambiguous` / `ambiguousOwner` | 见上 | 活规则已换面；剩余按本表清理 |
