# 测试设计: rust-extractor-name-leaf-path-resolution

> **输入**：`proposal.md`（`### 涉及模块` 1 项 `Backend.Core.Archi` + `### 禁止修改模块` 8 组 + AC-1–AC-7 + 决策表 + 风险表）、`design.md`（C1–C7、DD1–DD10、变更清单模块 `Backend.Core.Archi` + `### crate 内面改动（非契约面）` + `### 无归属` + `### 禁止修改文件` + 数据模型 + 风险表）、delta `specs/desktop-archi-api/spec.md`（MODIFIED「Rust 取数面的模块路径表与 reexport 别名物化」+ ADDED「Rust 取数面的 glob 统一解析与导出展开」）、`tasks.md`（测试相位交接面）。上版 `test-design.md` 不存在（本次为首版）。
> **范围**：只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写执行期读数或归因。
> **测试框架与测区（实测）**：后端 Rust workspace（`crates/core/archi`）crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`api/extract/mod.rs` 挂 `rust_test.rs` / `mod_test.rs`；`api/mod.rs` 挂 `check_test.rs`；`lib.rs` 挂 `lib_test.rs`）；断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`core/archi` 无 `tempfile` dev-dep，用 `std::env::temp_dir()` 自建 RAII `TempDir`（`TempDir::new(tag)` / `write(relative, content)`）；源码自证用 `include_str!("rust.rs")`。测试文件扩展名 `.rs`。
> **契约资产核对（`design.md` 变更清单）**：
> - `Backend.Core.Archi`：接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` **在盘且非空**（`archi_detail`：`assets.interface.present = true`，189 677 字节；`properties` 45 键 = 9 个 `x-function` op + 36 个类型导出纯 `$ref`；`$defs` 157 项 = 114 object + 34 enum + 9 opaque，零纯 `$ref` 别名）；**本变更契约面零增量**——零新 op、零 `$defs` 增删、零键名 / 形状变化，`.schema.json` 逐字不动；生成物 `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` 不重生成（MUST NOT 手改）；模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md` 在盘（`assets.doc.present = true`、零改动）；模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml` 零改动（拓扑零改动）；delta spec `specs/desktop-archi-api/spec.md` 已在盘（两处改写，归档时合并主 spec）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**：
> - `Backend.Core.Archi`：接口定义可解析且有 op 与具名类型 ⇒ **有效契约**。`design.md` 的「公共函数 / API」与「类型定义」两表均为**空**（`—（空）`：本变更零契约面公共函数 / 类型增量），接口定义本次亦零新增 / 修改条目 ⇒ 两侧零差异，**一致性核对通过**（**不是**「接口面留白」：协议在盘且非空）。改动的全部条目是 **crate 内面（非契约面）**（`extract_crate` / `extract_file` + 私有接线函数与私有类型），`design.md` 已在「crate 内面改动（非契约面）」独立小节逐条登记（`extract_crate` / `extract_file` 不是 `properties` 键面 op，`Archi.schema.json` 无同名 `x-function` / `$ref` 导出 ⇒ 无契约条目可对齐，非缺行）。它们的行为由本章「本次变更的模块内面」条目 + `api/extract/rust_test.rs` 行为用例承载。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**：

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约且一致**（`Archi.schema.json` 9 op / 157 具名类型 = 166 条；本批零新增 / 修改 ⇒ 全量回归口径）+ `design.md`「crate 内面改动（非契约面）」：2 个 `pub` 函数（`extract_crate` / `extract_file`）+ 私有接线面函数与私有类型（逐条见 `#### 待测功能`）+ 退役清单 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs` + 既有 sidecar `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs`（改 + 新）、`packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs`（回归锚）、`packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`（回归锚） |
| `### 无归属`（`packages/desktop/package.json` / `openspec/specs/**` / `openspec/changes/**`） | — | 无 | **无测试单元**：`package.json` 版本行为与 spec 资产见 `## 不可测试项`；change 文稿无单测 | — |

> **测试面与落点说明**：`Backend.Core.Archi` 入口已声明 ⇒ **模块级**，本章**恰一个**模块级章节；`api/extract/rust.rs`、`api/check.rs`、`api/extract/mod.rs`、`lib.i.rs` 等均为模块内文件，**MUST NOT** 另立文件级章节（修改的 `api/extract/rust.rs` 登记在 `## 间接覆盖`）。本变更不属「纯重构 / 内部实现（无测试变更）」：公开签名不变但 `extract_crate` / `extract_file` 行为变化且 AC-1–AC-4 明确要求行为验证与既有断言随动 ⇒ 按模块级全量设计。**取数面边界**：待测功能派生源只取接口定义（`Archi.schema.json` 的 9 个 op 与 157 个 `$defs` 具名类型；`properties` 的 36 个类型导出是纯 `$ref`，不另立条目）与 `design.md` 的「crate 内面改动（非契约面）」/ 修改文件表 / DD1–DD10（及文件公开导出）；接口定义是手写真相，MUST NOT 用 grep 源码导出声明替代取数；生成物 `lib.i.rs` 不进待测功能派生面（只在用例观察面被读）。**用例条件**取 `design.md`（DD1–DD10、C1–C7、数据模型、失败 / 留白口径、风险表）、proposal AC-1–AC-7 与 delta 的 `#### Scenario:`（契约面各类的「接口面描述所述行为」作为回归条件复跑）。
> **迭代类型词汇**：`新增`（本变更引入的断言面）/ `修改`（既有断言换面或同批随动）/ `回归`（断言语义不变的对照与零改动反向锚）。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 7 条 AC（AC-1…AC-7）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **glob 统一解析**：`pub use api_gen::*`（`#[path = "lib.i.rs"] mod api_gen;`）的完整段进 `GlobFact`；`pub use a::b::*` 按完整模块路径解析（不按 ident 名撞 `mod b`）、多段 / 嵌套 / 非根直接子模块的 glob 均生效；可达闭包由 `pub mod` 边与 glob 边（源可达 ∧ 非 test）共同构成并回写 `modules[*].reachable`；`declared_pub` 后提升只提 `pub` ∧ 非 test 的 `CrateOnly` 符号（`pub(crate)` 不提），`TraitInfo.visibility` 与继承方法同批刷新（在 `expand_inherited` 之前）；exports 展开 glob 含全 kind；显式（`direct` / 具名 `pub use`）压 glob；两条 glob 同名不同 index ⇒ 不登记（静默跳过零 panic）；`#[cfg(test)]` 的 glob 不喂生产面；glob 目标命中边界模块跳过；不做 lookup 递归回退 | `Backend.Core.Archi`（模块级；`api/extract/rust_test.rs` + `api/extract/mod_test.rs` 回归锚） |
| AC-2 | **Name 叶路径解析（分叉 A）**：`resolve_aliases` 去掉 `renamed` 门槛；Name 叶命中不 push 符号——只登记 exports + 原地按三判定重设 `visibility`（`file` / `line` / `kind` / `params` / `returns` / `owner` 不动）；符号数不变（`validate` 恰 1 条 / `symbols.len() == 3` 等既有锚不破）；私有模块里的 `pub use` → `CrateOnly`；`#[cfg(test)]` → `TestOnly`；链式 Name 叶与经 glob 出线的目标（`drift::config::{CheckConfig, IgnoreRule}`、`drift::report::ArchiDriftKind`）可解；`pub use a::Sub;`（目标为 mod）静默跳过 | `Backend.Core.Archi`（模块级；`api/extract/rust_test.rs` + `api/check_test.rs` 存在性读数回归） |
| AC-3 | **退役与 owner 传播**：`upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports` 的名字半边、`Collected.glob_types`、`collect_glob_types`、`wildcards`（含 `walk_modules` 参数）全仓源码面 + 测试面零命中；`expand_inherited` 之后统一 owner 传播（`external_types` = `visibility == External ∧ kind != Function` 的符号名 → `owner ∈ external_types` 的符号 → `External`，幂等）；同名符号不再被全局误升 | `Backend.Core.Archi`（模块级；`api/extract/rust_test.rs` 源码锚 + `src/lib_test.rs` 出口面 / 删除名回归锚）；全仓 grep 静态面见 `## 不可测试项` |
| AC-4 | **锚 / 测试 / spec 同批验证**：源码锚重数（`rust侧visibility值域三值且零unused` 抽掉两处 `External` 后重数；`wildcards.push` 锚随 glob 事实改；`syn::parse_file` 4 处、`file形参保持私有` 等不动）；会改语义的既有测试复核通过（`extract_crate的pub_use白名单升级` / `extract_crate的pub_use通配升格` / `pub_use通配升格只对通配前缀生效` / `模块表与use事实采集的可观察面` 的失准注释修正）；过渡期快照对拍（49 元素语料 `(name, kind, visibility, owner)` 逐元素 diff，差异只允许 ① 真链式再导出修好 ② 真同名误升修好 ③ 其余回改）；`desktop-archi-api` spec 两处改写同批落档 | `Backend.Core.Archi`（模块级；`api/extract/rust_test.rs` 锚重冻 + 既有语义测试复核）；快照对拍与 spec 归档合并见 `## 不可测试项` |
| AC-5 | **判据面零改动与存量口径**：`api/check.rs` 零改动（`apiMissing` 只看 `visibility != TestOnly`、`apiUndeclared` 只数 `External`）；本变更不造 `apiMissing` error、不砍 `External`；存量报错（本变更引起的 `apiUndeclared` 名单涨跌 / 存量债）不进验收条件——不改 schema 数据、不加 `ignore`、不回写基线表；change `reports/` 读数照常留痕 | `Backend.Core.Archi`（模块级；`api/check_test.rs` 判据面回归锚）；`api/check.rs` 零 diff 与存量读数留痕见 `## 不可测试项` |
| AC-6 | **架构模型零改动**：模型声明文件逐字不动（无新元素 / 无新边 / 无 `kind` 改动）；`archi_check` 不新增 errors / apiErrors / structuralErrors | 模型声明与 `archi_check` 读数（`## 不可测试项`）；`src/lib_test.rs` 契约同源回归锚间接确认 |
| AC-7 | **版本纪律**：`packages/desktop/package.json` `version` 按 patch +1；`tauri.conf.json` 跟随（`"version": "../package.json"`）；`src-tauri/Cargo.toml` 的 crate 版本行不随动 | `packages/desktop/package.json`（`### 无归属`；无单测路径，见 `## 不可测试项`） |

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`api/extract/rust.rs` / `api/extract/mod.rs` / `api/check.rs` / `api/contract.rs` / `lib.i.rs` / `drift/*` 等均为模块内文件，**不另立文件级章节**（修改的 `api/extract/rust.rs` 登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（4 份，全部既有：`src/lib_test.rs` 为入口同级契约同源与出口面回归锚；`src/api/extract/rust_test.rs` 改 + 新（行为用例 + 源码锚重冻 + 既有语义测试复核）；`src/api/extract/mod_test.rs` 回归锚（`extract_element` 整元素导出集）；`src/api/check_test.rs` 回归锚（判据面存在性读数））。

**测试面**：`Archi.schema.json` 在盘、可解析且非空（**9 op / 157 具名类型** = 166 条；`properties` 45 键 = 9 op + 36 类型导出 `$ref`（纯引用，不另立条目）；`$defs` 157 项 = 114 object + 34 enum + 9 opaque，零纯 `$ref`）= **有效契约**，与 `design.md` 一致性核对**通过**（本批契约面零增量）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 157 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 157 = 166 条）**，每条在 `#### 用例` 至少一行——都是回归口径（其接口面描述所述行为复跑，MUST NOT 当回归锚略过）。本次变更的 crate 内面（`design.md`「crate 内面改动（非契约面）」：`extract_crate` / `extract_file` + 私有接线面函数 + 私有类型 + 退役清单 + DD1–DD10 + delta 场景）另起条目，**不替代**契约面条目。**用例条件**取 `design.md`（DD1–DD10、C1–C7、数据模型、失败 / 留白口径、风险表）、proposal AC-1–AC-7 与 delta 的 `#### Scenario:`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/api/extract/rust_test.rs`（改 + 新） | AC-1 / AC-2 / AC-3 全部行为行（glob 事实完整段与多段 / 嵌套 / 非根直接子模块；`resolve_module` / `normalized_bases`；`ModEdge` 与可达闭包三夹具；`declared_pub` 后提升区分 `pub` / `pub(crate)` 与 `TraitInfo.visibility` 刷新时序；exports 展开 glob 全 kind / 显式压 glob / 两 glob 同名不登记 / 同 index 幂等 / 多趟收敛 / test glob / 边界跳过 / 无递归回退；Name 叶原地升级不克隆 / 同名不再误升 / 私有模块 CrateOnly / `#[cfg(test)]` TestOnly / 链式与 glob 接通 / 目标为 `mod` 与边界符号静默跳过；`propagate_owners` 在 `expand_inherited` 之后、排除 Function、幂等）+ 源码锚随动（退役零命中、visibility 三值重冻、`UseTree::Glob` 分支锚、`syn::parse_file` / `file形参保持私有` 不变）+ 既有语义测试复核（白名单升级 / 通配升格 / 只对通配前缀生效 + 标签更名 / 模块表可观察面注释修正 / 其余别名测试族） |
| `src/lib_test.rs`（回归锚） | 契约同源 / 根出口面 / 删除名零命中 / 封闭词汇计数复跑（契约面零增量、`properties` 45 / `$defs` 157 零增删、`lib.rs` 出口面逐字不变） |
| `src/api/extract/mod_test.rs`（回归锚） | `extract_element整元素导出集含子模块op`（`mod op; pub use op::run;` 仍 `External` 且 `symbols == from_crate`）与 `extract` / `extract_element` 既有行复跑 |
| `src/api/check_test.rs`（回归锚） | 判据面零改动回归（`apiMissing` 只看 `visibility != TestOnly`、`apiUndeclared` 只数 `External`；`#[cfg(test)]` 别名 TestOnly 不满足实现存在性；Name 叶经 `extract_element` 真实抽取的存在性正反例，按需补夹具、既有断言不变） |

#### 待测功能

**契约面 · 操作（`Archi.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现；入参 token，返回 boolean
- `is_fqn()`: 元素 FQN 形态判据——非空、不含路径分隔符与盘符前缀、无空段；FQN 兼作契约资产文件名（叶段）与分层目录段，是落盘路径派生的唯一前置
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属、区域四类、三资产在盘、缺口六类、资产落点、一跳邻居汇总组；空模型合法（全归 `null` 并进 `gaps.unowned`）、三组坐标全空拒绝、超上限截断以 `coverage.truncated` 留痕
- `edge_facts()`: 元素对边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小；未声明元素对同样可查、起点元素不存在才拒绝
- `trace_expand()`: 多跳邻域（1..3 跳）——节点 BFS 层序、同层 FQN 序、边按端点序（同输入逐字节相同）；超节点 / 边上限截断并 `truncated` 留痕、计数位仍是真值
- `trace_path()`: 最短依赖链——找不到链回 `found = false` 报告而不是错误；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边一次算清（`counts` 真值、清单受上限约束）；根元素不存在即拒绝
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验（文件缺失即空配置；`ignore` 两级锚点二选一、`checks` 必填非空 21 值且与 arity 匹配、`reason` 必填非空白、锚点在 `known` 内；未知键 / 旧 `pathRules` 拒绝；任一条非法整份拒绝并点名第 N 条）

**契约面 · 具名类型（`Archi.schema.json` 的 157 个 `$defs`，按 schema 序；114 object + 34 enum + 9 opaque，无纯 `$ref`；本批契约面零增量，全量回归口径）**

- `ResolveInput`: 坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（不产出空切片）
- `ResolveReport`: 一份坐标切片：模型规模、本次覆盖读数、逐文件归属、命中元素的三资产与缺口、资产落点、缺口六类、区域四类（键恒在场，空输入下各数组为空）
- `ResolveModel`: 模型规模事实：回答「这份切片出自多大的模型」，供调用方判断读数是否可信
- `ResolveCoverage`: 本次输入的覆盖读数：`files` 是输入真值，其余是按输入算出的分类计数；超上限只截断出线数组，计数位不受影响
- `ResolveMatch`: 单文件的归属事实：`element = null` 即无主（无主是事实，不是错误）
- `ResolveElement`: 单元素的结构与资产事实：调用方凭它判「这个模块的契约面齐不齐」，不必再逐项调详情
- `ResolveEntry`: 入口三态的出线形态：`path` 有值是可用入口；`absence` 标合法缺席的两态；`problem` 标形态非法或不在盘（三字段互斥，最多一者非空）
- `ResolveAssets`: 三份资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时三段恒「无路径、不在盘」，调用方 MUST NOT 把它读成缺口
- `ResolveAsset`: 单份资产的派生路径与在盘事实：`path` 为 `null` 即这份资产对该元素无落点（不适用），与「有落点但不在盘」是两件事
- `ResolveAssetFiles`: 资产落点按四类分组：`model` 是模型声明文件（可多条），其余三份按元素派生
- `ResolveAssetFile`: 单条资产落点
- `ResolveGaps`: 缺口六类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口
- `ResolveNeighbors`: 邻居汇总组（整棵子树口径）：子树的全部叶子边按对端归组——出向组 / 入向组，组序按对端 FQN 字典序
- `ResolveNeighbor`: 邻居汇总组（出 / 入同形）：一个对端的全部贡献叶子边
- `ResolveRegion`: 区域四类：`equal` / `inside` / `partial` 是「路径落在查询目录内」的三个方向，`containing` 是「路径包住查询目录」的祖先方向——`containing` 与 `matches` 是两个键，祖先永不进 `matches`
- `RegionEntry`: 区域内的元素（`paths` 是命中的 `path` 条目原文，不是归一后的路径）
- `RegionPartial`: 跨区域边界的元素：两份清单合计为该元素的全部 `path` 条目，故调用方据此判「这个元素横跨了两块目录」
- `ExpandRequest`: 多跳邻域查询的入参
- `PathRequest`: 最短依赖链查询的入参
- `SubtreeRequest`: 子树聚合查询的入参：层级容器的直接出入边常为零，聚合读数是它唯一能回答影响面的形态
- `EdgeRequest`: 元素对边事实查询的入参：未声明的元素对同样可查（声明缺席是事实，不是错误）
- `TraceNode`: 拓扑节点：已带 `kind` / `summary` / `path`，调用方不必为邻居再调详情
- `TopologyEdge`: 拓扑边：带模型声明的 `apis` / `types` 两份名字清单，与边事实面的两桶同源
- `FrontierNode`: 收敛点：达到跳数上限仍有未展开边的节点，连同出入度数——调用方据此判「要不要再深一跳」
- `TraceCounts`: 计数位：与三个数组长度对拍；被截断时仍是真值
- `ExpandReport`: 多跳邻域报告：节点按 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同
- `PathReport`: 最短依赖链报告：找不到链回 `found = false`（缺席是事实，不是错误），多解只取一条确定性链、不承诺唯一
- `SubtreeEdges`: 子树三类边清单（每类受上限约束；真值见 `SubtreeCounts`）
- `SubtreeCounts`: 子树三类边计数：不受清单上限影响，故它是唯一可用于「影响面多大」的读数
- `SubtreeReport`: 子树聚合报告：节点是自身加全部后代（严格 FQN 前缀、FQN 序）
- `EdgeReport`: 元素对边事实报告：声明可空、两桶求差、命中点与取样面大小一并给出（`scannedFiles = 0` 是有效信号）
- `TraceOccurrence`: 一条命中点：回答「这个依赖写在哪个文件的哪一行」
- `PairFacts`: 元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小（与边事实查询同一份对账）
- `PairDeclared`: 一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置
- `TraceDirection`: 拓扑遍历方向（三值封闭）：`in` 是「谁依赖我」，`out` 是「我依赖谁」，`both` 两者并集；`trace_path` 只收 `in` / `out`
- `ArchiDriftKind`: 架构漂移判据词表（十值封闭，线格式 camelCase）：它是漂移条目的唯一分类位，消费方 MUST NOT 另按文案或路径特征猜类别
- `CheckConfig`: 架构域看护配置（两键封闭：`ignore` / `exclude`；文件缺失即空配置）
- `IgnoreRule`: 校验后的一条看护豁免：两级锚点恰一种形态（`element` 或 `from` + `to`，另一形态字段为 `null`），`checks` 必填非空、`reason` 必填非空白
- `ArchiDriftSuppressedEntry`: 被抑制的违例条目（豁免不等于不存在：保留锚点、检查项与理由）
- `Ancestor`: 一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns` 进 `namespace`）
- `ApiCheckInput`: 判据求值入参（全部借用；零 clone 大结构）
- `ApiError`: 接口面错误面（封闭四值）：接口定义是判定的输入资产，资产坏了应「检查不执行、不产出半真报告」
- `ApiFindingSeverity`: 判据级档位（封闭二值，纯进程内枚举）：`warn` 产出提示、`error` 产出提示并阻断门禁
- `ApiMeta`: 生成载元（`schema` / `emit` / 索引三处共用的一份；MUST NOT 另立第二份）
- `ApiParam`: 单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）
- `ApiSnapshot`: 一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）
- `ApiStatus`: 接口承诺开关（封闭二值；缺省 `Declared`）：`declared` 承诺接口面、`none` 显式无 API
- `ApiSymbol`: 一个候选代码符号（bootstrap 与判据共用的中间形态）——形状零改动；Name 叶原地升级只改 `visibility`，`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处
- `ApiSymbolKind`: 代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）——owner 传播的 `external_types` 以 `kind != Function` 划分
- `ApiType`: 归一后的逻辑类型（`Unknown` 使归一仍可比对且显式留痕）
- `ArchiApiCheck`: 生成物新鲜度的出线事实（`archi_api_check` 出参）
- `ArchiApiFinding`: 契约判据条目（`apiFindings[]` 的条目形状）
- `ArchiApiFindingKind`: 接口判据种类（封闭十一值；线格式 camelCase）——词面、档位、桶、`ALL` 长度锚零改动
- `ArchiApiMeta`: 生成载元的出线形态（`ArchiApiCheck.meta`）
- `ArchiApiRef`: 接口状态与三条路径的线面投影（并列字段，投影只报文件在案事实）
- `ArchiApiWriteOutcome`: 生成物写盘结果（`archi_api_generate` 出参）
- `ArchiAssetSet`: 模块三份资产的结构面（`assets`）：三段各自 `present`，MUST NOT 全或全无
- `ArchiChangeSummary`: 模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）
- `ArchiCheckStatus`: 检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）
- `ArchiDependedBy`: 入向汇总组（`dependedBy` 条目）
- `ArchiDependsOn`: 出向汇总组（`dependsOn` 条目）
- `ArchiDiagnostic`: 结构诊断投影（`line == 0` 表示位置未知）
- `ArchiDiagnosticKind`: 结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）
- `ArchiDocAsset`: 文档资产：`<叶段>.md` 的段名与体量（零正文）
- `ArchiDriftEntry`: 漂移条目（`errors[]` / `warnings[]` / `model.warnings[]` 共用形状）
- `ArchiDriftModel`: 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）
- `ArchiDriftOccurrence`: 违例命中点（同元素对的全部命中点聚合在一条条目内，不按行铺开）
- `ArchiDriftReport`: 架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）
- `ArchiElement`: 元素投影（`modelFile` / `modelLine` 指向声明表头，可直接 edit）
- `ArchiElementBrief`: 元素薄条目（检索条目 / 候选与画像面的公共投影）
- `ArchiExcludedFile`: 被排除的文件（逐条留痕，MUST NOT 静默丢弃）
- `ArchiFileEntry`: 文件树条目（七字段按声明序出线；扁平、无嵌套）
- `ArchiFileTree`: 文件树数据（扁平条目数组、`path` 字节序、确定性；不产 `""` 根条目）
- `ArchiGraph`: 画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空）
- `ArchiInterfaceAsset`: 接口资产（`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读，零 content）——本变更零形状改动（`properties` 45 键 / `$defs` 157 项零增删）
- `ArchiReexportAlias`: 接口面的一跳再导出别名：本元素的名字被哪个祖先元素以何别名再导出
- `ArchiMatchedElement`: 按元素聚合的归属结果（元素 FQN 字典序、`files` 路径字典序）
- `ArchiModuleDetail`: 单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）
- `ArchiModulePage`: 单元素关系图页（`archi_module` 的返回）：`detail` / `slice` / `rollup` 三段嵌套
- `ArchiRollupGroup`: 汇总组：整棵子树与一个外部对端之间的全部叶子边（组内 `apis` / `types` 并集去重字典序）
- `ArchiRelation`: 关系投影（`reason` 本期恒 `null`，`exempt` 场景的呈现载体）
- `ArchiResolvedEntry`: 入口解析结果（`resolvedEntry`；三字段皆不省略）
- `ArchiScanReport`: 扫描面事实（枚举 / 排除 / 归属 / 留痕）
- `ArchiSearchResult`: 检索结果（薄条目 + 入口文档路径串）
- `ArchiTopologyAsset`: 拓扑资产：元素在模型里的声明位置与出入汇总组数（整棵子树口径）
- `ArchiUnresolvedFile`: 不可判定的文件 / 导入（留痕，MUST NOT 冒充违例）
- `ArtifactDiff`: 三类差异（进程内类型；出线由 `artifact_check` 投影为 `ArchiApiCheck`）
- `ArtifactWriter`: 生成物写盘端口（纯类型：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）
- `BootstrapDrafts`: 起草的两段文本（唯一返回形，CLI 与 agent 工具两个出口共用同一份内容）
- `CheckError`: 判定域错误面（封闭四值）：取消与失败面必须可辨
- `CheckInput`: 判定入参（观察根 + change 上下文 + 取消标志）；无模式与变更集（判据面恒全仓）
- `CommonRule`: 跨语言映射规则的一条（`common.json` 解析后的内存形态）
- `ConfigError`: 看护配置错误面（二态）：JSON 语法错与语义 / 形态错可辨
- `Contract`: 一份接口定义的内存投影（手写真相的读面形态）
- `ContractOp`: 一个操作 + 其签名（`x-function` 解包后的值）；op reexport 键的 `signature` 恒 `{}`、`reexport` 记目标
- `DeleteSet`: 删除动作的唯一入参形态：待删元素集 + 待删关系对集
- `DependencyEdge`: 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）
- `Diagnostic`: 结构化诊断（`line == 0` 表示位置未知）
- `EdgeMark`: 边标记（封闭四值；本期生产者恒 `None`）
- `EditError`: 写面错误：失败的判据（封闭枚举）+ 当前事实
- `EditErrorKind`: 写面判据（封闭二十三值：前置组二十一 + 自证组二）
- `EditWarning`: 一条写面 warning：判据词 + 档位词 + 判据句与下一步
- `Element`: 单个架构元素
- `ElementFacts`: 一次判定所需的元素级事实（构建后只读）
- `ElementKind`: 元素种类（封闭三值；线格式小写词）
- `ElementSpec`: 元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 落点 + 乐观锁
- `EmitTarget`: 单份生成物的渲染目标（语言 + 入口形态 + 透传查表）；形态与透传路径由调用方给
- `EntryAbsence`: 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` / `disabled`
- `EntryForm`: 入口形态（封闭三值）：只由入口自身派生
- `EntryProblem`: 入口不可用的理由（封闭二值）：`Malformed` / `NotOnDisk`
- `EntryState`: 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）；`Resolved` 的 `form` 只供 `EmitTarget.form`
- `ExcludeSet`: 编译一次复用的排除矩阵：默认规则在前、配置追加在后（追加不替换）；最小下标优先
- `ExportKind`: 导出面的类别（统一导出模型：`properties` 的键只有三种落点）
- `ExportSurface`: 单文件的导出面（`extract_surface` 两遍语句遍历的产物）
- `FileEntryKind`: 文件树条目的形态（封闭二值）
- `FileTreeMark`: 文件树节点的归属标记（封闭四值；优先级单值 `elementRoot > member > containsElements > none`）
- `FixScope`: 处置对象（封闭九值，纯进程内枚举——零 serde / 零 specta）
- `FixTarget`: 处置落点的层（封闭二值，纯进程内枚举）：也是反馈文本的段序
- `GeneratedFile`: 应生成物（内存载体）：写盘归工具 crate，本类型只承载「应生成什么」
- `GeneratedKind`: 生成物种类（封闭二值）
- `ImportBinding`: 一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）
- `ImportFact`: 两套解析器的共同产出形状（单条 import 事实）
- `Language`: 源文件语言（封闭三值；按扩展名判定）；两个消费面对 `Unknown` 的处置不同
- `Model`: 聚合后的完整模型（多文件合并，声明序保留）
- `ModelDiff`: 两模型结构差异（全零即等价）
- `ModelGraph`: 内存架构图（唯一构建点产物；非 `Clone`）
- `ModelWrite`: 待落盘产物（绝对路径 + 全文 + 写后内容哈希）
- `ModuleRef`: 一条透传目标的三项事实：`module_path` / `is_public` / `ts_specifier`
- `NamedExport`: 一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specifier）
- `Neighborhood`: 1-hop 邻域三项（出边 / 入边 / 直接子元素）
- `NodeMark`: 节点标记（封闭两值；结构错不入标记——结构错一律停摆）
- `OpReexport`: op reexport 的目标：目标元素 FQN + 目标 op 名
- `Owner`: 归属结果（封闭二值）
- `OwnerIndex`: 归属索引（构建一次复用）：`(元素 FQN, 前缀)` 条目表 + 生成物入口索引
- `ParseOutcome`: 解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）
- `Position`: 类型出现的位置（位置词汇的唯一落点）
- `Relation`: 单条关系（`from -> to`）
- `RelationSpec`: 内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作
- `RelationTally`: 内联出边四态计数（四者之和恒等于入参 `relations` 长度）
- `Reorder`: 一次写回顺带搬迁的块回报（恒在场：零值也写 `{"moved":0,"blocks":[]}`）
- `RustError`: Rust 清单面错误（二态）：TOML 语法错与清单语义 / 缺项可辨
- `RustResolver`: Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）
- `ScanInput`: 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）
- `ScanOutcome`: 扫描产出（事实面）
- `SearchOutcome`: 检索结果（元素 FQN 清单 + 资产路径串）
- `SearchScope`: 检索范围（封闭三值）
- `SourceParser`: 单文件解析契约（关联函数，无接收者）：产出诊断不带文件身份，聚合层回填 repo 相对路径
- `SourceSpan`: 源文本字节区间（进程内，不进线面、无 serde）
- `StarExport`: 一条通配 re-export（`export * from './x'`）
- `SymbolFace`: 符号在目标语言模块里的含义面（导出类型轴，与 `ApiSymbolKind` 正交）
- `TomlParser`: TOML 源解析器（`SourceParser` 的唯一实现）
- `TsResolver`: TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolver）
- `TypeDecl`: 一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）
- `Visibility`: 可见性（封闭四值，bootstrap 剪枝的机械判据）：Rust 侧四值全可判（`pub mod` 链 / `pub(crate)` / `#[cfg(test)]` 树 / 调用方按引用事实降级 `Unused`）；本变更产出面仍只三值 `External` / `CrateOnly` / `TestOnly`
- `WriteAction`: 写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表
- `WriteCounts`: 元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）
- `WriteOutcome`: 计划层产物：待落盘三元组 + 反馈面（`warnings` 恒在场，空数组 = 无异常）

**本次变更的 crate 内面（`design.md`「crate 内面改动（非契约面）」/ 退役清单 / DD1–DD10 / delta 场景 / AC-1–AC-4）**

- 模块内面 · `extract_crate(root: &Path, entry: &str, boundaries: &[String]) -> Vec<ApiSymbol>`（`api/extract/rust.rs`，`pub`，签名不变）：管线按 DD9 固定次序 `walk_items(module="")` → `register_module("")` → `collect_use_facts` → `walk_modules` → **`resolve_glob_reachability`** → `resolve_aliases` → `expand_inherited` → **`propagate_owners`**；`collect_reexports` / `reexported` / `glob_types` / `upgrade_reexported` 全退场（DD8）
- 模块内面 · `extract_file(file: &str, source: &str, crate_name: &str) -> Vec<ApiSymbol>`（同文件，`pub`，签名不变）：`walk_items(descend_inline = true, module = "")` → `register_module("")` → `collect_use_facts` → `resolve_aliases`（`glob_edges` 空 ⇒ glob 展开空转）→ `expand_inherited` → `propagate_owners`；**不调** `resolve_glob_reachability`（DD9：无模块树，避免私有内联 `mod` 的 `pub` 符号被后提升误提）
- 内部接线面 · `resolve_glob_reachability(collected: &mut Collected)`（新增，私有；DD3 / DD4）：① 解析 `Collected.globs` → `Collected.glob_edges`（`fact.public && !fact.in_test` 才解析；`resolve_module` 命中即 push；解析不到 / 边界目标无此边）；② 可达闭包不动点（种子 `""`；`ModEdge` 且 `is_pub && !in_test`：父可达 → 子可达；`GlobEdge`：源可达 → 目标出线）；③ 回写 `modules[*].reachable`；④ `declared_pub` 后提升（可达模块里 `declared_pub && CrateOnly → External`）；⑤ 刷新 `TraitInfo.visibility = symbols[symbol_index].visibility`（`expand_inherited` 之前）
- 内部接线面 · `resolve_module(modules: &BTreeMap<String, ModuleEntry>, start: &str, segments: &[String]) -> Option<String>`（新增，私有；DD2）：`normalized_bases(start, segments)?` 逐候选拼键入 `modules` 首个命中即返；**整段都是模块路径**；只查 `modules`（边界模块自然 `None`）；零 finding、零 panic
- 内部接线面 · `normalized_bases(module: &str, segments: &[String]) -> Option<Vec<(String, Vec<String>)>>`（修改，私有；参数泛化、语义逐字保持；DD2）：`crate::` 截断到根、`self::` 当前模块、连续 `super::` 上弹（越界 `None`）、前导 `::` / 裸名「先当前模块、再 crate 根」两候选；`crate` / `self` 余段空 ⇒ `None`（`pub use crate::*` 一类静默跳过）
- 内部接线面 · `propagate_owners(symbols: &mut [ApiSymbol])`（新增，私有；DD7）：`external_types` = `visibility == External ∧ kind != Function` 的符号名集合；凡 `owner ∈ external_types` 的符号 → `External`（幂等）；在 `extract_crate` / `extract_file` 的 `expand_inherited` 之后统一跑
- 内部接线面 · `resolved_visibility(in_test: bool, public: bool, reachable: bool) -> Visibility`（新增，私有；DD6）：三判定单点（`if in_test { TestOnly } else if public && reachable { External } else { CrateOnly }`）；Rename / Name 两臂共用
- 内部接线面 · `resolve_aliases(collected: &mut Collected)`（修改，私有；签名不变；DD5 / DD6）：去掉 `if !fact.renamed` 门槛（`resolved` 防重留）；不动点每轮**先** glob 展开（`glob_claims` 侧表）**后** facts 解析；Name 叶命中 `Indexed` 只 `exports.insert` + 原地重设 `visibility`（不 push）；`Boundary` 命中静默跳过；目标为 `mod` 自然 `None` 静默跳过
- 内部接线面 · `lookup_alias_target(collected, exports, glob_claims, fact) -> Option<AliasTarget>`（修改，私有；DD5 / DD6）：返回 `AliasTarget`；查表序 显式 `exports` → `glob_claims` 的 `Unique`（`Conflict` 视为未命中）→ `boundary_symbols` 同键回退；**不做 lookup 递归回退**
- 内部接线面 · `walk_items(items: &[syn::Item], module: &str, reachable: bool, in_test: bool, file: &str, descend_inline: bool, collected: &mut Collected)`（修改，私有；增 `module` 形参；DD4）：`extract_file` / crate 根传 `""`，`walk_modules` 两处传 `&child_path`；按五类入表点登记 `Collected.declared_pub`（`pub` ∧ 非 test：`push_type` 的 struct / enum / trait、自由 fn、inherent impl 方法；trait impl 方法与 trait 自身方法不记）；`fn walk_items(` 定义仍恰 1 处
- 内部接线面 · `push_type(...) -> Option<usize>`（修改，私有；DD4）：返回入表下标（`visibility_of` 为 `None` 时 `None`），供 `declared_pub` 登记与 `record_trait` 的 `symbol_index`
- 内部接线面 · `record_trait(item_trait, symbol_index, reachable, in_test, file, collected)`（修改，私有；DD4）：`TraitInfo` 记 `symbol_index: usize`（trait 符号下标），后提升后据此刷新 `visibility`
- 内部接线面 · `walk_modules(items, root, directory, file, reachable, in_test, boundaries, module_path, collected)`（修改，私有；DD1 / DD3）：删 `wildcards: &[String]` 形参 / `glob_exported` / 两处 `&[]`；`inner_reachable = reachable && is_pub(&item_mod.vis)`（内联 / 文件两支同）；两支 `register_module` 之后补记 `ModEdge`；边界命中 / 定位失败 / 解析失败不进表也不记边
- 内部接线面 · `collect_use_facts(items, module, reachable, in_test, collected)`（修改，私有；签名不变，行为扩 glob 事实；DD1）：局部 `globs` 不再丢弃——逐段转 `GlobFact { module, segments, in_test, public: true }` 进 `Collected.globs`；根 / 内联 / 文件模块共用；边界命中模块仍走 `collect_boundary_symbols`（不产 glob 事实）
- 内部接线面 · `flatten_use_tree(tree, stack, leaves, globs)`（修改，私有；第四参改 `globs: &mut Vec<Vec<String>>`；DD1）：`UseTree::Glob(_)` 分支 `if !stack.is_empty() { globs.push(stack.clone()); }`（记完整路径段，不再只留末段名）
- 退役 · `upgrade_reexported` / `collect_reexports` / `collect_glob_types`（删除，私有；DD8）：全仓源码面 + 测试面零命中；`reexported: Vec<String>` / `Collected.glob_types` / `wildcards`（含局部与形参）同批退场；owner 传播由 `propagate_owners` 接替
- 私有类型 · `GlobFact`: 新增 `struct GlobFact { module: String, segments: Vec<String>, in_test: bool, public: bool }`——一条 `pub use x::*` 事实（完整路径段）
- 私有类型 · `ModEdge`: 新增 `struct ModEdge { parent: String, child: String, is_pub: bool, in_test: bool }`——`walk_modules` 补记的父子模块边
- 私有类型 · `GlobEdge`: 新增 `struct GlobEdge { parent: String, child: String }`——已解析的 glob 边（`in_test` glob 不产边；解析不到 / 边界目标无此边）
- 私有类型 · `GlobClaim`: 新增 `enum GlobClaim { Unique(usize), Conflict }`——exports 侧表值：唯一声明 / 两 glob 同名不同 index 的冲突（`Conflict` 不登记、lookup 未命中）
- 私有类型 · `AliasTarget`: 新增 `enum AliasTarget { Indexed(usize), Boundary(ApiSymbol) }`——别名解析命中目标（`symbols` 下标 / 边界名字表符号）
- 私有类型 · `Collected`: 增 `globs: Vec<GlobFact>` / `mod_edges: Vec<ModEdge>` / `glob_edges: Vec<GlobEdge>` / `declared_pub: Vec<(usize, String)>`；删 `glob_types: Vec<String>`
- 私有类型 · `TraitInfo`: 增 `symbol_index: usize`（trait 符号下标；后提升后刷新 `visibility` 快照）
- 私有类型 · `ModuleEntry` / `UseFact`: 字段零增删，doc 随动（`ModuleEntry.reachable` 由闭包回写；`UseFact.renamed` doc 改「`Rename` 叶克隆物化、`Name` 叶原地升级（不克隆）」）
- 行为面 · glob 统一解析（delta ADDED 六场景）：根 glob 展开让链式再导出可解 / 多段与嵌套 glob 按完整模块路径解析 / 可达闭包由 `pub mod` 边与 glob 边共同构成 / 冲突规则（显式压 glob、两 glob 同名不登记）/ `#[cfg(test)]` glob 与边界模块跳过 / `declared_pub` 后提升区分 `pub` 与 `pub(crate)`
- 行为面 · Name 叶路径解析（delta MODIFIED 场景）：Name 叶走路径解析原地升级（不克隆符号）/ 同名符号不再按名误升 / 链式 Name 叶经 exports 与 glob 展开接通 / 目标为 `mod` 的 `pub use` 静默跳过 / owner 传播在 `expand_inherited` 之后统一生效 / 既有别名物化场景回归（根与模块 entry、内联 mod / `#[path]` / 目录 mod 路径拼法、不可解析静默、别名链与路径归一、`#[cfg(test)]` TestOnly、边界名字表、内联 mod 双递归钉点）
- 行为面 · 锚 / 测试 / 退役随动（AC-3 / AC-4）：退役符号源码面零命中 / `rust侧visibility值域三值且零unused` 重冻（预期合计 20：`External` 6 / `CrateOnly` 5 / `TestOnly` 9）/ `extract_crate补两处取数面后基线不漂移` 的 glob 分支锚改口 / 既有语义测试复核（`extract_crate的pub_use白名单升级` / `extract_crate的pub_use通配升格` / `pub_use通配升格只对通配前缀生效` / `模块表与use事实采集的可观察面`）/ `TempDir::new("crate-two-wildcards")` 更名 `crate-two-globs` / `syn::parse_file` 4 处与 `file形参保持私有` 锚不变

#### 用例

**本次变更的 crate 内面（行为 / 场景 / 异常 / 边界）**

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `extract_crate` 管线接线（DD8 / DD9） | 正向 | 临时根同时含 `#[path]` glob + 具名 `pub use` + 私有 Name 叶 + trait 默认方法：`resolve_glob_reachability` 先于 `resolve_aliases`（后者读到回写后的 `reachable` 做三判定）、`resolve_glob_reachability` 先于 `expand_inherited`（`TraitInfo.visibility` 刷新先行）、`propagate_owners` 晚于 `expand_inherited`（继承默认方法此时才存在）；`extract_crate` 管线不再含 `collect_reexports` / `reexported` / `glob_types` / `upgrade_reexported`（源码锚零命中）；`extract_crate` 公开签名不变 | 新增 |
| `GlobFact` 采集 · 根 `#[path]` glob（`flatten_use_tree` / `collect_use_facts`） | 正向 | 临时根 `#[path = "../../archi.i.rs"] mod api_gen; pub use api_gen::*;`（`archi.i.rs` 含 `pub struct LocalArchiCheck; pub fn file_stem(…)`）⇒ `GlobFact { module: "", segments: ["api_gen"], in_test: false, public: true }`（完整路径段，不再只留末段名）；`resolve_module` 命中 `"api_gen"`；行为面：`LocalArchiCheck` / `file_stem` 均 `External`，`symbols.len() == 3` 只含声明处 3 条（`pub use` 不出副本） | 新增 |
| `GlobFact` 采集 · 内联 / 文件模块 glob（`collect_use_facts`） | 正向 | 根只写 `mod a;`，`a.rs` 内写 `pub use inner::*;`（`a/inner.rs` 含 `pub fn f() {}`）⇒ glob 事实 `module = "a"` / `segments = ["inner"]` 进 `Collected.globs`（内联 / 文件模块都进表）；`a::inner` 出线、`f` 经后提升 `External`（非根直接子模块的 glob 生效，递归 `&[]` 已取消） | 新增 |
| `GlobFact` / `resolve_module` · 多段完整路径解析 | 正向 | `mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::*;`，另有无关 `mod b { pub fn g() {} }` ⇒ 仅完整段 `a::b` 被解析并展开（`f` 出线且 `External`）；无关 `b::g` 不因 ident 名 `b` 被撞（保持 `CrateOnly`） | 新增 |
| `resolve_module` · 嵌套 / 深层模块路径 | 正向 | `pub mod a { pub mod b { pub mod c { pub fn f() {} } } }` + 根 `pub use a::b::c::*;` ⇒ `f` 出线 `External`；另在 `a` 内写 `pub use b::*;`（局部裸名）同样解析到 `a::b` 并生效（任意模块位置 / 嵌套深度均生效） | 新增 |
| `resolve_module` / `normalized_bases` · glob 路径归一形态 | 正向 | 四形态各一夹具：`pub use crate::inner::*;`（截根）/ `pub use self::inner::*;`（当前模块）/ `pub use super::sib::*;`（上弹）/ 裸名 `inner::*`（先当前模块、再 crate 根）⇒ 各命中对应模块并出线；当前模块与根同名模块并存时当前模块优先（候选序保持） | 新增 |
| `resolve_module` · 不可解析 / 余段空静默跳过 | 异常 | `pub use ghost::*;`（目标不在 `modules` 表）；`pub use crate::*;`（`crate` 余段空 ⇒ `normalized_bases` `None`）；`super::` 越界 ⇒ 不产 `GlobEdge`、零新符号、零 finding、零 panic，其余符号集不受影响 | 新增 |
| `ModEdge` / `GlobEdge` · 边界命中模块跳过 | 边界 | `pub mod child;` + 根 `pub use child::*;`，`boundaries = ["src/child.rs"]`（`child.rs` 含 `pub fn validate() {}` 等）⇒ 子模块不进 `modules` 表（不记 `ModEdge` / 不产 `GlobEdge`），glob 不展开 exports；零 panic、零 finding；「边界名字表可解而不并入父导出集」既有口径不变（具名 `pub use child::validate as ask_validate;` 仍物化，`other` / `ChildType` 不并入） | 新增 |
| `ModEdge` / `GlobEdge` · 可达闭包由 `pub mod` 边与 glob 边共同构成 | 正向 | 夹具 A `pub mod a { pub mod b { pub fn f() {} } }` ⇒ `f` 经 `pub mod` 边 `External`；夹具 B 把 `mod b` 改私有（`mod b { pub fn f() {} }`）⇒ `f` 为 `CrateOnly`；夹具 C 在 B 上加根 `pub use a::b::*;` ⇒ glob 边让 `a::b` 出线（`modules["a::b"].reachable = true`），`f` 经后提升变 `External` | 新增 |
| `resolve_glob_reachability` · `#[cfg(test)]` 边不传染 | 边界 | `#[cfg(test)] pub mod tests { pub fn helper() {} }` ⇒ `helper` 为 `TestOnly`（不被生产可达闭包提升为 `External`）；`#[cfg(test)]` 子树内的 `pub mod` 边不使子模块并入生产可达集 | 新增 |
| `GlobFact` / `GlobEdge` · `#[cfg(test)]` glob 不喂生产面 | 边界 | `mod inner { pub fn hidden() {} }`（私有）与 `#[cfg(test)] mod tests { pub use super::inner::*; }` ⇒ test glob 不产 `GlobEdge`、不使 `inner` 出线、不参与 exports 展开；`hidden` 保持 `CrateOnly`；零 panic、零符号增删 | 新增 |
| `resolve_module` · 只查 `modules` 与首个候选即返 | 边界 | 目标模块键不在 `modules`（含边界模块命中）⇒ `None` 静默跳过；同一候选序列多候选可命中时首个命中即返（`self::` 当前模块候选先于 crate 根候选） | 新增 |
| `normalized_bases` · 泛化参数语义保持 | 回归 | `(module: &str, segments: &[String])` 泛化后五形态语义逐字不变：`crate::` 截到根 / `self::` 当前模块 / 连续 `super::` 上弹（越界 ⇒ `None`）/ 前导 `::` 与裸名两候选（先当前再根）/ `crate` 与 `self` 余段空 ⇒ `None`；既有 `路径归一五形态` 与 `不可解析路径静默跳过` 复跑 | 回归 |
| `Collected` · `declared_pub` 后提升 · 区分 `pub` 与 `pub(crate)`（`walk_items`） | 正向 | 私有模块内同时有 `pub fn a() {}` 与 `pub(crate) fn b() {}`，该模块经 `pub mod` 链或 glob 边变可达 ⇒ `a` 由 `CrateOnly` 升 `External`、`b` 维持 `CrateOnly`；`TestOnly` 符号不被提升（`declared_pub` 已排 test） | 新增 |
| `Collected` · `declared_pub` 五类入表点与只升不降（`push_type` / `walk_items`） | 边界 | `push_type`（struct / enum / trait）、自由 fn、inherent impl 方法（`trait_name.is_none()`）按 `pub ∧ 非 test` 登记后提升；trait impl 方法与 trait 自身方法不登记（由 trait 符号后提升 + owner 传播出线）；已是 `External` 的符号保持 `External`（只升不降） | 新增 |
| `TraitInfo` 刷新时序（`record_trait` / `resolve_glob_reachability`） | 边界 | 私有模块内 `pub trait Base { fn m(&self); }` 经 glob 边 / `pub use` 达后提升为 `External` ⇒ `TraitInfo.symbol_index` 指向的符号可读、`TraitInfo.visibility` 在 `expand_inherited` **之前**刷新；supertrait / 默认方法克隆出的继承成员同批拿 `External`（不掉回 `CrateOnly`） | 新增 |
| `extract_file` 不跑 `resolve_glob_reachability` | 异常 | `extract_file("src/lib.rs", "mod secret { pub fn f() {} }", "x")`（私有内联 mod，`descend_inline = true`）⇒ `f` 保持 `CrateOnly`（MUST NOT 被后提升误提为 `External`）；对照 `extract_crate` 同源私有内联 mod 同样 `CrateOnly` | 新增 |
| `extract_crate` 参数边界（`entry` / `boundaries`） | 边界 | `entry = ""` 与非 Rust 入口（既有 `extract_crate的入口缺失与非rust入口` 复跑）；`boundaries = &[]`（空数组）、`[单元素]`（行 7 / 33）、超大列表（数百项，远超实际规模）⇒ 零 panic、对无边界命中的符号集不漂移 | 回归 |
| `extract_file` 源文本边界（`source` / `file` / `crate_name`） | 边界 | `source = ""`（空源）⇒ 零符号零 panic；超长源（>1000 字符 / 大文件规模，既有 `extract_file大文件规模` 复跑）；含 `\0` / emoji / 语法错源（既有 `extract_file语法错源不猜` 复跑）⇒ 零 panic、不猜符号；`file` 形态只影响 `file` 字段；`crate_name` 为 `""` / 含 emoji 不 panic 且不改符号集（既有 `extract_file的crate_name形参不影响符号集` 复跑） | 回归 |
| `resolve_module` / `normalized_bases` 路径段边界 | 边界 | 空段（`a::::b`）、超长段（>1000 字符）、含 `\0` / emoji 的段、巨大段数（数组超长）⇒ `modules.contains_key` 不命中即 `None` 静默跳过，零 panic、零 finding；`segments = []` 留给 `normalized_bases` 的余段空分支（`None`） | 新增 |
| `flatten_use_tree` 空 `stack` 守卫 | 边界 | `UseTree::Glob` 分支 `if !stack.is_empty()`：空 `stack` 不 push 空段（源码锚 + 行为面 `pub use crate::*;` 等异常形态零 panic、零 glob 事实） | 新增 |
| `GlobClaim` / `AliasTarget` / `Visibility` / `ApiSymbolKind` 枚举全值 | 边界 | 枚举值逐个覆盖：`GlobClaim::{Unique, Conflict}`（行 22 / 23）；`AliasTarget::{Indexed, Boundary}`（行 26 / 33）；`Visibility::{External, CrateOnly, TestOnly}` 三判定矩阵（行 35）且 `Unused` 在 `rust.rs` 零产出；`ApiSymbolKind::{Type, Trait, Enum, Function}`（owner 传播以 `!= Function` 划外部类型，行 38） | 新增 |
| `GlobClaim` · exports 展开 glob 全 kind | 正向 | `mod a;`（含 `pub struct S;` / `pub enum E { A }` / `pub trait T { fn m(&self); }` / `pub fn f() {}`）+ 根 `pub use a::*;` ⇒ 四个名字全进根 exports（不按 `kind` 过滤）；链式 `pub use crate::f as g;` 克隆物化为 `g`（`Function` / `External` / params 与 returns 与 `f` 一致） | 新增 |
| exports 展开 glob · 根 glob 接通链式 Name 叶（delta 场景） | 正向 | `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub struct CheckConfig`）+ 根 `pub use api_gen::*;`，另一模块写 `pub use crate::CheckConfig;` ⇒ 根 exports 收 `("", "CheckConfig")`；`api_gen` `reachable = true`、`CheckConfig` 后提升 + Name 叶原地升级为 `External`；`symbols` 里 `CheckConfig` 恰 1 条 | 新增 |
| exports 展开 glob · 新链式叶三目标可解（AC-2 真实形态） | 正向 | 复刻 `drift::config` / `drift::report` 形态：`#[path = "lib.i.rs"] mod api_gen;`（含 `pub struct CheckConfig` / `pub struct IgnoreRule` / `pub enum ArchiDriftKind`）+ 根 `pub use api_gen::*;` + 子模块 `pub use crate::{CheckConfig, IgnoreRule};` 与 `pub use crate::ArchiDriftKind;` ⇒ 三目标 Name 叶命中并原地升级为 `External`，各恰 1 条符号，`file` / `line` 保持定义处 | 新增 |
| `GlobClaim` · 显式压 glob（`direct`） | 边界 | 根 `pub fn f() {}` 与 `mod a { pub fn f() {} pub fn g() {} }` + 根 `pub use a::*;` ⇒ `("", "f")` 指向显式声明（`exports` 已有键 ⇒ glob 展开跳过，别名解析取 direct index 不取 glob）；`g` 正常展开；`f` 零同名副本 | 新增 |
| `GlobClaim` · 具名 `pub use` 压 glob | 边界 | `mod a { pub fn x() {} }`、`mod b { pub fn x() -> String { String::new() } }` + 根 `pub use a::*;` + 根 `pub use b::x;` ⇒ 显式 exports `("", "x")` 指向 `b::x`；`pub use crate::x as y;` 克隆的 `y` 取 `b::x` 的签名（lookup 先显式表，不取 glob 声明） | 新增 |
| `GlobClaim::Conflict` · 两 glob 同名不同 index 不登记 | 异常 | `mod a { pub fn x() {} }`、`mod b { pub fn x() {} }` + 根 `pub use a::*; pub use b::*;` ⇒ 根侧表 `("", "x")` 记 `Conflict`（不登记），后续 `pub use crate::x;` 静默跳过（零符号、零 panic、零 finding）；其余名字照常展开 | 新增 |
| `GlobClaim::Unique` · 两 glob 同名同 index 幂等 | 边界 | 两条 glob 边指向同一目标模块（或同一 `pub use a::*;` 重复两遍）⇒ `Unique(index)` 保持、不判 `Conflict`；名字只展开一次、无重复符号 | 新增 |
| `GlobEdge` · 多趟不动点（glob of glob / 环收敛） | 正向 | `mod a { pub use b::*; }`、`mod b { pub use c::*; }`、`mod c { pub fn f() {} }` + 根 `pub use a::*;` ⇒ 多轮收敛后根 exports 含 `f`，`pub use crate::f as g;` 可解；`a` 与 `b` 互 glob 的环收敛、零 panic、不无限循环 | 新增 |
| `lookup_alias_target` / `AliasTarget` · 查表序与无递归回退 | 边界 | 查表序 = 显式 `exports` → `glob_claims` 的 `Unique` → `boundary_symbols` 同键回退；`Conflict` 视为未命中；目标不在任何一表 ⇒ 静默跳过（不做递归回退：`mod a { pub use ghost::f; }` 后根 `pub use a::f as g;` 不物化 `g`） | 新增 |
| `resolve_aliases` / `AliasTarget::Indexed` · Name 叶原地升级不克隆 | 正向 | `mod ask { pub fn validate() {} }` + 根 `pub use ask::validate;` ⇒ `symbols` 里 `validate` 恰 1 条（零同名副本）；`visibility` 由 `CrateOnly` 原地变 `External`；`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处不动；`exports[("", "validate")]` 指向该 index（可供链式 fact 继续查） | 新增 |
| `resolved_visibility` / `resolve_aliases` · 符号数不变（既有锚） | 回归 | Name + Rename 共存夹具：`pub use ask::validate; pub use ask::run as flow_run;` ⇒ `validate` 恰 1 条（原地升级不克隆）、`flow_run` 恰 1 条（Rename 克隆）；`symbols.len()` 与既有 `validates == 1`、`symbols.len() == 3` 锚一致；`schema_draft` 无重复键面不受影响 | 回归 |
| `resolve_aliases` · 同名符号不再按名误升 | 异常 | 两个私有模块各含 `pub fn run() {}`（`a::run` / `b::run`），根只写 `pub use a::run;` ⇒ `a::run` 原地升 `External`；`b::run` 维持 `CrateOnly`（旧 `upgrade_reexported` 会按全局名两条一起升——已退役、零按名残留） | 新增 |
| `resolve_aliases` · 私有模块里的 `pub use` → `CrateOnly` | 边界 | `mod ask;` + `mod facade { pub use crate::ask::validate; }`（私有内联 / 私有文件 / 私有目录三形态各一）⇒ 目标 `validate` 原地 `visibility = CrateOnly`（`public && module.reachable` 不成立，三判定第三支） | 新增 |
| `resolve_aliases` · `#[cfg(test)]` Name 叶 → `TestOnly` | 边界 | `pub fn f() {}` + `#[cfg(test)] mod tests { pub use super::f; }` ⇒ `f` 原地 `TestOnly`（不 push 副本）；`apiMissing` 存在性判定看不见它（`TestOnly` 不计入实现存在性） | 新增 |
| `collect_use_facts` / `flatten_use_tree` · `pub(crate) use` 不登记 | 边界 | `pub(crate) use ask::validate;`（Name 叶）与 `pub(crate) use ask::validate as v;`（Rename 叶）⇒ 均不产 `UseFact` / 不入解析（只收 `is_pub`）；反证同模块 `pub use ask::validate;` 照常原地升级 | 回归 |
| `lookup_alias_target` · 目标为 `mod` 静默跳过（设计留白） | 异常 | `pub mod a {}` + 根 `pub use a;`（目标是 `mod` 不是符号）⇒ `a` 在 `symbols` 查不到 ⇒ `lookup` 返回 `None`、零新符号、零 finding、零 panic，其余符号不受影响 | 新增 |
| `AliasTarget::Boundary` · 命中边界符号静默跳过（Q1） | 边界 | `boundaries` 命中 `src/child.rs`（`pub fn validate() {}`），根 `pub use child::validate;`（Name 叶）⇒ 边界名字表命中但无 `symbols` 下标可改 ⇒ 记 `resolved` 后静默跳过：不 push 副本、不并入父导出集、零 panic；同夹具 Rename 叶（`as ask_validate`）仍物化（对照） | 新增 |
| `resolve_aliases` · 链式 Name 叶两跳 / 环收敛 | 边界 | `mod a { pub fn f() {} }`、`mod b { pub use crate::a::f; }`、根 `pub use b::f;` ⇒ `f` 恰 1 条且 `External`（exports 链式登记接通）；互指环（两模块互相 `pub use` 同名）⇒ `resolved` + 不动点收敛，零 panic、零无限循环、零伪造符号 | 新增 |
| `resolved_visibility` · 三判定矩阵 | 边界 | `in_test = true` → `TestOnly`（无论 public / reachable）；`in_test = false ∧ public ∧ reachable` → `External`；`in_test = false` 且 `public` / `reachable` 任一 false → `CrateOnly`；Rename 与 Name 两臂同夹具对照得同一结果（单点共用） | 新增 |
| `resolved_visibility` · Name 叶可见性可降级形态 | 边界 | 目标原为 `External` 而 Name 叶位于私有模块 ⇒ 原地降 `CrateOnly`（三判定）；目标原 `CrateOnly` 而 Name 叶在可达模块 ⇒ 升 `External`（DD10 ② / ③ 口径的行为锁） | 新增 |
| `propagate_owners` · `expand_inherited` 之后统一生效 | 正向 | trait `T`（`pub trait T { fn m(&self) {} }` 默认方法）+ `impl T for S { … }`，根 `pub use ask::S;` 把 `S` 原地升 `External` ⇒ `expand_inherited` 之后统一 owner 传播：`owner = S` 的成员（含继承来的默认方法 `m`）变 `External`；`CrateOnly` 的类型名不在 `external_types`，其 owner 成员不被误升 | 新增 |
| `propagate_owners` · `external_types` 排除 Function | 边界 | `External ∧ kind == Function` 的名字不进入 `external_types`（函数名不驱动 owner 传播）；仅 `External ∧ kind != Function`（`Type` / `Enum` / `Trait`）作为 owner 命中源 | 新增 |
| `propagate_owners` · 幂等 | 边界 | 多条 fact 指向同一 index（重复 `pub use` 同一符号 / 多条路径命中）⇒ 重复设 `External` 无害；符号数不变、`visibility` 仍 `External` | 新增 |
| 退役 · `rust.rs` 源码面零命中（`upgrade_reexported` / `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` / `walk_modules`） | 回归 | `include_str!("rust.rs")` 源码锚：`upgrade_reexported` / `reexported`（Rust 标识符）/ `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` 零命中；`walk_modules` 无 `wildcards` 形参；`UseTree::Glob` 分支内为完整 `stack` 记录动作（`globs.push` / `stack.clone()` 形态） | 修改 |
| 退役 · 既有源码锚重冻 | 修改 | `rust侧visibility值域三值且零unused`：三值合计按实测重冻（预期 20 不变：`External` 6 / `CrateOnly` 5 / `TestOnly` 9），注释产出点分组改口；`Visibility::Unused` 零命中与零 `.test.` 字面量保持；`rust侧走ast不截行且零正则`（`syn::parse_file` 4 处 / 零 `regex`）与 `file形参保持私有`（`file: file.to_owned(),` 2 处、`fn walk_items(` 1、`fn function_symbol(` 1、四条 `pub fn` 禁词）复核不变 | 修改 |
| 退役 · `extract_crate补两处取数面后基线不漂移` 锚改口 | 修改 | `UseTree::Glob` 分支源码锚由 `wildcards.push` 改指新分支内记完整 `stack` 段的动作；文案改「分支内记完整 `stack` 段」；行为面 `LocalArchiCheck` / `file_stem` 均 `External` 断言不变 | 修改 |
| 既有语义测试 · `extract_crate的pub_use白名单升级` 复核 | 回归 | 断言不动：Name 叶原地升级 + owner 传播仍出 `Runner` 与 `run` 双 `External`；注释由「白名单升级」改口为「路径解析原地升级 + owner 传播」 | 修改 |
| 既有语义测试 · `extract_crate的pub_use通配升格` 复核 | 回归 | 断言不动：`LocalArchiCheck` / `file_stem` `External`、`helper` `CrateOnly`、`symbols.len() == 3`；机制改为 glob 闭包 + `declared_pub` 后提升，注释按新机制改口 | 修改 |
| 既有语义测试 · `pub_use通配升格只对通配前缀生效` + 标签更名 | 修改 | 三组断言不变（具名精确升级 / 两 glob 前缀并存互不覆盖 / 幽灵前缀零符号零 panic）；`TempDir::new("crate-two-wildcards")` 标签更名 `TempDir::new("crate-two-globs")`（AC-3 `wildcards` 全仓源码面 + 测试面零命中） | 修改 |
| 既有语义测试 · `模块表与use事实采集的可观察面` 注释修正（`ModuleEntry` / `UseFact`） | 修改 | 失准注释「`Name` 叶不产 `UseFact`」改为「Name 叶走路径解析但不克隆符号（原地升级 `validate`）」；`validates == 1` / `flow_run` `External` 断言不变 | 修改 |
| 既有测试族 · 别名 / 路径 / 边界 / 继承全量复核 | 回归 | 复跑 `别名链两跳与环收敛` / `路径归一五形态` / `不可解析路径静默跳过` / `边界名字表可解而不并入父导出集` / `私有模块内的pub_use别名为crateonly` / `pubcrate_use不登记别名` / `cfg_test树内别名为testonly` / `物化全kind` / `extract_crate根别名物化` / `extract_crate模块entry别名` / `内联mod逻辑路径拼法与根别名` / `extract_crate的path模块别名` / `extract_crate目录mod别名` / `extract_crate与extract_file逐字段同源` / `extract_crate的modrs形态与内联mod`（双递归钉点 `inner.len() == 2 → 1` 不变）；零断言改动 | 回归 |
| 既有测试族 · `extract_element` 整元素导出集回归（`mod_test.rs`） | 回归 | `extract_element整元素导出集含子模块op`（`mod op; pub use op::run;` 仍 `External` 且 `symbols == from_crate`）与 `extract` / `extract_element` 既有行复跑 | 回归 |
| 既有测试族 · 判据面回归（`check_test.rs`，AC-5） | 回归 | 既有判据行复跑：`apiMissing` 只看 `visibility != TestOnly`、`apiUndeclared` 只数 `External`；`#[cfg(test)]` 别名（`TestOnly`）不满足实现存在性；Name 叶（`pub use ask::validate;`）经 `extract_element` 真实抽取的动作存在性正反例（按需补夹具，断言不变） | 回归 |
| 契约面同源回归（`lib_test.rs`） | 回归 | `lib_test.rs` 既有 `契约同源` / `lib出口面六op与类型glob` / `根出口面与删除名零命中` / `封闭词汇计数零改动` 复跑：`Archi.schema.json` `properties` 45 键 / `$defs` 157 项零增删、`Archi` 根出口面逐字不变、退役名在 `lib.rs` / `lib.i.rs` 等零命中 | 回归 |

**契约面 · 操作回归（9 条，每个 op 至少一行）**

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `is_identifier()` | 回归 | 接口面描述所述行为复跑：ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）全串匹配；`"abc"` / `"_x1"` true，`""` / `"1a"` / `"a-b"` / 非 ASCII false；`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用同一条实现（契约面零增量） | 回归 |
| `is_fqn()` | 回归 | 接口面描述所述行为复跑：非空、不含路径分隔符与盘符前缀、无空段；`"App.Core.Archi"` true，`""` / `".App"` / `"App..X"` / `"a/b"` / `"C:App"` false（既有断言复跑） | 回归 |
| `resolve()` | 回归 | 接口面描述所述行为复跑：坐标切片；空模型合法（全归 `null` 并进 `gaps.unowned`）、三组坐标全空拒绝、`includeFiles` 才读源文件清单、超上限截断以 `coverage.truncated` 留痕；区域四类（`containing` 永不进 `matches`） | 回归 |
| `edge_facts()` | 回归 | 接口面描述所述行为复跑：`declared` 可空 + `used` + 两桶求差 + `occurrences` + `scannedFiles`；未声明元素对可查；起点元素不存在才拒绝 | 回归 |
| `trace_expand()` | 回归 | 接口面描述所述行为复跑：depth 1..3；BFS 层序 / 同层 FQN 序 / 边端点序确定性；超上限截断留痕且 `counts` 真值 | 回归 |
| `trace_path()` | 回归 | 接口面描述所述行为复跑：有链确定性单链 `found = true`；无链 `found = false` 是合法报告；起点 / 终点不存在才拒绝；`direction` 只收 `in` / `out` | 回归 |
| `trace_subtree()` | 回归 | 接口面描述所述行为复跑：节点 = 自身 + 严格 FQN 前缀后代；`counts` 三类边真值、清单受上限约束；根元素不存在即拒绝 | 回归 |
| `trace_edge()` | 回归 | 接口面描述所述行为复跑：以元素对为入口的拓扑投影；`declared = null` 缺席不是错误；起点元素不存在才拒绝 | 回归 |
| `load_config()` | 回归 | 接口面描述所述行为复跑：文件缺失 ⇒ 空配置；`ignore` 两级锚点二选一、`checks` 必填非空 21 值、arity 匹配、`reason` 必填非空白、锚点在 `known` 内；未知键与旧 `pathRules` 拒绝 | 回归 |

**契约面 · 具名类型回归（157 条，每个具名类型至少一行）**

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ResolveInput` | 回归 | 接口面描述所述行为复跑：坐标查询入参——三组坐标至少给一组，三组全空由调用方与领域层各自拒 | 回归 |
| `ResolveReport` | 回归 | 接口面描述所述行为复跑：一份坐标切片——模型规模 / 覆盖读数 / 逐文件归属 / 三资产与缺口 / 资产落点 / 缺口六类 / 区域四类（键恒在场） | 回归 |
| `ResolveModel` | 回归 | 接口面描述所述行为复跑：模型规模事实（元素 / 关系计数），供调用方判断读数可信度 | 回归 |
| `ResolveCoverage` | 回归 | 接口面描述所述行为复跑：`files` 是输入真值，其余是分类计数；超上限只截断出线数组、计数位不受影响 | 回归 |
| `ResolveMatch` | 回归 | 接口面描述所述行为复跑：单文件归属；`element = null` 即无主（事实，不是错误） | 回归 |
| `ResolveElement` | 回归 | 接口面描述所述行为复跑：单元素结构与资产事实 | 回归 |
| `ResolveEntry` | 回归 | 接口面描述所述行为复跑：入口三态（`path` 有值 / `absence` 两态 / `problem`）三字段互斥 | 回归 |
| `ResolveAssets` | 回归 | 接口面描述所述行为复跑：`applicable = false` 时三段恒「无路径、不在盘」，MUST NOT 读成缺口 | 回归 |
| `ResolveAsset` | 回归 | 接口面描述所述行为复跑：`path = null` 即无落点（不适用），与「有落点但不在盘」两件事 | 回归 |
| `ResolveAssetFiles` | 回归 | 接口面描述所述行为复跑：资产落点按四类分组（`model` 可多条，其余三份按元素派生） | 回归 |
| `ResolveAssetFile` | 回归 | 接口面描述所述行为复跑：单条资产落点 | 回归 |
| `ResolveGaps` | 回归 | 接口面描述所述行为复跑：缺口六类事实数组、零政策位；空数组即该类无缺口 | 回归 |
| `ResolveNeighbors` | 回归 | 接口面描述所述行为复跑：邻居汇总组（整棵子树口径）——出向 / 入向按对端归组，组序按对端 FQN 字典序 | 回归 |
| `ResolveNeighbor` | 回归 | 接口面描述所述行为复跑：邻居汇总组（出 / 入同形）：一个对端的全部贡献叶子边 | 回归 |
| `ResolveRegion` | 回归 | 接口面描述所述行为复跑：区域四类；`containing` 是祖先方向、永不进 `matches` | 回归 |
| `RegionEntry` | 回归 | 接口面描述所述行为复跑：区域内的元素（`paths` 是命中的 `path` 原文） | 回归 |
| `RegionPartial` | 回归 | 接口面描述所述行为复跑：跨区域边界元素（两份清单合计为该元素全部 `path` 条目） | 回归 |
| `ExpandRequest` | 回归 | 接口面描述所述行为复跑：多跳邻域查询的入参 | 回归 |
| `PathRequest` | 回归 | 接口面描述所述行为复跑：最短依赖链查询的入参 | 回归 |
| `SubtreeRequest` | 回归 | 接口面描述所述行为复跑：子树聚合查询的入参 | 回归 |
| `EdgeRequest` | 回归 | 接口面描述所述行为复跑：元素对边事实查询的入参；未声明元素对同样可查 | 回归 |
| `TraceNode` | 回归 | 接口面描述所述行为复跑：拓扑节点带 `kind` / `summary` / `path` | 回归 |
| `TopologyEdge` | 回归 | 接口面描述所述行为复跑：拓扑边带 `apis` / `types` 两份名字清单（与边事实面的两桶同源） | 回归 |
| `FrontierNode` | 回归 | 接口面描述所述行为复跑：收敛点连同出入度数 | 回归 |
| `TraceCounts` | 回归 | 接口面描述所述行为复跑：计数位与三个数组长度对拍、截断时仍是真值 | 回归 |
| `ExpandReport` | 回归 | 接口面描述所述行为复跑：节点 BFS 层序 / 同层 FQN 序 / 边端点序，同输入逐字节相同 | 回归 |
| `PathReport` | 回归 | 接口面描述所述行为复跑：找不到链回 `found = false`，多解只取一条确定性链 | 回归 |
| `SubtreeEdges` | 回归 | 接口面描述所述行为复跑：子树三类边清单受上限约束（真值见 `SubtreeCounts`） | 回归 |
| `SubtreeCounts` | 回归 | 接口面描述所述行为复跑：子树三类边计数不受清单上限影响 | 回归 |
| `SubtreeReport` | 回归 | 接口面描述所述行为复跑：节点是自身加全部后代（严格 FQN 前缀、FQN 序） | 回归 |
| `EdgeReport` | 回归 | 接口面描述所述行为复跑：声明可空、两桶求差、命中点与取样面大小（`scannedFiles = 0` 是有效信号） | 回归 |
| `TraceOccurrence` | 回归 | 接口面描述所述行为复跑：一条命中点（文件 + 行） | 回归 |
| `PairFacts` | 回归 | 接口面描述所述行为复跑：元素对事实面——声明（可空）+ 两桶求差 + 命中点 + 取样面大小 | 回归 |
| `PairDeclared` | 回归 | 接口面描述所述行为复跑：一条关系的模型声明面（说明 + 两份名字清单 + 位置） | 回归 |
| `TraceDirection` | 回归 | 接口面描述所述行为复跑：三值封闭 `in` / `out` / `both`；`trace_path` 只收 `in` / `out` | 回归 |
| `ArchiDriftKind` | 回归 | 接口面描述所述行为复跑：十值封闭词表、线格式 camelCase、`ALL` 长度锚；本变更不改其形状（`drift::report::ArchiDriftKind` 链式叶接通只影响取数面 `visibility` 读数） | 回归 |
| `CheckConfig` | 回归 | 接口面描述所述行为复跑：两键封闭 `ignore` / `exclude`、文件缺失即空配置；形状零改动（`drift::config::CheckConfig` 链式叶接通只影响取数面读数） | 回归 |
| `IgnoreRule` | 回归 | 接口面描述所述行为复跑：两级锚点恰一种形态、`checks` 必填非空 21 值、`reason` 必填非空白；形状零改动（`drift::config::IgnoreRule` 链式叶接通只影响取数面读数） | 回归 |
| `ArchiDriftSuppressedEntry` | 回归 | 接口面描述所述行为复跑：被抑制条目保留锚点 / 检查项 / 理由 | 回归 |
| `Ancestor` | 回归 | 接口面描述所述行为复跑：一条继承边（`ns.Base` 的 `ns` 进 `namespace`） | 回归 |
| `ApiCheckInput` | 回归 | 接口面描述所述行为复跑：判据求值入参（全部借用） | 回归 |
| `ApiError` | 回归 | 接口面描述所述行为复跑：封闭四值 `Io` / `Contract` / `Element` / `Syntax` | 回归 |
| `ApiFindingSeverity` | 回归 | 接口面描述所述行为复跑：封闭二值 `warn` / `error`（`off` 已退役） | 回归 |
| `ApiMeta` | 回归 | 接口面描述所述行为复跑：生成载元（`schema` / `emit` / 索引共用一份） | 回归 |
| `ApiParam` | 回归 | 接口面描述所述行为复跑：单参数（名字不参与签名比对） | 回归 |
| `ApiSnapshot` | 回归 | 接口面描述所述行为复跑：一次装载的只读快照（无「缺接口清单」字段） | 回归 |
| `ApiStatus` | 回归 | 接口面描述所述行为复跑：封闭二值、缺省 `Declared` | 回归 |
| `ApiSymbol` | 回归 | 接口面描述所述行为复跑：候选代码符号形状零改动；本变更 Name 叶原地升级只改 `visibility`，`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处；Rename 克隆流程零改动 | 回归 |
| `ApiSymbolKind` | 回归 | 接口面描述所述行为复跑：封闭四值；构造器不单独成值；owner 传播的 `external_types` 以 `kind != Function` 划分 | 回归 |
| `ApiType` | 回归 | 接口面描述所述行为复跑：归一后的逻辑类型（`Unknown` 显式留痕） | 回归 |
| `ArchiApiCheck` | 回归 | 接口面描述所述行为复跑：生成物新鲜度出线事实（`written` / `unchanged` / `mismatched` / `missing`） | 回归 |
| `ArchiApiFinding` | 回归 | 接口面描述所述行为复跑：契约判据条目形状（`kind` / `element` / `target` / `occurrences` 等） | 回归 |
| `ArchiApiFindingKind` | 回归 | 接口面描述所述行为复跑：十一值封闭词汇、线格式 camelCase、`ALL` 长度锚、`as_str` / `severity` / `category_of` 逐字不变（本变更判据面零改动） | 回归 |
| `ArchiApiMeta` | 回归 | 接口面描述所述行为复跑：生成载元出线形态（只两项，`commonDigest` 全量 sha256） | 回归 |
| `ArchiApiRef` | 回归 | 接口面描述所述行为复跑：接口状态与三条路径并列字段（只报文件在案事实） | 回归 |
| `ArchiApiWriteOutcome` | 回归 | 接口面描述所述行为复跑：生成物写盘结果（`written` / `unchanged` 不交叠、生成从不删文件） | 回归 |
| `ArchiAssetSet` | 回归 | 接口面描述所述行为复跑：三段各自 `present`，MUST NOT 全或全无 | 回归 |
| `ArchiChangeSummary` | 回归 | 接口面描述所述行为复跑：模型结构 diff 摘要 | 回归 |
| `ArchiCheckStatus` | 回归 | 接口面描述所述行为复跑：封闭五值（线格式 lowercase 其四 + `noChanges` 驼峰） | 回归 |
| `ArchiDependedBy` | 回归 | 接口面描述所述行为复跑：入向汇总组条目 | 回归 |
| `ArchiDependsOn` | 回归 | 接口面描述所述行为复跑：出向汇总组条目 | 回归 |
| `ArchiDiagnostic` | 回归 | 接口面描述所述行为复跑：结构诊断投影（`line == 0` 表示位置未知） | 回归 |
| `ArchiDiagnosticKind` | 回归 | 接口面描述所述行为复跑：封闭十一值（parser 五 + 自实现六） | 回归 |
| `ArchiDocAsset` | 回归 | 接口面描述所述行为复跑：文档段名与体量（零正文） | 回归 |
| `ArchiDriftEntry` | 回归 | 接口面描述所述行为复跑：漂移条目共用形状 | 回归 |
| `ArchiDriftModel` | 回归 | 接口面描述所述行为复跑：模型面事实（元素 / 关系计数 + 结构错 + 模型警告） | 回归 |
| `ArchiDriftOccurrence` | 回归 | 接口面描述所述行为复跑：违例命中点聚合（同元素对聚在一条内） | 回归 |
| `ArchiDriftReport` | 回归 | 接口面描述所述行为复跑：全仓口径漂移报告（命令面出线与门禁面 `passed` 同源）；本变更零形状改动 | 回归 |
| `ArchiElement` | 回归 | 接口面描述所述行为复跑：元素投影（`modelFile` / `modelLine` 指向声明表头） | 回归 |
| `ArchiElementBrief` | 回归 | 接口面描述所述行为复跑：元素薄条目（检索条目 / 候选与画像公共投影） | 回归 |
| `ArchiExcludedFile` | 回归 | 接口面描述所述行为复跑：被排除文件逐条留痕、不静默丢弃 | 回归 |
| `ArchiFileEntry` | 回归 | 接口面描述所述行为复跑：文件树条目七字段按声明序出线（扁平、无嵌套） | 回归 |
| `ArchiFileTree` | 回归 | 接口面描述所述行为复跑：扁平条目数组、`path` 字节序、确定性、不产 `""` 根条目 | 回归 |
| `ArchiGraph` | 回归 | 接口面描述所述行为复跑：停摆判据 `diagnostics` 非空，停摆态 `elements` / `relations` 恒空 | 回归 |
| `ArchiInterfaceAsset` | 回归 | 接口面描述所述行为复跑：接口资产键名摘要 / 形状分布 / 一句话判读（零 content）；本变更 `properties` 45 键 / `$defs` 157 项零增删、九字段零改动 | 回归 |
| `ArchiReexportAlias` | 回归 | 接口面描述所述行为复跑：一跳再导出别名 `{ name, element, alias }` | 回归 |
| `ArchiMatchedElement` | 回归 | 接口面描述所述行为复跑：按元素聚合的归属结果（元素 FQN 字典序、`files` 字典序） | 回归 |
| `ArchiModuleDetail` | 回归 | 接口面描述所述行为复跑：单元素详情（与 IPC `archi_module` 同一投影） | 回归 |
| `ArchiModulePage` | 回归 | 接口面描述所述行为复跑：单元素关系图页（`detail` / `slice` / `rollup` 三段嵌套） | 回归 |
| `ArchiRollupGroup` | 回归 | 接口面描述所述行为复跑：汇总组（整棵子树与一个外部对端的全部叶子边，并集去重字典序） | 回归 |
| `ArchiRelation` | 回归 | 接口面描述所述行为复跑：关系投影（`reason` 本期恒 `null`） | 回归 |
| `ArchiResolvedEntry` | 回归 | 接口面描述所述行为复跑：入口解析结果三字段皆不省略 | 回归 |
| `ArchiScanReport` | 回归 | 接口面描述所述行为复跑：扫描面事实（枚举 / 排除 / 归属 / 留痕） | 回归 |
| `ArchiSearchResult` | 回归 | 接口面描述所述行为复跑：检索结果（薄条目 + 入口文档路径串） | 回归 |
| `ArchiTopologyAsset` | 回归 | 接口面描述所述行为复跑：拓扑资产（声明位置 + 整棵子树口径的出入汇总组数） | 回归 |
| `ArchiUnresolvedFile` | 回归 | 接口面描述所述行为复跑：不可判定文件 / 导入留痕（MUST NOT 冒充违例） | 回归 |
| `ArtifactDiff` | 回归 | 接口面描述所述行为复跑：三类差异（进程内类型，出线由 `artifact_check` 投影） | 回归 |
| `ArtifactWriter` | 回归 | 接口面描述所述行为复跑：生成物写盘端口纯类型（本 crate 零写盘、零 spawn、零 IO） | 回归 |
| `BootstrapDrafts` | 回归 | 接口面描述所述行为复跑：起草两段文本唯一返回形 | 回归 |
| `CheckError` | 回归 | 接口面描述所述行为复跑：判定域错误面封闭四值 | 回归 |
| `CheckInput` | 回归 | 接口面描述所述行为复跑：判定入参（观察根 + change 上下文 + 取消标志）；无模式与变更集 | 回归 |
| `CommonRule` | 回归 | 接口面描述所述行为复跑：跨语言映射规则一条（`common.json` 内存形态） | 回归 |
| `ConfigError` | 回归 | 接口面描述所述行为复跑：看护配置错误面二态（`Syntax` / `Invalid`） | 回归 |
| `Contract` | 回归 | 接口面描述所述行为复跑：一份接口定义的内存投影（含 `op_reexports` 与既有字段） | 回归 |
| `ContractOp` | 回归 | 接口面描述所述行为复跑：操作 + 签名；op reexport 键 `signature = {}`、`reexport` 记目标 | 回归 |
| `DeleteSet` | 回归 | 接口面描述所述行为复跑：删除动作唯一入参形态（元素集 + 关系对集） | 回归 |
| `DependencyEdge` | 回归 | 接口面描述所述行为复跑：跨元素依赖事实（已剔同元素内边） | 回归 |
| `Diagnostic` | 回归 | 接口面描述所述行为复跑：结构化诊断（`line == 0` 表示位置未知） | 回归 |
| `EdgeMark` | 回归 | 接口面描述所述行为复跑：边标记封闭四值（本期生产者恒 `None`） | 回归 |
| `EditError` | 回归 | 接口面描述所述行为复跑：写面错误（封闭判据 + 当前事实） | 回归 |
| `EditErrorKind` | 回归 | 接口面描述所述行为复跑：写面判据封闭二十三值 | 回归 |
| `EditWarning` | 回归 | 接口面描述所述行为复跑：写面 warning（判据词 + 档位词 + 判据句与下一步） | 回归 |
| `Element` | 回归 | 接口面描述所述行为复跑：单个架构元素 | 回归 |
| `ElementFacts` | 回归 | 接口面描述所述行为复跑：一次判定所需的元素级事实（构建后只读） | 回归 |
| `ElementKind` | 回归 | 接口面描述所述行为复跑：封闭三值、线格式小写词 | 回归 |
| `ElementSpec` | 回归 | 接口面描述所述行为复跑：元素写回规格（三态字段 + `kind` + 内联出边 + 落点 + 乐观锁） | 回归 |
| `EmitTarget` | 回归 | 接口面描述所述行为复跑：渲染目标（语言 + 入口形态 + 透传查表） | 回归 |
| `EntryAbsence` | 回归 | 接口面描述所述行为复跑：缺席两态 `undeclared` / `disabled`（线格式小写词） | 回归 |
| `EntryForm` | 回归 | 接口面描述所述行为复跑：入口形态三值（只由入口自身派生） | 回归 |
| `EntryProblem` | 回归 | 接口面描述所述行为复跑：入口不可用理由二值 `Malformed` / `NotOnDisk` | 回归 |
| `EntryState` | 回归 | 接口面描述所述行为复跑：入口解析结论三态；`Resolved` 的 `form` 只供 `EmitTarget.form` | 回归 |
| `ExcludeSet` | 回归 | 接口面描述所述行为复跑：排除矩阵（默认在前、配置追加在后；最小下标优先；非 `Clone`） | 回归 |
| `ExportKind` | 回归 | 接口面描述所述行为复跑：导出面类别（`properties` 键三种落点） | 回归 |
| `ExportSurface` | 回归 | 接口面描述所述行为复跑：单文件导出面（两遍语句遍历产物） | 回归 |
| `FileEntryKind` | 回归 | 接口面描述所述行为复跑：文件树条目形态封闭二值 | 回归 |
| `FileTreeMark` | 回归 | 接口面描述所述行为复跑：归属标记封闭四值（优先级 `elementRoot > member > containsElements > none`） | 回归 |
| `FixScope` | 回归 | 接口面描述所述行为复跑：处置对象封闭九值（纯进程内枚举） | 回归 |
| `FixTarget` | 回归 | 接口面描述所述行为复跑：处置落点层封闭二值（反馈文本段序） | 回归 |
| `GeneratedFile` | 回归 | 接口面描述所述行为复跑：应生成物内存载体 | 回归 |
| `GeneratedKind` | 回归 | 接口面描述所述行为复跑：生成物种类封闭二值 | 回归 |
| `ImportBinding` | 回归 | 接口面描述所述行为复跑：顶层 import 绑定（只供继承解析，不产 API 符号） | 回归 |
| `ImportFact` | 回归 | 接口面描述所述行为复跑：两套解析器的共同产出形状 | 回归 |
| `Language` | 回归 | 接口面描述所述行为复跑：源文件语言封闭三值（按扩展名判定） | 回归 |
| `Model` | 回归 | 接口面描述所述行为复跑：聚合后的完整模型（多文件合并，声明序保留） | 回归 |
| `ModelDiff` | 回归 | 接口面描述所述行为复跑：两模型结构差异（全零即等价） | 回归 |
| `ModelGraph` | 回归 | 接口面描述所述行为复跑：内存架构图（唯一构建点产物；非 `Clone`） | 回归 |
| `ModelWrite` | 回归 | 接口面描述所述行为复跑：待落盘产物（绝对路径 + 全文 + 内容哈希） | 回归 |
| `ModuleRef` | 回归 | 接口面描述所述行为复跑：透传目标三项事实（`module_path` / `is_public` / `ts_specifier`） | 回归 |
| `NamedExport` | 回归 | 接口面描述所述行为复跑：一条具名 re-export 的 specifier | 回归 |
| `Neighborhood` | 回归 | 接口面描述所述行为复跑：1-hop 邻域三项（出边 / 入边 / 直接子元素） | 回归 |
| `NodeMark` | 回归 | 接口面描述所述行为复跑：节点标记封闭两值（结构错不入标记） | 回归 |
| `OpReexport` | 回归 | 接口面描述所述行为复跑：op reexport 目标（目标元素 FQN + 目标 op 名） | 回归 |
| `Owner` | 回归 | 接口面描述所述行为复跑：归属结果封闭二值 | 回归 |
| `OwnerIndex` | 回归 | 接口面描述所述行为复跑：归属索引（归一后的 `(元素 FQN, 前缀)` 条目表 + 入口索引） | 回归 |
| `ParseOutcome` | 回归 | 接口面描述所述行为复跑：解析产物（模型 + 诊断，单次加载单次诊断、不做首错短路） | 回归 |
| `Position` | 回归 | 接口面描述所述行为复跑：类型出现的位置（位置词汇唯一落点） | 回归 |
| `Relation` | 回归 | 接口面描述所述行为复跑：单条关系（`from -> to`） | 回归 |
| `RelationSpec` | 回归 | 接口面描述所述行为复跑：内联出边唯一入参形态（`to` + 三态字段 + 动作） | 回归 |
| `RelationTally` | 回归 | 接口面描述所述行为复跑：内联出边四态计数（之和恒等于入参 `relations` 长度） | 回归 |
| `Reorder` | 回归 | 接口面描述所述行为复跑：写回搬迁块回报（恒在场，零值也出线） | 回归 |
| `RustError` | 回归 | 接口面描述所述行为复跑：Rust 清单面错误二态（`Syntax` / `Invalid`） | 回归 |
| `RustResolver` | 回归 | 接口面描述所述行为复跑：Rust specifier 解析器（crate 清单 + 模块路径 → 文件表） | 回归 |
| `ScanInput` | 回归 | 接口面描述所述行为复跑：扫描入参（观察根 + 白名单 + 排除 + 取消标志 + 已建好元素表） | 回归 |
| `ScanOutcome` | 回归 | 接口面描述所述行为复跑：扫描产出（事实面） | 回归 |
| `SearchOutcome` | 回归 | 接口面描述所述行为复跑：检索结果（元素 FQN 清单 + 资产路径串） | 回归 |
| `SearchScope` | 回归 | 接口面描述所述行为复跑：检索范围封闭三值 | 回归 |
| `SourceParser` | 回归 | 接口面描述所述行为复跑：单文件解析契约（关联函数，无接收者） | 回归 |
| `SourceSpan` | 回归 | 接口面描述所述行为复跑：源文本字节区间（进程内，不进线面、无 serde） | 回归 |
| `StarExport` | 回归 | 接口面描述所述行为复跑：一条通配 re-export | 回归 |
| `SymbolFace` | 回归 | 接口面描述所述行为复跑：符号含义面（导出类型轴，与 `ApiSymbolKind` 正交） | 回归 |
| `TomlParser` | 回归 | 接口面描述所述行为复跑：TOML 源解析器（`SourceParser` 唯一实现） | 回归 |
| `TsResolver` | 回归 | 接口面描述所述行为复跑：TS / JS specifier 解析器（观察根 + 缓存） | 回归 |
| `TypeDecl` | 回归 | 接口面描述所述行为复跑：顶层 class / interface 继承元数据 | 回归 |
| `Visibility` | 回归 | 接口面描述所述行为复跑：封闭四值、Rust 侧四值全可判；本变更产出面仍只三值 `External` / `CrateOnly` / `TestOnly`（`Visibility::Unused` 在 `rust.rs` 零命中）；三判定抽单点 `resolved_visibility` 不增减产出点 | 回归 |
| `WriteAction` | 回归 | 接口面描述所述行为复跑：写面动作封闭二值 | 回归 |
| `WriteCounts` | 回归 | 接口面描述所述行为复跑：元素 / 关系计数共享一形 | 回归 |
| `WriteOutcome` | 回归 | 接口面描述所述行为复跑：计划层产物（待落盘三元组 + 反馈面，`warnings` 恒在场） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实 `extract_crate` / `extract_file`） | 临时目录夹具 `TempDir::new(tag)`（`std::env::temp_dir()` 自建 RAII，`write(relative, content)` 落真实源文件）真实跑取数器；不替身任何抽取内部函数（`walk_items` / `walk_modules` / `resolve_glob_reachability` / `resolve_aliases` / `expand_inherited` / `propagate_owners` 一律真实组合） | AC-1 / AC-2 / AC-3 全部行为行（glob 统一解析 / Name 叶原地升级 / owner 传播） |
| 无 mock（源码自证 `include_str!("rust.rs")`） | 直接读源文本做子串 / 计数锚（`glob_branch.contains("globs.push")` / visibility 三值计数 / 退役名零命中 / `syn::parse_file` 计数）；零替身 | 退役零命中 / 既有源码锚重冻 / glob 分支锚改口行 |
| 无 mock（契约同源与出口面真实读盘） | `lib_test.rs` 既有 `include_str!` 与真实 `Archi.schema.json` 读盘断言不替身；`properties` 45 键 / `$defs` 157 项只作不变量断言 | 契约面同源回归 / 根出口面与删除名回归行 |
| 无 mock（`extract_element` / 判据面真实调用） | `mod_test.rs` 与 `check_test.rs` 走真实 `extract_element` / `extract_crate`（临时根写源文件）与真实判据求值；不手造 `ApiSymbol` 假装抽取结果 | 整元素导出集回归 / 判据面回归行 |
| 进程边界：无外部进程依赖 | 本变更不触及 IPC / DB / 配置文件读取 / 网络 / 子进程；`core/archi` 只读盘、零写盘、零 spawn（临时目录仅由 std 自建 RAII 夹具提供）；无新增 dev-dependency | 全部用例 |
| 零时钟 / 零随机 / 零全局可变状态 | 不使用时间或随机源；`TempDir` 计数器用 `AtomicU64`（既有形态），互不干扰 | 全部用例 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs`（改：glob 事实采集 + `resolve_module` + `ModEdge` / `GlobEdge` + 可达闭包 + `declared_pub` 后提升与 `TraitInfo` 刷新 + exports 展开 glob（`GlobClaim`）+ Name 叶路径解析（`AliasTarget` / `resolved_visibility`）+ `propagate_owners` + `upgrade_reexported` / `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` 退役 + doc / 文案同批改） | 用例表「本次变更的 crate 内面」全部行：`GlobFact` 采集 / `resolve_module` / 多段与嵌套 / 路径归一 / 不可解析跳过 / 边界跳过 / `ModEdge` 与可达闭包 / `#[cfg(test)]` 门控 / `declared_pub` 后提升与 `TraitInfo` 刷新 / `extract_file` 不跑后提升 / exports 展开 glob 与冲突规则 / `lookup_alias_target` 查表序 / Name 叶原地升级不克隆 / 同名不再误升 / 私有模块 CrateOnly / test 树 TestOnly / 目标为 `mod` 与边界符号静默跳过 / 链式 Name 叶 / 三判定矩阵 / `propagate_owners`（时序 / 排除 Function / 幂等）/ 退役源码零命中 / 既有锚重冻 / 既有语义测试复核 + 契约面 `ApiSymbol` / `Visibility` / `ApiSymbolKind` 回归行 | `design.md` 模块 `Backend.Core.Archi` 修改文件表 `api/extract/rust.rs` 行 / C1–C4 / DD1–DD9 / `desktop-archi-api` delta 两条（MODIFIED + ADDED） |

> 说明：`design.md` 修改文件表中的测试文件（`api/extract/rust_test.rs`）与本批列入章节右侧的回归锚测试文件（`src/lib_test.rs` / `api/extract/mod_test.rs` / `api/check_test.rs`）不登记本表；零改动既有内部文件（`api/check.rs` / `api/extract/mod.rs` / `lib.i.rs` / `drift/*` 等）不登记（保留其既有测试即可）；`### 无归属` 的 `packages/desktop/package.json` 与 `openspec/specs/**` 属非模块文件，由 `## 不可测试项` 承接。

---

## 不可测试项

1. **AC-4 过渡期快照对拍（49 元素语料 diff）**：收口验证（`tasks.md` Step 7）需在改动前后用 `extract_crate` 对 49 个有入口元素逐元素提取 `(name, kind, visibility, owner)` 集合并 diff，每条差异归三类（① 真链式再导出修好；② 真同名误升修好，`External → CrateOnly` 掉级是修正不是回归；③ 其余回改实现）。该对拍用临时脚本 / 临时用例完成、**不入仓、不新增产品代码** ⇒ 无单测落点，不属单元测试面；本设计只以行为用例锁住三类口径（Name 叶三判定、同名不误升、链式叶可解）。

2. **AC-4 spec 同批落档与归档合并**：delta `specs/desktop-archi-api/spec.md`（MODIFIED「Rust 取数面的模块路径表与 reexport 别名物化」+ ADDED「Rust 取数面的 glob 统一解析与导出展开」）已在盘；主 spec `openspec/specs/desktop-archi-api/spec.md` 本批不手改，归档时按 delta 合并。spec 与 `openspec/changes/rust-extractor-name-leaf-path-resolution/**`（proposal / design / tasks / explore / reports）均为规格文本与 change 资产 ⇒ 无单测路径。

3. **AC-5 判据面零改动与存量口径**：`api/check.rs` 逐字不动（`apiMissing` 只看 `visibility != TestOnly`、`apiUndeclared` 只数 `External`）；本变更不造 `apiMissing` error、不砍 `External`；存量报错（本变更引起的 `apiUndeclared` 名单涨跌 / 存量债）**不进验收条件**——不改 schema 数据、不加 `ignore`、不回写基线表；`reports/archi/*.json` 读数照常留痕供后续取用。这些是静态 diff 与 `archi_check` 读数，非单元测试（判据行为回归由 `api/check_test.rs` 既有行承接）。

4. **AC-6 架构模型零改动**：`.dev-team/architecture/graph/model/*.toml` 逐字不动（零新元素 / 零新边 / 零 `kind` 改动），`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`、`artifacts` 三列全空。模型声明为静态资产，仓库无读真实模型文件的单测约定 ⇒ 静态 / `archi_check` 复读门禁（`lib_test.rs` 契约同源回归锚只作间接确认）。

5. **AC-7 版本纪律**：`packages/desktop/package.json` 的 `version` `0.8.0` → `0.8.1`（唯一改动键）；`src-tauri/tauri.conf.json` 的 `"version": "../package.json"` 跟随（字节不变）；`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 行不随动。`package.json` 是 `### 无归属` 文件，仓库无「断言版本号」的测试约定 ⇒ 无单测路径（静态核对）。

6. **契约资产零增量（不是接口面留白）**：`Archi.schema.json`（`properties` 45 键 / `$defs` 157 项）、生成物 `lib.i.rs`（MUST NOT 手改）、模块文档 `Archi.md`、模型声明 `02-backend-core.toml` 逐字不动；`archi_contract(action = "generate")` 幂等零写与零 diff 核对属执行门禁。接口定义已在盘且非空、一致性核对通过，无契约缺口；`lib_test.rs` 的契约同源回归锚作间接确认。

7. **AC-3 全仓零命中（源码面 + 测试面）**：`upgrade_reexported` / `reexported`（Rust 标识符）/ `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards`（含 `TempDir` 标签）须在生产源码与测试源码零命中。`rust_test.rs` 源码锚覆盖 `rust.rs` 源码面；全仓 grep（含测试标签）属收口静态门禁；change 目录文档、archive 与本测试设计中的历史叙述不属该面。

8. **执行门禁（非单元测试）**：`cargo check -p archi --all-targets`、`cargo clippy -p archi --all-targets`、`cargo test` 全绿以及 `archi_check` 全仓复读属执行相位；`tasks.md` Step 5 的既有断言与既有语义测试复核已按用例表落位，本相位不复制命令串。

9. **`### 禁止修改文件`（8 组模块，零改动面）**：`Backend.Core.Checks` / `Backend.Core.Orchestration` / `Backend.Core.Workflow`、`Backend.Infra.AgentRuntime` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.Exec` / `Backend.Infra.Store`、`Backend.Shell` 全部逐字零 diff（其 `pub use` 是取数对象的**输入**，不是改动面；跨 crate 别名 `orchestration/state.rs:4` 维持「解析不到静默跳过」）；不进变更清单、无测试单元。

10. **`### 无归属` 与配置零改动**：`openspec/specs/desktop-archi-api/spec.md`（本批不动、归档合并）、`openspec/changes/rust-extractor-name-leaf-path-resolution/**`（proposal / design / tasks / explore / reports / specs）无单测；`### 配置` 不涉及（`config.schema.json` / `.dev-team/architecture/config.json` / 工作区配置零改动）。

11. **私有接线面的直接调用不可测（经行为与源码锚间接观察）**：`resolve_glob_reachability` / `resolve_module` / `normalized_bases` / `propagate_owners` / `resolved_visibility` / `resolve_aliases` / `lookup_alias_target` / `walk_items` / `push_type` / `record_trait` / `walk_modules` / `collect_use_facts` / `flatten_use_tree` 与私有类型 `GlobFact` / `ModEdge` / `GlobEdge` / `GlobClaim` / `AliasTarget` / `Collected` / `TraitInfo` / `ModuleEntry` / `UseFact` 均为 `api/extract/rust.rs` 私有实现，`rust_test.rs` 为其兄弟模块不能直接调用 ⇒ 不在测试面新增导出（no test-only exports），其行为由 `extract_crate` / `extract_file` 行为用例与 `include_str!("rust.rs")` 源码锚承接（用例表已逐项映射）。

