# 设计: archi-assets-phase-responsibility

> **变更**: `archi-assets-phase-responsibility`（判据档位由「判据类别 × 元素事实」派生；检查点从「相位名」迁到「写权窗口」）
> **输入**: 本目录 `proposal.md`（定稿）、`explore.md`（§1–§18）、`specs/` 十个能力 delta（`desktop-archi-api-check` / `desktop-archi-drift` / `desktop-archi-gate` / `desktop-workflow-write-face` / `desktop-change-orchestration` / `desktop-phase-prompts` / `desktop-archi-agent` / `desktop-archi-api` / `desktop-archi-canvas` / `desktop-archi-contract-panel`）
> **性质**: **判据面与检查点的重新绑定一次交付**——档位不再由人写的 `gate` 决定、不再绑相位名，而由「判据语义类别 × 元素是否有代码」派生；检查点从两处扩到四处且口径统一为全仓一次幂等检查。字段面（`gate` / `api` / `apis`）**零改动**，模型与接口定义**零字节变化**。
> **模型面**: **零 delta**——不调用 `archi_element` / `archi_relation`。落笔前实测（`openspec/changes/archi-assets-phase-responsibility/reports/archi/20261201T1738092987153Z.json`）：`version = 3`、`status = clean`、`passed = true`、54 元素 / 127 关系、`byGate = {strict 0, warn 0, off 54}`、`scan.matched = 0` / `unmatchedFiles = 431` / `scannedFiles = 431` / `unresolved = 0`、`errors = 0` / `warnings = 0` / `suppressed = 0`、`observations = 51`（全 `unfulfilledDeclaration`，其中 `Backend.*` 50 条、`Desktop.Views.Changes.Agent → Desktop.Components.Ui` 1 条）、`apiFindings = 35`（全 `docMissing`）。
> **契约资产实况**: 三份模块文档已在工作树落地（`proposal` 起草、**本相位定稿**）：`Backend/Core/Archi.md` 的「判据面」段（四原则 + 元素事实 + 观察项退役 + 十一判据 / 八分组 + 「没有接口面启用这一层」）、`Backend/Infra/ArchiRuntime.md` 的门禁执行体段（四处挂载 + 全仓 + 零 vcs + 三合取换面）、`Desktop/Views/Architecture.md` 的标记取数段（`errors[] ∪ warnings[]`）。13 份 `<叶段>.schema.json`、六个 `NN-*.toml` 与全部 `.i.*` / `INDEX.toml` **零改动**。
> **回退重发对齐（2026-12-02）**: 提案已重发「变更范围」权威清单（补入 design † 表 9 个机械随动源文件、`sdk/mount.rs` + `mount_test.rs`、21 个测试文件、「两格例外」；`edit/warnings.rs` 与「不要修改 `edit/**`」的冲突已解）。本设计按提案「与 design.md 的对齐」三条同步：① 变更清单补 `mount.rs` / `mount_test.rs` 两行（三处工具描述 + 断言面）；② 「零改动面」纠错（`edit/**` 除 `warnings.rs`、排除规则的错误路径改 `scan/exclude.rs` + `drift/config.rs`、`api/emit/**` 只允许 `mod_test.rs`）；③ C8 补「工具面按可用面分层（两格例外）」与 `archi_scaffold` 的 `bootstrap` 指路限定；另补 AC-20 的回应行与决策 D-12、Q-4 结案。**承载面已落地**（tasks §13）：`mount.rs` 三处工具描述与骨架工具行已按「两格例外」换面，`archi_knowledge.rs` 模块 doc 同步。
> **第二轮回退重发（2026-12-02）**: 只修**文档算术与读数计数**——步数合计 **32**（requirement，31 → 32：基线 31 仅 dev-design +1 步；`code-analyze` 在 test-only 表 25 → 26）、全量读数 **432 可扫 / 361 排除 / 2 真无主**（原文「31 → 33 / 合计 33」与 433/360 为陈旧值）。判据面、检查点、写权与变更范围**零变化**；本设计的 C7、AC-8 回应行与 `reports/archi-readings-v4.md` 的计数已与 proposal / spec 同源对齐。

本设计遵守三资产分工：**TOML 答拓扑、schema 答接触面、md 答理由**。拓扑与接触面零 delta ⇒ 落笔顺序退化为：**登记簿口径（元素事实）→ 语义（档位派生）→ 检查点（四处挂载）→ 承载面（prompt / 知识 / 呈现）**。delta spec 已定稿判据清单、求值序、挂载点与验收锚；本设计只定**实现口径**：单点落位、函数形状、字段面去留、以及六处 spec 未钉死的接线（元素事实的传参形态、`ArchiApiFinding` 的档位承载、scan 的定向取样、`FIX_HINT` 的切分、命令面的模式撤线、绑定差异的实际类目）。

---

## 架构组件 (Architecture Components)

### C1 · 元素事实单点（`core/archi/src/drift/fact.rs`，新）

- **职责**：判据档位的**第二入参**的唯一来源——「元素是否有代码」与「该元素的依赖事实取不取得到」，外加 ① 第三降级所需的「引入方是否至少有一条跨元素 import 事实」。三者在 `drift`（①/①ᵃ）与 `api`（P3 契约两项）两侧共用，MUST NOT 各写一份。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/drift/fact.rs`（模块声明落 `drift/mod.rs` 的 `pub mod fact;`）。
- **依赖**：`crate::scan::{walk_source_files, is_source_file, posix, DependencyEdge}`、`scan::owner::{Owner, OwnerIndex}`、`crate::dto::ArchiElement`、`drift::report::ArchiUnresolvedFile`。**不新增依赖边**：`drift` 早已依赖 `scan`（判定只经扫描取事实），`fact` 只是把这份依赖收窄到「读事实」一层。
- **技术**：
  - `pub struct ElementFacts { with_code: BTreeSet<String>, unresolved: BTreeMap<String, Vec<String>> }`——键都是 FQN；`with_code` 是「`path` 下有代码」的元素集，`unresolved` 的值是该元素命中的成因清单（`file：message`，去重后按字典序）。构建后只读。**为什么 `unresolved` 是映射而非集合**：降级文案 SHALL 点名命中的 file / message（R-4 的可审计要求），只留 FQN 集合就写不出这句；成因在构建期一次定型，不进报告线面。
  - `ElementFacts::build(root: &Path, elements: &[ArchiElement], unresolved_files: &[ArchiUnresolvedFile]) -> ElementFacts`：**一次** `walk_source_files` + **一次** `OwnerIndex::build`；`with_code` = 「归属某元素且 `is_source_file`」的文件折算的 FQN 集，`unresolved` = 每条 `unresolved_files[]` 过同一份归属索引折算成「FQN → 成因清单（`file：message`，去重）」。**排除约定不参与**：`exclude` / `.gitignore` 之外的排除矩阵是判据面的排除，不是「代码在不在」的权威；`matched[]` 更是归属结果（含排除），MUST NOT 拿它反推。
  - `pub fn element_has_code(root: &Path, element: &ArchiElement) -> bool`：单元素形态，等价于 `ElementFacts::build(root, std::slice::from_ref(element), &[]).has_code(&element.fqn)`——**它是判据语义的单点，`ElementFacts::build` 是它的批量形态**。两条 MUST NOT 逐字沿用 spec：**不读 `entry`**（`entry_state` 的 `Resolved` 只说明生成面信任声明，文件可能不在盘）、**不含「能编过」**（编译错归 `StaticCheck`）。
  - `pub fn unresolved_notes(&self, fqn: &str) -> &[String]`：该元素命中的成因清单（`file：message`）。两个判据族的「不可判」降级 `message` 都从这里取字面（`api/check.rs` 的 P3 契约两项、`drift/mod.rs` 的 ①/①ᵃ），MUST NOT 各自重扫 `report.unresolved`。
  - `pub fn has_import_facts(edges: &[DependencyEdge], fqn: &str) -> bool`：`edges.iter().any(|edge| edge.from == fqn)`——该元素作为**引入方**在本次扫描里是否有 ≥1 条跨元素事实。**只读扫描事实**，零语言 / 目录 / `kind` / 模型来源启发式（第三条降级必须是机械判据）。
  - 本模块的公开项（批量构建 + 三个查询）都**零 `entry_state` 调用、零 `cargo`、零进程**（AC-2 的源码锚）。
- **为什么单独成文件而不是塞进 `drift/mod.rs`**：`api/check.rs` 也要用同一份事实（P3 契约两项），而 `api` MUST NOT 依赖 `drift` 的判定内部；`fact.rs` 与 `drift/mod.rs` 同级、只依赖 `scan` / `dto` / `report` 的类型，两侧都能引。

### C2 · 归属面（`core/archi/src/scan/owner.rs` + `scan/mod.rs`）

- **职责**：**前置机制**——`gate = off` 不再把文件排除出归属面（`matched[]` 由 0 变全量、② 对所有元素可见）；同时把 scan 的入参从「模式 + 变更集」换成「可选文件白名单」，让模式轴在 scan 层也不留残迹。
- **文件**：`.../core/archi/src/scan/owner.rs`、`.../core/archi/src/scan/mod.rs`。
- **依赖**：`crate::dto::{ArchiElement, GateTier}`（元素表；**本变更后 `GateTier` 从 scan 面整体离场**——`ArchiElement.gate` 仍是模型字段，但归属不再读它）、`crate::scan::exclude::ExcludeSet`、`crate::scan::owner::{Owner, OwnerIndex}`、`crate::drift::report::{ArchiDriftEntry, ArchiDriftKind, ArchiExcludedFile, ArchiMatchedElement, ArchiScanReport, ArchiUnresolvedFile}`（线面词汇；`ArchiDriftMode` 随之离场）、`crate::drift::CheckError`（错误面透传）、`foundation::cancel::CancelFlag`、`ignore::WalkBuilder`。**不新增依赖边**：归属仍只用 `dto` 的元素表与既有遍历；本组件是上游事实源，被 `fact`（C1）、`relation`（定向取样）与 `drift`（C4）消费，反向零引用。
- **技术**：
  - `Owner::Element { fqn: String }`（删 `gate` 分量）；`OwnerEntry` 删 `gate`；`OwnerIndex::build` / `owner_of` / `longest_prefix_hits` 的三元组改二元组。**归属判据逐字保留**：路径归一、三候选并集（整组剥离 ∪ 替换扩展名 ∪ 主干对齐）、最长前缀、同长即 `Ambiguous`（不任选）。
  - `scan()` 的归属循环删 `if gate == GateTier::Off` 分支——命中即入 `matched_files`，`unmatched_files` 只剩 `Ambiguous` / `None` 两类（真无主）。
  - `ScanInput` 由 `{ root, mode, changed, exclude, elements, cancel }` 改为 `{ root, files: Option<&[String]>, exclude, elements, cancel }`：`None` = 全仓（判定的唯一口径），`Some(list)` = 只扫清单内源文件（`relation_detail` 的**定向取样**）。**没有第二个模式轴**：`files` 是扫描范围白名单，不进报告、不参与定级、不由 vcs 派生。
  - `ArchiScanReport` 线面删 `mode`（`ArchiDriftMode` 类型随之删除）与 `changed_files`；`scanned_files` / `excluded[]` / `unmatchedFiles[]` / `matched[]` / `unresolved[]` 逐字保留。
  - **零改动的面**：排除约定（默认 13 条 + `config.exclude` 追加 + 豁免两层）、两套解析器与 `unresolved` 留痕、`DependencyEdge` 形状、`normalize_names`。

### C3 · 报告面与档位派生（`core/archi/src/drift/report.rs`）

- **职责**：报告词汇与**档位规则**的单点。本变更的三处净删除（`observations` 字段、`ArchiObservationKind`、`ArchiDriftMode`）与两处扩面（`ArchiDriftKind` 5→7、`ArchiApiFindingKind` 10→11）都在这里；档位从「三值常量表」变成「类别 × 元素事实」的函数。
- **文件**：`.../core/archi/src/drift/report.rs`。
- **依赖**：`serde`（`Serialize` / `Deserialize`）与 `specta::Type`（线面与类型图——`#[serde(skip)]` 一个属性同时管住两处）、`crate::dto::{ArchiDiagnostic, GateTier}`（结构诊断与 `gate` / `byGate` 事实投影的承载类型）。**crate 内零依赖**：`report` 是全 crate 的最底层词汇面（`drift` / `scan` / `api` 三方都引它），本文件 MUST NOT 反引任何一方——档位函数只吃枚举 + `bool`，零 IO、零判定上下文。
- **技术**：
  - `const REPORT_VERSION: u32 = 4`（字段面净删除触发递增；旧报告按目录自然淘汰，MUST NOT 回放）。
  - `ArchiDriftKind` **七值**：既有五值逐字保留，`UnfulfilledDeclaration` / `UnusedDeclaration` **末位追加**；`ALL: [Self; 7]` 同序。
  - `ArchiObservationKind` / `ArchiDriftObservation` **删除**（两值已入漂移组）。
  - `ArchiApiFindingKind` **十一值**：`SchemaMissing` 末位追加；`ALL: [Self; 11]`。
  - `ApiFindingSeverity` 由三值收为**二值**（`Warn` / `Error`，`Off` 退役，`ALL: [Self; 2]`，`as_str` 词面不变），并补 `Default`（`#[default] Warn`——只为 C3 的进程内档位字段在反序列化时可用，见下条）。
  - **档位派生函数（本变更的语义核心）**：
    ```rust
    /// 契约判据的档位（唯一来源）：判据类别 × 元素是否有代码
    pub fn severity(kind: ArchiApiFindingKind, element_has_code: bool) -> ApiFindingSeverity;

    /// 漂移判据的档位（唯一来源）：同一张档位规则，另一张类别映射
    pub fn drift_severity(kind: ArchiDriftKind, element_has_code: bool) -> ApiFindingSeverity;

    /// 私有档位规则单点（两面共用）：P1 / P2 与元素事实无关；P3 随事实两档；P4 / 判不了恒 warn
    fn tier(principle: Principle, element_has_code: bool) -> ApiFindingSeverity;
    ```
    `enum Principle { Contradiction, ImplementationUndeclared, DeclaredUnbuilt, AssetMissing, Unavailable }`（私有）。两张 `kind → Principle` 映射各随自己的封闭词汇单点（词汇本来就不复用）；**档位规则只有 `tier` 一处**。
  - **`ArchiApiFinding` 的档位承载（本设计的唯一字段面裁决，见决策 D-1）**：六个线面字段（`kind` / `category` / `element` / `target` / `message` / `occurrences`）**逐字不变**，新增一个**不进线面**的进程内字段：
    ```rust
    #[serde(skip)]                  // specta 的字段属性解析同样认 `serde(skip)` ⇒ 类型图同步跳过
    pub tier: ApiFindingSeverity,   // 构造期由 severity(kind, element_has_code) 一次算出
    ```
    `passed()` 与 `derive_status` 靠它判「`error` 档 `apiFindings` 空」，三合取形状因此逐字保留；JSON 键集不变 ⇒ `bindings` 面不多出字段（AC-13 的五类差异不受影响）。
  - `has_error_tier(findings: &[ArchiApiFinding]) -> bool` 签名不变，判据体改读 `finding.tier`。
  - `ArchiDriftReport` 删 `mode` / `base` / `observations` 三键；`ArchiDriftEntry.gate` 与 `ArchiDriftModel.by_gate` **保留**（事实投影、零定级语义，注释标明随 `archi-model-field-shrink` 退役）；`passed()` 签名与三合取形状不变。

### C4 · 漂移判定装配（`core/archi/src/drift/mod.rs`）

- **职责**：① 家族从「观察项」升为「漂移条目」的唯一实现点（P3 两档 + 三条降级）、② 恒 warn、`status` 推导收成一条、`check` 入参瘦身。
- **文件**：`.../core/archi/src/drift/mod.rs`。
- **依赖**：`crate::scan::{scan, DependencyEdge, ScanInput}`（扫描事实与跨元素边表）、`crate::drift::fact::ElementFacts`（元素事实的**唯一构建点**，C1）、`crate::drift::report::{ArchiDriftEntry, ArchiDriftKind, ArchiGateCount, ArchiUnresolvedFile, drift_severity, has_error_tier}`（词汇与档位同源，C3）、`crate::api::findings`（契约判据装配——**本变更后 `drift → api` 只剩这一条边**，`gating_findings` 接线撤除）、`crate::dto::{graph_view, ElementKind}`（图单点构建）、`foundation::cancel::CancelFlag`、`sha2`（`modelHash`）。**反向零依赖**：`api` 只经 `drift::report` / `drift::fact` 两个纯数据面回看，不引本文件的装配与判定。
- **技术**：
  - `CheckInput { root: &'a Path, change: Option<&'a str>, cancel: CancelFlag }`（删 `mode` / `changed`）；`check(input) -> Result<Report, CheckError>` 不变。
  - 装配序：模型读取 → 配置 → 路径事实 → **扫描** → `ElementFacts::build`（用 `outcome.report.unresolved`）→ ② 对账（**删 `off` 短路**，恒 `warnings`）→ ④ `pathNotFound`（恒 `warnings`）→ **① 家族**（迁出观察项）→ ②ᵃ（恒 `warnings`）→ 契约判据（`api::findings`，传 `facts`）→ `derive_status`。
  - **① 的档位与三条降级（单点，`api/check.rs` MUST NOT 复制）**：
    ```
    drift_severity(UnfulfilledDeclaration, facts.has_code(from))
      Error ⇐ from 有代码 ∧ has_import_facts(edges, from) ∧ !facts.unresolved(from)
      Warn  ⇐ 否则；message 分列三种成因：
              「未激活（元素无代码）」/「不可判（引用方命中 unresolved: <file / message>）」 /
              「依赖事实取不到（本次扫描零跨元素 import 事实）」
    ```
    ①ᵃ（`UnusedDeclaration`）同族同函数，`from` 取关系声明方；三条降级与 `message` 分列同构。**每条 `message` 必须点名成因**（R-4 的可审计要求）。
  - `derive_status(structural_errors, scanned_files, errors, warnings, api_findings)`：删「纳管子集」入参，改吃**全量** `api_findings`；`errors` 分支 = `!structural_errors.is_empty() || !errors.is_empty() || has_error_tier(api_findings)`；`noChanges` / `warnings` / `clean` 三臂逐字不变（序 `skipped → errors → noChanges → warnings → clean`）。
  - 删 `crate::api::gating_findings` 调用与 `ArchiObservation` 相关装配；`edges` 在函数体内保留（`has_import_facts` 与 `occurrences` 都用它）。

### C5 · 契约判据（`core/archi/src/api/{check,mod}.rs` + `dto.rs` + `lib.rs` + `edit/warnings.rs`）

- **职责**：求值序改「资产段并列 + 实现段首错」；`schemaMissing` 新建；`apiUndeclared` 转 warn；`enabled` 前置整体退役；P3 契约两项的「不可判」降级。
- **文件**：`.../api/check.rs`、`.../api/mod.rs`、`.../dto.rs`、`.../lib.rs`、`.../edit/warnings.rs`。
- **依赖**：`crate::drift::report::{ArchiApiFinding, ArchiApiFindingKind, ApiFindingSeverity, severity}`（档位同源，C3）、`crate::drift::fact::ElementFacts`（只读 `has_code` / `unresolved` / `unresolved_notes` 三个查询方法；MUST NOT 引 `drift::mod` 的装配或判定——①/①ᵃ 的档位在那一侧单点）、`crate::api::{paths, schema, extract, emit, contract}`（入口解析、九道写闸、声明抽取与渲染——逐字零改动）、`crate::dto::{ArchiElement, ArchiApiCheck, ArchiApiMeta, ArchiApiRef}`。**不新增依赖边**：`api` 早已依赖 `drift::report`（判据 DTO 的持有者），新增的 `drift::fact` 与它同层、同为纯数据面。
- **技术**：
  - **求值链（单点，`check::check`）**：
    ```
    资产段（P4，并列、不短路、各报一条）
      ⓐ schemaMissing   api = declared ∧ 派生 <叶段>.schema.json 不在盘
      ⓑ docMissing      派生 <叶段>.md 不在盘
    实现段（单支首错）
      ① schema 不在盘 ⇒ 短路（无声明集）
      ② apiEntryMissing（entry_state 非 Resolved）
      ③ apiMissing / ④ 一致性（签名 → 构造器）
      ⑤ api = none 支：apiUnexpected 排第一，随后 docMissing
    完备性：apiUndeclared（声明集前提 = schema 在盘）→ 恒 warn，每元素至多一条
    pair 锚点（不进元素循环）：nestedCrossCrate → refMissing → shadowing
    ```
  - `ArchiApiFindingKind` 的新增值只在 `category_of` 加一条 `SchemaMissing => "schema"`（八分组，`doc` / `schema` 各自单成员）。
  - **推入序不承载语义**：`api::check` 的对外入口在返回前按 `(kind, element, target)` 稳定排序，故「资产段先算、实现段后算」与 `api = none` 支内 `apiUnexpected` 在前的相对次序不影响报告字节；「排在前面」只约束**短路关系**（资产段不短路、实现段首错、`apiUnexpected` 不被 `docMissing` 遮住），不约束 push 顺序。
  - **档位**：每条 finding 构造时调 `severity(kind, facts.has_code(element))`；P3 两项在 `facts.unresolved(element)` 为真时强制降 `warn`（`message` 由 `facts.unresolved_notes(element)` 拼出命中的 file / message）。`apiUndeclared` 的「档位 `off` ⇒ 跳过」守卫删除（恒产出）。
  - `ApiCheckInput` 删 `enabled`、加 `facts: &'a ElementFacts`；`pub fn findings(root: &Path, elements: &[ArchiElement], facts: &ElementFacts) -> Result<Vec<ArchiApiFinding>, ApiError>`（**+1 参**，装载与稳定排序不变）。
  - `api/mod.rs`：删 `enabled(root, elements) -> bool` 与 `gating_findings(root, elements, findings)`；`artifact_check(root) -> Result<ArchiApiCheck, ApiError>` 删 `enabled` 字段赋值与随之空转的 `elements_of` 调用（模型结构错的 `Err` 面由 `diff::compare → workspace_render → render_all → elements_of` 同一条链保住）。
  - `lib.rs`：再导出面删 `enabled as api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind`。
  - `edit/warnings.rs`：`contract_severity(kind)` 由 `kind.severity()` 改为 `report::severity(kind, true)`——写面只报两条与元素事实无关的判据（`docMissing` P4 / `apiUnexpected` P1），档位词同源同函数、不另立表。
  - **零改动面**：`api/paths.rs`（`entry_state` 四判据逐字不变）、`api/schema.rs` 九道写闸、`api/emit/**`、`api/common.json`、`api/extract/**`。

### C6 · 门禁执行体（`core/orchestration/src/{port,steps,walker}.rs` + `infra/archi/src/{runner,lib}.rs`）

- **职责**：模式轴整体撤线（port 形状 −1 参、零 vcs 取数）、`detail` 去 `mode`、反馈文案的**两类处置提示**。
- **文件**：`.../core/orchestration/src/port.rs`、`.../core/orchestration/src/steps.rs`、`.../core/orchestration/src/walker.rs`、`.../crates/infra/archi/src/runner.rs`、`.../crates/infra/archi/src/lib.rs`（后者只改 crate 头注释）。
- **依赖**：`core/archi`（`drift::{check, CheckInput, CheckError, ArchiDriftReport}` 与 `drift::report` 词汇）、`foundation::layout::{change_reports, ReportSlot}`（报告槽位单点）、`foundation::cancel::CancelFlag`、`orchestration::port::{ArchiCheckOutcome, ArchiCheckRunner, BoxToolFuture}`（本变更改的是 trait 形状，`ArchiCheckOutcome` 五字段零改动）、`orchestration::verdict::MAX_REPORT_CHARS`（文本上限，零新常量）、`crate::report::write_report`（落盘单点）。**撤除的两条边**：`ArchiCheckMode`（连带 port ↔ 判定域的模式词映射 `drift_mode`）与 `ArchiveVcsPort`（`ArchiCheck` 臂零引用；端口本身仍被 mutation 臂使用，故 `LocalToolSteps` 的 vcs 字段保留）。
- **技术**：
  - `port.rs`：删 `ArchiCheckMode`（含 `as_str`）；`ToolCommand::ArchiCheck { change_id: String }`（−1 字段）；trait 改 `fn run(&self, root: &str, name: &str, cancel: CancelFlag) -> BoxToolFuture`（−2 参）；`ArchiCheckOutcome` 字段面零改动。
  - `steps.rs`：`ArchiCheck` 臂删 `changed` 取数与 `match mode`，直接 `archi.run(&step.root, &name, cancel).await`；name 解析、审计行与 `Err` 面逐字保留；`ArchiveVcsPort` 在本臂零引用（它仍被 mutation 臂使用，故 `LocalToolSteps` 的 vcs 字段保留）。
  - `walker.rs`：`step_archi_check_terminal` / `step_archi_check_feedback` 两处 `ToolCommand::ArchiCheck` 构造去 `mode`；分派仍按 `step.on_fail`（`Terminal` 一臂 / `FeedbackLoop` 一臂 / 其余计划图漂移 `Err`）——**执行体零新增，四处挂载天然落进同一对执行体**；`diagnose_brief(&outcome.diagnostics)` 与透传纪律逐字不变；`fix_prompt` 只拼 `outcome.diagnostics`（本层零文案、零类别判断）。
  - `infra/archi/runner.rs`：`impl ArchiCheckRunner for LocalArchiCheck` 改三参；删 `drift_mode` 映射函数；`CheckInput { root, change: Some(&name), cancel }`；`compose_text` 的三条摘要行去 `mode=…`，末行提示改「两句可选」：
    ```rust
    /// 失败态处置提示（**单常量**：两段可选句，各占一行，按报告命中类别取舍）
    const FIX_HINT: &str = "拓扑类（缺元素 / 缺边 / kind 错）：先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例\n登记类（entry / path / apis / schema / doc）：改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现";
    ```
    `compose_text` 按 `FIX_HINT.split('\n')` 取两段，**取舍判据**：拓扑段出现 ⟺ `!report.errors.is_empty() || !report.warnings.is_empty()`；登记段出现 ⟺ `!report.api_findings.is_empty()`。两句在 `Warnings` 与 `Errors` 两臂都按该判据追加（`Clean` / `Skipped` / `NoChanges` 不加）；仅结构错（`errors` / `warnings` / `apiFindings` 三空）⇒ 两句皆不出现。截断仍走 `clip`（`MAX_REPORT_CHARS`）与 `TRUNCATED` 尾注。
  - `infra/archi/lib.rs`：crate 头注释的「零 vcs（变更集经 port 注入）」改为「零 vcs（无变更集概念）」，零代码改动。

### C7 · 挂载点（`core/workflow/src/write/phase_table.rs`）

- **职责**：`DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 各 +1 步，位置在 `ApiGenerate` 之后、`Evaluator` 之前，`on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`。
- **文件**：`.../core/workflow/src/write/phase_table.rs`（仅两个 static 的步序列与其 doc）。
- **依赖**：`crate::state::{ArtifactSpec, OnFail, StepDefinition, StepNode}`（复用既有 `StepNode::ArchiCheck` 与 `OnFail::FeedbackLoop { limit }`，零新变体）、本文件既有 `ARCHI_FEEDBACK_LIMIT`（= 3，与 implement 同源同预算）、`agent::ModelLevel`（既有相位 spec）。**零新依赖边、零新常量**：挂载点只增加表项，不引入第二套执行语义。
- **技术**：`INITIALIZE_STEPS` / `IMPLEMENT_STEPS` / `TEST_EXECUTION_STEPS` / `ARCHIVE_STEPS` 逐字不变；`StepNode` / `RunStepKind` / `ChangeStepKind` 二十三值**冻结**（复用既有 `archi_check`，MUST NOT 新增变体——`RunNodeRecord.step` 经 bincode 按下标编码）；步数合计 31 → **32**（requirement：基线 31 仅 dev-design +1 步，code-analyze 在 test-only 表）/ 25 → **26**（test-only）；`on_fail` 归属守卫的 `FeedbackLoop` 允许集扩入「dev-design / code-analyze 的 `ArchiCheck`」（守卫断言与语料归测试相位）。

### C8 · 工具面、知识骨架与三份 planner md（`infra/agent` + `workflow/prompts`）

- **职责**：写权两段 handoff 的四类载体——注入矩阵、跨相位知识骨架、**三个工具的描述面**（`mount.rs`：`archi_api` / `archi_drift` / `archi_scaffold`）、三份 planner prompt。**描述面与知识骨架是承载面两半**：两者都不参与编译与判定，删漏不会红（R-13），故各有断言面（`mount_test.rs` / `archi_knowledge_test.rs`，归测试相位）并受 AC-20 的全仓 grep 门约束。
- **文件**：`.../crates/infra/agent/src/compose.rs`、`.../crates/infra/agent/src/archi_knowledge.rs` + `.../crates/infra/agent/src/archi-knowledge.md`、`.../crates/infra/agent/src/sdk/mount.rs`（三处描述 + 三处 doc 注释）、`.../core/workflow/src/prompts/proposal-planner.md`、`.../core/workflow/src/prompts/dev-design-planner.md`、`.../core/workflow/src/prompts/code-analyze-planner.md`。**`mount.rs` 的兄弟描述函数（其余工具）、工具名常量、参数 schema 与 `build_registry` 项数零变化**。
- **依赖**：`crate::sdk::mount`（`ARCHI_*_TOOL` 工具名常量，矩阵的取值来源；`mount.rs` 自身只改描述文本，常量与参数面是只读边界）、本文件既有 `model_write_lock`（写工具 ⇔ 锁同集对拍）、`crate::archi_knowledge::knowledge()`（骨架装配点，`include_str!("archi-knowledge.md")`）、`agent` 会话装配类型与 `crate::sdk::config` / `store`（矩阵的宿主面，零改动）；三份 md 由 `phase_table.rs` 的 `include_str!` 编译期嵌入（改文本即改产物字节，零运行时 IO）。**零新依赖边**：矩阵、骨架与三处描述各只有一个装配点，MUST NOT 在 `prompts/` 之外另立第二份工具清单。
- **技术**：
  - `infra/agent/src/compose.rs`：`("proposal", "executor")` 行改 `[ARCHI_MODULE, ARCHI_SEARCH, ARCHI_DRIFT, ARCHI_SCAFFOLD, ARCHI_ELEMENT, ARCHI_RELATION]`（撤 `ARCHI_API_TOOL` / `ARCHI_GENERATE_TOOL`，增 `ARCHI_DRIFT_TOOL`）；其余八行逐字不变；`archi_matrix` 的 doc 段补一句「`api` / `generate` 的可下发格收为两处登记相位」。**写工具 ⇔ `model_write_lock` 同集对拍集不变**（仍恰 `{archi_element, archi_relation}`）。
  - `infra/agent/src/sdk/mount.rs`（**三处描述收口**，AC-20 ①）：
    - ① `archi_api_definition`：第 ④ 句由「`artifacts.enabled = false` 即接口面未启用 / 不等于零问题」改为「判据摘要全量、无『接口面是否启用』这一层：没有 schema 时每个 `api = declared` 元素各一条 `schemaMissing`（`warn` 档不阻断）」——描述与 doc 注释（改前锚点：doc `:387` / 描述 `:403`）零 `enabled`、零「不等于零问题」。
    - ② `archi_drift_definition`：删「`gate` 全 `off` 时 `unmatchedFiles` 是数百条量级的常态不是错误」整句（改前锚点：doc `:422` / 描述 `:430`），改为「归属面覆盖全部 `path` 非空元素（`gate` 不参与匹配）、`unmatchedFiles` 只剩真无主（明细只在 `scope = files` 出现）；`errors` / `warnings` / `apiFindings` 非空即逐条修——`warn` 档不阻断、`errors` 档阻断」；「恒全量、零写盘」「`files` 只在排查归属问题时用」「`durationMs`」三句逐字保留。
    - ③ `archi_scaffold_definition`：`bootstrap` 指路限定到已下发 `archi_api` 的会话（改前锚点 `:460`）——「接口面的草稿（契约骨架 + 文档骨架）用 `archi_api` 的 `bootstrap` 取——该工具只在已下发它的会话（登记与接触面的写权会话）可用」。
    - **三处只换文本与 doc**：参数 schema、`required`、工具名常量、`ToolTier` / `ToolExec`、`build_registry` 项数逐字不变。
  - `infra/agent/src/archi-knowledge.md` + `archi_knowledge.rs`：骨架第四次改写——加「拓扑 / 登记两层（含可读出判据）」段；「设计顺序」的单相位三步换成一句**跨相位**表述（先拓扑 → 再接触面 → 最后理由）；**工具面按可用面分层（AC-12 / AC-20 ②）**：全相位读四件逐名各一句何时用（`archi_search` 发现 / `archi_module` 定位 / `archi_drift` 漂移读数 / `archi_scaffold` 词典）+ 写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘），`archi_api`（三动作）与 `archi_generate`（生成物重生成）**只作「两格例外」出现**——限定在登记与接触面的写权会话，并配自我定位句「本会话未下发者即不属本相位，MUST NOT 调用」；MUST NOT 出现「读五件」式并列、MUST NOT 用相位名 / 步名 / 检查点排布教学，骨架零 `enabled` / 零 `observations`；新增禁令「判据档位与检查点知识 MUST NOT 进骨架」。`archi_knowledge.rs` 的模块 doc 同批改面（现文「第三个写工具 `archi_generate`…在骨架里以一句点名、不占写面名单」改为「两格例外」措辞）。体量锚按重测值冻结：改写前实测骨架 **1824 B** / 全文 **2013 B**（门限 1831 / 2031）；改后实测 **2022 B** / **2211 B**，两处精确断言与三处门限文案按此值重冻（断言改写归测试相位，见「测试文件（承载面断言，仅登记）」表）；净增只来自新段，超限压缩同段冗余，MUST NOT 抬门限恢复语法教学。
  - `workflow/src/prompts/proposal-planner.md`：工具行六名（module / search / drift / scaffold / element / relation）；写面 = **拓扑定稿 + 登记预测 + 文档初稿**；两条禁令（MUST NOT 写 `.schema.json` / MUST NOT 调 `archi_generate`）；「变更范围 - 实现文件 MUST 列出架构契约资产清单」；自查边界（只处理拓扑类）。
  - `workflow/src/prompts/dev-design-planner.md` / `code-analyze-planner.md`：写面 = **登记定稿 + 接口定义 + 模块文档 + 生成物**；MUST NOT 改拓扑（缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal）；`code-analyze` 另加执行前提（实现已就位，不成立即停，不扩写权）。三份 md 零字段形态长表、零路径模板；其余 11 份 md 字节零变化。

### C9 · 决策 prompt 回退分工（`core/orchestration/src/prompt.rs`）

- **职责**：`decision_prompt` 输出里恒在场的一段**两行静态对照**（缺陷类型 → 回哪个相位），把「软挡」的发现点从人工 `git diff` 提前到决策回合。
- **文件**：`.../core/orchestration/src/prompt.rs`、`.../core/orchestration/src/decision.rs`（后者零代码改动，只补 doc）。
- **依赖**：`crate::port::DecisionInput`（既有输入面，**零字段增删**）、`crate::state` 的相位与既有 `allowed_backtrack_phases` 事实（本变更不读任何新输入）。**零新类型、零新模板引擎**：对照段是 `&'static str` 常量，与 `phase` 无关地恒拼接。
- **技术**：新增私有 `fn write_scope_attribution_section() -> &'static str`（**与 `phase` 无关、恒注入**，两行固定文案）：
  ```
  拓扑类（缺元素 / 缺边 / kind 错）⇒ 回 proposal 补拓扑声明；
  登记类（entry / path / apis / schema / doc）⇒ 回 dev-design / code-analyze（测试向工作流没有 dev-design，由 code-analyze 承接）。
  ```
  插在「失败清单」与「可回溯白名单」之间；`DecisionInput` 字段面零增删、`allowed_backtrack_phases` 集合零变化（对照行是措辞，MUST NOT 成为白名单来源）；`decision.rs` 零代码改动（只改 doc 措辞指明分工段落在 `prompt.rs`）。

### C10 · 命令面与呈现面（IPC + 前端）

- **职责**：模式轴与 `enabled` 在**外部接触面**上的收口。
- **文件**：`packages/desktop/src-tauri/src/commands/archi/mod.rs`、`.../core/archi/src/dto.rs`（`ArchiApiCheck` 出参）、`packages/desktop/src/types/generated/**`（重生成）、`packages/desktop/src/views/architecture/lib/drift-marks.ts`、`.../hooks/use-archi-drift.ts`、`.../components/architecture-panel.tsx`、`.../components/dashboard/contract-panel.tsx`。
- **依赖**：后端 `archi::drift::{check, CheckInput}`、`archi::dto::ArchiApiCheck`、`archi::relation::relation_detail`（`archi_relation` 命令不变）、`agent_runtime::write_atomic`（既有写命令的落盘单点）；**撤除** `ProcessArchiveVcs` / `ArchiveVcsPort`。前端 `types/generated/bindings`（`ArchiDriftReport` / `commands` 的生成面，`bindings:export` 是唯一跨端边界、MUST NOT 手改）；`lib/drift-marks` 与 `hooks/use-archi-drift` 的唯一消费点是 `components/architecture-panel.tsx`，`hooks/use-archi-api-check` 的唯一消费点是 `components/dashboard/contract-panel.tsx`。**零新命令、零新 DTO 类型**（`DTO_TYPES` 净减 3），前端零新增 runtime 依赖。
- **技术**：
  - `src-tauri/src/commands/archi/mod.rs`：`archi_drift(root: String)`（−1 参）与 `archi_drift_inner(root: &Path)`（−2 参：`mode` 与 `vcs`）；`ProcessArchiveVcs` / `ArchiveVcsPort` 引用从本命令撤除；`archi_api_check` / `archi_api_check_inner` 出参去 `enabled`（DTO 在 `dto.rs`）。
  - `views/architecture/lib/drift-marks.ts`：`unfulfilled` 取数由 `observations[]` 改为 `errors[] ∪ warnings[]` 的 `kind === 'unfulfilledDeclaration'`（两段同读，P3 两档一视同仁）；`suppressed[]` → `exempt` 与冲突取 `unfulfilled` 的口径不变；零判定、零 IO、不派生节点标记。
  - `views/architecture/hooks/use-archi-drift.ts`：`useArchiDrift(root: string | null)`（−1 参）、`loadedKey` 改 `${root}`；两挂载点同源同形态，只差观察根。
  - `views/architecture/components/architecture-panel.tsx`：调用点改 `useArchiDrift(root)`；`mode: CanvasMode` 入参保留（它承载「能力差异」的写入口门控，与报告取数无关）。
  - `views/architecture/components/dashboard/contract-panel.tsx`：删 `if (!check.enabled) return '接口面未启用…'` 分支，冷启动态由判据轴（`schemaMissing` / `docMissing`，来自 `archi_drift`）呈现。
  - `types/generated/**`：随 `bindings:export` 重生成，MUST NOT 手改，提交前 review diff。

---

## 变更清单 (Change Inventory)

### 新增文件

| 文件 | 说明 | 关联条目 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/drift/fact.rs` | 元素事实单点：`ElementFacts`（`with_code` 集 + `unresolved` 成因表，查询三方法）、`element_has_code`、`has_import_facts` | C1（同批在 `drift/mod.rs` 加 `pub mod fact;`）；消费方 C4 / C5 |

<!-- 其余子表（修改文件 / 测试文件（承载面断言）/ 公共函数 / 类型定义 / 配置）均适用，逐表给出；其余测试与语料文件不在本表，见文末「边界」。 -->

### 修改文件

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `.../core/archi/src/drift/report.rs` | `REPORT_VERSION` 3 → 4；`ArchiDriftKind` +2（末位）、`ALL` 7；`ArchiApiFindingKind` +1（`SchemaMissing`）、`ALL` 11；删 `ArchiObservationKind` / `ArchiDriftObservation` / `ArchiDriftMode`；`ApiFindingSeverity` 三值 → 二值 + `Default`；新增 `severity` / `drift_severity` / 私有 `tier` + `Principle`；`ArchiApiFinding` 加 `#[serde(skip)] tier`；`ArchiDriftReport` 删 `mode` / `base` / `observations`；`ArchiScanReport` 删 `mode` / `changed_files`；`has_error_tier` 改读 `tier`；`gate` / `by_gate` 保留并标注释 | C3；`passed()` 签名与三合取形状不变 |
| `.../core/archi/src/drift/mod.rs` | 加 `pub mod fact;`；`CheckInput` 删 `mode` / `changed`；①/①ᵃ 装配迁入 `errors` / `warnings`（`drift_severity` + 两事实 + 三降级，`message` 分列成因）；② / ②ᵃ / ④ 恒 `warnings`（删 `off` 短路与 `strict` 分档）；`derive_status` 吃全量 `apiFindings`、删纳管子集；`api::findings` 调用传 `facts`；删 `gating_findings` 调用 | C4；装配序与豁免三层逐字保留 |
| `.../core/archi/src/drift/fact.rs` | 见「新增文件」 | C1 |
| `.../core/archi/src/scan/owner.rs` | `Owner::Element` 去 `gate`；`OwnerEntry` 去 `gate`；`build` / `owner_of` / `longest_prefix_hits` 返回值降一元 | C2；归属判据逐字不变 |
| `.../core/archi/src/scan/mod.rs` | 归属循环删 `off` 分支（命中即 `matched`）；`ScanInput` 改 `files: Option<&[String]>`（删 `mode` / `changed`）；删 `changed_files` 计数与模式过滤 | C2；排除约定与抽取/解析不变 |
| `.../core/archi/src/relation.rs` † | 定向取样入参改 `files: Some(&from_side_sources(..))`（`from_side_sources` 保留）；删 `ArchiDriftMode::Incremental` 引用 | C2 的消费面；`relation_detail` 输出零变化 |
| `.../core/archi/src/api/check.rs` | 求值序改「资产段并列（`schemaMissing` / `docMissing`）+ 实现段首错」；新建 `schemaMissing`；`apiUndeclared` 守卫删除（恒产出）；每条 finding 构造时定 `tier`；P3 两项读 `facts`（`has_code` / `unresolved` 降级）；`category_of` +`schema` | C5；`apiEntryMissing` 四理由、pair 锚点序、构造器排除逐字不变 |
| `.../core/archi/src/api/mod.rs` | 删 `enabled` / `gating_findings`；`ApiCheckInput` 删 `enabled` 加 `facts`；`findings` +1 参；`artifact_check` 去 `enabled` 赋值与空转的 `elements_of` 调用 | C5；`paths` / `render_all` / `index_entries` / `bootstrap` / `load_contracts` 零改动 |
| `.../core/archi/src/api/paths.rs` | **零行为变化**（提案列出仅为口径登记） | 入口解析四判据逐字不变（AC-15 相邻面） |
| `.../core/archi/src/dto.rs` † | `ArchiApiCheck` 删 `enabled` 字段（五键 → 四键），`missing` 字段注释去 `enabled = false` 措辞 | C10；`ArchiApiRef` 等其余 DTO 零改动 |
| `.../core/archi/src/lib.rs` † | 再导出面删 `enabled as api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind` | C5；零新增导出 |
| `.../core/archi/src/edit/warnings.rs` † | `contract_severity(kind)` 改调 `report::severity(kind, true)`；`drift_severity()`（写面恒 warn 的本地助手）注释改准 | C5；写面 warning 的 `kind` / `severity` 词面不变 |
| `.../core/orchestration/src/port.rs` | 删 `ArchiCheckMode`；`ToolCommand::ArchiCheck { change_id }`；`ArchiCheckRunner::run(root, name, cancel)` | C6 |
| `.../core/orchestration/src/steps.rs` | `ArchiCheck` 臂删 `changed` 取数与模式分支，改三参调用；审计行与 `Err` 面不变 | C6；`ArchiveVcsPort` 在本臂零引用 |
| `.../core/orchestration/src/walker.rs` | 两处 `ArchiCheck` 构造去 `mode`；两执行体的 doc 去模式表述；`fix_prompt` 仍只拼 `outcome.diagnostics` | C6；`on_fail` 分派与反馈边计数逻辑零改动 |
| `.../core/orchestration/src/decision.rs` | **零代码改动**：doc 补一句「写权分工对照段在 `prompt.rs`」（提案的变更范围已列本文件，故不标 †） | C9 |
| `.../core/orchestration/src/prompt.rs` | 新增 `write_scope_attribution_section()` 并把两行对照恒拼进 `decision_prompt` | C9；`DecisionInput` 零字段增删 |
| `.../core/workflow/src/write/phase_table.rs` | `DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 各 +1 `ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT})`（`ApiGenerate` 后、`Evaluator` 前）；两 static 的 doc 同步为 4 步 | C7；其余 static 逐字不变 |
| `.../crates/infra/archi/src/runner.rs` | `impl ArchiCheckRunner::run` 三参；删 `drift_mode`；`compose_text` 去 `mode=`、末行改 `FIX_HINT` 两句可选；`CheckInput` 三字段 | C6；落盘与降级语义不变 |
| `.../crates/infra/archi/src/lib.rs` | crate 头注释的「零 vcs / 变更集注入」改准 | C6；零代码改动 |
| `.../crates/infra/agent/src/compose.rs` | `("proposal","executor")` 行改六名；`archi_matrix` doc 补收面口径 | C8 |
| `.../crates/infra/agent/src/sdk/mount.rs` ★ | 三处描述收口：① `archi_api_definition` 的冷启动句由 `artifacts.enabled = false` 改为「无启用前置：无 schema ⇒ 每个 `api = declared` 元素各一条 `schemaMissing`，`warn` 不阻断」（doc + 描述）；② `archi_drift_definition` 的「`gate` 全 `off` 时 `unmatchedFiles` 常态」句改为「归属面覆盖全部 `path` 非空元素（`gate` 不参与匹配）、`unmatchedFiles` 只剩真无主；`errors` / `warnings` / `apiFindings` 非空即逐条修，`warn` 档不阻断」（doc + 描述）；③ `archi_scaffold_definition` 的 `bootstrap` 指路限定到已下发 `archi_api` 的会话 | C8 / AC-20 ①；参数面、工具名常量、档位与 `build_registry` 项数零变化 |
| `.../crates/infra/agent/src/archi_knowledge.rs` + `archi-knowledge.md` | 骨架加「拓扑 / 登记」段、设计顺序改跨相位、新增判据/相位知识禁令；**工具面按可用面分层**（读四件 + 写两件 + `archi_api` / `archi_generate` 两格例外 + 自我定位句，零「读五件」并列）；模块 doc 的 `archi_generate` 表述改「两格例外」；体量锚重测冻结 | C8 / AC-20 ②；`build` 的目录追加段不变 |
| `.../crates/infra/agent/src/sdk/archi_tool.rs` † | `archi_drift` 工具调用改 `CheckInput { root, change: None, cancel }`；`archi_api` 的 `check` 动作构造 `ElementFacts::build(root, elements, &[])` 传给 `api::findings` | C1 / C5 的第二个驱动面 |
| `.../crates/infra/agent/src/sdk/preclose.rs` † | 收口自检的 `CheckInput` 去 `mode` / `changed` | C6 |
| `.../crates/infra/agent/src/sdk/archi_drift_view.rs` † | `drift_summary` 删 `mode` 键与 `counts.observations`、删 `scan.changedFiles`；`bySeverity` 改读 `finding.tier.as_str()`；`drift_entries` 删 `observations` 注入 | C3 / C10；三 scope 的层级（summary ⊂ entries ⊂ files）不变 |
| `.../core/workflow/src/prompts/proposal-planner.md` | 写面收口（拓扑 + 登记预测 + 文档初稿）、两条禁令、契约资产清单责任、自查边界 | C8 / AC-11 |
| `.../core/workflow/src/prompts/dev-design-planner.md` | 写面收口（登记定稿 + 接口定义 + 模块文档 + 生成物）、MUST NOT 改拓扑 | C8 / AC-11 |
| `.../core/workflow/src/prompts/code-analyze-planner.md` | 同 dev-design + 执行前提句 + 「P3 的 error 指向实现未到位」边界句 | C8 / AC-11 |
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | `archi_drift` / `archi_drift_inner` 去 `mode` 与 vcs 依赖；`archi_api_check` 出参去 `enabled` | C10 |
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | `unfulfilled` 取数改 `errors[] ∪ warnings[]`；doc 随改 | C10 / AC-13 |
| `packages/desktop/src/views/architecture/hooks/use-archi-drift.ts` † | `useArchiDrift(root)`（−1 参）、`loadedKey` 改 `root` | C10 / AC-13 |
| `packages/desktop/src/views/architecture/components/architecture-panel.tsx` † | 调用点改 `useArchiDrift(root)` | C10 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 删 `enabled` 分支与「接口面未启用」文案分支 | C10 |
| `packages/desktop/src/types/generated/**` | `bindings:export` 重生成（差异见「路由 / API 设计」），MUST NOT 手改 | AC-13 |
| `packages/desktop/package.json` | `version` +1 patch | 版本纪律（`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 不随动） |
| `.dev-team/architecture/config.json` | ① 残条处置**已选 `ignore`**：`ignore` 追加 `(Desktop.Views.Changes.Agent, Desktop.Components.Ui)` + `reason`（唯一引用点只在测试文件） | AC-14；MUST NOT 用 glob、MUST NOT 用 `exclude` 掩盖 |

### 测试文件（承载面断言，仅登记）

> 本表只登记**承载面**两处断言，因为它们的断言对象是 prose（`mount.rs` 三处描述 / 骨架文本），在实现期就必须与正文同批换面；其余测试与语料文件以 `proposal.md` 的「测试文件」表为唯一来源、由测试相位承接，本设计不另列。

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `.../crates/infra/agent/src/sdk/mount_test.rs` ★ | 三处描述断言换面：`archi_api` 冷启动句（含 `schemaMissing` + 「不阻断」，`enabled` / 「不等于零问题」零命中）、`archi_drift` 归属与读数句（零「`gate` 全 `off` 时」、零「常态不是错误」）、`archi_scaffold` 的 `bootstrap` 指路限定到两格例外；参数面（`action` 三值 / `required == ["action"]` / `scope` 三值 / `kind` enum）、单源与单行散文顺序断言逐字不变 | 与 `mount.rs` 三处同批（AC-20 ① / ③）；现断言面在 `mount_test.rs:1203` / `:1252` / `:1293` / `:1669` 附近（`enabled`、`gate 全 off`、`bootstrap` 位次三组） |
| `.../crates/infra/agent/src/archi_knowledge_test.rs` † | 五段结构（含「拓扑 / 登记」两层）+ **工具行可用面分层**（读四件 + 两格例外；零「读五件」并列）+ 体量锚按重测值重冻 + 三条既有禁令断言保留 | 与 `archi-knowledge.md` 同批（AC-20 ② / ③）；`archi_knowledge.rs` 的 doc 改面由本文件的反向断言覆盖 |

### 契约资产（理由文档，本相位定稿）

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 「判据面」段定稿：判定纯函数「输入只有观察根」（去模式）、冷启动「没有任何接口文件 ⇒ 各自一条接口未就位」、判据十一条 / 分组八个 / 档位由类别与元素事实派生、两份资产两对象各报一条、删「文档债永不纳管」与「启用是一次性整体开关」两条、类型段「判定侧三组 / 三组 MUST NOT 复用」 | 已在工作树（proposal 起草 + 本相位定稿）；MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 门禁执行体段：取变更名 / 取消信号（去模式与变更集）、四个挂载点、`passed` 三合取换面、四个「零」中的零版本控制改准 | 已在工作树；MUST NOT 列导出名 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 漂移标记取数段：`errors[] ∪ warnings[]` 的 `unfulfilledDeclaration` + `suppressed[]` 三段取数、只读错误桶会漏灰虚线、观察项桶已撤 | 已在工作树；零判定口径不变 |
| 13 份 `<叶段>.schema.json` + 六个 `graph/model/*.toml` + 全部 `.i.*` / `INDEX.toml` | **零改动**（导出面与拓扑都不变；`api::enabled` / `gating_findings` 未进任何 schema 的声明面） | AC-15 的验收锚 |

† = **机械随动文件**（`git status` 会命中，共 9 项；提案 2026-12-02 回退重发后已全部列入权威清单，Q-4 结案）：`dto.rs` / `lib.rs` / `edit/warnings.rs` 承载被删与被换面的 API；`archi_tool.rs` / `preclose.rs` / `archi_drift_view.rs` 是 `CheckInput` 与报告字段的三个第二驱动面；`use-archi-drift.ts` / `architecture-panel.tsx` 是 `archi_drift` 去参的调用链；`relation.rs` 是 `ScanInput` 换面的第二个消费面（`ArchiDriftMode::Incremental` 的唯一 `scan` 调用点，属 C2）。

★ = **承载面收口的两行**（`sdk/mount.rs` + `mount_test.rs`，AC-20）：此前「`gate` 全 `off` 常态」与「`artifacts.enabled = false`」两句与被取代的判据面同源，`git status` 会命中却无归属——提案已把它们补入实现文件表与测试文件表，收口由 tasks §13 承接。

### 公共函数 / API

crate 级导出（`pub`，跨 crate 可见面）：

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `drift::check` | `.../drift/mod.rs` | 修改（入参结构） | `pub fn check(input: CheckInput<'_>) -> Result<Report, CheckError>` | 签名不变；`CheckInput` 瘦身（−`mode` −`changed`）；装配序含 ① 家族三档 |
| `report::severity` | `.../drift/report.rs` | **新增** | `pub fn severity(kind: ArchiApiFindingKind, element_has_code: bool) -> ApiFindingSeverity` | 契约判据档位的**唯一来源**；`Off` 档零成员 |
| `report::drift_severity` | `.../drift/report.rs` | **新增** | `pub fn drift_severity(kind: ArchiDriftKind, element_has_code: bool) -> ApiFindingSeverity` | 漂移判据档位的唯一来源（同一 `tier` 规则，另一张类别映射） |
| `report::has_error_tier` | `.../drift/report.rs` | 修改（判据体） | `pub fn has_error_tier(findings: &[ArchiApiFinding]) -> bool` | 改读 `finding.tier`；`passed()` 与 `derive_status` 共用 |
| `Report::passed` | `.../drift/report.rs` | 修改（第三合取成员） | `pub fn passed(&self) -> bool` | `errors` 空 ∧ `structural_errors` 空 ∧ 零 `error` 档 `apiFindings`；形状不变 |
| `fact::element_has_code` | `.../drift/fact.rs` | **新增** | `pub fn element_has_code(root: &Path, element: &ArchiElement) -> bool` | 「`path` 下存在至少一个源文件」的单点；零 `entry` 读、零编译 |
| `fact::ElementFacts::build` | `.../drift/fact.rs` | **新增** | `pub fn build(root: &Path, elements: &[ArchiElement], unresolved_files: &[ArchiUnresolvedFile]) -> ElementFacts` | 一次遍历 + 一次归属索引；`element_has_code` 的批量形态 |
| `ElementFacts::has_code` | `.../drift/fact.rs` | **新增** | `pub fn has_code(&self, fqn: &str) -> bool` | P3 两档的入参 |
| `ElementFacts::unresolved` | `.../drift/fact.rs` | **新增** | `pub fn unresolved(&self, fqn: &str) -> bool` | 「不可判」降级的入参 |
| `ElementFacts::unresolved_notes` | `.../drift/fact.rs` | **新增** | `pub fn unresolved_notes(&self, fqn: &str) -> &[String]` | 降级文案的成因来源（`file：message`，去重） |
| `fact::has_import_facts` | `.../drift/fact.rs` | **新增** | `pub fn has_import_facts(edges: &[DependencyEdge], fqn: &str) -> bool` | ①/①ᵃ 第三降级（引入方零跨元素事实）的机械判据 |
| `scan::scan` | `.../scan/mod.rs` | 修改（入参结构） | `pub fn scan(input: ScanInput<'_>) -> Result<ScanOutcome, CheckError>` | 签名不变；`ScanInput` 换 `files: Option<&[String]>` |
| `api::findings` | `.../api/mod.rs` | 修改（+1 参） | `pub fn findings(root: &Path, elements: &[ArchiElement], facts: &ElementFacts) -> Result<Vec<ArchiApiFinding>, ApiError>` | 装载 → 求值 → 稳定排序；两个驱动面（`drift::check` / agent 工具）共用 |
| `api::check`（`check::check` 的对外入口） | `.../api/mod.rs` | 修改（入参结构） | `pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding>` | 签名不变；`ApiCheckInput` −`enabled` +`facts` |
| `api::check::category_of` | `.../api/check.rs` | 修改（+1 值） | `pub fn category_of(kind: ArchiApiFindingKind) -> &'static str` | 八分组，新增 `schema` |
| `api::artifact_check` | `.../api/mod.rs` | 修改（出参少一字段） | `pub fn artifact_check(root: &Path) -> Result<ArchiApiCheck, ApiError>` | 三列差异与 `Ok` 面不变 |
| `api::enabled` | `.../api/mod.rs` | **删除** | — | 「接口面是否启用」这一层不存在 |
| `api::gating_findings` | `.../api/mod.rs` | **删除** | — | 纳管子集退役后零调用点 |
| `ArchiCheckRunner::run` | `.../orchestration/src/port.rs` | 修改（−2 参） | `fn run(&self, root: &str, name: &str, cancel: CancelFlag) -> BoxToolFuture` | 恒全仓；`ToolCommand::ArchiCheck { change_id }`（−1 字段） |
| `prompt::decision_prompt` | `.../orchestration/src/prompt.rs` | 修改（+两行） | `pub fn decision_prompt(input: &DecisionInput) -> String` | 两行写权分工对照恒在场；输入字段零增删 |
| `driftMarks` | `packages/desktop/src/views/architecture/lib/drift-marks.ts` | 修改（取数面） | `export function driftMarks(report: ArchiDriftReport \| null, graph: ArchiGraph): ArchiGraph` | 三段取数：`errors[] ∪ warnings[]`（`unfulfilledDeclaration`）+ `suppressed[]` |
| `useArchiDrift` | `packages/desktop/src/views/architecture/hooks/use-archi-drift.ts` | 修改（−1 参） | `export function useArchiDrift(root: string \| null): ArchiDriftState` | 两挂载点同源；`loadedKey` 改 `root` |

**私有单点**（不进任何导出面，签名在此钉死）：`prompt::write_scope_attribution_section()`（`prompt.rs` 内私有，恒注入的两行对照）、`runner::compose_text(...)` / `runner::fix_hint(...)`（runner 内私有，签名不变）、`report::tier(principle, element_has_code)` / `report::Principle`（`drift/report.rs` 内私有——档位规则与判据类别集，两面共用）。

### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `ArchiDriftReport` | `.../drift/report.rs` | 修改（−3 字段） | 删 `mode` / `base` / `observations`；其余字段逐字不变 |
| `ArchiScanReport` | `.../drift/report.rs` | 修改（−2 字段） | 删 `mode` / `changed_files` |
| `ArchiDriftKind` | `.../drift/report.rs` | 修改（5 → 7 值） | 末位追加 `unfulfilledDeclaration` / `unusedDeclaration`；前五值与序不变 |
| `ArchiObservationKind` / `ArchiDriftObservation` | `.../drift/report.rs` | **删除** | 两值已入漂移组；观察桶退役 |
| `ArchiDriftMode` | `.../drift/report.rs` | **删除** | 模式轴整体退役（报告无 `mode` 键 ⇒ 类型无持有者） |
| `ArchiApiFindingKind` | `.../drift/report.rs` | 修改（10 → 11 值） | 末位追加 `SchemaMissing`（`category = schema`） |
| `ApiFindingSeverity` | `.../drift/report.rs` | 修改（3 → 2 值） | 删 `Off`；`ALL` 长度 2；补 `Default = Warn`；`as_str` 词面不变 |
| `ArchiApiFinding` | `.../drift/report.rs` | 修改（+1 进程内字段） | 六线面字段不变；`#[serde(skip)] tier: ApiFindingSeverity`（线面与 `bindings` 均不出线） |
| `ArchiApiCheck` | `.../dto.rs` | 修改（−1 字段） | 删 `enabled`；四键：`meta` + 三列 |
| `CheckInput` | `.../drift/mod.rs` | 修改（−2 字段） | `{ root, change, cancel }` |
| `ScanInput` | `.../scan/mod.rs` | 修改（−2 +1 字段） | `{ root, files: Option<&'a [String]>, exclude, elements, cancel }` |
| `Owner` / `OwnerEntry` | `.../scan/owner.rs` | 修改（−1 分量） | `Owner::Element { fqn }`；`OwnerEntry` 去 `gate` |
| `ApiCheckInput` | `.../api/mod.rs` | 修改（−1 +1 字段） | 删 `enabled`、加 `facts: &'a ElementFacts` |
| `ElementFacts` | `.../drift/fact.rs` | **新增** | `with_code`（FQN 集）+ `unresolved`（FQN → 成因清单 `file：message`）+ 三个查询方法（`has_code` / `unresolved` / `unresolved_notes`） |
| `ToolCommand::ArchiCheck` | `.../orchestration/src/port.rs` | 修改（−1 字段） | `{ change_id: String }` |
| `ArchiCheckMode` | `.../orchestration/src/port.rs` | **删除** | 模式位退役；判定恒全仓由 port 形态自表达 |
| `ArchiCheckOutcome` | `.../orchestration/src/port.rs` | 零改动 | 五字段逐字不变 |

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | 现值 `0.7.37` | +1 patch（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |
| `ignore`（元素对数组） | `.dev-team/architecture/config.json` | 新增条目（已落） | `[{ from: string, to: string, reason: string }]` | `[]` | ① 残条按豁免处置（AC-14）：`reason` 必填、MUST NOT glob、MUST NOT 用 `exclude` 掩盖判定面 |

**零配置键变化**：`desktop-workspace-config` 的 `KNOWN_KEYS` 与 schema 镜像零变化（架构域 `config.json` 两键语义不变，本变更只改键内的条目）。

---

## 数据模型 (Data Model)

### 判据档位表（语义锚：`principle × 元素事实`）

| 原则 | 契约判据（`ArchiApiFindingKind`） | 漂移判据（`ArchiDriftKind`） | 元素有代码 | 元素无代码 |
|---|---|---|---|---|
| P1 结构 / 自相矛盾 | `apiShadowing` / `apiRefMissing` / `apiNestedCrossCrate` / `apiConstructorDeclared` / `apiUnexpected` | —（结构诊断九类另计，`structuralErrors`） | `error` | `error` |
| P2 有实现无声明 | `apiUndeclared` | `undeclaredDependency` / `undeclaredApi` / `ambiguousOwner` | `warn` | `warn` |
| P3 声明有、实现无 | `apiMissing` / `apiSignatureMismatch` | `unfulfilledDeclaration` / `unusedDeclaration` | **`error`** | `warn`（未激活） |
| P4 声明有、资产无 | `docMissing` / `schemaMissing` | `pathNotFound` | `warn` | `warn` |
| 判不了 | `apiEntryMissing` | `noPath`（恒 warn，声明不完整） | `warn` | `warn` |

- **两条降级叠加在 P3 之上**（两者都只降不升）：引用方文件命中 `scan.unresolved[]` ⇒ `warn`「不可判」；漂移侧引入方零跨元素 import 事实 ⇒ `warn`「依赖事实取不到」。
- **档位不读 `gate`**：把任一元素 `gate` 从 `off` 改 `strict`，报告逐字不变（AC-1 的反证形态）。
- **`gate` 仍是报告字段**（`ArchiDriftEntry.gate` / `model.byGate`），但零定级语义，注释标明随 `archi-model-field-shrink` 退役。

### 报告结构 `version 4`（全仓唯一形态）

```jsonc
{
  "version": 4,                       // 3 → 4：observations 移除（字段面净删除）
  "timestamp": "…", "root": "…", "change": "…|null",
  "modelHash": "sha256:…",
  "model": { "elements": 54, "relations": 127,
             "byGate": { "strict": 0, "warn": 0, "off": 54 },   // 事实投影、零定级语义
             "structuralErrors": [], "warnings": [] },
  "scan":  { "scannedFiles": 432, "excluded": [], "unmatchedFiles": [],
             "matched": [], "unresolved": [] },                  // 删 mode / changedFiles；本仓实测 432 可扫 / 361 排除 / 2 真无主
  "errors":   [],   // P1 与 P3 的 Err 档（含 ① 家族）
  "warnings": [],   // P2 / P4 / 判不了 / noPath
  "suppressed": [], // 豁免留痕（config | inline）
  "apiFindings": [],// 契约判据（十一值，八分组）；档位只进 status / passed，不进线面
  "status": "clean" // clean | errors | warnings | noChanges | skipped
}
```

- **没有 `mode` / `base` / `changedFiles`**：模式轴退役的三个投影同时离场。
- **`status` 推导一条链**：`skipped`（无模型，早退）→ `errors`（`structuralErrors` 非空 ∨ `errors[]` 非空 ∨ `apiFindings` 含 `error` 档）→ `noChanges`（`scannedFiles == 0`）→ `warnings`（`warnings[]` 非空 ∨ `apiFindings` 非空）→ `clean`；按此序 `status == errors ⟺ passed == false` 恒成立。
- **`apiFindings` 的档位不落线**：契约面板 / 画布只读 `kind` / `category` / `element` / `target` / `message` / `occurrences`；档位是 `status` 与 `passed` 的入参，前端不区分。
- **幂等**：同一 root 连跑两次，报告除 `timestamp` 外逐字段相同（`modelHash` 因模型零字节改动而在变更前后相同）。

### 判定入参与事实流

```
check(root, change, cancel)
  ├─ 读模型（graph_view）→ known FQN 集 + 元素表
  ├─ 读看护配置（ignore / exclude）
  ├─ scan{files: None, exclude, elements, cancel} → ScanOutcome{ report, edges, findings }
  ├─ ElementFacts::build(root, elements, &report.unresolved)   ← 元素事实（唯一构建点）
  ├─ ② 对账（全元素，恒 warn）→ ④ path（恒 warn）→ ① 家族（drift_severity + 三降级）
  ├─ api::findings(root, elements, &facts) → Vec<ArchiApiFinding>（构造期定 tier）
  └─ derive_status(…, has_error_tier(api_findings))
```

- **两个驱动面同源**：命令面 `archi_drift(root)`、门禁 runner、agent 工具 `archi_drift`、CLI 与收口自检全部调同一 `check`，除 `timestamp` / `change` 逐字段相同。
- **`scan` 的定向取样**（`relation_detail`）走 `files: Some(list)`——只影响扫描范围，不进报告、不参与定级。

### 持久化

- **报告**：`reports/archi/<timestamp>.json`（`ReportSlot::Archi` 单点派生，四处挂载共用），不入库、不作判红面；历史 `version 3` 报告按目录自然淘汰，消费方 MUST NOT 回放。
- **审计行**：`steps.rs` 的 `archi_check passed=…` 审计行与报告目录引用逐字不变。
- **零新增持久化面**：不新增表、不迁移数据、不改 `config.json` 的键集（只在需要豁免时增条目）。

---

## 路由 / API 设计 (Route / API Design)

| 端点 | method / 形态 | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|---|
| `archi_drift` | IPC 命令（Tauri，async + `spawn_blocking`） | 架构漂移检查的命令面 | `root: String`（**−1 参**：`mode` 退役） | `Result<ArchiDriftReport, String>`（`version = 4`、无 `mode` / `base` / `observations`） | 无（本地应用） |
| `archi_api_check` | IPC 命令 | 生成物新鲜度 | `root: String` | `Result<ArchiApiCheck, String>`（**四键**：`meta` + 三列） | 无 |
| agent 工具 `archi_drift` | 进程内工具 | 漂移读数（三 scope） | `scope: summary \| entries \| files` | JSON 投影（`mode` / `observations` / `scan.changedFiles` 三处离场） | 会话成员校验 |

**`bindings:export` 的差异类目（review 口径）**：

| # | 差异 | 归属类目 |
|---|---|---|
| 1 | `ArchiObservationKind` 类型离场 | AC-13 第 1 类 |
| 2 | `ArchiDriftKind` +2 值 | 第 2 类 |
| 3 | `ArchiApiCheck.enabled` 离场 | 第 3 类 |
| 4 | `ArchiDriftReport.observations` 离场 | 第 4 类 |
| 5 | 报告 `mode` / `base` / `changedFiles` 三键离场 | 第 5 类 |
| 6 | `ArchiDriftMode` 类型离场 + `archiDrift(root)` 命令 −1 参 + `ArchiScanReport.mode` / `changedFiles` 离场 | **第 5 类的同一模式轴投影**（见 Q-1） |

- **应生成集不变**：`INDEX.toml` / `.i.rs` / `.i.ts` 三类；`<叶段>.schema.json` 永不在应生成集。
- **零新命令、零新 DTO 类型**：`DTO_TYPES` 清单**净减 3**（`ArchiDriftObservation` / `ArchiDriftMode` / `ArchiObservationKind` 三类型离场），零新增（见 Q-1）。

---

## 依赖 (Dependencies)

### 运行时依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| `ignore`（`walk_source_files`） | `ElementFacts::build` 的遍历面（与文件树 / 扫描同源） | 复用既有，零新增 |
| `sha2` | `modelHash` / `assets_hash` | 零 |
| `time` | 报告 `timestamp` | 零 |
| `serde` / `serde_json` / `specta` | 报告与 DTO 线面 | 零（`#[serde(skip)]` 一个属性同时管住线面与类型图） |
| `foundation::layout` | 报告槽位与架构域路径 | 零 |
| **撤除的依赖用法** | `commands/archi/mod.rs` 不再用 `ProcessArchiveVcs` / `ArchiveVcsPort`（模式撤线）；`steps.rs` 的 `ArchiCheck` 臂零 vcs 引用 | 依赖边收窄，`Cargo.toml` 条目零变化 |

### 构建 / 测试依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| `cargo`（既有 workspace） | 编译 / `cargo fmt` / `cargo clippy` / 四个 crate 的测试 | 零新 crate、零 `Cargo.toml` 改动 |
| `vp`（vite-plus） | 前端测试与构建 | 零 |
| 既有 `bindings:export` 命令串 | 重生成 `src/types/generated/**` | 零 |

---

## 决策留痕

| # | 决策 | 内容 | 被否方案与理由 |
|---|---|---|---|
| D-1 | **契约判据的档位承载** = `ArchiApiFinding` 的**进程内**字段 `tier`（`#[serde(skip)]`；specta 的字段解析同样认 `serde(skip)`，线面与类型图都不出线） | 构造期由 `severity(kind, element_has_code)` 一次算出；`has_error_tier` / `passed()` / `derive_status` 读它 ⇒ 三合取形状逐字保留 | ① **序列化字段**：wire 多一键 ⇒ 绑定差异变六类（违 AC-13 的五类）而前端并不需要档位；② **`passed() = status != Errors`**：等价但把三合取折进 `status`，与 gate spec「`passed` 逐字为三合取」冲突；③ **`has_error_tier(findings, facts)` 传参**：`Report::passed(&self)` 无事实可用（报告不持元素表），要改公共签名并把事实穿到 runner |
| D-2 | **档位规则单点** = 私有 `tier(principle, has_code)`；两张 `kind → principle` 映射各随自己的封闭词汇 | 契约侧 `severity`、漂移侧 `drift_severity` 都只是薄壳 | 「一个函数吃两个枚举」必须引入公共 `Principle` 类型（词汇面外溢）；「各写一张档位表」正是本变更要消灭的两人配项 |
| D-3 | **漂移侧档位靠桶物化**、契约侧靠字段物化 | `drift_severity` 的输出由装配器决定进 `errors[]` 还是 `warnings[]`（报告线面已有两桶）；契约判据只有 `apiFindings` 一个槽，故须进程内字段 | 把契约判据塞进 `errors/warnings`：违「`apiFindings` MUST NOT 与两桶混装」；给漂移条目也加 `tier` 字段：冗余（桶已表达） |
| D-4 | **元素事实批量构建、单点语义** | `ElementFacts::build`（一次遍历 + 一次归属索引）是批量形态；`element_has_code` 是它的单元素包装（spec 钉死的名字与签名） | 逐元素调 `element_has_code`：48 次全仓遍历（p95 预算 3 s 内不可接受）；用 `matched[]` 反推：含排除、非代码存在性的权威（spec 明令禁止） |
| D-5 | **scan 的定向取样改「可选文件白名单」** | `ScanInput.files: Option<&[String]>`；判定恒 `None`，`relation_detail` 传 `Some` | 删掉白名单（relation 改全仓再筛）：语义等价但把一次 UI 交互的扫描面从 from 侧放大到全仓，属无关的性能变更；保留 `ArchiDriftMode` 只给 scan 用：等于留下第二个模式轴（AC-9 要零命中） |
| D-6 | **`FIX_HINT` 单常量 + 换行切分** | 一个常量内两句各占一行，`compose_text` 按命中类别取舍后追加 | 两个常量：违 AC-18「恰一个常量、MUST NOT 拆成两个」；按 `errors` 逐条判类别：反馈文案要去分类，而分类只该看「报告里有没有这一类桶」 |
| D-7 | **两句提示的取舍判据** = 拓扑段看 `errors ∨ warnings` 非空、登记段看 `apiFindings` 非空 | 与报告桶一一对应，零类别词表、零逐条分类 | 按 `kind` 白名单判类：等于在 runner 里再建一张「哪些 kind 属拓扑」的表（第二份类别规则） |
| D-8 | **决策 prompt 的对照段与 `phase` 无关** | `write_scope_attribution_section()` 恒拼接；既有 `contract_attribution_section(phase)` 保持不变（它答「契约资产缺失归谁」，新段答「缺陷类型 → 回哪个相位」） | 按 phase 门控：AC-19 要求「两行在任一 `DecisionInput` 下恒在场」；把新段并进既有段：现有两段有粗门控、语义也不同（前者是失败清单归因，后者是写权归属） |
| D-9 | **`archi_drift` 命令撤 `mode` 与 vcs** | 判定纯函数零模式入参 + 报告无 `mode` 键 ⇒ 命令保留形参只能是一个被忽略的死参 | 保留死参：`ArchiDriftMode` 会继续出现在 bindings 与前端 hook，AC-9 的「四层零命中」不成立 |
| D-10 | **`edit/warnings.rs` 传 `severity(kind, true)`** | 写面只报两条与元素事实无关的判据（P4 `docMissing` / P1 `apiUnexpected`），任一事实值都得同一档 | 写面自建第二张档位表：违「档位单点」；删掉写面 severity 字段：`EditWarning` 线面对用户可见，属无关变更 |
| D-11 | **归属面放开与 P3 升格分两步落**（同 change 内两个提交级次序） | 先「归属面 + 事实」并跑一次全量留痕 ⇒ 按读数处置 ① 残余 ⇒ 再落 P3 升格与两段求值序 | 一次落完：R-1 的自噬风险（存量 ① 落 `errors` ⇒ initialize 的 `Terminal` 绿门与 implement 的 `FeedbackLoop` 直接红）无法在读面上定位 |
| D-12 | **承载面两半的分层依据相反**：三处工具描述归「判据面的同向投影」（口径变则描述变，旧口径必须整句离场）；骨架工具行归「可用面分层 + 自我定位句」 | 描述面只讲判据（`archi_api` 无启用前置 / `archi_drift` 归属面全量 / `archi_scaffold` 的 `bootstrap` 限定），不讲「哪个相位下发什么」；骨架只讲「全相位读四件 + 两格例外，本会话未下发者即不属本相位」 | ① 把 3×9 下发矩阵写进描述面：矩阵会有第二份副本（漂移源），且描述只能自述当前格；② 把判据口径（四原则 / 档位 / 检查点）写进骨架：违「判据与相位知识 MUST NOT 进骨架」，骨架会被误读成判定面；③ 骨架继续「读五件」平铺：proposal / implement 会话被指向未下发的 `archi_api` / `archi_generate`（本次回退的直接成因） |

---

## 提案风险的落点

| # | 风险 | 本设计的处置 |
|---|---|---|
| R-1 | 自噬：本变更的门禁拦本变更 | D-11 的两步次序；C1 的第三降级让 50 条后端 Cargo 派生边落 `warn`（`message` 点名「依赖事实取不到」）；残余 1 条前端边按 tasks 的「补声明 / 删边 / `ignore` + reason」处置（AC-15 零模型字节 ⇒ 本设计选 `ignore`） |
| R-2 | 归属面放开放出 ② Warn | ② 属 P2（恒 `warn`、不进 `passed`）；读数写进 change `reports/` 留痕（AC-14 表）；MUST NOT 为降噪把 ② 改回观察桶 |
| R-2′ | ① 对后端边实质失效 | 已接受为过渡态（spec 明记）；本设计**不**擅自改 `repo-archi-model` 的数据纪律，两条后续路径留给独立裁决 |
| R-3 | 半个模块假阳 | 检查只在 executor 完成后跑（相位表步序天然保证）；两句提示只给两条落点（回 proposal / 在本相位修），不提供放宽阀位 |
| R-4 | 「判不了」被读成「没问题」 | C4 要求三条降级的 `message` 逐条点名成因（元素 / `unresolved` 的 file+message / 「零跨元素事实」）；`unresolved` 非空本身进 `warnings`（P2 读数面） |
| R-5 | 全仓检查的性能与噪声 | D-4（一次遍历）+ 判定纯函数 + `FeedbackLoop` 文本按元素对聚合与 `MAX_REPORT_CHARS` 截断（既有）；性能锚 p95 ≤ 3 s 归测试相位 |
| R-6 | `gate` 变零语义字段的过渡态 | 报告 `gate` / `byGate` 注释标明「事实投影、零定级语义」；drift spec 明写「定级 MUST NOT 读 `gate`」；字段退役随 `archi-model-field-shrink` |
| R-7 | `apiUndeclared` 转 Warn 首日读数可能很大 | 按元素聚合成一条（`occurrences` 承载多处）；读数进 AC-14 留痕表；若 > 11 条即视为实现缺陷（每元素至多一条） |
| R-8 | 决策 prompt 的分工表述失效 | 接受（软挡的已知代价）；对照段只给两行静态措辞、不解析产物、不扩白名单 |
| R-9 | 知识骨架改写撑破体量 | C8：门限随重测值同批冻结；三条禁令逐字保留；超限压缩同段冗余而非删段 |
| R-10 | `version 4` 的消费方分叉 | 消费面只读本次调用返回的报告；`reports/archi/` 不入库、不作判红面；MUST NOT 对旧报告回放或补默认值 |
| R-11 | 硬编码断言散落 | 变更清单逐文件列锚点；实现期一轮 `cargo test -p archi -p archi-runtime -p orchestration -p workflow` 收敛（测试用例本身归测试相位） |
| R-12 | `api` 字段保留导致的两义 | `schemaMissing` 只对 `api = declared` 生效、文案写明分层；「所有元素都期望两份资产」留到 follow-up（随 `api` 退役） |
| R-13 | 承载面三处旧句「看起来正确」（删漏不会红） | D-12 的两半分工 + C8 的三处描述逐句给出替换目标；三处各配 `mount_test.rs` 描述断言、骨架配 `archi_knowledge_test.rs`；AC-20 ② 另加全仓 grep 门（`artifacts.enabled` / 「gate 全 off」/「读五件」在骨架与 14 份 md 零命中），收口归 tasks §13 |
| R-14 | 范围判据对「零 diff 行」的误伤 | 变更清单保留 `api/paths.rs`（零行为变化）等登记行，AC-16 已写明「零 diff 行需在实现期说明」——本设计在 tasks §13 的收口项里要求逐行说明，不要求制造 diff |

---

## 验收标准回应

| AC | 落点 |
|---|---|
| AC-1 四原则派生 | C3 的 `severity` / `drift_severity` / `tier`（D-2）；C4 的 ① 家族；C5 的 P3 两项；`gate` 无定级消费者（C3 注释 + R-6） |
| AC-2 元素事实的判据面 | C1（`element_has_code` 的四正两反语料由测试相位钉；函数本体零 `entry_state` / 零 cargo / 零进程） |
| AC-3 归属面放开 | C2（`Owner` 去 `gate`、`scan()` 删 `off` 分支、`matched[]` 全量）；本仓实测 **432 可扫 / 361 排除**，430 份被元素认领后 **2 份真无主**；读数留痕归 tasks 的 §2 / §11 |
| AC-4 ①/①ᵃ 三档与三降级 | C4 的档位伪码 + 三条降级 `message` 分列；语料单点归 `drift/mod_test.rs`（测试相位） |
| AC-5 `schemaMissing` 进场 | C5 的资产段 ⓐ；`api = none` 支零该条（C5 的 ⑤）；空 schema 与文件缺的可分性由「schema 在盘即跳过 ⓐ」承担 |
| AC-6 观察项退役 | C3（字段 / 类型删除、`REPORT_VERSION = 4`、`ALL` 长度 7 且旧五值序不变）；C10 的绑定与前端零命中 |
| AC-7 `status` / `passed` 单条推导 | C3 的 `has_error_tier` + `passed()`（D-1）；C4 的 `derive_status`；P4 两条只抬 `warnings`（C5 的档位表） |
| AC-8 四处挂载与零新步词 | C7（两相位 +1 步；步数合计 **32**（requirement，31 → 32）/ **26**（test-only，25 → 26），逐相位 4+2+4+2+4+3+2+1+1+9 与 4+2+4+2+3+2+9）+ C6（执行体零新增、`StepNode` 二十三值冻结）；AC-8 的表项计数由 `phase_table_test` 断言（测试相位） |
| AC-9 零 vcs 取数 | C6（`port` 删 `ArchiCheckMode`、`steps` 删取数、`runner` 三参）；C10（命令面去 `mode`）；C2 的 `relation.rs` 消费面（`ScanInput` 换可选白名单 ⇒ `ArchiDriftMode` 全 crate 零命中） |
| AC-10 成本与幂等 | D-4（一次遍历）+ C3 的幂等口径（报告除 `timestamp` 外相同）；本仓 **432 可扫文件**、装置夹具 1000 文件 / 300 元素；p95 测点归测试相位 |
| AC-11 写权分工（软挡） | C8 的三份 md（拓扑 / 登记两段 handoff、两条禁令、契约资产清单、`code-analyze` 执行前提、其余 11 份零变化） |
| AC-12 矩阵与知识骨架 | C8（`(proposal, executor)` 六名、写工具对拍集不变、骨架五段与重测锚） |
| AC-13 前端与绑定 | C10（`drift-marks.ts` 两段同读、`use-archi-drift` 去参、`contract-panel` 零 `enabled`、`bindings:export` 幂等与差异类目）+ D-1（档位不落线） |
| AC-14 存量债留痕与门禁可绿 | D-11 的两步次序 + tasks 的 §2 / §11（全量留痕表、① 残余处置、`status = warnings` / `passed = true` 收口） |
| AC-15 零数据与零契约漂移 | 模型面零 delta（本设计不调 `archi_element` / `archi_relation`）；C5 的零改动面（`paths.rs` / `schema.rs` / `emit/**` / `common.json`）；生成物重跑零字节 |
| AC-16 改动集与版本 | 变更清单（含 † 补遗）+ 配置表的 `version` 行；`src-tauri/Cargo.toml` 与基线 spec 列入零改动面 |
| AC-17 spec delta 形态 | 归 proposal / spec 相位（本设计不改 `specs/`） |
| AC-18 两句处置提示 | C6（`FIX_HINT` 单常量 + 取舍判据 D-6 / D-7；walker 只透传） |
| AC-19 决策 prompt 两行对照 | C9（恒在场、`DecisionInput` 零字段增删、白名单零变化） |
| AC-20 承载面收口（工具描述 + 知识骨架「两格例外」） | C8 的两半：三处描述（`mount.rs` 的 `archi_api_definition` / `archi_drift_definition` / `archi_scaffold_definition`，D-12）+ 骨架工具行按可用面分层（读四件 + 写两件 + 两格例外 + 自我定位句）+ `archi_knowledge.rs` 模块 doc 改面；断言面归「测试文件（承载面断言，仅登记）」表，全仓 grep 门归 tasks §13；③ 的「承载面 diff 只出现在五处」由「零改动面 + 例外三格」共同保证 |

---

## 待决问题 (Open Questions)

| # | 问题 | 现状与建议 |
|---|---|---|
| Q-1 | AC-13 说绑定差异「恰为五类」，但模式轴退线还带来第 6 组机械差异：`ArchiDriftMode` 类型离场、`archiDrift` 命令 −1 参、`ArchiScanReport.mode` / `changedFiles` 离场；同理 `DTO_TYPES` 无法「零增删」（三类型离场：`ArchiDriftObservation` / `ArchiDriftMode` / `ArchiObservationKind`，长度 −3） | 本设计把第 6 组归为「第 5 类的同一模式轴投影」（D-9）。**已核对**：`bindings.ts` 的 `archiDrift(root)` 已去参、`ArchiDriftMode` / `ArchiObservationKind` 零命中、`ArchiScanReport` / `ArchiDriftReport` 的 `mode` / `changedFiles` / `base` / `observations` 零键。**建议**归档前在 `desktop-archi-drift` / `desktop-archi-contract-panel` 的 delta 里补一句口径，否则下一轮会把它当「多出来的差异」重挖 |
| Q-2 | 金样语料 `DRIFT_CASES` 的「登记面零改动」与事实冲突：`DriftExpectation` 自带 `mode` / `changed` / `changed_files` / `observations` 四字段，且 `undeclared-three-gates` 的期望（`off` 元素进 `unmatched`、`strict` 产 `errors`）正是本变更要取代的行为 | **已由测试相位裁决并落地**：`DriftExpectation` 的 `mode` / `changed` / `changed_files` 三字段离场（`mode` 退化为纯文件名标签 `variant`），`observations` 只作「按 `kind` 从 `errors[]` ∪ `warnings[]` 合并取数」的**期望列**保留（不是报告字段）；逐 case 期望按 `version 4` 重写，case 目录数与语料目录不变。设计的建议与实际落地的唯一差异（`observations` 期望列保留）记于此 |
| Q-3 | `ArchiApiFinding.tier` 是「进程内派生态、不落线」（D-1）——报告从磁盘反序列化后该字段回落 `Warn` | 唯一 `passed()` 调用点在 `infra/archi/src/runner.rs`，且紧跟 `check()` 之后（内存态），结构性不受影响；前端不读档位。**建议**在 `drift/report.rs` 的字段注释与 `desktop-archi-api-check` 的 Module Contract 增量里写明「档位只在组装态有效，MUST NOT 从落盘报告重算」 |
| Q-4 | 提案「变更范围 - 实现文件」漏列 9 个机械随动文件（`dto.rs` / `lib.rs` / `edit/warnings.rs` / `archi_tool.rs` / `preclose.rs` / `archi_drift_view.rs` / `use-archi-drift.ts` / `architecture-panel.tsx` / `relation.rs`）+ `commands/archi/mod.rs` 的 `archi_drift` 去参未描述 | **已裁决（2026-12-02 回退重发）**：提案已采纳该 9 项、`sdk/mount.rs` + `mount_test.rs` 与 21 个测试文件，并把「不要修改 `edit/**`」改成「例外三格」，AC-16 的 `git status ⊆` 判据改以提案四张表为唯一来源。本设计据此补 `mount.rs` / `mount_test.rs` 两行（变更清单）与 C8 的承载面两半 |
| Q-5 | `Desktop.Views.Changes.Agent → Desktop.Components.Ui` 这条 ① 的处置：唯一引用点是 `change-chat-panel.test.tsx`（测试文件），但 AC-15 要求六个 `NN-*.toml` 逐字节不变 ⇒ 「删边」不可用 | **已落**：`config.json` 的 `ignore` 追加该元素对 + reason「该元素对仅测试文件引用（本仓测试文件跨元素引用不产生违例），非架构依赖」（与设计建议逐字一致），读数 `suppressed = 1`、`via = config` 留痕；若后续允许改模型，删边是更干净的正解 |
| Q-6 | `relation_detail` 的定向取样保留白名单（D-5），意味着 `scan` 仍有「不是全仓」的调用形态——与「检查恒全仓」的措辞容易被读成冲突 | 本设计在 C2 明确：白名单是**扫描范围参数**，不进报告、不参与定级、不由 vcs 派生。**建议**在 `desktop-archi-drift` 的 delta 里补一句「观察根与扫描范围：判定面恒全仓；按需事实取样（`archi_relation`）可给文件白名单」 |

---

## 边界

- **测试与语料不在本设计的产出面**（唯一例外：上行「测试文件（承载面断言，仅登记）」表的两行——它们的断言对象是 prose，须与正文同批换面）：`drift/{report,mod,fact}_test.rs`、`api/check_test.rs`、`api/mod_test.rs`、`phase_table_test.rs`、`{port,steps,walker,prompt}_test.rs`、`runner_test.rs`、`compose_test.rs`、`bindings/mod_test.rs`、`tests/{golden_test,perf}.rs` + `tests/corpus/**`、前端 `*.test.ts(x)` 的改动登记以 `proposal.md` 的「测试文件」表为准（本轮回退已把那 21 个文件补入该表），由测试相位承接（含 Q-2 的裁决）。
- **零改动面**（出现 diff 即误改）：`.../archi/src/model.rs`、`parse/**`、`api/schema.rs` 的九道写闸、`api/common.json`、`api/extract/**`、`api/paths.rs` 的行为、**排除规则**（`scan/exclude.rs` 的默认 13 条 + `drift/config.rs` 的 `config.exclude` 追加与豁免两层）、`.../crates/infra/archi/src/report.rs`、`orchestration/src/state.rs`、`workflow/src/state.rs`、`.../crates/infra/agent/src/sdk/mount.rs` 的**兄弟描述函数 / 工具名常量 / 参数 schema / `build_registry` 项数**、六个 `NN-*.toml`、13 份 `<叶段>.schema.json`、全部 `.i.*` / `INDEX.toml`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`openspec/specs/**`、其余 11 份角色 md。
- **例外三格**（AC-16 ② 的「两格例外」原文，逐格限定到文件级；超出即误改）：`edit/**` 只允许 `edit/warnings.rs`（+ `warnings_test.rs`）；`scan/**` 只允许归属面（`scan/mod.rs` / `scan/owner.rs` + 两个测试），`scan/exclude.rs` 与 `drift/config.rs` 的排除规则零 diff；`api/emit/**` 只允许 `api/emit/mod_test.rs`（渲染规则本体零 diff）。
