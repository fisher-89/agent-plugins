# 变更流程接入架构契约面：设计与落点

workflow_type: requirement

## 0. 本文状态

目标：让变更流程（proposal → dev-design → test-design → implement → code-review）真正接入架构契约面，做到**契约优先**——契约在起草相位定稿，实现相位只对着契约写代码。

| 条目 | 状态 |
|---|---|
| **A. 契约优先**：生成面放宽入口存在判据，允许新模块提前生成 i 文件 | 已定案 |
| **B. dev-design 加确定性 ApiGenerate 步（Evaluator 之前）** | 已定案 |
| **C. implement 优先继承 i 文件类型** | 已定案（依赖 A + B） |
| **D-1. test-design**：有契约面时严格按契约测；章节左侧写模块根 | 已定案 |
| **D-2. test-execution**：覆盖率不足的 ①②③ 归因注入决策步背景知识 | 已定案 |
| **E. code-review：新增 C11（协议有、代码无 / 语义不符）；补 `archi_api`；orphaned 本轮不做** | 已定案 |

数据基线核对于 `HEAD = 7443ca34`（其后提交 `7643f5b1` 退役了脚本面，本文按退役后形态书写）。

---

## 1. 基线：当前代码事实

### 1.1 相位流水线

```
initialize → proposal → dev-design → test-design → implement → test-gen → test-execution → code-review → acceptance → archive

步序：
  initialize     [Clean, StaticCheck, ArchiCheck, TestExecution]    全 Terminal
  proposal       [Executor, Evaluator]
  dev-design     [Executor, Evaluator]
  test-design    [Executor, Evaluator]
  implement      [Executor, StaticCheck, ArchiCheck, Evaluator]     前两门 FeedbackLoop
  test-gen       [Executor, StaticCheck, Evaluator]
  test-execution [TestExecution, MutationTest]                      双 Escalate，零 agent
  code-review    [Evaluator]
  acceptance     [Evaluator]
  archive        [Preflight, Commit, Rebase, ResolveConflicts, Merge, SpecSync, Cleanup, Seal, Finalize]
```

**中间三个相位（proposal / dev-design / test-design）零编译门禁**——这是 A / B 方案成立的关键前提。

### 1.2 契约资产与门禁

```
┌──────── 契约资产（架构域 `.dev-team/architecture/`，不在 change 目录内）────────┐
│ graph/model/*.toml          模型：拓扑 + api / entry / path / doc 状态指针       │
│ models/**/*.schema.json     接口：唯一凭据、手写真相                             │
│ models/**/*.md              理由：无结构文档，读面零解析                         │
│ graph/INDEX.toml + **/*.i.rs / *.i.ts    生成物：勿手改、入仓                    │
└──────────────────────────────────────────────────────────────────────────────────┘
      ▲ 写：仅 proposal / dev-design 的 executor（相位锁两把）
      │ 读：任意相位经 archi_* 工具
      ▼ 生成：archi_generate 工具（写盘经 ArtifactWriter 端口 → write_artifacts 单点）

门禁各看见什么：
  StaticCheck = `pnpm run check`
              = server:check → bindings:export → client:check     （三段；api:check 已退役）
              ⇒ 编译 + lint + 类型绑定；零生成物新鲜度守卫
  ArchiCheck  = 进程内 drift 判定（只调 api::findings）
              ⇒ 归属 / 依赖 + apiFindings 十判据（契约 vs 代码）；不含生成物新鲜度
  Evaluator   = LLM 读产物
              ⇒ code-review / acceptance 今天只有 archi_module，零接口协议判据
```

### 1.3 现场数字

| 项 | 值 |
|---|---|
| 元素 | **54** |
| 关系 | **127** |
| `api = "none"` 元素 | 2 |
| 显式 `entry` 的元素 | **2**（`Backend.Shell` → `src-tauri/src/lib.rs`；`Backend.Tools.ExportBindings` → `src/main.rs`） |
| schema 文件 | 12 份，其中**非空 3 份**（Foundation 9 op / ArchiRuntime 3 / Archi 2），其余 9 份是空 schema（留白） |
| `.i.rs` | **3 份**（core/archi、core/foundation、infra/archi） |
| `.i.ts` | **0 份** |

### 1.4 i 文件是编译期见证，不只是产物

```rust
// core/foundation/src/lib.i.rs（生成物）
const _: fn(&str) -> bool = super::layout::is_archi_rel_path;   // 参数数或类型不符即 E0308
```
```rust
// infra/archi/src/lib.rs
#[path = "lib.i.rs"] mod api_gen;
pub use api_gen::*;        // 类型也在这里；手写 impl 落 runner.rs / report.rs
```

⇒ 契约写到代码前面 + 立刻生成，会让 `.i.rs` 的见证指向尚不存在的函数 ⇒ 整 crate 不编译。

---

## 2. 四条诉求 × 现状

| # | 诉求 | 现状 | 缺口 |
|---|---|---|---|
| 1 | proposal / dev-design 更新文档与接口协议，**生成 i 文件** | 写权、接口面纪律、`archi_generate` 工具、prompt 说明均已就位 | **新模块生成不出来**——`render_all` 要求入口在盘（定案 A 解决） |
| 2 | test-design **有契约面时严格按契约 API 测**，否则降级按文件 | 已下发 `archi_module`，prompt 有「取 `ops` / `types` 核对 design 的公共 API」 | 只有**核对一致性**，没有**派生**（定案 D-1） |
| 3 | implement **优先继承 i 文件类型** | prompt 定成「不改契约、生成物过期按 `remedy` 交用户」 | 无「先读 i 文件、不重复声明类型」的指令；且新模块无 i 文件可继承（定案 A + B 解决） |
| 4 | code-review **检查模块文档 / 接口协议 / 代码一致** | 只有 `archi_module`；C1–C10 无契约条目 | 缺 C11 + `archi_api`；orphaned 盲区**本轮不做**（定案 E） |

---

## 3. 定案 A：契约优先（放宽入口存在判据）

### 3.1 阻塞点只有一行

```rust
// core/archi/src/api/paths.rs:448
if !root.join(&declared).is_file() {
    return EntryState::Invalid(EntryProblem::NotOnDisk { entry: declared });
}
```

它之后的派生**全是纯字符串、零 IO**：

```
form_of(entry, element)           根 == 入口 ? SingleFile : 入口以 src/lib.rs 收尾 ? Crate : SubdirModule
language_of(entry)                扩展名 → Rust / TypeScript / Unknown
generated_path(root, entry, kind) <入口目录>/<入口主干>.i.<rs|ts>
```

⇒ 「模块是目录还是文件 + 生成物落哪」在 `entry` 声明那一刻就全定了，不需要文件存在。

### 3.2 规格内部本来就不对称

| 面 | 不在盘时 | 档位 | 规格原文 |
|---|---|---|---|
| `path` | `PathNotFound` | **warn** | 尾句明写「**先行声明可忽略**」（`desktop-archi-model:565`） |
| `entry` | `Invalid(NotOnDisk)` | **判无效** | `desktop-archi-model:61` 四条判据之一「存在 = 盘上必须有」 |

模型对 `path` 早就允许先声明后落地，`entry` 却不允许。**这不是新造能力，是补一处不一致。**

#### 3.2.1 逐字核实：什么情况才会触发 `NotOnDisk`

只看规格容易误判成「契约优先要往正当性清单里加第三类」。实际读 `entry_candidates` 的三条路径后，结论不同：

```rust
① 显式 entry（归一后）           → [entry]
② 文件型根（末段有扩展名）        → [<root>]       根文件自身即模块
③ 目录型根（按序取首个落盘者）    → [<root>/src/lib.rs, <root>/mod.rs,
                                     <root>/index.ts, <root>/index.tsx]
```

⇒ **「已有入口且文件在盘」走 ②③，命中即 `Resolved`，根本不触发存在判据。**
⇒ **只有一种形态落到 `NotOnDisk`：显式声明了 `entry`，而那个文件不在盘。**

而 `spec:63` 又规定显式 `entry` 只在该「约定默认指不到」时才正当。两个事实叠起来，`NotOnDisk` 在当前规格下**几乎是不可达状态**——它是为「先声明、后落地」准备的通道，却被「正当用法只有两类」挡住了入口。

#### 3.2.2 修法选择：清单式 → 原则式

| 方案 | 措辞 | 副作用 |
|---|---|---|
| A. 放宽清单 | 「只有两类」改成「三类」，加「新模块契约先行时可预声明入口」 | 保留穷举清单这个易腐形态，将来有第四类还得再改 |
| **B. 改写为原则 + 显式例外**（采用） | 删穷举，写「显式 `entry` 用于约定默认指不到的场合」，再把「契约先行时新模块可预声明未落盘的入口」作为**关于存在判据的例外**列出 | 清单形态消失；例外挂在「存在」而不是「正当用法」上，语义归位 |

选 B 的理由：`spec:63` 那两类本质是**同一条原则的两个例子**（约定默认指不到），本来就该写成原则；而契约先行的例外**管的是存在判据，不是冗余性**——它该挂在解析链说明里，不该塞进「正当用法」话题。

#### 3.2.3 要改的四处（精确替换文本）

**① `desktop-archi-model:61` —— 存在判据改为「按消费面而异」**

现在（节选）：

> 四条判据（基准 / 落位 = 某条 `path` 或目录型 `path` 之内 / **存在 = 盘上必须有** / 跨元素唯一）与三态解析链（声明 → 语言约定默认 → 无入口）归 `desktop-archi-api`「生成物落点与入口查找」……

改为：

> 四条判据（基准 / 落位 = 某条 `path` 或目录型 `path` 之内 / **存在** / 跨元素唯一）与三态解析链（声明 → 语言约定默认 → 无入口）归 `desktop-archi-api`「生成物落点与入口查找」。**其中「存在」按消费面而异**：检查面（判据、投影、`bootstrap`）要求文件在盘；**生成面（生成物落点与 `INDEX.toml` 的 `generated` 列）信任声明、跳过在盘检查**——契约先行的新模块因此可获得生成物。两面共用同一条解析链，唯一差别是存在判据（见 `desktop-archi-api`）。

**② `desktop-archi-model:63` —— 穷举清单改为原则 + 例外**

现在（节选）：

> 单文件根元素（`views/welcome-view.tsx` 一类）MUST NOT 声明 `entry`——它的根文件就是入口，声明即冗余；显式 `entry` 的正当用法只有「约定默认指不到」的两类：目录型壳（`src-tauri/src/` → 显式 `src/lib.rs`）与二进制 crate（只有 `src/main.rs`）。

改为：

> 单文件根元素（`views/welcome-view.tsx` 一类）MUST NOT 声明 `entry`——它的根文件就是入口，声明即冗余。显式 `entry` 的正当用法是**约定默认指不到**的场合（目录型壳 `src-tauri/src/` → `src/lib.rs`、二进制 crate 只有 `src/main.rs` 两例同属此原则）；**契约先行时新模块可预声明尚未落盘的入口**，这是「存在判据按消费面而异」的**显式例外**（见 `desktop-archi-api`），与上一条禁令不冲突：该例外只管「文件还没落盘」，不管「文件已存在时的风格选择」——已存在的单文件根元素仍 MUST NOT 声明 `entry`。

**③ `desktop-archi-model:125` scenario —— 补一个新模块预声明用例**

现在：

> - **WHEN** 解析三份模型：一份省略 `entry`、一份对目录型壳 `Backend.Shell`（…）写 `entry = "…/src/lib.rs"`、一份写 `entry = ["./a.rs", "./b.rs"]`
> - **THEN** 前者投影出 `entry = null`（字段不省略）；中者逐字读出该字符串（…）；后者报 `invalidValue`（…）

改为四份模型，THEN 补一句：

> - **WHEN** 解析四份模型：① 省略 `entry`；② 目录型壳 `Backend.Shell` 写 `entry = "…/src/lib.rs"`；③ **新模块预声明 `entry` 而该文件尚未落盘**；④ 写 `entry = ["./a.rs", "./b.rs"]`
> - **THEN** ① 投影 `entry = null`；② 逐字读出该字符串；③ **解析成功且 `entry` 逐字保留**（存在判据不属模型解析面；检查面判 `NotOnDisk`、生成面照常产出）；④ 报 `invalidValue`

**④ `desktop-archi-api`「生成物落点与入口查找」——双解析面**

（实现细节见 §3.4 / §3.5；此处只给 spec 措辞。）该能力的解析链段落增两句：

> 入口解析 SHALL 提供**同一解析链的两个消费面**：`entry_state`（检查面，含在盘判据，三态语义不变）与 `generation_entry`（生成面，声明即信任）。生成面的消费者 SHALL 恰为两处——生成物渲染（`render_all`）与 `INDEX.toml` 的 `generated` 列派生；判据面（`apiMissing` 等）、投影面与 `bootstrap` MUST NOT 换用生成面（换用会让契约先行中间态误报 `apiMissing`，且 `bootstrap` 本需读源码抽符号）。
> 生成面的信任规则 SHALL 为三条：声明了 `entry` ⇒ 信任并跳过在盘判据；文件型根 ⇒ 取根自身；**目录型根且未声明 `entry` ⇒ 仍 `Absent`**（四个候选靠「首个落盘者」定序，全不在盘时无从选择，MUST NOT 用语言 / 位置启发式替代）。

#### 3.2.4 一处曾经误判：`Desktop.GeneratedBindings` 不是「待解决的盲区」

14 个前端目录型根元素里 13 个有约定 `index.ts(x)` 入口，**只有 `Desktop.GeneratedBindings` 没有**（`src/types/generated/` 下只有生成产物）。它无显式 `entry`、目录型根、四候选全不落盘 ⇒ 解析为 `Absent` ⇒ 零生成物。

**初看像是「契约先行要解决的现成样本」，实际不是。** `desktop-archi-api` spec 明写它是刻意设计：

> 「无入口」是合法终态……本仓现基线**恰一例**（生成物中继元素 `Desktop.GeneratedBindings`：目录内是三个叶子文件、没有 `index.ts(x)`，且它 **`api = none`** 已退出入口判据 ⇒ 零 `apiEntryMissing`）……反向也 **MUST NOT** 为消一个 `Absent` 而给生成目录造 `index.ts`（**生成目录不是模块入口，造了即造假入口**）。

其模型声明也确认 `api = "none"`（`06-frontend.toml:191`）。⇒ **它是「`Absent` 是合法终态」的正面样本，不是缺陷。给 `GeneratedBindings` 补 `entry` 是错的**（会造假入口 + 违反 `api = none` 的留白）。

由此浮出一个真实问题：**A 在本仓没有可验证的正例**。

| 模块形态 | A 是否必要 | 本仓实例 |
|---|---|---|
| 已有入口（在盘） | 不需要——现在就能生成 | 2 个显式 entry + 12 个目录 index + 前端单文件根，全部走 ②③ |
| `api = none` 且刻意无入口 | **不该生成** | `GeneratedBindings`（1 例） |
| 新模块（尚无任何源文件） | **需要 A** | **本轮 0 例** |

⇒ A 是为「未来新增模块」铺路的**前置能力**，它的验收只能靠单测构造（临时目录 + 预声明 entry），无法在本仓真实基线上找到正例。这一点必须写进 proposal 的验收标准，否则 acceptance 会找不到可执行证据。

### 3.3 陷阱：不能直接放宽 `entry_state`

```
放宽 entry_state
   ├─ render_all:495   靠 Resolved 生成           → 提前生成 OK
   └─ check.rs:131     靠 Resolved 才做 ⑤⑥ 判断   → 也放行了（坏）
                          导出集：element_symbols 读不存在的文件 → 空
                          ⇒ 接口声明的 op 全部「代码里没有」
                          ⇒ apiMissing —— error 档、进 gating、进 passed
                          ⇒ archi-check 立刻红
```

档位（`api/drift/report.rs`）：`error` 恰两项 `apiMissing` / `apiSignatureMismatch`；`off` 恰 `apiUndeclared`；其余七项 `warn`（含 `apiEntryMissing`）。**契约先行的中间态会被门禁判死。**

### 3.4 方案：拆双解析面

```rust
// paths.rs：同一条解析链，唯一差别 = 存在判据
fn resolve(root, elements, element, require_present: bool) -> EntryState
pub fn entry_state(...)      -> EntryState { resolve(..., true)  }   // 检查面：三态不变
pub fn generation_entry(...) -> EntryState { resolve(..., false) }   // 生成面：信任声明
```

**换生成面的消费者恰两个：**

| 消费者 | 作用 | 备注 |
|---|---|---|
| `mod.rs:495` `render_all` | 产出 `.i.rs` / `.i.ts` | 主目标 |
| `mod.rs:973` `generated_path_of` | 被 `index_entries:555` 用于 `INDEX.toml` 的 `generated` 列 | **必须同批换**，否则文件已落盘而索引说「无生成物」，自相矛盾 |

**不换（保持检查面）：**

| 消费者 | 理由 |
|---|---|
| `check.rs:131` ⑤⑥ 门控 | 换即 `apiMissing` 误红（见 3.3） |
| `api_ref_of:877` | 投影面如实显示「入口还没落盘」 |
| `bootstrap:683` | 它要**读源码抽符号**，新模块无源可抽——对新模块本就无效（既知边界） |

### 3.5 生成面的信任规则（三条）

```
声明了 entry             → 信任，跳过 is_file
文件型根                 → 取根自身（scan::is_source_file(path[0])）
目录型根且未声明 entry   → 仍 Absent，不生成
```

第三条是不得已：`entry_candidates` 的候选 ③ 是 `[<root>/src/lib.rs, <root>/mod.rs, <root>/index.ts, <root>/index.tsx]`，**靠「首个落盘者」定序**；文件一个都不在时无从选择（`index.ts` 还是 `index.tsx`？）。加语言 / 位置启发式等于第二份判定，不做。

⇒ 由此得到一条清晰纪律：**新模块要提前生成 ⇒ 必须显式声明 `entry`**。

### 3.6 附带必改

`check.rs:242` 的 `NotOnDisk` 文案现在是「声明的入口 `X` 不在盘上——**写接口定义之前先修入口或删掉声明**」，与契约优先方向相反，改为「入口尚未落地（契约先行中间态）」。

### 3.7 代价

1. **已有 crate 扩 op ⇒ 红窗变长**（**已裁定：可接受，不加 prompt 约束**）：`.i.rs` 的签名见证立刻悬空，从 proposal 红到 implement 的 StaticCheck。中间三相位零编译门禁 ⇒ 对流程无害，只对 agent 途中 `cargo check` 与本机开发有噪声。**新 crate 安全**（不在 `Cargo.toml` 的 `members`，无人编译）。
   ⇒ 明确**不**在 proposal / dev-design 的 prompt 里加「此阶段勿跑 cargo」——红窗是可接受的代价，额外纪律反而增加提示词负担，且这类禁令无法自验。
2. **前端比后端危险，但无需为本条变更新增判据**（**已裁定**）：`cargo` 按 `members` 编译，孤儿 crate 目录不可见；`tsc` / `vp check` 按 `src/**` include 扫——孤儿 `.i.ts` 会被编译，若 reexport 到尚未生成的 `.i` 则 `client:check` 红。
   ⇒ **`knip` 是当前项目的生态工具，其行为 MUST NOT 作为本变更的判据依据**。§3.5 的三条信任规则即为全部判据，**不新增**「新模块 schema MUST NOT 含跨元素 `$ref`」这类限制——含透传时连带生成是使用者的责任，不是 schema 的形态禁令。

---

## 4. 定案 B：dev-design 确定性 ApiGenerate 步

### 4.1 为什么需要这一步

`artifact_check` 当前的全部调用点只有三处：agent 工具 `archi_api(check)`、前端 IPC `archi_api_check`、`remedy` 内部判定。**没有相位步、没有 before_done、没有 check 链**。

⇒ `desktop-archi-agent` spec 那句「契约冻结的 implement 期生成物恒新鲜」依赖一个**无守卫的假设**：起草相位确实调了 `archi_generate`。漏调 ⇒ implement 期生成物陈旧，而 implement 因相位锁无权生成 ⇒ 流程停在等用户。

**契约优先（A）之后这个缺口更尖**：生成物对新模块也可能存在，陈旧面变大。

### 4.2 步序：放在 Evaluator **之前**，不是末尾

```
提议 [Executor, Evaluator, ApiGenerate]     ← 有坑
  Evaluator pass 之后 executor 再为修生成失败去改契约
  ⇒ evaluator 刚判过的「D10 变更清单与 tasks 一致」立刻失效，要重判

定案 [Executor, ApiGenerate, Evaluator]
  ① executor 写完契约 → ② 机械生成（幂等）→ ③ evaluator 评估
  ✔ evaluator 看到的是新鲜生成物，可顺带加一条「生成物 ↔ 契约一致」的 checklist
  ✔ evaluator fail → 回溯 executor → 再生成（幂等，零额外成本）
```

### 4.3 `on_fail`

取 `Some(OnFail::FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT })`（3 次，与 implement 的 archi-check 同源同预算）：生成失败 = schema 过不了 `validate_schema` 九道闸或 IO 失败，诊断注入**同一 executor 会话**让它修契约——正是写权相位该干的事。超限升格相位 fail。

### 4.4 精确触点（12 处，按依赖序）

| # | 层 | 文件 | 改动 |
|---|---|---|---|
| 1 | orchestration | `port.rs` | `ToolCommand::ApiGenerate { change_id }` + `ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)` + 新 `struct ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }` + 新 `trait ArtifactGenerateRunner`（不塞进 `ArchiCheckRunner`：一个 runner 一件事，且那是只读判定） |
| 2 | | `steps.rs` | `LocalToolSteps` 加 `generate` 字段 + `new()` 形参 +1 + `execute()` 分派 |
| 3 | | `walker.rs` | `run_step` 加 `StepNode::ApiGenerate` 分派 + `step_api_generate` 执行体（照 `step_static_check` 的 FeedbackLoop 臂） |
| 4 | | `state.rs:48` | `ChangeStepKind::ApiGenerate` + `as_str() = "api_generate"`（DTO / specta ⇒ 必然改生成物） |
| 5 | workflow | `state.rs` | `StepNode::ApiGenerate` + `as_str()` |
| 6 | | `phase_table.rs:159` | `DEV_DESIGN_STEPS` → `[Executor, ApiGenerate, Evaluator]` |
| 7 | | `phase_table_test.rs` | 撞 4 处 `steps.len()` 硬断言（:1458 / :2135 / :3546 / :3557）+ 步序断言 + `corpus_golden_test` |
| 8 | infra | `infra/archi/src/` | 新 runner 实现，委托 `archi::api::workspace_render` + `api_artifacts::write_artifacts`（零新增依赖：`archi` 与 `foundation` 已在该 crate 依赖表） |
| 9 | shell | `commands/change_flow/mod.rs:227` | 装配 +1 行 |
| 10 | frontend | `views/changes/flow/run-state.ts` | `normalizeKind` 加 `'api_generate' → 'apiGenerate'`；`stepWord` 加反向；`groupOf` 走 default 归 `toolStep` |
| 11 | | `bindings:export` | `bindings.ts` / `bindings.zod.ts` 重生成（勿手改） |
| 12 | | `run-state.test.ts` | 步骤词汇 22 → 23（词汇表 / 逐词对拍 / 身份键三处锚） |

**spec 三份**：`desktop-workflow-write-face`（步序 + step 种类清单）、`desktop-archi-agent`（机械生成触发点）、`desktop-change-flow-view`（步骤词汇值数）。

### 4.5 spec 必补的那句话

`desktop-archi-agent` 现在的论证是：

> 生成物的渲染输入只有 schema，代码变化不影响生成物 ⇒ 契约冻结的 implement 期生成物恒新鲜，不给即正确

**缺的是机制前提**（「契约变化后生成物会被更新」）。改写形态：

> ……代码变化不影响生成物；**dev-design 相位的 ApiGenerate 确定性步在 evaluator 之前机械生成一轮**（渲染输入只有 schema ⇒ 该步之后契约不再变化）⇒ implement 期生成物恒新鲜，不给即正确

### 4.6 零改动面（同批断言，不是省略）

`archi_generate` 工具本身、`archi_api` 三动作、`ArtifactWriter` 端口、`write_artifacts` 幂等语义、注入矩阵八行、相位锁两把——全部逐字不变。本变更只加「谁在什么时候调它」。

---

## 5. 定案 C：implement 继承 i 文件类型

### 5.1 前提链

```
A（放宽入口）   → .i.rs 对新模块也能提前生成
B（确定性生成） → .i.rs 在 implement 开相时已由 dev-design 生成
C（继承类型）   → implement 读 i 文件、不重复声明类型、只写 impl
```

**A 之前 `render_all` 对新模块恒零产出，B 只对存量模块有用。** A 是 C 能成立的关键。

### 5.2 相位锁现状（已核实，无需改动）

`model_write_lock` 返回**两条**规则：

```
**/{archi_graph_model_rel_dir}/**    模型      session_lock_template
**/{archi_models_rel_dir}/**         契约资产  contract_lock_template
```

implement 既改不了模型也改不了契约——这正是 C 想要的不变量，**已就位**。

### 5.3 待做的改动

`implementation-generator.md` 补一条纪律（Class B，下一条变更生效）：

> 本模块若已有 `<入口主干>.i.rs` / `.i.ts`（dev-design 相位已生成），**先整读它**：类型定义以它为准，MUST NOT 在别的文件重复声明同名类型（会 `E0428`）；`impl` 块写在本模块任意手写文件，照 `impl LocalArchiCheck` 的既有写法。

### 5.4 验证边界（已裁定）

`.i.ts` 当前**零实例**，所以 C 对前端只能是**预防性**的——本轮接受「C 只在 Rust 侧可验证」。这不算缺口：C 的语义（先读生成物、不重复声明类型、`impl` 另置）两语言同构，Rust 侧跑通即可作为机制证据；`.i.ts` 落地时按同一纪律适用。

### 5.5 一个易混的分工

dev-design 的 evaluator 评估的是 `design.md` / `tasks.md`，**判 pass 不等于契约正确**；生成物本身的正确性由 implement 的 StaticCheck（`cargo check` 验证签名见证）兜住。两件事不要混。

---

## 6. 定案 D-1：test-design —— 契约面优先的测试设计

### 6.1 原则

**有契约面 ⇒ 严格按契约 API 测试。** 不再有「文件级兜底补覆盖率」这条路。

契约面（schema 的 `properties` 里带 `x-function` 的键 + `$defs` 里非纯 `$ref` 的类型）**就是**这个模块该被测的公共接口清单。测试设计不再从 `design.md` 的「公共函数 / API」子表猜，而是从契约资产派生。

### 6.2 设计期只判「契约面覆盖」，不判代码覆盖率

这是一个必须划清的边界：

| 覆盖 | 判定时点 | 判据 | 归属 |
|---|---|---|---|
| **契约面覆盖** | **test-design（设计期，静态可判）** | schema 的每个带 `x-function` 的 `properties` 键 + 每个非纯 `$ref` 的 `$defs` 类型，是否都有对应用例 | 本节（test-design） |
| **代码覆盖率** | **test-execution（执行期）** | lines 90 / branches 85 / functions 90 | 见 §7（test-execution / 决策步） |

设计期手上只有产物与契约，**没有任何执行数据**——所以 test-design 只能对前者负责。后者是执行期事实，归 test-execution 的裁定（§7）。

⇒ 由此一条硬纪律：**覆盖率归因 MUST NOT 写进 `test-design.md`**，也不作为 test-design evaluator 的判据。测试设计的产物里只有「契约面每个 op / type 都有用例」这条静态自检。

### 6.3 章节形态：复用既有格式，左侧写模块根

保住 T8-U1（`###` 标题含 `->`，两侧为路径），**只把左侧从「源文件」放宽为「源文件或模块根」**：

> 三级标题：`[模块根路径] -> [测试文件路径]`
> 四级标题 ①：`待测功能` ← schema 的 properties（x-function 键） + `$defs` 非纯 ref 类型
> 四级标题 ②：`用例` ← 契约面声明的场景 + 场景异常 + 边界
> 四级标题 ③：`Mock策略`

- 一个模块根可出现多次（每次配一个测试文件）——`core/foundation` 的测试分散在 `cancel_test.rs` / `identity_test.rs` / `layout/mod_test.rs` 等。
- 既有先例已支持「左侧 ≠ 同目录同名源文件」：历史 change 里有 `### .../src/lib.rs -> .../edit/mod_test.rs`。

### 6.4 要改的三处（全部落在 test-design 相位内）

**`test-design-planner.md`**

| 位置 | 改动 |
|---|---|
| 过程 4a | `### <源文件> -> <测试文件>` 放宽为「**有契约面 ⇒ 左侧写模块根**，否则写源文件」（后者是降级路径） |
| 过程 4b | **有契约面 ⇒ `#### 待测功能` 从 schema 派生**（`properties` 的 `x-function` 键 + `$defs` 非纯 `$ref` 类型），不再从 `design.md` 的「公共函数 / API」子表筛；无契约面 ⇒ 维持现状 |
| 过程 4c | 用例必须覆盖契约声明的场景 + 场景异常 + 边界 |
| 新增自检 | 契约面每个 op / type 至少被一行用例覆盖（设计期静态可判） |

**`test-design-evaluator.md`**

| 判据 | 改动 |
|---|---|
| T8-U1 | 左侧放宽为「文件路径**或模块根路径**」 |
| T2 | `验收范围` 的「被测文件或模块」列与 heading 左侧双向一致（模块根同判） |
| 新增 T10 | 契约面覆盖：schema 的每个 `x-function` 键与每个非纯 `$ref` 的 `$defs` 类型，都有 `#### 待测功能` 条目（有契约面时） |

**`desktop-phase-prompts/spec.md`**

- test-design-planner 的「契约阅读纪律」段落扩写：`archi_module` 的 `assets.interface` 从「核对一致性」升级为「**用例派生的唯一来源**」。
- evaluator 判据数从 T1–T9 扩到 **T10**。

### 6.5 与既有约束的关系

| 约束 | 状态 |
|---|---|
| 契约词汇只覆盖 Foundation 的 9/24 公开函数（37.5%） | **不阻塞本节**——test-design 只保证「契约面 100% 有用例」；契约面之外的代码覆盖率问题归 §7 裁定 |
| T8-U1 / T2 格式门 | **不撞**——左侧放宽为模块根即兼容 |
| `archi_module` 已下发 test-design | 够用——`assets.interface` 给 `ops` / `types` 键名清单 + 六形态判读 |
| 判定谓词是否下沉成机器动作 | **不做**——用 `archi_module` 既有返回即可，不新增 `archi_api` 动作 |

---

## 7. 定案 D-2：test-execution —— 覆盖率不足的裁定

### 7.1 触发条件与位置

```
test-execution 相位： [TestExecution, MutationTest]      双 on_fail = Escalate

TestExecution 步：
  失败（failed > 0）或 覆盖率不达标（coverage_non_pass）
      ⇒ Conclusion::Fail（checks/aggregate.rs:59 determine_conclusion）
      ⇒ 首败即升格交决策、零 agent 修复（OnFail::Escalate）
      ⇒ 进入 WorkerRole::Decision 会话
```

⇒ 覆盖率不足的裁定发生在**决策会话**里，不在 test-design 相位、也不在 test-execution 的自动步骤里。

### 7.2 归因框架（①②③）

覆盖率不达标不是「补几个测试」的债，先归因到三个根因之一：

```
覆盖率不足
 ├─ ① 用例设计遗漏 —— 契约/文档已描述的场景、场景异常、边界没有对应用例
 │      ⇒ 责任在 test-design，回溯重做测试设计
 ├─ ② 文档落后于代码 —— 契约没跟上实现
 │      ⇒ 责任在契约，回溯到 dev-design 修订 schema 并重走生成
 └─ ③ 模块间依赖与接口设计不合理 —— 模块里出现了与它职责不符的判定
        ├─ 影响面可控（改动落在本次变更范围内）⇒ 回溯 dev-design 修订设计
        └─ 影响面过大（存量债务）⇒ ★ 中断流程，告知用户风险
```

**③ 是这条规则的精髓：它是架构越界的征兆，不是测试债，也不是 implement 的执行错误。**

判据不是「特殊语法」或「罕见分支」，而是**这个分支本不该出现在这个模块里**。典型形态：

> `infra/agent` 里出现了「判断当前所处 step」的代码。
> 但 step 是 orchestration 的领域概念，`infra/agent` 不该知道——正确做法是 orchestration 把「是否需要该行为」**经注入传进来**。
> 于是：`infra/agent` 的模块文档自然没有「step 场景」的说明（本来就不该有）
> ⇒ 测试设计照文档走，无从派生该分支的用例
> ⇒ 覆盖率出现空洞。

⇒ **根因是「依赖方向错了 / 接口没设计对」**——所以责任相位是 **dev-design**，不是 implement。implement 只是照着错误的设计实现了一遍。

**③ 不需要调整协议**。它不是「契约词汇表达不出来」，而是「这个分支根本不该存在于这个模块」。MUST NOT 为它新增 `x-unexpressible` 之类的标注位——那会把架构越界洗成契约缺陷。

### 7.3 ③ 的分叉：可控则回溯，过大则中断

**③ 往往是存量债务**：真正的修法（改依赖方向、重切接口）可能牵动**本次变更范围之外**的模块。若不设门槛，一个覆盖率缺口会演变成大规模重构，而用户对此毫无预期。

⇒ 决策 agent 必须先估影响面，再二选一：

| 影响面 | 动作 | 机制 |
|---|---|---|
| 改动落在 `proposal.md` 的「变更范围」之内 | `backtrack` 到 **dev-design**，修订依赖 / 接口设计后重走 | 既有 `DecisionAction::Backtrack` |
| 需要变更范围之外的重构（存量债务） | **中断流程，告知用户风险** | `DecisionAction::Stop { reason }` → `ChangeRunStatus::Stopped`，run 的 `reason` 为「决策 stop: …」 |

`stop` 的 `reason` 必须写清三件事：**根因**（哪个模块的哪条依赖/接口设计不合理）、**影响面**（需要动哪些范围外的文件/模块）、**建议**（是否值得单开变更）。

**软路径已存在，不必新造**：决策 prompt 已含 `ask_user_question`（「无法裁决时调用 `ask_user_question` 工具提问；应答后可在同一轮内继续决策」）。所以另一种合规做法是**先问用户**「这需要范围外重构，是否继续？」——用户答继续则 `backtrack` dev-design，答停则 `stop`。两条都符合「不擅自动范围外代码」这条底线。

### 7.4 注入点：决策 prompt（不是静态 md）

落点单点在 `crates/core/orchestration/src/prompt.rs` 的 `decision_prompt`（**程序化拼装**，非 `include_str!` 静态 md）。

现有段序：`失败相位报告 → 失败清单 → 可回溯白名单 → 候选相位评估报告 → 报告文件`。归因框架作为新段插在**「失败清单」之后、「可回溯白名单」之前**（先给判断依据，再给可选动作）：

> **覆盖率不足的归因框架**（决策 prompt 新增段的原文）
>
> 覆盖率不达标不是「补几个测试」的债，先归因到三个根因之一：
>
> ① 用例设计遗漏 —— 契约/文档已描述的场景、场景异常、边界没有对应用例
>     ⇒ 回溯 test-design，重做测试设计
> ② 文档落后于代码 —— 契约没跟上实现
>     ⇒ 回溯 dev-design，修订 schema 并重走生成
> ③ 模块间依赖 / 接口设计不合理 —— 模块里出现了与它职责不符的判定
>     （典型：本该由调用方经注入传入的决策，写成了模块内部的分支判断）
>     该分支在模块文档里没有场景说明（本不该有），测试设计无从派生
>     ⇒ 回溯 **dev-design** 修订依赖与接口设计
>     ⚠ 此类问题往往是存量债务，修复可能牵动本次变更范围之外的模块。
>        动手前先对比 `proposal.md` 的「变更范围」：
>        · 改动落在范围内 ⇒ 回溯 dev-design
>        · 需要范围外大规模重构 ⇒ 调用 `finish_step` 的 `stop`（或先用
>          `ask_user_question` 征询用户），reason 写清根因 / 影响面 / 建议，
>          不要擅自动范围外的代码

### 7.5 实现缺口与补法：决策 prompt 需渲染 change 目录名（已定案）

7.4 的归因框架要求决策 agent **对比 `proposal.md` 的变更范围**来估影响面。现状做不到：

```rust
// prompt.rs:112-128 —— decision_prompt 的 format! 只有两个插值位
format!("相位「{phase}」第 {attempt} 次 attempt 评估失败，需要你做出路由决策。…",
        phase = input.phase,
        attempt = input.attempt)
```

⇒ prompt 里没有变更目录路径，agent 不知道 `openspec/changes/<哪个>/proposal.md`。

#### 定案：`{{change}}` 同源替换（用户裁定）

相位 prompt 侧早有同构机制——`phase_next.rs:471` 的 `build_phase_response`：

```rust
let mut context = Context::new();
context.insert("change", name);                       // name = ChangeRecord.name（目录名）
Tera::one_off(spec.prompt, &context, false).unwrap()  // 渲染 {{change}}
```

`decision_prompt` **采用同一语义**：渲染 change 目录名，段内写「变更目录：`openspec/changes/<name>/`（提案与变更范围见其 `proposal.md`）」。

**但不必引入 Tera**：orchestration crate 零 tera 依赖（`Cargo.toml` 只有 agent / foundation / notification / serde / specta / tokio / workflow），且 `decision_prompt` 本就全员 `format!` 拼装——加一个插值位即可，效果等价。

**取值链路已存在，无需新增查询**（已核实）：

```
decision 分支：snapshot.detail(&request.root, &request.change_id)
                 └─ 得到 ChangeDetail（queries/detail.rs:191，**含 `pub name: String`**）
                      └─ build_decision_input(detail, …)（walker.rs:3295）已持有该 detail
                           └─ 只需把 detail.name 塞进 DecisionInput
```

⇒ 改动三处：`DecisionInput` 加 `change: String` 字段；`build_decision_input` 填 `detail.name.clone()`；`decision_prompt` 的 `format!` 加一个插值位 + 一行段文本。

**为什么不用 `change_id`**：`change_id` 是 UUID（`model.rs:626`「建档铸出的稳定唯一身份锚」），而目录名是 `name`（`model.rs:628`「change 名（恒裸名）」）。`openspec/changes/<name>/` 用的是 **name**，用 id 会拼出不存在的路径——这正是 `{{change}}` 槽位填 `record.name` 而非 id 的原因。

**只补路径，不补内容**（用户裁定）：agent 自己决定读不读、读哪一段。

**已知软约束**：这是知识层引导而非机器闸——若 agent 不读 `proposal.md`，③ 的影响面判断仍会落空。接受该风险（无机器兜底是刻意选择：把内容塞进 prompt 会多一处文件解析 + 一处文本裁剪，且 `proposal.md` 形态可能漂移）。

### 7.6 门控（已定：粗门控）

`DecisionInput` 现有字段只有 `phase` / `attempt` / `fail_checklist` / `fail_report` / `allowed` / `candidates` / `backtrack_window`——**没有「失败类型」**。而「测试失败（`failed > 0`）」与「覆盖率不达标（`coverage_non_pass`）」同落 `Conclusion::Fail`。两种口径：

**定案（用户裁定）：粗门控。** `input.phase == "test-execution"` ⇒ 恒注入归因段。

| 口径 | 做法 | 结论 |
|---|---|---|
| **粗门控**（采用） | `phase` 判据 ⇒ 恒注入 | 纯测试失败时也会看到覆盖率归因——属噪声但无害；零新字段 |
| 细门控（否决） | `DecisionInput` 增失败类别字段 | 精确但多一字段 + 一处填充 + 一处测试，收益不足 |

### 7.7 明确不做

| 不做 | 理由 |
|---|---|
| 不在流程图新增节点 / 不做独立可读产物 | 归因是**知识**不是过程产物；决策节点 `detail` 已有「backtrack → <to>」摘要 |
| 不写进 `test-design.md` | 设计期判不了真实覆盖率（见 §6.2） |
| 不作为 test-design evaluator 的判据 | 它不是产物形状的判据 |
| 不给 ③ 加契约标注位 | 那是架构越界，不是协议缺陷（见 §7.2） |
| 不自动 `stop` 而不给理由 | `stop` 的 reason 必须含「根因 / 影响面 / 建议」三件，否则用户无法决策 |

---

## 8. 定案 E：code-review 补契约一致性判据（用户裁定）

### 8.1 裁定

1. **新增 C11**：检查「存在文档 / 协议但缺少代码实现」。
2. **补 `archi_api`** 到 code-review 的注入矩阵（当前只有 `archi_module`）。
3. **「文档缺失」「逻辑冲突」不单独判**——由「测试通过 + 覆盖率达标」自验证。
4. **`orphaned`（无元素认领的 schema）本轮忽略**——用户已记录为遗留，后续单开变更。

### 8.2 C11 的判据边界：它其实被现成机制覆盖了

新增 C11 之前必须说清它与既有门禁的分工，否则会写成一条重复判据。

`apiMissing` 判的**正是**「有协议无实现」（`check.rs:254`）：

> `$defs` 类型面与 op 面同一条判据、同一次求值：两类都只判存在（签名归一致性第一步），
> 共同排除面两条——构造器双向排除、透传纯 `$ref` alias 排除。

且它的档位是 **`error`**（进 `gating`、进 `passed`），已在 implement 相位的 `ArchiCheck` 步跑过：

```
implement: [Executor, StaticCheck, ArchiCheck, Evaluator]
                                        └─ apiMissing / apiSignatureMismatch（error 档，进 passed）
```

⇒ **C11 的位置不是「再判一遍」，而是「以人的/agent 的判读方式，复核机器已经判过的那件事」**。三条不同的价值：

| 机器判据（`apiMissing`） | C11（code-review） |
|---|---|
| 只按**元素派生路径**装载 schema | 能发现「schema 在盘但元素对不上」的资产（见 8.6，本轮不做） |
| 只判**存在性**（名字在不在导出集里） | 能判**语义**：文档描述的行为与代码实现是否一致 |
| 不进 LLM 上下文 | 有 `proposal.md` / `design.md` / 模块 `.md` 可对读 |

⇒ C11 的判据文字应是「**契约声明的行为在代码中是否落实**」，而**不是**「契约声明的名字在代码里存不存在」——后者机器已经 100% 覆盖，重复写只会让 evaluator 浪费上下文。

### 8.3 判据文本（建议）

在 `code-review-evaluator.md` 的 Check List 追加：

| ID | 检查项 | 判断依据 |
|---|---|---|
| C11 | 契约声明的行为在代码中已实现，且实现与模块文档的描述一致 | 逐条对照变更涉及元素的 `<叶段>.schema.json`（`x-function.description` 与 `$defs`）与同目录 `<叶段>.md`，检查对应代码是否存在、行为是否吻合；**名字存在性不归本条**（`apiMissing` 已机器判定，见 implement 的 archi-check）；无契约面的模块本条记 pass 并注明「无契约面」 |

要点：
- **「不存在」不判 C11**——那是 `apiMissing` 的活。
- **「无契约面」不等于 fail**——按 `archi_module` 的 `assets.interface.abstract` 判：`「接口未写」` / `「接口面留白」` ⇒ pass 并注明；`「接口文件不可解析」` ⇒ fail（停摆）。
- **覆盖面**：只判本次变更涉及的模块（`git diff` 命中的元素），不做全仓契约巡检。

### 8.4 注入矩阵补 `archi_api`

```
("code-review", "evaluator") => [ARCHI_MODULE_TOOL, ARCHI_API_TOOL]
```

契约面复用的既有纪律（全部已就位，零新增语义）：

- `archi_api` 是**只读**档（`check` / `bootstrap` / `link`），给 evaluator 不破写权不变量。
- `check` 的响应已含 C11 所需的全部原料：`findings.items`（含 `apiMissing` / `apiSignatureMismatch` 等十条）+ `findings.byCategory` + `artifacts` + **矩阵感知的 `remedy`**。
- evaluator 拿到 `remedy` 也**不生成**（它是 `ToolTier::Read`，且本轮无 `archi_generate`）——`remedy` 第三态会指向「架构页会话」，正好作为 C11 的 fail 提示语。

**矩阵同步面**（一处改，四处同步）：

| 面 | 改动 |
|---|---|
| `compose.rs` `archi_matrix` | code-review 行加 `ARCHI_API_TOOL` |
| `desktop-archi-agent/spec.md` | 矩阵表 + 「逐相位矩阵命中」scenario + archi 来源臂不变 |
| `desktop-phase-prompts/spec.md` | 工具引用纪律表 `code-review-evaluator` 行：`archi_module` → `archi_module` + `archi_api` |
| `code-review-evaluator.md` | 工具行补 `archi_api` 一句 + C11 |
| `compose_test.rs` | 矩阵表测试（`code-review/evaluator` 行）|

**写权对拍不受影响**：不变量是「矩阵含 `archi_element` ⟺ `model_write_lock` 为 None」——`archi_api` 是只读，不参与该对拍（与 `archi_generate` 同理）。

### 8.5 三条不判的核实结论

| 项 | 裁定 | 核实结论 |
|---|---|---|
| 文档缺失 | 不单独判 | **成立**。`docMissing` 已是 `warn` 档、永不纳管（`api/mod.rs` 的 gating 口径），且它是**静态可判**的（派生 `.md` 在不在盘），不需要 LLM。 |
| 逻辑冲突 | 不单独判，靠测试+覆盖率 | **部分成立**。真逻辑冲突必然让测试红 ⇒ test-execution 的 `Conclusion::Fail` 会先拦住。 |
| 覆盖率自验证 | — | **此处前提有误**：覆盖率不达标同样落 `Conclusion::Fail`（`aggregate.rs:59` `determine_conclusion`），随后 `OnFail::Escalate` 交决策。⇒ **覆盖率不达标的变更根本走不到 code-review**。 |

⇒ 精确表述应是：**code-review 只处理「测试通过且覆盖率达标」之后的残余**。覆盖率不是 code-review 的输入，而是它的**准入前提**——test-execution 已经是硬闸。

这带来一个有益的推论：C11 看到的代码，其**行为**已被测试验证过，其**名字存在性**已被 `apiMissing` 验证过。C11 剩下的唯一增量就是 **语义一致性**（文档描述的意图 vs 代码实际行为），这正是 LLM 擅长而机器判不了的部分。

### 8.6 本轮不做（用户已记录为遗留）

- **`orphaned` 面（无元素认领的 schema）**：`api/diff.rs` 的三类差异只覆盖 `.i.*` / `INDEX.toml`；十判据只按元素派生路径装载 ⇒ 一份「文件名与叶段不符」「没有元素认领」的 schema 既不校验也不生成，`archi_api check` 安静通过。**单开变更处理。**
- 因此 C11 也**不承担**这项职责：它的覆盖面限定在「模型内有元素、且 schema 在派生路径上」的模块。

### 8.7 两条边界的裁定（用户）

**① C11 与 C3 的分工不写进判据文本。**

C3 是「实现与 `design.md` 意图一致」，C11 是「契约声明的行为在代码中落实」——两者对象不同（`design.md` vs 契约资产 + 模块 `.md`），但**不需要在判据文本里显式声明分工**。evaluator 只要能读到两份产物，自然会对读；补一句「本条不判 C3 已覆盖的」反而增加上下文负担，且这类元规则容易与 C3 的实际文本漂移。

⇒ `code-review-evaluator.md` 的 C11 只写检查项与判断依据（见 8.3），**不写「与 C3 的边界」**。

**② acceptance 不动：它只做 proposal 的产品级验收。**

`acceptance-evaluator` 的定位收窄为：**只回答「`proposal.md` 的每条验收标准（AC）是否达成」**，做真实执行级验收（构建 / 运行 / 测试 / 只读核对），不做契约巡检、不做语义一致性复核。

这条定位反过来解释了现状为什么是自洽的：

| 事实 | 与定位的关系 |
|---|---|
| `acceptance-evaluator.md` 零 archi 工具字样（工具仍下发但 prompt 不承诺） | 不是遗漏——产品级验收不需要读架构模型 |
| `ACCEPTANCE_STEPS` 只有 `[Evaluator]` 一步 | 与 `code-review` 同形，都是评估-only 相位 |
| 它的 Check List 只有 A1（AC 达成）与 A2（生产数据红线） | 两条都锚在 proposal，不锚契约 |
| `prerequisites = ["proposal", "dev-design", "implement"]` | 前置不含 code-review / test-execution——它验的是**目标**，不是**过程产物** |

⇒ **C11 的唯一落点是 code-review**，MUST NOT 在 acceptance 复刻。契约一致性属过程面，AC 达成属产品面，两者不重叠。

---

## 9. 横切约束

### 9.1 Class A / Class B：自举仓库的验证边界

本仓就是桌面端源码，改源码不改变正在运行的桌面端。

| 类 | 内容 | 生效时点 | 本条变更能否自验 |
|---|---|---|---|
| **A** | worktree 内被 `cargo run` / spawn 执行的代码，以及被门禁直接编译的源码 | 本条变更的门禁立刻用新代码（static-check 的 spawn `cwd = root`） | 能 |
| **B** | 桌面端二进制内：prompt（`include_str!` 编译期装配）、注入矩阵、相位表 / step、agent 工具面 | 必须重编译 + 重启，只对**下一条**变更生效 | 只能靠单测 / 源码锚 / corpus golden |

**本文六条定案全部落在 Class B**（`paths.rs`、`phase_table.rs`、walker、`prompt.rs`、各 prompt md 都在桌面端进程内或编译期装配）。唯一 Class A 的是 §3.2.3 里 spec 文档的改写（改规格不改代码）。⇒ 六条定案本身无法用流程自验，验证策略只能是「一次写好 + 单调断言」，不能靠「跑一遍看看」。

### 9.2 矩阵改动成本

```
compose.rs  archi_matrix 一行
  ├─ desktop-archi-agent/spec.md      矩阵表 + 「逐相位矩阵命中」scenario
  ├─ desktop-phase-prompts/spec.md    工具引用纪律表 + scenario（锁定句禁 ASCII archi）
  ├─ prompts/*.md                     命中者才可提及，其余零 archi 字样
  └─ compose_test.rs                  源码锚（签名逐字）+ 矩阵表测试
不变量：矩阵含 archi_element ⟺ model_write_lock 返回 None（逐格相等，两向断言）；
        archi_generate 不参与该对拍（写工具但不写模型）。
```

### 9.3 三条不能违反的既有纪律

1. **`archi_api` 保持只读三动作**（check / bootstrap / link）——`generate` 已另立 `archi_generate` 工具，MUST NOT 回填进 `archi_api`。
2. **生成物 MUST NOT 手改**——过期按 `check` 响应的 `remedy` 指路（三态矩阵感知：本轮下发 `archi_generate` ⇒ 指向该工具；未下发 ⇒ 指向架构页会话）。
3. **写盘单点**：`write_artifacts` 是唯一实现，agent 面经 `ArtifactWriter` 端口委托，MUST NOT 新增第二份写盘。

---

## 10. 待定汇总

**待定项已清零。** 六条定案全部闭合，无阻塞项。

**A 已闭合**：契约优先不新增「第三类正当用法」——`desktop-archi-model:63` 由穷举清单改写为**原则 + 显式例外**（例外管存在判据、不管冗余性），单文件根元素的禁令逐字保留；精确替换文本见 §3.2.3 的四处（model:61 / model:63 / model:125 / archi-api 解析链）。

**B 已闭合**：唯一新增 StepNode 是 `ApiGenerate`；步序取 `[Executor, ApiGenerate, Evaluator]`（evaluator 之前，非末尾）；`on_fail = FeedbackLoop{ARCHI_FEEDBACK_LIMIT}`。

**C 已闭合**：相位锁两把（模型 + 契约资产）已就位，implement 改不了契约；补一条「先整读 i 文件、不重复声明类型」的 prompt 纪律即可。

**D-1 已闭合**：判定谓词用 `archi_module` 的 `assets.interface` 六形态（不新增 `archi_api` 动作）；章节形态复用 `### ... -> ...`、左侧放宽为模块根（保住 T8-U1）；覆盖率豁免——不豁免，因为覆盖率不归本节判（见 D-2）。

**D-2 已闭合**：归因 ①②③ 是决策步背景知识，不产流程图产物、不写进 `test-design.md`、不作 evaluator 判据；③ 的根因是**模块间依赖 / 接口设计不合理**，责任相位 **dev-design**（不是 implement），**不调整契约协议**、MUST NOT 加 `x-unexpressible` 类标注；③ 常为存量债务 ⇒ 影响面过大时 **`stop` 中断并告知用户风险**（软路径：先 `ask_user_question` 征询）。

**E 已闭合**：C11 只判语义一致性（名字存在性归 `apiMissing`）；C11 不写与 C3 的分工；acceptance 定位收窄为 proposal 产品级验收，C11 唯一落点是 code-review。

**已移交（用户记录为遗留，单开变更）**：`orphaned` 面——无元素认领 / 文件名与叶段不符的 schema 既不校验也不生成，`archi_api check` 安静通过。本文与 C11 均不承担该职责。

**非待定的遗留**：A 在本仓无可验证正例，验收须靠单测构造（见 §11.3）。

---

## 11. 复查：验证结果与已裁定事项

`§10` 的「待定清零」指**决策层已全部裁定**。逐节复查后又发现一批事项，经当场验证与用户裁定，**现已全部闭合**——本节保留结论备查。

### 11.1 当场验证（原列为风险，全部排除）

| # | 原假设 | 验证结果 |
|---|---|---|
| 1 | `entry` 的落位判据要求 `path` 目录存在 | **不要求**。`within_path`（`paths.rs:488`）是**纯字符串比较**：`entry == normalized` 或 `entry.starts_with("<normalized>/")`，零 IO。⇒ 新模块 `path` 指向尚不存在的目录，`entry` 仍能通过落位判据。**这是 A 最脆弱的一环，现已排除。** |
| 2 | `archi_scaffold` 对新模块不可用 | **可用**。`scaffold_payload`（`archi_tool.rs:164`）只读入参 `kind`，直接返回 `scaffold_draft(kind)`——**完全不查模型**。 |
| 3 | `render_all` 在入口不在盘时可能 `Err` | **返回空 `Vec`，不报错**。`element_symbols`（`mod.rs:449`）`let ... else { return Vec::new() }`。 |
| 4 | code-review 能不能跑 `git diff` | **能**。`compose.rs:143` 对 change 来源恒给 `mount::builtin()`（七内建含 `bash`），archi 工具是**追加**不是替换。 |
| 5 | `desktop-archi-api` 是否写了「存在」判据 | **写了，且是硬性 MUST**：「**存在** 声明或默认命中的文件 MUST 在盘上」。⇒ §3.2.3 ① 的改写**必要**，且主落点在 **api 侧**（拆成双面），`model:61` 只同步归属表述。 |
| 6 | `Desktop.GeneratedBindings` 是不是「待解决的解析盲区」 | **不是**（我先前误判）。它 `api = "none"` + 刻意无入口，spec 明令「MUST NOT 为消一个 `Absent` 而给生成目录造 `index.ts`」。见 §3.2.4。 |

### 11.2 用户已裁定（六条）

| # | 事项 | 裁定 |
|---|---|---|
| 7 | 归因段门控口径 | **粗门控**——`phase == "test-execution"` 恒注入，不加失败类别字段（§7.6） |
| 8 | 决策 prompt 如何拿到变更范围 | **只补路径**，参考 `build_phase_response` 的 `{{change}}` 语义渲染 change 目录名；不引入 Tera、不预抽内容（§7.5） |
| 9 | 已有 crate 扩 op 的红窗 | **可接受，不加 prompt 约束**（§3.7 第 1 条） |
| 10 | 前端孤儿 `.i.ts` 的连带生成判据 | **无需新增判据**——`knip` 是当前项目生态，其行为 MUST NOT 作为本变更判据；含透传时连带生成是使用者责任（§3.7 第 2 条） |
| 11 | `.i.ts` 零实例下 C 的意义 | **接受**「C 本轮只在 Rust 侧可验证」，前端为预防性（§5） |
| 12 | §8.5 标题措辞 | **已改为**「三条不判的核实结论」 |

### 11.3 遗留的唯一验收缺口（非待定，须写进 proposal 的 AC）

**A 在本仓没有可验证的正例。** 三条模块形态里：

| 形态 | 需要 A | 本仓实例 |
|---|---|---|
| 已有入口在盘 | 不需要——现在就能生成 | 全部既有模块 |
| `api = none` 且刻意无入口 | **不该生成** | `Desktop.GeneratedBindings`（1 例） |
| 新模块（尚无任何源文件） | **需要 A** | **本轮 0 例** |

⇒ A 是为「未来新增模块」铺路的前置能力，**验收只能靠单测构造**（临时目录 + 预声明 `entry`），无法在本仓真实基线上找到正例。写 proposal 时这条 MUST 进 AC，否则 acceptance 会找不到可执行证据。

---

## 12. 六条定案汇总：一条完整链

```
proposal       写契约（schema）——用 archi_scaffold 取模板；对新模块 bootstrap 无效（无源可抽）
   │           写权：archi_element / archi_relation；生成物写入：archi_generate（已下发）
   ▼
dev-design     [Executor, ★ApiGenerate, Evaluator]      ★新增确定性步（定案 B）
   │            契约冻结 → 机械生成一轮 → evaluator 看到新鲜生成物
   │            新模块靠定案 A（生成面信任 entry 声明）才有产出
   ▼
test-design    ★有契约面 ⇒ 严格按契约测；章节左侧写模块根（定案 D-1）
   │            待测功能从 schema 派生；只判「契约面 100% 有用例」这一静态事实
   │            覆盖率归因 MUST NOT 进产物（设计期无执行数据）
   ▼
implement      ★继承 i 文件类型（定案 C）——开相时生成物已就位
   │            StaticCheck（cargo check 验证签名见证）→ ArchiCheck（apiMissing 等十判据）
   ▼
test-execution TestExecution → MutationTest；失败或覆盖率不达标 ⇒ Escalate 交决策
   │            ★决策 prompt 注入归因框架（定案 D-2，prompt.rs 程序化拼装）
   │            ①→test-design  ②→dev-design  ③→dev-design（依赖/接口设计）
   │            ③ 若需范围外重构 ⇒ ★stop 告知用户风险（存量债务，不擅自开工）
   ▼
code-review    ★C11 语义一致性；补 archi_api（定案 E）
                名字存在性已由 apiMissing 判过；行为已由测试验证过
                C11 只剩「文档描述的意图 vs 代码实际行为」

acceptance     不动：只做 proposal 的产品级验收（AC 达成），不做契约巡检
```

**③ 是唯一带「止损」的归因**：①② 的责任都在流程内（重做 test-design / dev-design 的产物），修法有界；③ 的根因是存量债务，修法可能无界。所以只有 ③ 需要「先估影响面，再决定回溯还是停」。这条设计意图是：**流程可以失败，但不能在用户不知情时把半个仓库重构掉**。

**按相位归口（六条定案各归一处，不跨相位混写）**

| 相位 | 定案 | 落点 |
|---|---|---|
| proposal / dev-design | A（入口判据） + B（ApiGenerate 步） | `paths.rs` / `phase_table.rs` / walker / port / infra；spec：`desktop-archi-model`（61 / 63 / 125）+ `desktop-archi-api`（解析链） |
| test-design | D-1 | `test-design-planner.md` / `test-design-evaluator.md` |
| implement | C（继承 i 类型） | `implementation-generator.md` |
| test-execution | D-2 | `prompt.rs` 的 `decision_prompt` |
| code-review | E（C11 + `archi_api`） | `code-review-evaluator.md` / `compose.rs` |

**唯一的新增 StepNode 是定案 B 的 `ApiGenerate`**；其余全部是 prompt / 矩阵 / 判据 / 规格面，不动相位表。
