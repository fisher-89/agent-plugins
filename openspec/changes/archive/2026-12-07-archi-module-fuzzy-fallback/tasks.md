# 任务: archi-module-fuzzy-fallback

> 依据 `design.md`（C1–C4 / D-1–D-15）与 `proposal.md` 的验收标准（AC-1–AC-9）。**次序即依赖**：候选面单点先落（`suggest.rs`）→ crate 根接线（`lib.rs` + `suggest_test.rs` 空壳）→ 未命中分支换面（`dto.rs`）→ 版本 patch → 架构写面复核 → 收口销账。测试用例的编写由测试相位承接，本清单不含任何测试编写任务；§6 只做零 diff 核对与交接，编译闭合由桌面端静态检查与执行门禁承接。
> **一条硬次序**：`suggest.rs` 与 `lib.rs` 的 `pub mod suggest;` **同批**（文件须先于声明，声明须先于调用），且两者都在 `dto.rs` 换面**之前**；`suggest.rs` 与 `dto.rs` 的换面**同批**提交（`suggest` 已会算而文案没用、或文案调用尚不存在的 `suggest`，两侧都不是可交付的半态）。
> **一条编译闭合硬约束（D-15）**：`lib.rs` 的 `#[cfg(test)] mod suggest_test;` 是编译面——`pnpm check` 实跑的 `cargo clippy --all-targets` 会解析并编译测试目标，挂载行在盘而 `suggest_test.rs` 缺席即 E0583。故 §2 必须**同批**建出仅含头注释的空模块壳（零 `#[test]`、零实现；先例 `archive/2026-10-26-desktop-build-mode-split/tasks.md:7`），用例内容留测试相位填例。
> **一条可见性硬约束（D-8 / D-14）**：候选面是 **crate 内面**——`suggest.rs` 内零 `pub fn` / 零 `pub struct` / 零 `pub const`（全 `pub(crate)`，与 `dto::load` / `dto::to_element` / `dto::Loaded` 同款写法），模块声明仍是 `pub mod suggest;`（与 `search` 同址同形）。导出面零变化 ⇒ `.schema.json` 零写入与设计一致（不是「留白」，是「无导出可写」）。

## 0 · 前置核对（零落笔）

- [x] `archi_module Backend.Core.Archi` 读四条：`kind = package`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`entry = ./packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）、`api = { status: declared, contractPath: …/Backend/Core/Archi.md, schemaPath: …/Backend/Core/Archi.schema.json, generatedPath: …/src/lib.i.rs }`；记录 `fileHash`（写面无调用，只作对照）
- [x] `archi_drift`（summary）与 design 头注对拍：54 元素 / 142 关系、`byGate = { off: 54 }`、`structuralErrors = []`、`errors = 0`、`warnings = 27`、`suppressed = 1`、`apiFindings.total = 94`（`apiEntryMissing 29` / `apiUndeclared 9` / `docMissing 29` / `schemaMissing 27`）、`modelHash = sha256:6ed97b4e…652a4662`、`scan = { 439 / 48 / 2 / 9 }`
- [x] `archi_api check` 读数记录：`mismatched = []` / `orphaned = []` / `missing = []`。工作树里 `packages/desktop/src-tauri/crates/core/orchestration/src/lib.i.rs` 是**未跟踪的存量生成物**（属 `Backend.Core.Orchestration`，不属本变更）——不修、不纳入 diff、也不调 `archi_generate`
- [x] 记录接口定义基线：`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 的 `$defs {}` 与两个 op（`is_identifier` / `is_fqn`）逐字，以及其内容哈希（收口零写入核对用）
- [x] 记录版本基线：`packages/desktop/package.json` = `0.7.47`；`src-tauri/tauri.conf.json` 的 `"version": "../package.json"`；`src-tauri/Cargo.toml` 的 `version = "0.1.0"`（收口对照）
- [x] 记录另三处「元素不存在」的现基线逐字（收口零 diff 核对用）：`crates/core/archi/src/relation.rs:33`、`crates/core/archi/src/api/mod.rs:542`、`crates/core/archi/src/edit/messages.rs:86`
- [x] 记录零字节基线：`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` 的内容哈希；`git status` 起点 = `M .dev-team/architecture/models/Backend/Core/Archi.md` + 未跟踪的本 change 目录 + 未跟踪的 orchestration `lib.i.rs`（存量，表外）
- [x] 确认模块文档两处初稿已在工作树（`git diff .dev-team/architecture/models/Backend/Core/Archi.md` 只含两段：面地图「候选兜底」行、不变量「候选是提示，不是解析」条）

## 1 · 候选面单点（C1 / C2 · 新增 `crates/core/archi/src/suggest.rs`）

- [x] 建文件 `packages/desktop/src-tauri/crates/core/archi/src/suggest.rs`，模块头 doc 写清四条边界：纯计算 / 零读盘 / 零索引 / 零跨调用缓存（与 `search.rs` 的「每次现算」同纪律）
- [x] 私有 `segments(raw: &str) -> Vec<String>`：按 `!char::is_alphanumeric` 切块 → `to_ascii_lowercase` → 丢空块；**不拆驼峰**（`ArchiRuntime` 是一段；MUST NOT 复用 `search.rs` 的分词/驼峰拆分实现）
- [x] 私有 `within_one_edit(a: &str, b: &str) -> bool`（语义 = Damerau 距离 ≤ 1）：等长「单处替换 / 单处相邻换位」两型、长度差 1「单处增删」一型；零新 crate 依赖、MUST NOT 退化成普通 Levenshtein
- [x] 私有 `tier(query: &[String], candidate: &[String]) -> Option<u8>`：五档逐档独立判定（0 全等 / 1 子序列 / 2 段数相等 + 前缀段全等 + 末段真前缀 / 3 同前 + 末段 Damerau ≤ 1 / 4 单段 + 末段相等或 ≤ 1），返回**最低**档号
- [x] `pub(crate) const MAX_CANDIDATES: usize = 3;` 与 `pub(crate) const SUMMARY_BUDGET: usize = 60;`（两常量带 doc：单点、调用方 MUST NOT 写字面量）
- [x] `pub(crate) struct Candidate { pub(crate) fqn: String, pub(crate) summary: Option<String> }` + `#[derive(Debug, Clone, PartialEq, Eq)]`（**零 serde、零 `specta::Type`**、字段可见性与结构体同窄——与 `dto::Loaded` 同款）
- [x] `pub(crate) fn near(model: &Model, query: &str) -> Vec<Candidate>`：归一后零段 ⇒ 空表（退化守卫）；逐元素求档并记「档 1 多余段数」；键序 = `(档号, 若档 1 则多余段数否则 0, fqn.cmp)`；`truncate(MAX_CANDIDATES)`；零 `static` / 零缓存
- [x] 私有行渲染（`block` 内单点）：`  <FQN> —— <summary>`（两空格 + 两个 U+2014 + 两侧各一空格）；`summary` 为 `None` 或 `trim()` 后空 ⇒ `  <FQN>`；摘要超 `SUMMARY_BUDGET` ⇒ `chars().take(SUMMARY_BUDGET - 1)` + `…`（按字符计，MUST NOT 按字节切）
- [x] `pub(crate) fn block(candidates: &[Candidate]) -> String`：逐行 `\n` 连接；空输入 ⇒ 空串（零尾部换行、零 `近似候选：` 标题——标题归 `dto`）
- [x] 可见性自查：本文件**零 `pub fn` / 零 `pub struct` / 零 `pub const`**（导出面零变化 ⇒ 接口定义无条目可写）；`grep` 出的 `pub(crate)` 覆盖 `near` / `block` / `Candidate`（含两字段）/ 两常量，私有实现（`segments` / `within_one_edit` / `tier` / 行渲染）零可见性修饰

## 2 · crate 根接线（C4 · `lib.rs` 三行 + `suggest_test.rs` 空壳）

- [x] `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`：`pub mod suggest;` 插在 `pub mod search;`（`:49`）与 `pub mod tree;`（`:50`）之间（与检索面同址同形；模块保持 `pub mod`，窄口径在条目上）——与 §1 的 `suggest.rs` **同批**（文件先于声明）
- [x] 同文件：`#[cfg(test)] mod suggest_test;` 插在 `mod search_test;`（`:102`）与 `mod tree_test;`（`:104`）之间
- [x] 同批建 `packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs` 的**空模块壳**：仅文件头注释（一句话说明「用例归测试相位填例」），**零 `#[test]`、零实现、零可见性出口**——挂载行在盘即被 `clippy --all-targets`（`pnpm check` 实跑）解析，缺文件报 E0583（先例 `archive/2026-10-26-desktop-build-mode-split/tasks.md:7`；D-15）
- [x] 同文件：模块头 doc（`:1`–`:2`）的模块清单补「候选兜底」（与「检索」并列；五条机械纪律逐字不变）
- [x] 自查：`git diff` 该文件只有三处（两行声明 + 一行 doc），**零新增 `pub use`**，`#[path = "lib.i.rs"] mod api_gen;` 与 `#[allow(unused_imports)] pub use api_gen::*;` 逐字不变；`git status` 里 `suggest_test.rs` 为未跟踪新文件、内容仅头注释（`grep -c '#\[test\]'` 为 0）

## 3 · 未命中分支换面（C3 · `dto.rs`）

- [x] 导入行：`use crate::{diff, search};` → `use crate::{diff, search, suggest};`；`use crate::model::{Diagnostic, Element, Relation};` → 补 `Model`
- [x] 新增私有 `fn missing_element_error(model: &Model, query: &str) -> String`：有候选 ⇒ 四段多行（`元素不存在：{query}（模型共 {n} 个元素）` + `\n近似候选：\n` + `suggest::block(…)` + `\n省略 element 参数可看全部元素薄概览`）；零候选 ⇒ 单行 `元素不存在：{query}（模型共 {n} 个元素；省略 element 参数可看全部元素薄概览）`（**逐字等于基线**，含全角括号与分号）
- [x] `module_detail`（`:1064`）的 `ok_or_else`（`:1069`–`:1074`）改为 `missing_element_error(loaded.graph.model(), fqn)`；`:1066`–`:1068` 的结构诊断分支与 `:1075` 起的命中路径**逐字不动**
- [x] `module_detail` 的 doc（`:1062`–`:1063`）第二句改为「结构错 → `Err`（附诊断清单）；元素缺席 → `Err`（附近似候选，零候选时附元素总数提示）」
- [x] 自查三件：① 本文件内零距离计算（无 `within_one_edit` / 无段归一）；② 零候选行拼装（`  ` / `——` 只出现在 `suggest.rs`）；③ 新增代码里零上限字面量（不出现 `MAX_CANDIDATES` / `SUMMARY_BUDGET` 的数值副本）
- [x] 自查首行回显：`query` 原样进文案（不 `to_lowercase`、不剥尾分隔符、不 trim）——`backend.core.archi` / `Backend.Core.Archi.` 两个输入的首行逐字含入参原文
- [x] 自查导出面：`module_detail` 的签名 / 导出名 / 返回类型逐字不变（`grep 'pub fn module_detail'` 与原行逐字相等）——行为变化（`Err` 两形态）不进契约面，`.schema.json` 零写入（D-13）

## 4 · 版本（配置表 · `packages/desktop/package.json`）

- [x] `version`：`0.7.47` → `0.7.48`（唯一改动；零新增配置键）
- [x] 确认 `src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`（跟随，不手改数值）、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 逐字不变

## 5 · 架构写面复核（AC-9 · 零写）

- [x] 模块文档两处在位且合格：面地图 `候选兜底 | suggest.rs | …` 行、不变量 `候选是提示，不是解析` 条；文档内**零导出名**（`suggest.rs` 是文件名，允许；`near` / `block` / `Candidate` / 常量名 MUST NOT 出现）；本相位**零改写**
- [x] 拓扑 / 登记零改动：零 `archi_element` / `archi_relation` 调用；`archi_drift` 复读仍 54 元素 / 142 关系 / `structuralErrors = []`
- [x] `.schema.json` 零写入：`git status --porcelain` 零命中 `models/**/*.schema.json`；`Archi.schema.json` 的 `$defs {}` 与 `is_identifier` / `is_fqn` 两个 op 逐字不变——依据是「零导出面变化」（候选面 `pub(crate)`、`module_detail` 签名不变），**MUST NOT** 在文档或注释里把它写成「接口面留白」
- [x] 零 `archi_generate` 调用：`lib.i.rs` 与全部 `.i.*` 内容哈希与 §0 基线逐字相等（orchestration 的未跟踪 `lib.i.rs` 不在本变更 diff 内，MUST NOT 借本轮清空或重生成）
- [x] `archi_drift` 落地后读数核对：`errors = 0` / `warnings = 27` / `suppressed = 1` / `apiFindings.total = 94`，且 `Backend.Core.Archi` 那条 `apiUndeclared` 的 `target` 名字清单**逐字不变**（`Candidate` 是 `pub(crate)` ⇒ 不进 external 导出集；清单里出现 `Candidate` 即说明可见性写宽了，回 §1 修）
- [x] `archi_api check` 复读：`mismatched` / `orphaned` / `missing` 三列与 §0 基线相等（本变更零接口面改动、零生成物改动）

## 6 · 收口与交接（AC-7 / AC-8）

- [x] `git status --porcelain` 逐行销账：应恰为 `crates/core/archi/src/suggest.rs`（新）、`crates/core/archi/src/suggest_test.rs`（§2 建的**空模块壳**，内容仅头注释——测试相位只在其内填例、不新建该文件）、`crates/core/archi/src/lib.rs`、`crates/core/archi/src/dto.rs`、`packages/desktop/package.json`、`.dev-team/architecture/models/Backend/Core/Archi.md`（§0 已在工作树）+ 测试相位改动的 `crates/core/archi/src/dto_test.rs`（若该相位已执行）+ 本 change 目录（销账面外）+ 未跟踪的 orchestration `lib.i.rs`（§0 已记录的存量，表外）；表外文件按 spec delta 逐条对照——delta 要求改的补登，未要求的判误改
- [x] 零 diff 核对（AC-7 / design「禁止修改文件」五条 + 「零改动面」逐行）：`crates/infra/agent/**`、`crates/infra/archi/**`、`src-tauri/src/**`、`src/**`（含 `src/types/generated/**`）、`crates/core/archi/src/{relation.rs,api/**,edit/**,graph.rs,model.rs,parse/**,tree.rs,diff.rs,scan/**,drift/**}`、`.dev-team/architecture/graph/model/*.toml`、`.i.rs` / `.i.ts`、`crates/core/workflow/src/prompts/**`、`archi-knowledge.md`、`src-tauri/Cargo.toml`、`openspec/specs/**`
- [x] 三处未接线文案逐字复读：`relation.rs:33` / `api/mod.rs:542` / `edit/messages.rs:86` 与 §0 基线逐字相等，且全文无 `近似候选：`
- [x] spec delta 形态复核（只读，不改）：一个能力目录 `desktop-archi-agent`、`### Requirement` ×1、`#### Scenario:` ×19、`## Module Contract` 五段齐备；`openspec/specs/**` 零改动
- [x] 交接测试相位（用例内容不在本清单）：`crates/core/archi/src/suggest_test.rs`（§2 已建**空模块壳**，**待测试相位填例**：五档正例 / 零候选四例 / 父容器不霸榜 / 复合错法四例 / 排序三键与「多档只出一次」/ 上限与摘要预算 CJK+ASCII / 摘要缺席只出 FQN / 不拆驼峰 / 连续两次逐字相等）、`crates/core/archi/src/dto_test.rs`（未知 FQN 两形态逐字断言，既有「元素不存在 + 总数」断言保留）；两者均由 §2 的挂载行接入（`suggest_test.rs` 的建文件动作已在 §2 完成，测试相位只填例）
- [x] 交接可见性与取数口径（本稿修订点）：测试面来源**不再**是「公共 API 两表」（本变更零导出面变化，两表零行），改为 spec delta 的判据条 + `design.md` 的 C1 / C2（`near` / `block` / `Candidate` / 两常量的 crate 内面签名）；crate 内测试可直接访问 `pub(crate)` 面，**MUST NOT** 为测试放宽可见性、MUST NOT 新增 `pub use`。`test-design.md` 现存稿的「测试面来源 / 不可测试项 1（契约与 design 一致性缺口）」须按本口径重取
- [x] 静态条件交接：新增 `suggest.rs` 与 `dto.rs` 的改动只含 `std` 用法与既有 crate 内导入（零新依赖）；`cargo fmt` / `clippy` / `nextest` 由**桌面端静态检查与执行门禁**承接，本清单不以命令输出作勾选依据
