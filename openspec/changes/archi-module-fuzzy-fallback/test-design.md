# 测试设计: archi-module-fuzzy-fallback

> **输入**: 本目录 `proposal.md`（AC-1–AC-9 + 「变更范围」三表 + 「不含」七条收口）、`design.md`（本稿修订版：C1–C4、D-1–D-15、一个 `### 模块 Backend.Core.Archi` 分组 + `### 无归属` 段 + 「零改动面」+ Q-1–Q-4 + 「行为变化记录」）、`specs/desktop-archi-agent/spec.md`（MODIFIED ×1、19 条 `#### Scenario:`、五条新 scenario、「测试增量」三行）、`tasks.md`（落笔次序与 §6 测试相位交接）。
> **范围**: 只设计单元测试范围、测试面与断言口径；不写测试命令细节。`cargo fmt` / `clippy` / `nextest` / `git status` / `archi_drift` 复跑等机械步骤由桌面端静态检查与执行门禁承接，本文不复制命令串。
> **性质**: **失败面判据轮**。新增一个纯计算候选面（`archi::suggest`：段序列归一 → 五档可命名判据 → 确定性序 → 上限 → 行渲染）+ 换掉 `archi_module` 的一处 `Err` 文案分支。候选只进 `Err: String`：零 DTO / 零 `specta::Type` / 零 IPC / 零绑定 / 零工具参数面 / 零描述面 / 零拓扑 / 零登记 / 零接口定义写入；另三处「元素不存在」（`relation.rs` / `api::bootstrap` / 写面反馈）**逐字不变**。
> **回溯销账 · 多字节预算边界（本轮重取点）**: 上稿「`block` 摘要多字节不切碎」一行把「40 个 `🚀`（字符 40 / 字节 160）」当作**越界**样本，并声明「⇒ 截断只落在字符边界」——该输入按字符预算（`SUMMARY_BUDGET = 60`）**在预算内、根本不截断**，而 `design.md` C2 与 AC-6 的口径是「按字符计、不按字节」。生成侧据此追加了越界断言（`suggest_test` 的「越界即截断」），与实现（正确地不截断）冲突而红；正确判据是：**字节超预算而字符在预算内 ⇒ 原文照出、零 `…`**（按字节切才会误截并切碎字符）。本稿把该行拆成两行：① `block` 摘要预算（多字节 · 字节超而字符未超）⇒ 原文照出、零 `…`；② `block` 摘要预算（多字节 · 字符超预算，70 个 `🚀`）⇒ 截到 `SUMMARY_BUDGET - 1` 个字符再补 `…`、只落字符边界。
> **回溯销账 · 另两处期望未复算（同批修，均为恒红风险）**: ① `is_identifier` / `is_fqn` 的形态越界两行原先一律写「全假」，与其判据不符——`is_identifier` 是**字符集判据、零长度闸**（`"a".repeat(1001)` ⇒ 真），`is_fqn` 只有三条判据（非空 / 无路径分隔符与盘符前缀 / 无空段；`" "` / `"App.🚀"` / `"X".repeat(1200)` ⇒ 真）；本稿按判据逐例给值。② 两行源码自证改成**代码面口径**（剔除注释行）：`dto.rs` 的 `近似候选` 全文三处、代码面一处；`suggest.rs` 的 `" —— "` 全文两处、代码面一处——未过滤注释即计数会恒红。
> **测试框架与测区（实测）**: 后端 Rust 2021 workspace（`crates/core/archi`，零 dev-dependency），运行器 `cargo nextest run --workspace`，零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息；crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经入口 `crates/core/archi/src/lib.rs` 尾部 `#[cfg(test)] mod <名>_test;` 挂载（既有八行：`diff_test` / `dto_test` / `graph_test` / `lib_test` / `model_test` / `relation_test` / `search_test` / `tree_test`），crate 根**模块级**测试落在 `lib_test.rs`（该文件模块头即「crate 根模块级测试（`Backend.Core.Archi`）」）。真实临时目录由 `std::env::temp_dir()` + RAII `TempDir` 在测试内自建；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；源码形态（单点 / 零随动 / 可见性）的既有判据手法是 `include_str!` 自证（`api/check_test.rs` / `api/contract_test.rs` / `dto_test.rs` 三处先例）。本变更零前端射程（零 DTO ⇒ 零 `vp test` 面）。
> **契约资产核对（`design.md` 变更清单三类，全部在盘）**: ① 模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md` —— 已复核：面地图含 `候选兜底 | suggest.rs | 未知 FQN 的近似候选：段序列五档判据 + 确定性序 + 上限；纯计算、零索引、零读盘` 一行，不变量含 `候选是提示，不是解析` 一条（覆盖「只差写法也仍 `Err`」/「不按可命名档位打分」/「零候选退回原文案」/「模糊列举归检索面」四层），文档内零导出名。② 接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` —— 在盘，`$defs {}` + 两个 `x-function` op `is_identifier` / `is_fqn`，**本变更零写入**（`git status` 零命中 `models/**/*.schema.json`）。③ 模型声明 `.dev-team/architecture/graph/model/*.toml` —— 在盘，54 元素 / 142 关系，**零改动**。⇒ `## 不可测试项` 无「契约资产未落盘」项。
> **一致性核对（契约面 ⇄ `design.md`，双向零）**: `archi_module` 实测 `Backend.Core.Archi`：`kind = package`、`path = ./packages/desktop/src-tauri/crates/core/archi/`、`api.status = declared`、`resolvedEntry.path` 有值（`…/src/lib.rs`、`absence = null`、`problem = null`）⇒ **入口已声明**；有效契约（`assets.interface`：`ops = [is_identifier, is_fqn]`、`types = []`、`reexports = []`）。正向核对：`design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改行**（候选面全部 `pub(crate)`，`dto::module_detail` 签名 / 导出名 / 返回类型逐字不变）⇒ 无「design 有、契约无」的条目；反向核对：接口定义本次**零新增 / 零修改** op 与 `$defs`（两个 op 均为既有）⇒ 无「契约有、design 无」的条目。行为面变化（`Err` 两形态）按 D-13 归**运行时文案**、不进契约面。⇒ **一致性核对通过，无缺口**。
> **粒度判定（两个正交判据：入口定单元 / 契约面与设计面定测什么）**:

| `design.md` 分组 | 入口读数 | 契约面 / 设计面 | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、`修改意图 = 新增行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 有效契约 `Archi.schema.json`：op `is_identifier` / `is_fqn`、`$defs {}`（零具名类型），本次零写入 ⇒ **契约面两条 op 作零改动回归锚**；变更本体在 crate 内面（`suggest::near` / `suggest::block` / `Candidate` / 两常量）+ `dto::module_detail` 的 `Err` 两形态，来自 `design.md` C1 / C2 / C3 与「公共函数 / API」段的 crate 内面签名 + spec 判据条 | **模块级**（恰一个章节） | 入口同级 three sidecars：`…/src/lib_test.rs`（既有）、`…/src/suggest_test.rs`（新增）、`…/src/dto_test.rs`（既有，改） |
| `### 无归属`：`packages/desktop/package.json` | — | 无 | 无测试单元（版本行，见 `## 不可测试项 3`） | — |
| 契约资产（`Archi.md` / `.schema.json` / `model/*.toml`） | — | 无 | 无测试单元（写面读数，见 `## 不可测试项 6`） | — |

> **测试面与落点的唯一表达**: 本模块**恰一个**模块级章节，章节标题里列出本次涉及的全部测试文件（`lib_test.rs` / `suggest_test.rs` / `dto_test.rs`）——`suggest.rs` / `dto.rs` / `lib.rs` 都是模块内文件，各自**不另立文件级章节**；sidecar 分配只是同一模块级单元内的文件划分。`design.md` / spec 的「测试增量」把新用例分到 `suggest_test.rs`（新）与 `dto_test.rs`（改），两者与 `lib_test.rs` 同目录（入口同级），`lib.rs` 的 `#[cfg(test)] mod suggest_test;` 挂载行由实现相位与空壳同批建出（D-15）。
> **用例条件来源**: 行为 / 场景 / 异常 / 边界取 `design.md`（C1 / C2 / C3、D-6 / D-7 / D-9 / D-13、Q-1–Q-3、「行为变化记录」）与 `specs/desktop-archi-agent/spec.md` 的「未知 FQN 的近似候选」判据条及五条新 scenario，MUST NOT 只从接口定义复述（两条 op 与本变更零交集，只承担回归）。
> **取数面边界**: 只到接口定义、`design.md` 的 crate 内面签名与该模块源公开导出。生成物（`lib.i.rs` / `.i.ts`）与任何生成物读数 **MUST NOT** 进入本相位取数面；`.schema.json` 零写入是 `git status` 读数（`## 不可测试项 6`），不是资产缺位。
> **语料夹具口径**: 真实语料（54 FQN，仓内实测）在 `near` 用例里以**内存 `Model` 快照**构造（FQN 原文 + `summary` 原文，含仓库真实错拼元素 `Desktop.Components.Standard.Dailog`、摘要恰 61 字符的 `Backend.Infra.ArchiRuntime`、最长 41 字符的 `Desktop.Components.Agent.AgentSessionView`），不经读盘；构造器形制复用 `search_test.rs` 的 `element(fqn)`（`ElementKind::Module` / `GateTier::Off` / `ApiStatus::None` / `entry: None` / `path: vec![]` / `metadata: BTreeMap::new()`）。`module_detail` 用例复用 `dto_test.rs` 的 `healthy_dir`（`App` / `App.Auth`（`summary = "认证域"`）/ `App.Billing` / `App.Billing.Invoice`，共 4 元素 / 3 关系）与 `TempDir` RAII 夹具。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面）/ `回归`（断言语义不变的对照与零改动反向锚）。本次既有 `dto_test` 断言全部仍绿——既有未知 FQN 语料（`App.Missing` / `App.Nope` / `""` / `"X".repeat(1200)`）均零候选、断言只判 `is_err` 与 `contains`；唯一会出候选的既有语料 `"App.🚀Auth"`（`🚀` 是分隔符 ⇒ 归一后等于 `App.Auth` ⇒ 四段多行形）其断言只是 `is_err()`，不咬形态 ⇒ `dto_test.rs` 属**改文件**（新增用例），无「修改」类断言换面行。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 9 条 AC（AC-1…AC-9）；每条都必须在此出现。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **判据齐备且单点**：候选判据与候选行渲染同落 `archi::suggest`，`dto` 的未命中分支零距离计算、零候选行拼接；五档各一正例（档 0 `backend.core.archi`、档 1 `Backend.Archi`、档 2 `Backend.Inf`、档 3 `Desktop.Components.Standard.Dialog` / `Backend.Infa`、档 4 `ArchiRuntim`；`Backend.Infra.ArchiRuntim` 按设计只作首条候选锚、不钉档号，见 Q-1）；归一化不拆驼峰（`archi` / `runtime` 不被拆成两段参与匹配） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs`（五档与归一化）；`…/src/dto_test.rs`（单点两行） |
| AC-2 | **反例不命中**：`Nonexistent` / `xyzzy` / `Foo` / `Runtime` 四例零候选；父容器不霸榜（`Backend.Infra.ArchiRuntim` 的候选内零 `Backend.Infra`）；复合错法四例（`Backend.Infra.Archi.Runtme` / `Desktop.Components.Agent.Message` / `Backend.Inf.AgentRuntime` / `ArchiRun`）零候选 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs` |
| AC-3 | **确定性排序与上限**：序为「档号 → 档 1 内多余段数 → FQN 字典序」；候选 ≤ `MAX_CANDIDATES` 条；同一输入连续两次调用逐字相等（零缓存）；多档只出一次、取最低档；先排序后截断 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs` |
| AC-4 | **文案两形态**：有候选 = 四段多行（首行回显入参原文 + 总数、`近似候选：`、候选行、末句）；零候选 = 单行**逐字等于本变更前文案**；`element` 入参零改写。`is_error` 恒真 / 响应体恒空 / `cap_result` 单点不变属零 diff 事实，见 `## 不可测试项 2` | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs` |
| AC-5 | **零隐式解析**：三例只差写法（大小写 / 分隔符 / 尾分隔符）均 `Err` 且首条候选为对应元素；文案内零「已纠正 / 已解析为 / 已替换为」；首行逐字回显入参原文（`element` 入参零改写） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs` |
| AC-6 | **摘要预算**：超长摘要截断到 `SUMMARY_BUDGET` 字符以内并以 `…` 结尾（CJK 与 ASCII 各一例，按字符计不按字节；**字节超预算而字符在预算内 ⇒ 原文照出、零 `…`**，多字节越界样本另例只验「只落字符边界」）；`summary` 缺席（`None` 或 `trim()` 后空）的候选行只出 FQN（零 `——`）；条数 / 预算两个数字由常量单点持有（用例遍历常量、零散落字面量） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs` |
| AC-7 | **零外溢**：其余三处「元素不存在」文案逐字不变（源码自证 + 写面既有事实段断言复跑）；DTO / IPC / `bindings` / 前端 / 模型 TOML / `.schema.json` / `.i.*` 全零 diff、`archi_drift` 仍 54 元素 / 142 关系 / `structuralErrors` 空、`archi-knowledge.md` 与 14 份 prompt 零 diff —— 后一组为 `git` 与 `archi_drift` 读数，见 `## 不可测试项 5` | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs`（三处文案自证）+ `…/src/dto_test.rs`（既有断言复跑） |
| AC-8 | **spec 与版本**：delta 恰一个能力目录、MODIFIED 段实质变化仅一条、19 条 `#### Scenario:`、`## Module Contract` 五段齐备；`package.json` patch +1、`src-tauri/Cargo.toml` 逐字不变 —— 规格文本形态与版本行非代码测试面，见 `## 不可测试项 3` / `4` | —（规格文本与版本行） |
| AC-9 | **架构写面**：拓扑与登记零改动、`Backend.Core.Archi` 模块文档两处初稿在位且文档内零导出名、`.schema.json` 零写入、零 `archi_generate`（`.i.*` 逐字节不变）——资产已在盘核对通过（见文首「契约资产核对」），其余为写入 / 读数事实，见 `## 不可测试项 6` | —（架构写面读数） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → 模块级章节的"五档"十行（含「档 0 与非档 0 的界」「档 2 / 3 并存取最低档」「档 4 只接单段」三行边界）+ 归一化五行（不拆驼峰 / 分隔符族与特殊字符 / 空段退化 / 空模型与超大模型 / 超长查询串）+ 可见性自证一行 + `dto` 侧单点两行（行为等价 / 源码自证代码面）。
> - **AC-2** → 同章召回边界四行（零候选四例 / 父容器不霸榜 / 复合错法四例 / 前缀段全等硬闸）。
> - **AC-3** → 同章三键序两行（多余段数 / FQN 字典序）+ 上限两行（截断位置 / 常量锚定）+ 声明序无泄漏 + 纯函数性 + 多档只出一次。
> - **AC-4 / AC-5** → `dto_test` 侧七行：四段多行逐字 / 摘要缺席候选行 / 零候选单行逐字 / 空串与纯分隔符 / 首行回显原文 / 零隐式解析 / 元素总数；结构诊断分支与命中路径两行回归另计。
> - **AC-6** → `block` 侧预算七行（CJK / ASCII / 恰等 / 预算内 / 含换行 / **多字节·字节超而字符未超 ⇒ 零截断** / **多字节·字符超预算 ⇒ 只落字符边界**）+ 两常量两行（值锚 spec 数字 + 用法锚常量）。
> - **AC-7** → 三处文案自证一行 + 写面既有事实段断言复跑一行；零 diff 读数组归 `## 不可测试项 5`。
> - **AC-8 / AC-9** → 无测试单元：规格文本形态、版本行、拓扑 / 登记 / 文档 / `.schema.json` / 生成物的零写入与零调用都是文件读数。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs / packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs

**粒度判定**：入口已声明（`crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`suggest.rs` / `dto.rs` / `lib.rs` 是模块内文件，各自**不另立文件级章节**。本章标题即本次测试文件清单的唯一表达：`suggest_test.rs`（新）与 `dto_test.rs`（改）与 `lib_test.rs`（既有）同在入口同级目录。

**落点**：模块级落点为入口同级 `…/src/lib_test.rs`（既有文件，模块头即「crate 根模块级测试（`Backend.Core.Archi`）」，挂载行已在位）。`design.md` C4 / spec「测试增量」把新用例的载体定为同目录的 `suggest_test.rs`（新，实现相位与 `#[cfg(test)] mod suggest_test;` 同批建出**空模块壳**，用例由本设计填，见 D-15）与 `dto_test.rs`（改，挂载行已在位）。三文件的用例分配：

| 测试文件 | 承载的用例 | 说明 |
|---|---|---|
| `suggest_test.rs`（新） | `near` / `block` / `Candidate` / `MAX_CANDIDATES` / `SUMMARY_BUDGET` 的全部行（含合成 `Model` 夹具） | crate 内测试可直接访问 `pub(crate)` 面，**零可见性放宽、零新增 `pub use`** |
| `dto_test.rs`（改） | `module_detail` 两形态 / 首行回显 / 元素总数 / 单点两行 + 既有 `module_detail*` 与 `异常面零响应体` 等断言复跑 | 既有断言零改写（只判 `is_err` / `contains`，不咬形态） |
| `lib_test.rs`（既有） | 契约 op 零改动回归锚（`is_identifier` / `is_fqn`，含形态越界两行）+ 可见性与接线自证 + 其余三处文案自证 | 该文件已有「零改动回归锚：契约 op 与封闭词汇」段（`契约op回归`），本次补接线与文案自证行 |

**测试面**：契约面（`is_identifier` / `is_fqn`，本变更零写入）作回归锚；变更本体取 `design.md` C1 / C2 / C3 的 crate 内面签名与「行为变化记录」+ spec delta 的判据条。零猜测：条目全部来自这两处，无一条来自 `grep` 源文件的导出声明；`suggest.rs` 内零 `pub fn` / 零 `pub struct` / 零 `pub const` 是设计事实（D-8 / D-14），测试只验证该事实在盘。

**夹具**：`corpus()` —— 真实 54 FQN 快照 + `summary` 原文（含错拼元素 `Desktop.Components.Standard.Dailog`、摘要恰 61 字符的 `Backend.Infra.ArchiRuntime`（159 字节）、摘要 16 字符的 `Backend.Core.Archi`、最长 41 字符的 `Desktop.Components.Agent.AgentSessionView`）的内存 `Model`；合成模型复用 `search_test.rs` 的 `element(fqn)` 构造器形制与 `Model { elements, relations: Vec::new() }` 直出（`Model::empty()` 为既有入口，空模型用例直接调用）；`module_detail` 用例复用 `dto_test.rs` 的 `healthy_dir`（4 元素 / 3 关系）与 `TempDir`，单点行为等价行另用 `dto::load(root).graph.model()`（`pub(crate)`，既有用例同款调用）。

#### 待测功能

**契约面（`Backend/Core/Archi.schema.json` 的 op；本变更零写入 ⇒ 仅作零改动回归锚，`$defs {}` ⇒ 零具名类型）**

- `is_identifier(token: string) -> boolean`: ASCII 标识符判据（字符集判据：首字符 ASCII 字母或下划线、其余 ASCII 字母数字或下划线；**零长度闸**），调用方 MUST NOT 自写字符集判定；候选面零借用本 op
- `is_fqn(fqn: string) -> boolean`: 元素 FQN 形态判据（三条：非空 / 无 `/` `\` 与盘符前缀 / 无空段；**不问段内字符、零长度闸**）；候选面 MUST NOT 借它判「像不像 FQN」

**本次变更的 crate 内面与行为面（`design.md` C1 / C2 / C3 + 「公共函数 / API」段 + 「行为变化记录」+ spec「测试增量」）**

- `near(model: &Model, query: &str) -> Vec<Candidate>`: 五档判据逐档独立判定并取最低档（0 归一后全等 / 1 输入段序列是候选子序列 / 2 段数相等 + 前缀段全等 + 末段真前缀 / 3 同前 + 末段 Damerau ≤ 1 / 4 单段输入且与候选末段相等或 Damerau ≤ 1）
- `near()`: 召回边界（零候选四例 / 父容器不霸榜 / 复合错法四例零候选 / 前缀段全等硬闸；有意的召回边界，MUST NOT 用连续量或放开「段数相等」去接）
- `near()`: 段序列归一与退化守卫（ASCII 小写、非字母数字一律作分隔、丢空段、**不拆驼峰**；归一后零段 ⇒ 空表；空模型 ⇒ 空表；纯计算、零读盘、零索引）
- `near()`: 三键确定性序、上限与纯函数性（档号 → 档 1 内多余段数 → FQN 字典序；每元素多档只出一次取最低档；先排序后 `truncate(MAX_CANDIDATES)`；同输入连续两次逐字相等、零缓存）
- `block(candidates: &[Candidate]) -> String`: 行形与缩进（`  <FQN> —— <summary>`；`summary` 为 `None` 或 `trim()` 后为空 ⇒ 只出 `  <FQN>`；空输入 ⇒ 空串，标题归 `dto`；FQN 不截断）
- `block()`: 摘要预算与字符计量（`chars().count() <= SUMMARY_BUDGET` 时原文照出、零 `…`；**超字符预算**才截到 `SUMMARY_BUDGET - 1` 个字符再补 `…`；按字符计、不按字节切、不归一换行）
- `Candidate { fqn: String, summary: Option<String> }`: crate 内类型（`Debug` / `Clone` / `PartialEq` / `Eq`）——零 serde、零 `specta::Type`、不进 DTO / 生成物
- `MAX_CANDIDATES: usize`: 候选条数上限的常量单点（调用方 MUST NOT 写字面量）
- `SUMMARY_BUDGET: usize`: 候选摘要预算的常量单点（按字符计、含结尾 `…`）
- 候选面可见性：`pub mod suggest;` + 条目全 `pub(crate)`（`near` / `block` / `Candidate` / 两常量）⇒ 本变更零 external 导出、零新增 `pub use`（D-8 / D-14）
- `module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String>`: 元素缺席两形态（有候选四段多行 / 零候选单行逐字等于本变更前文案）；首行回显入参原文；零隐式解析；签名 / 导出名 / 返回类型逐字不变；命中路径与结构诊断分支零改动
- 其余三处「元素不存在」：`relation_detail` / `api::bootstrap` / 写面反馈文案逐字不变（本轮 MUST NOT 接线，spec「其余三处零随动」）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `is_identifier` | 回归 | 既有 `lib_test.rs::契约op回归` 语料七例逐条复跑（`App` / `_a1` 真；`""` / `1a` / `a-b` / `App.Auth` / `类型` 假）；候选面零借用（`suggest` 自持归一函数，D-9） | 回归 |
| `is_identifier` | 边界 | 形态越界按「字符集判据 + 零长度闸」**逐例给值**：`""` / `"a\nb"` / `"a\0b"` / `"🚀"` / `"全角Ａ"` / `"a-b"` ⇒ 假；超长**合法**形态 `"a".repeat(1001)` ⇒ **真**（判据是字符集不是长度——本行 MUST NOT 写「一律为假」）；全流程零 panic、零切片 | 回归 |
| `is_fqn` | 回归 | 既有语料七例复跑（`App` / `App.Auth` 真；`""` / `App..Auth` / `src/auth` / `C:x` / `C:\x` 假） | 回归 |
| `is_fqn` | 边界 | 形态越界按三条判据**逐例给值**：`App.Auth.`（尾分隔符 ⇒ 空段）与 `.` ⇒ 假；`" "` / `"App.🚀"` / `"X".repeat(1200)` ⇒ **真**（不问段内字符、零长度闸，本行 MUST NOT 写「一律为假」）。本行同时钉住分界：尾分隔符正是档 0 的输入形态，而 `is_fqn` 判其为假 ⇒ 候选面 MUST NOT 借本 op 判「像不像 FQN」 | 回归 |
| `near` 档 0 | 正向 | corpus 上 `backend.core.archi` / `Backend/Infra/ArchiRuntime` / `Backend.Core.Archi.`（尾分隔符）⇒ 首条候选依次 `Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Core.Archi`，且各 `len() == 1`（归一后全等只出自身一条） | 新增 |
| `near` 档 0 与非档 0 的界 | 边界 | `Backend.Core.Arch`（少尾字符）⇒ 首条 `Backend.Core.Archi`（档 2 真前缀）；`Backend.Core.ArchiX`（多尾字符）⇒ 同一候选（档 3 替换）——两者都**不**进档 0（档 0 只认归一后全等，不认「看起来一样」） | 新增 |
| `near` 档 1 | 正向 | `Backend.Archi` ⇒ 唯一候选 `Backend.Core.Archi`（多余段数 1）；对照 `Backend.Infra.Archi.Agent`（多一段且 `archi` / `agent` 段链不成子序列）⇒ 空表 | 新增 |
| `near` 档 1（单段全等由档 1 覆盖） | 边界 | 单段 `ArchiRuntime` / `Store`（末段**全等**）⇒ 各恰一条，首条依次 `Backend.Infra.ArchiRuntime` / `Backend.Infra.Store`——末段全等的单段输入走档 1，档 4 不重复出线（取最低档） | 新增 |
| `near` 单段命中容器自身 | 边界 | 单段 `Backend`（等于容器自身）⇒ 首条 `Backend`（档 0 全等），次两条 `Backend.Core` / `Backend.Infra`（档 1 余段 1、FQN 序）；本行与「档 1 单段全等」配对说明：单段输入先出**最短的多余段数**，容器只在归一等时占首位 | 新增 |
| `near` 档 2 | 正向 | `Backend.Inf` ⇒ 唯一候选 `Backend.Infra`（末段真前缀）；`Backend.Infra` 作输入时该元素以档 0 出线（末段相等**不**属真前缀） | 新增 |
| `near` 档 3 | 正向 | `Backend.Infa` ⇒ `Backend.Infra`（单字符替换）；`Desktop.Components.Standard.Dialog` ⇒ `Desktop.Components.Standard.Dailog`（仓库真实错拼，相邻换位计 1——用 Levenshtein 会判 2 而漏命中） | 新增 |
| `near` 档 4 | 正向 | `ArchiRuntim`（单段、末段拼写）⇒ 唯一候选 `Backend.Infra.ArchiRuntime` | 新增 |
| `near` 档 4 只接单段 | 异常 | `Backend.Inf.ArchiRuntim`（多段 + 同一拼写错 + 前缀段不匹配）⇒ 空表（档 4 只接单段输入，多段 MUST NOT 退化成「跟任何末段比」） | 新增 |
| `near` 档 2 与档 3 并存取最低档 | 边界 | `Backend.Infra.ArchiRuntim` ⇒ 恰一条候选 `Backend.Infra.ArchiRuntime`；本行只钉首条候选与条数、**不钉档号**（Q-1：`archiruntim` 是 `archiruntime` 的真前缀 ⇒ 档 2 / 3 同时成立，档号不进呈现面） | 新增 |
| `near` 零候选四例 | 异常 | `Nonexistent` / `xyzzy` / `Foo` / `Runtime` ⇒ 各空表；`Runtime` 与 `agentruntime` 的 Damerau 距离 5 > 1，MUST NOT 因「包含该词」命中（spec「零候选退回单行原文案」） | 新增 |
| `near` 父容器不霸榜 | 异常 | `Backend.Infra.ArchiRuntim` 的候选内零 `Backend.Infra`、零输入自身（候选段少 ⇒ 档 1 不成立；段数不等 ⇒ 档 2 / 3 不成立；输入多段 ⇒ 档 4 不成立） | 新增 |
| `near` 复合错法四例 | 异常 | `Backend.Infra.Archi.Runtme` / `Desktop.Components.Agent.Message` / `Backend.Inf.AgentRuntime` / `ArchiRun` ⇒ 各空表（有意的召回边界，交给 `archi_search` 与薄概览兜底；放开「段数相等」才能接住，代价是父容器重新霸榜） | 新增 |
| `near` 前缀段全等硬闸 | 异常 | `Backend.Inf.AgentRuntime` ⇒ 空表（前缀段 `backend` / `inf` ≠ `backend` / `infra`，末段全等也不硬凑）；对照 `Backend.Infra.AgentRuntim`（同层真拼写错）⇒ 命中 `Backend.Infra.AgentRuntime` | 新增 |
| `near` 归一化不拆驼峰 | 正向 | `archi`（单段小写）⇒ 唯一候选 `Backend.Core.Archi`；`runtime` ⇒ 空表——若沿用 `search.rs::tokenize` 拆驼峰，`ArchiRuntime` 会以 `archi` / `runtime` 两段参与而命中（D-9：两处归一各自持有） | 新增 |
| `near` 归一化分隔符族与特殊字符 | 边界 | `BACKEND-INFRA-ARCHIRUNTIME` / `Backend_Infra_ArchiRuntime` / `"Backend.Infra.\0ArchiRuntim"` / `"Backend\tInfra\tArchiRuntim"` / `Backend🚀Infra🚀ArchiRuntim` ⇒ 首条候选均 `Backend.Infra.ArchiRuntime`（ASCII 小写、非字母数字一律作分隔、`\0` 与 emoji 零特殊处理） | 新增 |
| `near` 空段序列退化守卫 | 异常 | `""` / `"   "` / `"."` / `"/"` / `"🚀"` / `"\0"` ⇒ 各空表（D-6 / Q-2：空序列数学上是任何序列的子序列，不设门会命中全表并占满预算） | 新增 |
| `near` 空模型与超大模型 | 边界 | `near(&Model::empty(), "Backend")` ⇒ 空表（冷启动合法起点、零 panic）；合成 500 元素模型（其中 ≥ `MAX_CANDIDATES` + 1 条末段为 `Store`）+ 查询 `Store` ⇒ `len() == MAX_CANDIDATES`、零 panic（线性现算、零索引；夹具须保证命中数超上限，否则本行不能断言截断） | 新增 |
| `near` 超长查询串 | 边界 | `"a".repeat(1200)`（单段、1200 字符）⇒ 空表（不 panic、不越界切字符、不发生「短串对齐长串」的假命中）；对照 `"Backend\nInfra\nArchiRuntim"`（换行分隔 + 拼写错）⇒ 首条 `Backend.Infra.ArchiRuntime`（`\n` 与 `.` 同权） | 新增 |
| `near` 排序三键（档 1 多余段数） | 正向 | `Core` ⇒ 前三恰 `[Backend.Core, Backend.Core.Agent, Backend.Core.Archi]`：多余段数 1 先于 2，同余段按 FQN 字典序 | 新增 |
| `near` 排序三键（FQN 字典序） | 边界 | `Backend.Infra` ⇒ 前三条 `[Backend.Infra, Backend.Infra.AgentRuntime, Backend.Infra.ArchiRuntime]`：容器因**档 0 全等**出线在前，同余段 1 的两条按 FQN 字节序（容器不因「段少」恒占首） | 新增 |
| `near` 上限与截断位置 | 边界 | `Agent` ⇒ `len() == MAX_CANDIDATES` 且依次 `Backend.Core.Agent` / `Desktop.Components.Agent`（余段 2、FQN 序）→ `Desktop.Components.Agent.AgentBlocks`（余段 3）；第四条 `Desktop.Components.Agent.AgentError` 缺席（先排序后 `truncate`） | 新增 |
| `near` 上限常量锚定 | 边界 | 合成 `MAX_CANDIDATES + 1` 个末段同名元素 + 查询该末段 ⇒ 恰 `MAX_CANDIDATES` 条（本行零 `3` 字面量，改常量不改逻辑） | 新增 |
| `near` 声明序无泄漏 | 边界 | 同一批元素以**逆声明序**构造 `Model` ⇒ 输出 `Vec<Candidate>` 与正序构造逐字相等（全序排序，零 `model.elements` 顺序 / 哈希序渗入） | 新增 |
| `near` 纯函数性 | 边界 | 同一 `(model, query)` 连续两次调用逐字相等；内容相同而独立构造的两个 `Model` 输出亦相等（零缓存 / 零索引 / 零 `static`） | 新增 |
| `near` 多档只出一次 | 边界 | 档 2 / 3 并存的 `Backend.Infra.ArchiRuntim` 与档 1 / 档 4 语义重合的 `archi` ⇒ 结果表内每个 FQN 至多出现一次（取最低档出线） | 新增 |
| `block` 单条带摘要 | 正向 | `[Candidate { fqn: "App.Auth", summary: Some("认证域") }]` ⇒ 逐字 `  App.Auth —— 认证域`（两空格缩进、`——` 为两个 U+2014 且两侧各一空格、零尾随换行） | 新增 |
| `block` 摘要缺席 | 边界 | `summary = None` ⇒ 逐字 `  App.Auth`（零 `——`、零占位符） | 新增 |
| `block` 摘要空白 | 异常 | `Some("")` / `Some("   ")` ⇒ 归入「缺席」、只出 `  App.Auth`（D-7：只判 `Option::is_none` 会渲染出悬挂 `——`） | 新增 |
| `block` 摘要首尾空白 | 边界 | `Some("  认证域  ")` ⇒ 摘要渲染前 `trim()`，行内零双空格（逐字 `  App.Auth —— 认证域`） | 新增 |
| `block` 多条与换行 | 正向 | 三条 ⇒ 三行、`\n` 连接、零尾随换行（`lines().count() == 3` 且 `!ends_with('\n')`） | 新增 |
| `block` 空输入与条数不截断 | 边界 | `&[]` ⇒ 空串（零 `近似候选：` 空段——标题归 `dto`）；10 条输入 ⇒ 行数 == 条数（截断只属 `near`，渲染面不改写条数） | 新增 |
| `block` FQN 不截断 | 边界 | 41 字符 FQN（模型最长 `Desktop.Components.Agent.AgentSessionView`）+ 超长摘要 ⇒ 行内 FQN 逐字完整（截断只作用于摘要；FQN 必须可复制重调） | 新增 |
| `block` 摘要预算（CJK） | 边界 | 真实 61 字符 / 159 字节摘要（`Backend.Infra.ArchiRuntime` 模型原文，**超字符预算**）⇒ 摘要段 `chars().count() == SUMMARY_BUDGET`、以 `…` 结尾、前 `SUMMARY_BUDGET - 1` 个字符与原文同前缀逐字相等（按字节切会切碎多字节字符或 panic） | 新增 |
| `block` 摘要预算（ASCII） | 边界 | 70 个 `a` 的摘要（超字符预算）⇒ 摘要段恰 `"a".repeat(SUMMARY_BUDGET - 1)` + `…` | 新增 |
| `block` 摘要预算边界 | 边界 | 恰 `SUMMARY_BUDGET` 字符 ⇒ 原文照出、零 `…`（预算含 `…`，恰等即未越界）；`SUMMARY_BUDGET - 1` 字符 ⇒ 零截断；用例零 `60` 字面量 | 新增 |
| `block` 摘要含换行 | 边界 | `Some("第一行\n第二行")`（7 字符，预算内）⇒ 原文照抄、零归一、零 `…`（Q-3 定稿：归一＝新增一条 spec 没有的判据，本轮不做） | 新增 |
| `block` 摘要预算（多字节 · 字节超而字符未超） | 边界 | 40 个 `🚀` 的摘要（**字符 40 / 字节 160**）：字符在 `SUMMARY_BUDGET` 内 ⇒ **原文照出、零 `…`**、摘要段 `chars().count() == 40`。本行是「按字符计」的判别式——字节口径会在 59 字节处误截并切碎字符（panic 或替换符）；MUST NOT 断言截断（回溯项：上稿在此行误称「越界即截断」） | 新增 |
| `block` 摘要预算（多字节 · 字符超预算） | 边界 | 70 个 `🚀` 的摘要（**字符 70 / 字节 280**，超字符预算）⇒ 摘要段 `chars().count() == SUMMARY_BUDGET`、以 `…` 结尾、前 `SUMMARY_BUDGET - 1` 个字符恰为 `🚀`（截断点只落字符边界，零 panic、零替换符） | 新增 |
| `Candidate` 构造与派生 | 正向 | 两字段构造可用；`PartialEq` / `Eq` 逐字段比较、`Clone` 相等、`Debug` 输出含 `fqn`；`summary` 的 `None` / `Some` 两态可辨 | 新增 |
| `Candidate` 不进线面 | 边界 | `include_str!("suggest.rs")` 零 `serde` / 零 `specta` / 零 `Serialize`；`serde_json::to_value(&ArchiModuleDetail)` 的键集零 `candidates` / `similar` 类键（既有键集断言复跑） | 新增 |
| `MAX_CANDIDATES` | 边界 | 常量值锚定 spec 数字（`== 3`）——**本行是全文唯一引用该字面量的位置**（产品承诺锚，改预算只改本行）；`Agent` / `Core` / `Backend.Infra` 三样本逐条 `len() <= MAX_CANDIDATES`；常量定义在 `suggest.rs` 恰一处（`pub(crate) const MAX_CANDIDATES`）、`dto.rs` 零引用 | 新增 |
| `SUMMARY_BUDGET` | 边界 | 常量值锚定 spec 数字（`== 60`）——本行是全文唯一引用该字面量的位置；CJK / ASCII / 恰等 / 超一 / 多字节两例 六样本逐条摘要段 `chars().count() <= SUMMARY_BUDGET`；常量定义在 `suggest.rs` 恰一处（`pub(crate) const SUMMARY_BUDGET`）、`dto.rs` 零引用 | 新增 |
| 候选面可见性（D-8 / D-14） | 边界 | **代码面**（剔除 `//` / `///` / `//!` 起首行）`include_str!("suggest.rs")` 零 `pub fn` / 零 `pub struct` / 零 `pub const` / 零 `pub use`；`near` / `block` / `Candidate` / 两常量五个符号各恰一处 `pub(crate)` 声明（导出面零变化 ⇒ 接口定义无条目可写） | 新增 |
| `lib.rs` 接线（C4） | 边界 | `include_str!("lib.rs")` 含 `pub mod suggest;`（`search` 与 `tree` 之间）与 `#[cfg(test)] mod suggest_test;`（`search_test` 与 `tree_test` 之间），且零 `pub use suggest`；模块头 doc 清单含「候选兜底」 | 新增 |
| `module_detail` 有候选四段多行 | 正向 | `healthy_dir`（4 元素）配 `element = "app.auth"` ⇒ 全文逐字 `元素不存在：app.auth（模型共 4 个元素）\n近似候选：\n  App.Auth —— 认证域\n省略 element 参数可看全部元素薄概览`（四段、`\n` 真换行、两空格缩进） | 新增 |
| `module_detail` 候选行摘要缺席 | 边界 | `element = "App.Billing.Invoic"` ⇒ 候选行只出 `  App.Billing.Invoice`（该元素模型无 `summary`），四段结构不变 | 新增 |
| `module_detail` 零候选单行逐字 | 边界 | `element = "App.Missing"` ⇒ 逐字 `元素不存在：App.Missing（模型共 4 个元素；省略 element 参数可看全部元素薄概览）`：单行、零 `近似候选：` 行、零占位符，逐字等于本变更前文案；既有断言（`contains("元素不存在")` / `contains('4')` / `contains("共 2 个元素")`）保留且仍绿——既有未知 FQN 语料（`App.Missing` / `App.Nope` / `""` / `"X".repeat(1200)`）均零候选，`"App.🚀Auth"` 归一后出候选但既有断言只判 `is_err()` | 新增 |
| `module_detail` 空串与纯分隔符 | 边界 | `element = ""` / `"."` / `"/"` / `"   "` ⇒ 零候选 ⇒ 单行基线形（退化守卫在 `near` 入口收口，`dto` 零第二份判据；MUST NOT 命中全表、MUST NOT panic） | 新增 |
| `module_detail` 首行回显入参原文 | 边界 | `element = "App.Auth."` / `"APP.AUTH"` / `"App/Auth"` ⇒ 首行逐字含入参原文（如 `元素不存在：App.Auth.（模型共 4 个元素）`），候选首条为 `App.Auth`（不 `to_lowercase`、不剥尾分隔符、不 `trim`） | 新增 |
| `module_detail` 零隐式解析 | 异常 | 三例只差写法（大小写 / 分隔符 / 尾分隔符）均 `Err`（MUST NOT 直接返回该元素的模块详情）；文案内零 `已纠正` / `已解析为` / `已替换为`；入参零改写（首行与入参逐字相等） | 新增 |
| `module_detail` 元素总数 | 正向 | 总数取 `model.elements.len()`：`healthy_dir`（4）与两元素夹具（2）各逐字命中 `共 4 个元素` / `共 2 个元素`（两形态的首行都含该措辞，故形态与断言正交） | 新增 |
| `module_detail` 结构诊断分支 | 回归 | 坏模型（`orphanHierarchy` / 语法错 / `duplicatePath`）⇒ `Err` 含诊断 `kind` 与 `file:line`、零 `近似候选：` 行（`dto.rs` 的结构诊断分支逐字不动） | 回归 |
| `module_detail` 命中路径 | 回归 | 既有 `module_detail*` 正向用例（三资产邻域 / `api` 四字段 / `resolvedEntry` 三态 / `fileHash` / `doc` 投影零回写 / 序列化键序）逐条复跑；候选面零影响 | 回归 |
| `module_detail` 文案单点（行为等价） | 边界 | 同一次装载下 `dto::load(root).graph.model()` 与 `module_detail(root, query)` ⇒ `Err` 文本的候选块逐字等于 `suggest::block(&suggest::near(model, query))`（`dto` 不自算距离、不自拼候选行、不写字面量预算） | 新增 |
| `module_detail` 文案单点（源码自证） | 边界 | **代码面**（同一注释过滤口径）自证：`include_str!("dto.rs")` 零 `" —— "`、零 `MAX_CANDIDATES` / `SUMMARY_BUDGET`、`suggest::near(` 与 `suggest::block(` 各恰一处、`近似候选` 恰一处；`include_str!("suggest.rs")` 代码面 `" —— "` 恰一处、零 `近似候选`（D-1 / AC-1）。两文件的**注释面**含同形字样（`dto.rs` 的 `近似候选` 全文三处、`suggest.rs` 的 `" —— "` 全文两处）⇒ MUST NOT 在未过滤注释的全文上计数 | 新增 |
| 其余三处「元素不存在」 | 回归 | 源码自证：`include_str!("relation.rs")` 含 `元素不存在：{from}（模型共 {} 个元素）`、`include_str!("api/mod.rs")` 含 `元素不存在：{element}（模型共 {} 个元素）`、`include_str!("edit/messages.rs")` 的 `ElementNotFound => "元素不存在"` 与 `include_str!("edit/mod.rs")` 的 `（模型共 {} 个元素）` 逐字在位；四文件零 `近似候选` | 回归 |
| 写面事实段断言复跑 | 回归 | 既有 `edit/mod_test.rs` 的 `App.Missing（模型共 2 个元素）` facts 断言原样复跑（写面反馈本轮零随动） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（内存 `Model` 构造器） | 零 mock：`near` 只吃 `&Model`、`block` 只吃 `&[Candidate]`，`Model` / `Element` / `Candidate` 由测试内构造器直出（零 fs、零解析、零进程边界、零环境变量）；`Model { elements, relations: Vec::new() }`、`Model::empty()` 与 `element(fqn)` 沿用 `search_test.rs` 形制 | 全部 `near` / `block` / `Candidate` / 两常量用例 |
| 无 mock（真实 `TempDir` + 真实投影） | 不注入文件系统替身：`module_detail` 的模型装载、诊断合并与元素总数都依赖真实盘面（替身会让「零候选退回单行」与「结构诊断分支」两臂不可辨） | `module_detail` 全部用例 |
| 无 mock（拒绝替身 `suggest`） | 不替身 `suggest` 与 `dto` 之间的调用：候选与行形都由真实 `suggest` 产出。替身会让 AC-1 的「单点」失去可判形态（`dto` 即使自拼候选行也照样绿） | 两形态逐字 / 首行回显 / 零隐式解析 / 文案单点行为等价 |
| 无 mock（源码自证 `include_str!`） | 单点、可见性、接线与零随动断言直接读真实源文件（`dto.rs` / `suggest.rs` / `lib.rs` / `relation.rs` / `api/mod.rs` / `edit/messages.rs` / `edit/mod.rs`），零环境垫片、零读盘抽象；形态类断言一律先剔注释行再计数 | 文案单点 / 可见性 / `lib.rs` 接线 / 其余三处零随动 / 不进线面 / 两常量单点 |
| 无 mock（零时钟 / 零网络 / 零子进程 / 零随机） | 判据全是纯计算，无外部输入面；唯一"外部状态"是 `TempDir` 的进程内目录名前缀（`AtomicU64` 计数器），不影响断言 | 全部用例 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|----------|----------|--------------------|------|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/suggest.rs`（新增） | 五档十行 / 召回边界四行 / 归一化五行 / 排序两行 / 上限两行 / 纯函数性一行 / 多档只出一行 / `block` 行形七行 / 预算七行 / `Candidate` 两行 / 两常量两行（`near` 与 `block` 两个 crate 内入口直接观察）；私有 `segments` / `tier` / `within_one_edit` / 行渲染 / 摘要截断只经这两个入口间接观察，**不另设直接用例** | `design.md` C1 / C2 与本模块文档面地图的「候选兜底」行（`suggest.rs` + 一句理由）；`lib.rs` 的 `pub mod suggest;` 调用链 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（改） | `module_detail` 九行（四段多行 / 摘要缺席候选行 / 零候选单行 / 空串与纯分隔符 / 首行回显 / 零隐式解析 / 元素总数 / 单点行为等价 / 单点源码自证）+ 结构诊断分支与命中路径两行回归；私有 `missing_element_error` 只经 `module_detail` 观察；其余投影入口（`graph_view` / `module_overview` / `search` / `change_summary`）由既有 `dto_test.rs` 原样复跑 | `design.md` C3 与变更清单「修改文件」行（本层只拼首行 + 末句 + 零候选回退，零距离计算、零候选行拼接） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（改） | 编译闭合（`crate::suggest::near` / `block` 在测试里可解析即证明 `pub mod suggest;` 在位；`#[cfg(test)] mod suggest_test;` 的挂载行由 `suggest_test.rs` 内的用例编译闭合——文件已在实现相位与挂载行同批建出）+ `lib.rs` 接线一行（零 `pub use suggest`、doc 清单含「候选兜底」） | `design.md` C4 / D-14 / D-15 与变更清单「修改文件」行（两行声明 + 一行 doc） |

---

## 不可测试项

1. **契约面（接口定义）不含本次变更条目——判定结论，不是缺口；回溯销账项**：`Backend/Core/Archi.schema.json` 在盘且可解析，`$defs {}`（零具名类型）+ 两个既有 op `is_identifier` / `is_fqn`；`design.md` 本稿「公共函数 / API」与「类型定义」两表**零新增 / 零修改行**，候选面五个符号（`near` / `block` / `Candidate` / `MAX_CANDIDATES` / `SUMMARY_BUDGET`）一律 `pub(crate)`（D-8 / D-14），`dto::module_detail` 的签名 / 导出名 / 返回类型逐字不变 ⇒ 本变更**零 external 导出**，`.schema.json` 无条目可写。双向核对结论：设计侧无「契约缺失的条目」，契约侧无「设计未说明的条目」，两处**一致**（上稿登记的「契约与 `design.md` 一致性缺口」由此作废；上稿「接口面留白 / 无可用契约」的措辞亦作废——事实是「在盘且两条 op，本变更无导出可写」）。后果：新增行为只能在 crate 内面观察 ⇒ 用例落 `suggest_test.rs` / `dto_test.rs`（crate 内测试直接访问 `pub(crate)` 面，MUST NOT 为测试放宽可见性、MUST NOT 新增 `pub use`）；两条既有 op 只作零改动回归锚，不承担本次行为的判据。
2. **`is_error` 恒真 / 响应体恒空 / `cap_result` 截断单点（AC-4 后半）**：三个判定与 `Err` 的执行体拼装全在 `crates/infra/agent`（proposal「禁止修改模块」`Backend.Infra.AgentRuntime`：`src/sdk/archi_tool.rs` 只透传 `dto` 的 `Err`，零拼装、零判据，`ToolTier` / 注入矩阵 / 六句描述逐字不变），本变更零 diff ⇒ 不设测试单元（out_of_scope）。既有 `archi_tool_test.rs` 的「元素不存在 ⇒ `Err`（`is_error`）」断言在实现后仍应保持绿：`Err` 仍是 `Err`，总长 ≈ 200 字符摘要 + 固定两句，远低于单结果上限；该复跑由执行门禁承接，本文不复制命令。
3. **版本行（AC-8 后半）**：`packages/desktop/package.json` 的 `0.7.47 → 0.7.48` 与 `src-tauri/Cargo.toml` 的 crate 版本行逐字不变，是文件读数；`package.json` 属 `### 无归属`（不落任何元素 `path` 覆盖）、全仓无「断言版本号」的测试约定 ⇒ 无测试单元，核对动作由收口相位做 `git diff`。
4. **spec delta 文本形态（AC-8 前半）**：一个能力目录 `desktop-archi-agent`、`MODIFIED ×1`、`#### Scenario:` 恰 19 条（标记恰 4 个 `#`）、`## Module Contract` 五段齐备、每条 `### Requirement` 带 SHALL / MUST —— 规格文本形态核对，不是代码测试面。
5. **零外溢的读数组（AC-7）**：`crates/infra/agent/**` / `crates/infra/archi/**` / `src-tauri/src/**` / `src/**`（含 `src/types/generated/**`）/ `crates/core/archi/src/{relation.rs,api/**,edit/**,graph.rs,model.rs,parse/**,tree.rs,diff.rs,scan/**,drift/**}` / `.dev-team/architecture/graph/model/*.toml` / `.i.rs` / `.i.ts` / `crates/core/workflow/src/prompts/**` / `archi-knowledge.md` / `src-tauri/Cargo.toml` 的零 diff，以及 `archi_drift` 的 54 元素 / 142 关系 / `structuralErrors = []` / `warnings = 27` / `suppressed = 1` / `apiFindings.total = 94`（含逐条 `target` 清单）—— 是 `git status` 与 `archi_drift` 读数，不含单元测试面（文案面已在章节里以源码自证与既有断言复跑覆盖）。
6. **架构写面（AC-9）**：拓扑与登记零改动（本相位零 `archi_element` / `archi_relation`）、`.dev-team/architecture/models/Backend/Core/Archi.md` 两处初稿在位且文档内零导出名（资产已在盘核对通过，见文首「契约资产核对」）、`.schema.json` 零写入、零 `archi_generate`（`.i.*` 逐字节不变）—— 都是写入事实与 `git status` 读数；文档与拓扑无「断言文档正文」的测试约定，不设测试单元。
7. **档号（内部排序键）无观测面，且 spec 括号与档表口径不一**：档号不进呈现面（`Candidate` 只有 `fqn` / `summary`，D-2）⇒ 无断言面；`Backend.Infra.ArchiRuntim` 在 spec 的 scenario 括号里记为「档 3」，而按档表 `archiruntim` 是 `archiruntime` 的**真前缀** ⇒ 取最低档为 **2**（`design.md` Q-1 已裁：实现按档表取最低档，观测面无差——首条候选与条数都不变）。故本设计的该样本**只钉首条候选与条数、不钉档号**；真正的档 3 样本用 `Desktop.Components.Standard.Dialog → Dailog` 与 `Backend.Infa → Backend.Infra`。spec 括号里的字若要校正，属后续 delta 修订，不在本变更内动 spec。
