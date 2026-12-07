# 设计: archi-module-fuzzy-fallback

> **变更**: `archi-module-fuzzy-fallback`（`archi_module` 的「元素不存在」从一句承诺变成可执行判据：段序列归一 → 五档可命名判据 → 确定性序 → 上限 3 → 摘要预算 60）
> **输入**: 本目录 `proposal.md`（定稿，失败面判据轮）、`explore.md`（§需求与靶子 / §关键发现 1–3 / §算法实验 A–C / §设计的硬边界 / §已裁决）、`specs/desktop-archi-agent/spec.md`（MODIFIED ×1 + 5 条新 scenario）、结构先例 `archive/2026-12-06-relation-types-and-line-semantics/{design,tasks}.md`
> **性质**: **失败面判据轮**——新增一个纯计算面（`archi::suggest`）+ 换掉一处 `Err` 文案分支。候选只进 `Err: String`：零 DTO / 零 `specta::Type` / 零 IPC / 零绑定 / 零工具参数面 / 零描述面 / 零注入矩阵 / 零判据新 kind / 零拓扑 / 零登记。另三处「元素不存在」（`relation.rs` / `api::bootstrap` / 写面反馈）**逐字不变**，本轮 MUST NOT 顺手接线。
> **本稿修订（回溯销账：接口面自相矛盾）**：候选面收窄为 **crate 内面**——`near` / `block` / `Candidate` / `MAX_CANDIDATES` / `SUMMARY_BUDGET` 一律 `pub(crate)`（与 `dto::load` / `dto::to_element` / `dto::Loaded` 同款写法），模块声明仍为 `pub mod suggest;`（与 `search` 同址同形）。⇒ 本变更 **零新增 external 导出**，故「公共函数 / API」与「类型定义」两表 **零新增 / 零修改条目**，与手写真相 `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`$defs {}` + op `is_identifier` / `is_fqn`）**一致**。`dto::module_detail` 的 `Err` 文案变化是**运行时行为**（签名 / 导出名 / 返回类型逐字不变）⇒ 契约面零写入、行为变化另记（见「行为变化记录」与 D-13）。原稿的「接口面留白 / 无可用契约」措辞**作废**：`Archi.schema.json` 在盘且有两条 op，事实不是留白，而是「本变更无导出可写」。
> **本稿修订 2（回溯销账：D4 登记类缺陷）**：① `lib.rs` 的 `#[cfg(test)] mod suggest_test;` 是**编译面**——`pnpm check` 实跑的 `clippy --all-targets` 会解析并编译测试目标，缺 `suggest_test.rs` 即 E0583，实现相位收不了口。故把 `suggest_test.rs` 的**空模块壳**（仅头注释、零 `#[test]`）登记进「新增文件」并要求与挂载行**同批**建出（先例 `archive/2026-10-26-desktop-build-mode-split/tasks.md:7`，D-15）；用例内容仍归测试相位。② 落笔次序的硬约束由「`pub mod suggest;` 必须先于两者」改为「`suggest.rs` 与 `pub mod suggest;` **同批**（文件须先于声明），两者都在 `dto.rs` 换面之前」——原表述与 `tasks.md` §1→§2 的批次相反，且「声明先于文件」本身不可能。
> **起手读数**（本 worktree 实测）：`archi_drift` = `status: warnings` / `passed: true` / `modelHash: sha256:6ed97b4e…652a4662` / 元素 **54** / 关系 **142** / `byGate.off = 54` / `structuralErrors = []` / `errors = 0` / `warnings = 27`（全 `undeclaredDependency`）/ `suppressed = 1` / `apiFindings.total = 94`（`apiEntryMissing 29` + `apiUndeclared 9` + `docMissing 29` + `schemaMissing 27`，全 `warn`）/ `scan = { scannedFiles: 439, matched: 48, unmatched: 2, unresolved: 9 }`。`archi_api check`：`mismatched = []` / `orphaned = []` / `missing = []`（工作树里 `crates/core/orchestration/src/lib.i.rs` 是**未跟踪的存量生成物**，不属本变更；本变更 **MUST NOT** 调 `archi_generate`）。基线测试 `reports/baseline/summary.json` = 11784 pass / 0 fail。
> **落地后读数预测**：拓扑 / 关系 / `gate` / `structuralErrors` / `warnings` / `suppressed` / `apiFindings.total` / **`apiFindings` 的逐条 `target` 清单** 全部**逐字不变**（`Candidate` 是 `pub(crate)` ⇒ 不进 external 导出集 ⇒ 既有那条 `Backend.Core.Archi` 的 `apiUndeclared` 名字清单**零变化**）；`modelHash` 也逐字不变（模块文档两处初稿已在工作树，本变更不再改文档、不改模型）。
> **契约资产实况**: 模块文档已在本工作树按本变更补两处（`git status` 一个 `M`）——`.dev-team/architecture/models/Backend/Core/Archi.md` 的「面地图」加 `候选兜底 | suggest.rs | 未知 FQN 的近似候选：段序列五档判据 + 确定性序 + 上限；纯计算、零索引、零读盘`、「不变量」加 `候选是提示，不是解析` 一条（覆盖「只差写法也仍 Err」/「不按可命名档位打分」/「零候选退回原文案」/「模糊列举归检索面」四层）。接口定义与生成物**零写入**（见「契约资产」子表与 D-8 / D-13）。本相位只复核文档、不重复改文。
> **落笔顺序**: 候选面单点（`suggest.rs`：归一化 → 五档 → 排序 → 上限 → 行渲染 → 两常量）→ crate 根接线（`lib.rs` 三行 + `suggest_test.rs` 空模块壳）→ 未命中分支换面（`dto.rs`）→ 版本 patch → 架构写面复核 → 收口销账。硬约束：`suggest.rs` 与 `lib.rs` 的 `pub mod suggest;` **同批**（文件须先于声明：先建 `suggest.rs`、同批落声明，否则 `crate::suggest` 解析不到），且两者都在 `dto.rs` 换面**之前**（后者的未命中分支调前者）；`dto.rs` 的换面与 `suggest.rs` 的两形态契约**同批**（错开一步就会留下「候选面已会算、文案还没用」或反向的半态，而两者都不编译或都不生效）。
> **下游需随本稿重取**: `test-design.md` 现存稿把「`design.md` 的公共 API 两表」当作测试面来源之一——本稿两表**零行**（面已收窄为 crate 内面），故该稿的「待测功能 / 用例」须按本稿 C1 / C2 的 crate 内面签名 + spec delta 的判据条重取（交接项见 `tasks.md` §6）。

---

## 架构组件 (Architecture Components)

### C1 · 候选判据单点：段序列归一 + 五档（新文件 `crates/core/archi/src/suggest.rs`）

- **职责**：回答「这个敲错的 FQN 最接近哪几个已声明元素」——**判据与排序的唯一落点**。入参是已装载的内存模型，纯计算、零读盘、零索引、零跨调用缓存；候选只出 FQN 与一行摘要，**不出档号**（档号是内部排序键，不是呈现面）。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/suggest.rs`（新增）。
- **可见性**：**crate 内面**——`near` 为 `pub(crate) fn`，其余实现私有。唯一的消费者是同 crate 的 `dto::module_detail`；`pub(crate)` 是本 crate 既有的「内面」写法（`dto::load` / `dto::to_element` / `dto::Loaded` / `dto::diagnostics_error` 四处先例），故候选面**零 external 导出**，不进 `.schema.json`（导出名的唯一持有者），不扩 `apiUndeclared`（D-8 / D-14）。
- **依赖**：`crate::model::{Element, Model}`（既有 AST；`Model::element` 之外不需要第二份查找）；`std` 的 `char::is_alphanumeric` / `str::to_ascii_lowercase` / `Vec::sort_by`。**零新 crate 依赖**，零 `foundation`、零 `graph`、零 `dto`（反向依赖会立刻制造一次循环：`dto` 要调它）。
- **技术**：
  - **段序列归一**（`segments(raw: &str) -> Vec<String>`，私有）：按 `!char::is_alphanumeric` 切块 → 每块 `to_ascii_lowercase` → 丢弃空块。**不拆驼峰**（`ArchiRuntime` 是一段）——这是与 `search.rs::tokenize` 的关键分歧，后者为「发现」把驼峰拆成 `archi` / `runtime`，这里若同款拆，档 2 / 3 的「末段」概念就失去载体。
  - **五档判据**（`tier(query: &[String], candidate: &[String]) -> Option<u8>`，私有）逐档独立判定、互不短路，返回**最低**档号：
    | 档 | 判据（`q` = 查询段序列，`c` = 候选段序列） | 典型形态 |
    |---|---|---|
    | 0 | `q == c` | 只差写法（`backend.core.archi` / `Backend/Infra/ArchiRuntime` / 尾分隔符） |
    | 1 | `q` 是 `c` 的子序列（逐段严格相等，不需要连续） | 漏层（`Backend.Archi` ⊂ `Backend.Core.Archi`） |
    | 2 | `q.len() == c.len()` ∧ `q[..n-1] == c[..n-1]` ∧ `c[n-1]` 以 `q[n-1]` 为**真前缀** | 没打完（`Backend.Inf` → `Backend.Infra`） |
    | 3 | 段数相等 ∧ 前缀段全等 ∧ `Damerau(q[n-1], c[n-1]) ≤ 1` | 拼写（`Dialog` → `Dailog`、`Backend.Infa` → `Backend.Infra`） |
    | 4 | `q.len() == 1` ∧（`q[0] == c[n-1]` ∨ `Damerau(q[0], c[n-1]) ≤ 1`） | 单段记得尾巴（`ArchiRuntim` → `…ArchiRuntime`） |
  - **「前缀段」= 除末段外的所有段**（`q[..n-1]`）：这三条硬边界把 explore 里两种翻车的度量显式挡住——父容器（段少）与「漏层 + 末段精确」都进不了档 2 / 3；档 4 只接单段输入，多段输入不会退化成「跟任何末段比」。
  - **单段输入的档序**：单段**全等**由档 1 覆盖（子序列 + 多余段数），故档 4 实际只接单段**拼写**。这是 spec 的原话，也是 `Core` / `Store` / `Agent` 在真实语料里「各自正确」的原因。
  - **Damerau ≤ 1 的有界判定**（`within_one_edit(a: &str, b: &str) -> bool`，私有）：语义即「Damerau 距离 ≤ 1」，实现按两种长度形态分治——等长时「逐位不等数为 1」或「不等数为 2 且两处相邻且互换后相等」；长度差 1 时「短串能否通过一次插入对齐长串」。**MUST NOT 用普通 Levenshtein**（`Dialog → Dailog` 会被判 2 而漏掉档 3），也 **MUST NOT** 引入第三方距离 crate（有界判定已足够表达「≤ 1」，全量 DP 在这里只多算不多少）。
  - **退化守卫**：归一后 `q` 为空（`element = ""` / 纯分隔符）⇒ **零候选**。空序列在数学上是任何序列的子序列，不设这道门会让空输入命中全表并占满 3 条预算——见 D-6 与 Q-2。
  - **排序与上限**（`near` 内）：键 = `(档号, 档 1 的多余段数, FQN 字典序)`，其中「多余段数」只对档 1 有意义（`c.len() - q.len()`），其余档恒 0（否则等于给档 0 / 2 / 3 / 4 编造一个 spec 没有的次键）；排序后 `truncate(MAX_CANDIDATES)`。同一元素在 `model.elements` 里只出现一次 ⇒ 天然「多档只出一次、取最低档」。FQN 比较用 `String::cmp`（字节序；模型 FQN 全 ASCII，故等于人读字典序）——确定性、不依赖 `HashMap` 迭代序。
- **签名（crate 内面，不进契约面）**：`pub(crate) fn near(model: &Model, query: &str) -> Vec<Candidate>`。
- **边界**：不认识模型结构诊断（装载期已停摆，`dto` 在调它之前就 `Err` 了）；不认识入口三态、`path`、`gate`；不读盘；不写日志；不持有任何缓存或 `static`。

### C2 · 候选行渲染与两个上限常量（同一文件，能力分面）

- **职责**：把候选项表渲染成「缩进 + FQN + 摘要」的多行块，并持有本变更的两个数字（条数 / 摘要预算）。**行形与预算的唯一落点**——`dto` 里出现 `  ` / `——` / `60` / `3` 任一形态即违约（第二份实现）。
- **文件**：同上 `suggest.rs`。
- **依赖**：零。
- **技术**：
  - `pub(crate) struct Candidate { pub(crate) fqn: String, pub(crate) summary: Option<String> }`：进程内类型，`#[derive(Debug, Clone, PartialEq, Eq)]`，**零 serde、零 `specta::Type`、不进 DTO**（进了就要跑 `bindings:export`，等于把一次文案改动放大成一次生成物轮）；`pub(crate)` 与结构体同窄（`dto::Loaded` 的字段同款）。
  - `pub(crate) const MAX_CANDIDATES: usize = 3;`、`pub(crate) const SUMMARY_BUDGET: usize = 60;`：**常量单点**。测试以常量锚定（改预算不改测试逻辑），调用方 MUST NOT 写字面量。
  - `pub(crate) fn block(candidates: &[Candidate]) -> String`：逐条渲染 `  <FQN> —— <summary>`（两空格缩进；`——` 是两个 U+2014 加两侧各一个空格，与 proposal / spec 的逐字形态一致），`\n` 连接；**输入为空 ⇒ 空串**（调用方零追加句，不产出 `近似候选：` 空段）。`summary` 为 `None`、或 `trim()` 后为空 ⇒ 只出 `  <FQN>`（零 `——`、零占位符）。超预算摘要按 `chars()` 截到 `SUMMARY_BUDGET - 1` 再补 `…`（**按字符计、不按字节切**——`…` 是 3 字节，按字节切会切出乱码）。
  - 摘要取原文 `trim()` 后渲染（模型侧 `summary` 允许首尾空白，行形不因此出现双空格）。
- **边界**：不判定「哪些候选」（那是 C1）；不改写摘要内容（**不做**换行归一 / 不做 markdown 转义——见 Q-3）；不截断 FQN（模型 FQN 最长 41 字符，且截断会让候选不可复制重调）。

### C3 · 未命中分支换面：`dto::module_detail`（`dto.rs` 改）

- **职责**：把「元素不存在」拼成**两形态**——有候选 = 四段多行；零候选 = 单行**逐字等于本变更前的文案**。本层**只拼句**：零距离计算、零候选行拼接、零上限数字。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`。
- **依赖**：`crate::suggest::{near, block}`（C1 / C2）、既有 `load`（`:928`）、既有 `Model`。
- **技术**：
  - 导入行 `use crate::{diff, search};` → `use crate::{diff, search, suggest};`；`use crate::model::{Diagnostic, Element, Relation};` → 补 `Model`（私有 helper 的形参类型）。
  - 新增**私有** helper（`dto.rs` 内、紧邻 `module_detail`）：

    ```rust
    fn missing_element_error(model: &Model, query: &str) -> String {
        let candidates = suggest::near(model, query);
        let total = model.elements.len();
        if candidates.is_empty() {
            format!("元素不存在：{query}（模型共 {total} 个元素；省略 element 参数可看全部元素薄概览）")
        } else {
            format!(
                "元素不存在：{query}（模型共 {total} 个元素）\n近似候选：\n{}\n省略 element 参数可看全部元素薄概览",
                suggest::block(&candidates),
            )
        }
    }
    ```

  - `module_detail`（`:1064`）的 `ok_or_else` 分支（`:1069`–`:1074`，文案在 `:1071`）改为 `missing_element_error(loaded.graph.model(), fqn)`；**命中路径（详情投影）与结构诊断分支逐字不变**（前者是 `load` 之后的主干，后者在 `:1066`–`:1068` 先返回 `diagnostics_error`）。
  - `module_detail` 的 doc（`:1062`–`:1063`）由「元素缺席 → `Err`（附元素总数提示）」改为「元素缺席 → `Err`（附近似候选，零候选时附元素总数提示）」。
  - 首行**回显入参原文**（`query`，不是归一后的段序列）：agent 才能逐字对照自己敲的是什么；也满足「零隐式改写 `element`」。
- **边界**：不回传候选给调用方（只有 `String`）；不给候选加「已纠正 / 已解析为」标注；不改 `is_error` / 响应体 / `cap_result`（三者都在 `infra/agent`，且 `Err` 总长 ≈ 200 字符摘要 + 固定两句，远低于单结果上限）；另三处「元素不存在」（`relation.rs:33` / `api/mod.rs:542` / `edit/messages.rs:86`）**零改动**。

### C4 · crate 根接线与模块文档（`lib.rs` 三行 + `suggest_test.rs` 空模块壳 + `Archi.md` 复核）

- **职责**：让 `crate::suggest` 可解析、测试模块可挂载（挂载行与空模块壳同批，保证 `--all-targets` 编译闭合）、模块头 doc 的模块清单点到候选面；并复核本变更的**唯一**契约资产（模块文档）已在盘。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`；`packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs`（新增空模块壳，D-15）；`.dev-team/architecture/models/Backend/Core/Archi.md`（已在工作树，本相位只复核）。
- **依赖**：零。
- **技术**：
  - `pub mod suggest;` 插在 `pub mod search;`（`:49`）与 `pub mod tree;`（`:50`）之间——与检索面**同址同形**（`pub mod <面>;` 一行、零属性；本 crate 既有 12 个模块一律 `pub mod`，候选面是第 13 个、同形）。**面的窄口径落在条目上**：`suggest.rs` 内零 `pub fn` / 零 `pub struct` / 零 `pub const`（全 `pub(crate)`）⇒ 模块在盘却不产出 external 导出；**零新增 `pub use`**（候选无跨 crate 消费者，不进 crate 根出口，也不进 `#[path] mod api_gen;` 那条生成物链）。
  - `#[cfg(test)] mod suggest_test;` 插在 `mod search_test;`（`:102`）与 `mod tree_test;`（`:104`）之间——与既有测试挂载逐字同形（crate 内测试可访问 `pub(crate)` 面，零额外出口，符合「不为测试加 `export`」的仓库纪律）。**同批建出 `suggest_test.rs` 空模块壳**（仅文件头注释、零 `#[test]`、零实现）：`pnpm check` 实跑的 `cargo clippy --all-targets` 会解析并编译测试目标，挂载行在盘而没有对应文件即 E0583（先例 `archive/2026-10-26-desktop-build-mode-split/tasks.md:7`）；空壳内的用例归测试相位。
  - 模块头 doc（`:1`–`:2`）的模块清单「… / 检索 / 结构 diff / …」补「候选兜底」（与「检索」并列，不改其余措辞与五条纪律）。
  - `Archi.md`：只核对两处初稿在位（面地图「候选兜底」行、不变量「候选是提示，不是解析」条）、且文档内**零导出名**（导出名的唯一持有者是 `.schema.json`；`suggest.rs` 是文件名不是导出名，允许）。**MUST NOT** 再补第三段、**MUST NOT** 把档表抄进文档（判据在 spec 与代码，文档只讲为什么）。

---

## 变更清单 (Change Inventory)

> **覆盖口径**：本表逐行覆盖 proposal「变更范围 - 涉及模块 · `Backend.Core.Archi`」的五个触点与 AC-1–AC-9 的实现面；零改动项收在「零改动面」并各给依据。proposal 的 `### 涉及模块` 只有 `Backend.Core.Archi` 一行，与模型归属（`archi_module` 的 `path` = `./packages/desktop/src-tauri/crates/core/archi/`）**一致**，故无重分组、无静默分叉。
> **模块分组是登记层事实**：`入口` / `覆盖` 取自 `archi_module` 的 `resolvedEntry` 与 `path` 读数；`修改意图` 四值封闭，同一模块取公开面变化更强的值。
> **导出面口径（本稿修订点）**：候选面是 **crate 内面**（`pub(crate)`），`module_detail` 的导出名与签名逐字不变 ⇒ 本变更**零 external 导出**；「公共函数 / API」与「类型定义」两表因此**零新增 / 零修改条目**，接口定义（`.schema.json`）**零写入**，两侧无矛盾（D-8 / D-13）。
> **测试面口径（本稿修订 2）**：`suggest_test.rs` 的**空模块壳**与 `lib.rs` 的挂载行是**编译面**，进本表（空壳仅含头注释、零 `#[test]`，见 D-15）；用例内容（断言）归测试相位，其范围与断言面由 spec delta 的「测试增量」三行（`suggest_test.rs` / `dto_test.rs` / `lib.rs` 挂载行）持有——`dto_test.rs`（既有文件）的用例改动因此不进本表。

### 模块 Backend.Core.Archi

- **入口**：`./packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`
- **修改意图**：`新增行为`（新增一个 crate 内候选面 + 未知 FQN 的 `Err` 文案换两形态）

#### 新增文件

| 文件 | 说明 | 关联条目 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/suggest.rs` | 候选判据单点：段序列归一 → 五档判据 → 确定性序 → 上限 → 行渲染；两个上限常量；crate 内 `Candidate` 类型（全 `pub(crate)`）。纯计算、零读盘、零索引、零缓存 | C1（`near` 的判据与签名）/ C2（`block`、两常量、`Candidate`） |
| `packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs` | **空模块壳**：仅文件头注释、零 `#[test]`、零实现。`lib.rs` 的 `#[cfg(test)] mod suggest_test;` 一旦在盘，`pnpm check` 实跑的 `cargo clippy --all-targets` 即解析测试目标，缺文件报 E0583 ⇒ 与挂载行**同批**建出（先例 `archive/2026-10-26-desktop-build-mode-split/tasks.md:7`）。用例内容（五档 / 零候选 / 排序 / 预算 / 纯函数性）归测试相位填例 | C4（挂载行）；用例面见「测试面口径」与 spec delta「测试增量」 |

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/lib.rs` | `pub mod suggest;`（`search` 之后、`tree` 之前）；`#[cfg(test)] mod suggest_test;`（`search_test` 之后、`tree_test` 之前，与空模块壳**同批**）；模块头 doc 清单补「候选兜底」 | 零新增 `pub use`；五条机械纪律、`#[path = "lib.i.rs"] mod api_gen;` 与 `#[allow(unused_imports)] pub use api_gen::*;` 逐字不变 |
| `packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | 导入行补 `suggest` 与 `Model`；新增私有 `missing_element_error(model, query)`；`module_detail` 的 `ok_or_else`（`:1069`–`:1074`）改调它；`module_detail` doc 补「附近似候选」 | 命中路径（详情投影）与结构诊断分支零改动；本层零距离计算、零候选行拼接、零上限字面量。**行为变化**（`Err` 两形态）见下「行为变化记录」 |

#### 契约资产

| 资产 | 路径 | 新增/修改 | 说明 |
|---|---|---|---|
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi.md` | 修改（**已在工作树**，本相位只复核） | 面地图加「候选兜底」一行、不变量加「候选是提示，不是解析」一条；文档内零导出名（导出名的唯一持有者是接口定义） |
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **零写入** | 本变更零新增 / 零修改导出 ⇒ 无条目可写；`$defs {}` 与 op `is_identifier` / `is_fqn` 逐字不动。这是**判定结论**（D-8），不是漏登记：`git status` MUST NOT 命中 `models/**/*.schema.json` |
| 模型声明 | `.dev-team/architecture/graph/model/*.toml` | **零改动** | 54 元素 / 142 关系、`gate` 全 `off`；本相位零 `archi_element` / `archi_relation` |

#### 公共函数 / API（零新增 / 零修改）

本变更**零新增、零修改模块级导出**。候选面的三个符号与两个常量全是 **crate 内面**，签名与判据写在 C1 / C2（内部契约，不是接触面）：

- `suggest::near`：`pub(crate) fn near(model: &Model, query: &str) -> Vec<Candidate>`——有序候选表（档号 → 档 1 多余段数 → FQN 字典序），至多 `MAX_CANDIDATES` 条；零命中 / 归一后零段 ⇒ 空表。
- `suggest::block`：`pub(crate) fn block(candidates: &[Candidate]) -> String`——候选行块；空输入 ⇒ 空串。
- `dto::module_detail`：`pub fn module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String>`——**签名、导出名、返回类型逐字不变**，唯一变化是元素缺席时的 `Err` 文案（见下）。

<!-- 本表按口径整段省略：无新增 / 无修改的模块级导出条目。`near` / `block` 收窄为 `pub(crate)` 后不进 external 导出集，故 `.schema.json`（导出名 / 签名 / 类型的唯一持有者）无对应条目可写（D-8 / D-14）。 -->

#### 类型定义（零新增 / 零修改）

本变更零新增、零修改**出线类型**。`Candidate` 是 crate 内类型：`pub(crate) struct Candidate { pub(crate) fqn: String, pub(crate) summary: Option<String> }`，`#[derive(Debug, Clone, PartialEq, Eq)]`，**零 serde / 零 `specta::Type` / 不进 DTO**；`ArchiModuleDetail` / `ArchiElement` / `Model` / `Element` 的字段集与被投影形态逐字不变。

<!-- 本表按口径整段省略：无新增 / 无修改的出线类型条目；`Candidate` 的 `pub(crate)` 形状与 `MAX_CANDIDATES` / `SUMMARY_BUDGET` 两常量的纪律见 C2（crate 内面）。 -->

#### 行为变化记录（不进契约面）

`archi_module` 的未知 FQN `Err` 从单行变两形态：有候选 = 四段多行（首行回显入参原文 + 总数、`近似候选：`、候选行、末句）；零候选 = 单行**逐字等于本变更前文案**。它是**运行时文案**——`module_detail` 的导出名 / 签名 / 返回类型零变化，契约词汇（`x-function` 只写签名与调用方语义，且本模块接口定义只登记 `is_identifier` / `is_fqn`）表达不了 `Err` 文本，故接口定义零写入；文案两形态由 spec delta 的判据条与 `dto_test` 的逐字断言锚定（D-13）。

<!-- 配置：本模块零配置键（候选面只吃 `&Model` 与一个查询串），整段省略。 -->

### 无归属

| 文件 | 原因 |
|---|---|
| `packages/desktop/package.json` | 不在任何元素的覆盖范围内——`Backend` 覆盖 `./packages/desktop/src-tauri/`、`Desktop` 覆盖 `./packages/desktop/src/`，包根清单文件落在两者之外；它只承载版本纪律（`0.7.47` → `0.7.48`），无模块归属。`tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 版本行不随动 |

> 契约资产（模块文档 / 接口定义 / 模型声明）的落点按资产路径派生（`<archi_models_dir>/<分层目录…>/<叶段>.md` 与同名 `.schema.json`），不在任何元素代码 `path` 覆盖内；其**归属**由派生叶段 FQN 确定为 `Backend.Core.Archi`，故登记在该模块的「契约资产」子表，不在本段重复。

### 禁止修改文件

> 翻译口径：proposal「禁止修改模块」经 `archi_module` 的 `path`（覆盖范围）落到文件前缀；下列前缀下的**任何**文件都 MUST NOT 出现在本变更的 diff 里。括号内是关键文件（review 时逐条对照），不是白名单的穷举。

| 模块 FQN | 覆盖（翻译源） | 文件（翻译结果） | 为什么必须零 diff |
|---|---|---|---|
| `Backend.Infra.AgentRuntime` | `./packages/desktop/src-tauri/crates/infra/agent/`（82 个文件） | 该前缀下全部文件；关键：`src/sdk/archi_tool.rs`（`archi_module` 执行体只把 `dto` 的 `Err` 透传给 agent）、`src/sdk/mount.rs`（工具描述面六句 / 参数 schema / `ToolTier` / 注入矩阵）、`src/compose.rs`（工具矩阵与档位） | 候选是 `Err: String` 的内容，执行体零拼装、零判据；工具名集合、参数面、描述面、档位与注入矩阵逐字不变 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/`（10 个文件） | `src/runner.rs`（`FIX_HINT` 与门禁反馈）、`src/api_artifacts.rs`（生成物写盘单点）、`src/report.rs`、`src/lib.rs`、`Cargo.toml` | 漂移判定与门禁执行体零改动：不新增 `ArchiDriftKind`、不改 `FixScope`、不动报告形状与写盘面 |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/`（47 个文件） | 该前缀下全部文件；关键：`src/commands/archi/mod.rs`（九个 IPC 命令清单与签名）、`src/bindings/**`（绑定导出与校验） | 零 `specta::Type` ⇒ 零 DTO 变更 ⇒ 零命令、零绑定；候选不进响应体 |
| `Desktop` | `./packages/desktop/src/`（332 个文件） | 该前缀下全部文件；关键：`src/types/dto.ts`、`src/lib/ipc.ts`、`src/views/architecture/**` | 前端零触点（零 IPC、零 DTO）：候选不画、不进契约面板、不进画布 |
| `Desktop.GeneratedBindings` | `./packages/desktop/src/types/generated/` | `bindings.ts` / `bindings.zod.ts` / `bindings.zod.check.ts` | 生成物 MUST NOT 手改；本变更 MUST NOT 跑 `bindings:export`（跑不出 diff 也会动生成时间戳与 review 面） |

### 零改动面（逐条销账）

| 对象 | 依据 |
|---|---|
| `crates/core/archi/src/relation.rs` | `relation_detail` 的「元素不存在：{from}（模型共 N 个元素）」（`:33`）逐字不变——本轮只接 `archi_module` 一处（proposal §范围收口 ①、spec 的「其余三处零随动」scenario） |
| `crates/core/archi/src/api/**` | `api::bootstrap` 的「元素不存在：{element}（模型共 N 个元素）」（`mod.rs:542`）逐字不变；接口装载 / 判据 / 生成物渲染 / `entry_state` 零改动 |
| `crates/core/archi/src/edit/**` | 写面反馈（`messages.rs:86` 的判据句 + 事实段）逐字不变；`archi_element` / `archi_relation` 的 `Err` 面零改动 |
| `crates/core/archi/src/graph.rs` / `model.rs` / `parse/**` / `tree.rs` / `diff.rs` / `scan/**` / `drift/**` | 零改动：候选读的是已装载 `&Model`，不新增字段、不新增诊断、不改归属与定级 |
| `crates/core/archi/src/dto.rs` 的其余投影入口 | `graph_view` / `module_overview` / `search` / `change_summary` / 详情投影逐字不变（只换未命中的一处 `Err` 分支） |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **零写入**（零导出面变化，见「契约资产」与 D-8）；`git status` MUST NOT 命中 `models/**/*.schema.json` |
| `apiFindings`（`archi_drift` / `archi_api check`） | 94 条逐字不变：`Backend.Core.Archi` 那条 `apiUndeclared` 的 `target` 名字清单**零变化**（`Candidate` 是 `pub(crate)` ⇒ 不进 external 导出集）；`mismatched` / `orphaned` / `missing` 三列与起手读数相等 |
| `.dev-team/architecture/graph/model/*.toml` | 拓扑与登记零改动：54 元素 / 142 关系、`gate` 全 `off`；本相位 `archi_element` / `archi_relation` **零调用** |
| archi 生成物 `.i.rs` / `.i.ts` | 接口定义零变化 ⇒ 逐字节不变；本相位 **MUST NOT 调 `archi_generate`**（工作树里 `crates/core/orchestration/src/lib.i.rs` 是未跟踪的存量生成物，不属本变更） |
| `archi-knowledge.md` 与 `crates/core/workflow/src/prompts/**` | 体量锚与 14 份角色 prompt 逐字不变（候选是工具响应内的自解释文案，工具名集合与用法不变） |
| `packages/desktop/src-tauri/Cargo.toml` / `src-tauri/tauri.conf.json` | 版本纪律：crate 版本行 `0.1.0` MUST NOT 随动；`tauri.conf.json` 经 `"version": "../package.json"` 跟随、字节不变 |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | `0.7.47` → `0.7.48` | 每个 desktop 源改动 +1 patch；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 版本行 MUST NOT 随动 |

<!-- 本变更零新增配置键：`config.json` 三键（`ignore` / `exclude` / `pathRules`）零改动；两个上限是编译期常量（`MAX_CANDIDATES` / `SUMMARY_BUDGET`），MUST NOT 升格成工作区配置——候选预算是产品文案的可读性参数，不是用户可调策略。 -->

---

## 数据模型 (Data Model)

本变更**零持久化**：无新文件、无新模型字段、无新配置、无数据库表、无迁移。下面三张表描述的是运行期的「内存形态 + 文案形态」——它们是本变更唯一的事实来源。

### 段序列与五档判据

| 层 | 形态 | 归一化 / 比较口径 |
|---|---|---|
| 查询串 | 入参 `element` 原文 | **原样回显**（不改写、不改大小写、不剥尾分隔符）；仅用于比较时归一段序列 |
| 段序列 | `Vec<String>` | 按「非字母数字」切块 → ASCII 小写 → 丢空块；**不拆驼峰**（`ArchiRuntime` 是一段） |
| 候选元素 | 模型 `elements[*].fqn` 原文 | 同一归一函数（与查询串**同源**，禁第二份） |
| 档号 | `u8`（0–4） | 逐档独立判定、取最低档；同元素只出一次 |
| 二次键 | 档 1 的多余段数（`c.len() - q.len()`），其余档恒 0 | 只在档 1 内生效（spec 的三键序） |
| 三次键 | FQN 原文 `String::cmp` | 确定性、不依赖哈希序 |

### 候选项与确定性序

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `fqn` | `String` | 是 | 模型元素 FQN 原文（可复制重调；**不截断**） |
| `summary` | `Option<String>` | 否 | 模型一行摘要原文；渲染时 `trim()`；`None` / 空白 ⇒ 候选行只出 FQN |

`Candidate` 是 **crate 内类型**（`pub(crate)`，零 serde / 零 `specta::Type`）；确定性三条：① 键序固定（档号 → 档 1 多余段数 → FQN 字节序）⇒ 同输入同输出；② 零缓存 / 零索引 / 零 `static` ⇒ 连续两次调用逐字相等；③ 候选来源只有 `model.elements`（单一事实源），不读盘、不读文档、不读 schema。

### 文案两形态（逐字）

| 形态 | 触发 | 逐字内容（`\n` = 真实换行） |
|---|---|---|
| 四段多行 | `near` 非空 | `元素不存在：{fqn}（模型共 {n} 个元素）`<br>`\n` + `近似候选：`<br>`\n` + `block` 的每条候选行（`  <FQN> —— <summary>` 或 `  <FQN>`）<br>`\n` + `省略 element 参数可看全部元素薄概览` |
| 单行 | `near` 空（含归一后零段） | `元素不存在：{fqn}（模型共 {n} 个元素；省略 element 参数可看全部元素薄概览）` |

两形态共同点：`is_error` 恒为真、响应体恒为空、`element` 入参零改写、文案内零「已纠正 / 已解析为 / 已替换为」。

---

## 路由 / API 设计 (Route / API Design)

### agent 工具响应面（九 IPC 命令不变，零新增）

| 项 | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|
| `archi_module`（未知元素） | 本变更唯一换面的工具响应：`Err: String` 两形态；执行体零改动（`infra/agent` 只透传） | `element: string`（单字段，参数面逐字不变） | 四段多行（有候选）/ 单行逐字（零候选）；`is_error = true`、响应体空 | 本地工具面，零鉴权 |
| `archi_module`（其余） | 命中路径的三份资产、薄概览、结构诊断、`resolvedEntry` / `fileHash` / `hasPath` | 同上 | 逐字不变 | — |
| 其余七支 archi 工具 | `archi_search` / `archi_scaffold` / `archi_element` / `archi_relation` / `archi_api` / `archi_drift` / `archi_generate` | — | 逐字不变（含 `archi_relation` / `archi_api` bootstrap / 写面反馈的三处「元素不存在」） | — |
| IPC 命令面 | 九条命令（`archi_module` 在内）的清单、签名与出参 | `root: string` / … | 零变化：零 `specta::Type` ⇒ 零 DTO / 零绑定 | 本地 IPC |

> 纯失败面改动：不新增端点、不新增参数、不改描述面（`mount.rs` 六句逐字不动）、不改工具档位与注入矩阵。候选面本身是 crate 内面，不是 HTTP / IPC / 工具的接触面。

---

## 依赖 (Dependencies)

### 运行时依赖

- **零新增 crate 依赖**：`suggest.rs` 只用 `std`（`char::is_alphanumeric` / `to_ascii_lowercase` / `Vec::sort_by` / `chars()`）。**刻意不引入** 距离计算 crate（`strsim` 一类）：需要表达的只有「Damerau ≤ 1」，有界判定十几行即可，多一个依赖换不来判据。
- **既有依赖用途不变**：`serde` / `specta`（投影与绑定，本变更零射程）、`::toml` / `toml_edit`（模型解析与写面，零射程）。
- **零新增 npm 依赖**：前端零触点。

### 构建 / 测试依赖

- **零新增 dev-dependency**：Rust 侧沿用既有 `TempDir` RAII 夹具（`dto_test` 的未知 FQN 两形态、`suggest_test` 的内存 `Model` 构造）与 nextest；前端零射程。
- **本变更不跑生成步骤**：`bindings:export`（零 DTO）与 `archi_generate`（零接口定义变化）都 MUST NOT 执行——两者都会把「零 diff」变成「需要 review 的 diff」。
- **编译闭合由桌面端静态检查承接**（`cargo fmt` / `clippy` / `nextest`），实现相位不重复执行；其中 `clippy --all-targets` 会解析测试目标 ⇒ `suggest_test.rs` 空模块壳与挂载行必须同批在盘（D-15），否则 E0583 让门禁首轮即红。

---

## 决策留痕

- **D-1 · 判据与行渲染同属 `suggest`，`dto` 只拼句**：候选算法与候选行渲染放同一个文件，是因为「行形 / 缩进 / 预算」是判据的呈现面——一旦分家，`dto` 就会顺手自己拼一行，第二份实现从此开始。`dto` 的边界收在「首行 + 末句 + 零候选回退」三件事，且**必须能从签名上看出来**（它拿到的只有 `Vec<Candidate>`，看不见档号与距离）。
- **D-2 · 档号不进呈现面**：`Candidate` 只有 `fqn` + `summary`。档号进类型会让「候选行」有机会标出「档 3 · 拼写」一类注解，而 spec 明写候选只是提示、MUST NOT 标注已纠正；档号是排序键，留在 `near` 内部。
- **D-3 · 排序次键只对档 1 生效**：spec 的三键序是「档号 → **档 1 内**多余段数 → FQN 字典序」。给其余档补一个次键（例如「末段长度差」）就是发明判据；实现里用 `if tier == 1 { extra } else { 0 }`，让这条边界在代码里可见。
- **D-4 · Damerau 用有界判定，不用全量 DP**：需要的语义只有「≤ 1」。等长分两型（单处替换 / 单处相邻换位）、长度差 1 一型（单处增删），三种形态穷尽且互斥；全量 DP 会引入一个「编辑距离常量」供后来者调，反而不如布尔判据稳。
- **D-5 · 两形态而零标记**：有候选四段多行、零候选单行逐字退回基线。**刻意不**统一成「零候选也输出 `近似候选：` + 空段」——那会让最常见的失败从 1 行变 2 行且带噪音；也**刻意不**把多行压成单行（`；` 分隔），因为摘要自带中文标点，混进同一行后子句边界不可辨（proposal「分隔符」一条的定稿即此）。
- **D-6 · 空段序列 ⇒ 零候选**：`element = ""` / `"."` / `"/"` 归一后是空序列，而空序列在数学上是任何序列的子序列——不设门就会命中全表并占满 3 条预算。判据落在 `near` 的入口（归一后 `q.is_empty()` → 返回空表），不落在 `dto`（否则 `dto` 又开始判归一）。spec 的档表未覆盖这一退化，见 Q-2。
- **D-7 · `summary` 缺席的判据扩到「`trim()` 后为空」**：spec 只写「`summary` 缺席时只出 `  <FQN>`」。模型侧允许首尾空白，若只判 `Option::is_none`，`summary = "  "` 会渲染出 `  <FQN> —— ` 这种带悬挂分隔符的行。归入「缺席」是行形的必要条件，且不改变 spec 的任何正例。
- **D-8 · 候选面收窄为 crate 内面（`pub(crate)`），导出面零变化 ⇒ 接口定义零写入**：`near` / `block` / `Candidate` / 两常量一律 `pub(crate)`——它唯一的消费者是同 crate 的 `dto`，而本 crate 的「内面」既有写法就是 `pub(crate)`（`dto::load` / `dto::to_element` / `dto::Loaded` / `dto::diagnostics_error` 四处先例）。于是：① `api/check.rs::undeclared` 只收 `Visibility::External` 的符号 ⇒ `Candidate` **不进** `Backend.Core.Archi` 那条 `apiUndeclared` 的 `target` 清单，`apiFindings.total` 仍 94；② `.schema.json` 是本模块导出名 / 签名 / 类型的唯一持有者，而本变更**没有导出可写** ⇒ 零写入与设计**一致**（不是「留白」——`Archi.schema.json` 在盘且带两条 op，措辞不能反过来用）。**被否决的备选**：把 `near` / `block` / `Candidate` 登记进 `.schema.json`——① 它要求先改 spec 的「`.schema.json` 与 `.i.*` 零变化」（spec 是 propose 相位资产，本相位 MUST NOT 改）；② 契约词汇表达不了 `&Model` / `&[Candidate]` / `Vec<Candidate>`；③ 为了签名位能落字，会把 `Model` 一类跨 crate 类型拖进 `$defs`，并让 `apiSignatureMismatch` 的归一比对依赖类型拼写——一次文案兜底不值这个价。
- **D-9 · 归一化与检索面共用精神、不共用函数**：`search.rs::tokenize` 拆驼峰是为「发现」（`AuthToken` → `auth` / `token` 两词 AND），`suggest` 不拆驼峰是为「定位」（末段是拼写比较的单位）。两处**各自持有**自己的归一函数，MUST NOT 抽公共件——抽了之后任一侧改分词口径都会连带改另一侧的判据含义，而这正是 spec 的档表钉死的东西。
- **D-10 · 模块文档只复核不重写**：`.dev-team/architecture/models/Backend/Core/Archi.md` 的两处初稿已在本工作树（`git status` 一个 `M`）。本相位只核对「面地图行 + 不变量条」在位、且零导出名——同一段散文在一轮里改两次，第二稿通常只剩结论、丢掉理由。
- **D-11 · 另三处「元素不存在」显式不接线**：`relation.rs` / `api::bootstrap` / 写面反馈的文案逐字不变是本变更的**范围判据**（proposal ①、spec 的「其余三处零随动」scenario）。`suggest` 的边界写成「`&Model` + 查询串」正是为了让后续接线只需要替换各自的首行拼装；本轮 MUST NOT 顺手改一句「更一致」的文案。
- **D-12 · 版本只动 `package.json`**：desktop 源改动一条 patch（`0.7.47` → `0.7.48`）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动（仓库纪律，见 `AGENT.md`）。
- **D-13 · 行为变化不进契约面（`module_detail` 的 `Err` 文本）**：元素缺席文案从单行变两形态，是**运行时行为**而非接触面形状——`module_detail` 的导出名、参数、返回类型逐字不变，接口定义的 `properties` 是「操作 → 签名」的登记表，写不进 `Err` 文本；硬写会把「文案」当成契约条款，下一次改文案就要改接口定义。故：接口定义零写入，行为由 spec delta 的判据条（两形态逐字）与 `dto_test` 的逐字断言锚定；文案的单点在 `suggest::block`（行形）与 `dto::missing_element_error`（首末句），不在 `.schema.json`。
- **D-14 · 模块声明 `pub mod`、条目 `pub(crate)`**：本 crate 既有 12 个模块一律 `pub mod`（同址同形的既有形态，spec 的 `lib.rs` 行也这么写），窄口径落在**条目**上——`suggest.rs` 内零 `pub fn` / 零 `pub struct` / 零 `pub const`。MUST NOT 把整个模块写成 `pub(crate) mod`（那不是本 crate 的既有形态，且会把「面」的读法从条目搬到模块，混淆 `dto::load` 一类的先例）。
- **D-15 · 挂载行与空模块壳同批，用例内容留测试相位**：`lib.rs` 的 `#[cfg(test)] mod suggest_test;` 是**编译面**——`pnpm check` 实跑的 `cargo clippy --all-targets` 会解析并编译测试目标，挂载行在盘而 `suggest_test.rs` 缺席即 E0583，实现相位收不了口。故按 `archive/2026-10-26-desktop-build-mode-split/tasks.md:7` 的先例，**同一批次**建出仅含文件头注释的空模块（零 `#[test]`、零实现、零可见性出口），断言内容全归测试相位填写；空壳因此进「新增文件」表（编译面），而**用例面**不进（`dto_test.rs` 为既有文件，不产生同类编译面）。`suggest.rs` 与 `pub mod suggest;` 同样**同批**（文件须先于声明）：先建文件、同批落声明，两步都在 `dto.rs` 换面之前。

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| **AC-1 判据齐备且单点** | C1（五档逐档独立判定 + 前缀段定义 + 不拆驼峰归一）；C2（行渲染与两常量同文件）；C3（`dto` 未命中分支只拼句，可见面只有 `Vec<Candidate>`）。五档正例对应：档 0 `backend.core.archi`、档 1 `Backend.Archi`、档 2 `Backend.Inf`、档 3 `Desktop.Components.Standard.Dialog` 与 `Backend.Infa`、档 4 `ArchiRuntim`（`Backend.Infra.ArchiRuntim` 的档号口径见 Q-1） |
| **AC-2 反例不命中** | C1 的「前缀段全等 + 段数相等」双闸：`Nonexistent` / `xyzzy` / `Foo` / `Runtime` 四例零候选（`Runtime` 与 `agentruntime` 的 Damerau 为 5）；`Backend.Infra.ArchiRuntim` 的候选内零 `Backend.Infra`（段少进不了档 2 / 3、三段进不了档 1）；四种复合错法各因缺层 / 多段 / 单复数零候选（有意召回边界，不修） |
| **AC-3 确定性排序与上限** | C1 的三键序（`if tier == 1 { extra } else { 0 }`）+ `truncate(MAX_CANDIDATES)`；C2 的常量；D-3 /「数据模型 · 确定性三条」。`Agent` 的真实语料读数：`Backend.Core.Agent` / `Desktop.Components.Agent`（多余段数 2）→ `Desktop.Components.Agent.AgentBlocks`（多余段数 3、FQN 序） |
| **AC-4 文案两形态** | C3 的 `missing_element_error` 两分支（四段多行 / 单行逐字）；`is_error` / 响应体 / `cap_result` 全在 `infra/agent`（禁止修改）且零改动 ⇒ 语义不变；`dto::module_detail` 签名不变（行为变化记录见「行为变化记录」与 D-13） |
| **AC-5 零隐式解析** | C1 / C3：档 0 只是「候选首条」而非直出详情；首行回显入参原文；文案内零「已纠正 / 已解析为 / 已替换为」；`element` 入参零改写（`near` 只读 `&str`） |
| **AC-6 摘要预算** | C2：`SUMMARY_BUDGET = 60`（字符计、含 `…`）、`chars()` 截断 + `…`；`summary` 缺席（`None` 或 `trim()` 空）只出 `  <FQN>`；两个数字由常量单点持有，测试以常量锚定 |
| **AC-7 零外溢** | 「禁止修改文件」五条 + 「零改动面」逐行；`archi_drift` 的 54 / 142 / `structuralErrors = []` / `warnings = 27` / `suppressed = 1` / `apiFindings.total = 94`（**含逐条 `target` 清单**）逐项不变（`Candidate` 是 `pub(crate)` ⇒ 不增名字，D-8）；`archi-knowledge.md` 与 14 份 prompt 零 diff |
| **AC-8 spec 与版本** | spec delta 由 propose 相位交付，本设计只读复核（一个能力目录 `desktop-archi-agent`、MODIFIED ×1、19 条 `#### Scenario:`、`## Module Contract` 五段齐备（模块增量 / Function / API / 测试增量 / Component·CLI））；版本由「配置」表一条（`0.7.48`）+ D-12 持有；`Cargo.toml` 逐字不变 |
| **AC-9 架构写面** | 拓扑 / 登记零改动（本相位零 `archi_element` / `archi_relation`）；模块文档两处初稿在位（C4 复核 + D-10）；`.schema.json` 零写入**且与本稿一致**（零导出面变化，D-8 / D-13）；零 `archi_generate`（`.i.*` 逐字节不变） |

> **测试面**不属本稿：用例设计（五档逐档、零候选四例、父容器不霸榜、复合错法、排序三键、上限与预算、不拆驼峰、纯函数性、`dto` 两形态逐字）由测试相位按 spec delta 的「测试增量」三行落地；测试面来源须取本稿 C1 / C2 的 crate 内面签名（两表零行），见文首「下游需随本稿重取」。

---

## 待决问题 (Open Questions)

- **Q-1（`Backend.Infra.ArchiRuntim` 的档号标注）· 口径已定，spec 括号字待后续 delta 校正**：proposal §一 的表与 spec 的 scenario 都把它记作「档 3」，但按档表 `archiruntim` 是 `archiruntime` 的**真前缀**（少尾字符 `e`）⇒ 它同时满足档 2，取最低档为 **2**。观测面无差：档号不进文案、首条候选不变（`Backend.Infra.ArchiRuntime`）。处置：实现按档表取最低档；测试相位该样本只钉「首条候选 = `Backend.Infra.ArchiRuntime`」，不钉档号；真正的档 3 样本用 `Desktop.Components.Standard.Dialog → Dailog` 与 `Backend.Infa → Backend.Infra`。spec 括号里的「档 3」若要改字，属后续 delta 修订，不在本变更内动 spec。
- **Q-2（空段序列的退化）· 本轮按零候选收口**：`element = ""` / `"."` / `"/"` 归一后为空序列，空序列是任何序列的子序列 ⇒ 档 1 会让它命中全表。spec 的档表未覆盖这一退化；本设计在 `near` 入口加「归一后零段 ⇒ 零候选」（D-6），使空输入退回单行原文案。若要在 spec 明写这一条，属后续 delta（本轮不改 spec）。
- **Q-3（`summary` 含换行）· 本轮不归一**：模型侧允许 `summary` 带换行，那会让「一条候选一行」的不变量破掉。仓内 54 个元素的 `summary` 全为单行（`grep 'summary = """'` 零命中），故本轮**照抄摘要原文、不加归一**（归一＝在候选面新增一条 spec 没有的判据）。若将来要求「候选行恒单行」，需 spec 加一条（归一为空格），实现侧只在 `block` 的行渲染一处落。
- **Q-4（`Candidate` 进不进 `$defs`）· 已定稿，非待决**：候选面是 crate 内面（`pub(crate)`），不是跨边界接触面 ⇒ 不进 `$defs`、不进 ops，`.schema.json` 零写入（D-8 / D-13）。若将来要把候选面纳入契约，得先扩契约词汇（签名位的具名类型 / 借用字符串）并改 spec 的「`.schema.json` 零变化」——那是独立一轮，不属本变更。

---

## 边界

- **不做**：相关度打分 / 权重 / 索引 / 跨调用缓存；`archi_search` 的语料与 `scope` 扩展；零命中复用候选；`archi_module` 的 `query` / `keyword` 参数；档 0 的隐式解析或「已纠正」标注；另三处「元素不存在」的接线（`suggest` 单点为后续轮预留）；`summary` 的换行归一；FQN 截断；配置化的候选预算。
- **MUST NOT 触碰**：`infra/agent/**`、`infra/archi/**`、`src-tauri/src/**`、`src/**`（含 `src/types/generated/**`）、`crates/core/archi/src/{relation.rs,api/**,edit/**,graph.rs,model.rs,parse/**,tree.rs,diff.rs,scan/**,drift/**}`、`.dev-team/architecture/graph/model/*.toml`、`.dev-team/architecture/models/**/*.schema.json`、`.i.rs` / `.i.ts`、`crates/core/workflow/src/prompts/**`、`archi-knowledge.md`、`src-tauri/Cargo.toml`、`openspec/specs/**`。
- **本相位禁令**：零 `archi_element` / `archi_relation` / `archi_generate` 调用；零 `.schema.json` 写入（本变更零导出可写）；零拓扑改动与零登记回填；零模块文档改写（只复核）。
- **范围内的措辞面**：`dto::module_detail` 的 doc 注释与 `lib.rs` 的模块头 doc——只改陈述、零行为（`module_detail` 的 `Err` 文本本身就是产品输出，按「新增行为」登记，但**不进契约面**，见 D-13）。
