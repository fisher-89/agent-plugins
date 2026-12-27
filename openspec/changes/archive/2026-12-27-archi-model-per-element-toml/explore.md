# 架构 toml 拆分为「每元素一份、与 md 伴生」的布局改造

workflow_type: requirement

## 起点

用户想改的是**文件布局**，不是语义：架构建模仍是「全 toml 扫描 → 合并成同一张图」。
目标状态：每个元素一份 `.toml`，与它的 `<叶段>.md` 同目录伴生，内容 = 该元素的定义 + 以它为 `from` 的依赖项（出边）。

落地目标（`git rm` 六个 `graph/model/*.toml` 后）：

```
.dev-team/architecture/models/
├── Backend.toml                       ← [element."Backend"] + Desktop 等它的出边
├── Backend.md
├── Backend/
│   ├── Core.toml                      ← 无 md 的纯容器（6 个之一）
│   ├── Core/
│   │   ├── Archi.toml                 ← 元素定义 + 出边（现状 12 条）
│   │   ├── Archi.md
│   │   └── Archi.schema.json          ← 残存死文件（已停读停写）
│   ├── Infra.toml                     ← 无 md
│   ├── Shell.toml / Shell.md
│   └── Tools.toml … 
├── Desktop.toml                       ← 现 3 条出边散在 01 + 06 两文件
└── Desktop/…
```

单份 toml 的形状（最小改动版 = 现格式原样）：
```toml
[element."Backend.Core.Archi"]
kind = "module"
path = [".../crates/core/archi/"]
entry = ".../src/lib.rs"
summary = "..."

[[relation]]
from = "Backend.Core.Archi"     # 可选：省略 = 本文件元素（见线索 C）
to   = "Backend.Core.Foundation"
desc = "..."
apis = ["..."]
```

## 现状（读一遍代码后的事实）

```
        读面                                        写面
graph/model/*.toml ──parse_dir（一级 read_dir、       edit::plan_* ── 读源 → toml_edit 改 AST
  6 文件、字典序）     is_file + .toml 后缀、        → edit::layout 规范化（E1/E2/R1）
        │              不递归）                        → 渲染 → 重解析自证
        ▼                     │
   TomlParser::parse(source)  跨文件 duplicateElement
        │                     │
        ▼                     ▼
     Model{elements, relations} ← 元素带 file/line 回填
        │
        ├─ graph.rs / dto.rs / drift / api / edit
        └─ 五消费面（check / agent 工具 / IPC / 画布 / 漂移门禁）
```

模型目录与契约资产目录**刻意分家**（`foundation::layout` 有各自派生函数，spec 与 spec 断言写死这一条）：

| 面 | 目录 | 住户 | 派生函数 |
|---|---|---|---|
| 模型声明面 | `graph/model/` | 6 个 `NN-<域>.toml`（一级、不递归） | `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` |
| 契约资产面 | `models/<FQN 段链>/` | `<叶段>.md`、`<叶段>.schema.json`（已退役的死文件） | `archi_models_dir` / `archi_models_rel_dir`；`api::paths::{dir_segments, dir_of, leaf_name, contract_path, schema_path}` |

关键事实（数据勘察，`tomllib` 现算）：
- 64 个元素 / 183 条关系；`01-app` 2、`02-backend-core` 18、`03-backend-infra` 8、`04-backend-shell` 1、`05-backend-tools` 2、`06-frontend` 33
- 64 元素 ↔ 58 份 `.md`：差 6 个 = 纯容器（无 md、无 schema）：`Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.Components` / `Desktop.Components.Standard` / `Desktop.Views`
- **md 路径 == FQN 段链**（`Backend.Infra.ArchiRuntime` → `models/Backend/Infra/ArchiRuntime.md`），逐条 100% 成立 ⇒ 元素 toml 路径可**复用同一派生点**（`api::paths` 的 `dir_segments` → `dir_of(root, fqn).join(format!("{leaf}.toml"))`）
- 15 个元素无出边（toml 只有 element 块）；出边 top：`Backend.Shell` 18 / `Backend.Infra.AgentRuntime` 12 / `Desktop.Shell` 12 / `Backend.Core.Orchestration.Run` 10
- **2 条关系的 `from` 不在其声明文件**（spec 明写「每条 relation 声明在 from 元素所在文件内」）：
  - `06-frontend.toml` 里的 `Desktop → Desktop.Components.Ui`
  - `06-frontend.toml` 里的 `Desktop → Desktop.GeneratedBindings`
  （`Desktop` 元素在 `01-app.toml`，`01-app.toml` 已有 `Desktop → Desktop.Components.Standard.Drawer`）
  ⇒ 拆分按 `from` 归并时，这 2 条会「回位」到 `Desktop.toml`（该文件共有 3 条出边）；拆分脚本不能只按原文件切
- 解析/聚合并**不**按「同一文件」分组关系以外的语义：「关系归属」= 声明文件字段（`Relation.file`），写面靠它定位

## 线索 A · 哪些地方会动（影响面清单）

| 层 | 具体落点 | 变化 |
|---|---|---|
| 解析 | `parse/mod.rs` `parse_dir` | 从「`graph/model` 一级 read_dir」改「`models/**` 递归收集 `.toml`」；序 = 相对路径字典序（`/` 归一）；`duplicateElement` 跨文件检查保留 |
| 布局派生 | `foundation::layout`：4 个 `archi_graph_*` 函数 + `lib.i.rs` 契约 | `graph/` 退役（或保留为空壳？）；4 个函数退役/改指向；`archi_models_*` 语义扩容为「模型 + 契约同目录」 |
| 聚合/哈希 | `drift::model_files` / `model_hash` / `collect_assets` / `assets_hash` | 前者改扫 `models/**/*.toml`；`assets_hash` 的 `keep` 判据（现 `.md \|\| .schema.json`）需加 `.toml`，否则「本轮动过架构资产」收口自检漏检 |
| 写面 | `edit/mod.rs` `check_target` / `plan_*` | 新建元素落点：现「省略 `file` 落父元素文件」→ 新结构下天然 = FQN 派生路径；`ElementSpec.file` 参数（spec 文案「模型声明目录一级 `*.toml`」）语义重定或退役；`create` + 目录建出逻辑仍需 |
| 写面 | `edit/mod.rs` 关系落点 + 内联出边 | `RelationOwnedElsewhere`（内联边只作用目标文件）与「同 `(from,to)` 多处声明 fail-closed」在新布局里可规则化为「出边只能住在 from 元素的 toml」——落点确定 ⇒ 相关分支简化 |
| 写面 | `edit/layout.rs`（写序不变量） | E1「父先于子」/ E2「子树连续」在新布局**无意义**（每文件 1 元素）；R1「同一 from 组连续」恒成立（每文件单一 from） ⇒ 整个规范化模块与 `reordered` 报告很可能可退役/退化为恒零 |
| 写面 | `cascade` 删除（`cascade_set` + `CascadeCrossFile`） | 现语义「只承诺同一模型文件内的子树+出入边闭包，跨文件报 `CascadeCrossFile`」。每元素一文件后：**同一文件内不再有子树**（父子分居）⇒ 删父元素时子元素 toml 仍在（`orphanHierarchy`）；cascade 语义须重新定义或退役——这是改动中真正要拍板的一处 |
| 读面 | `dto.rs` `model_file` 展示、`archi_module.fileHash`（`root.join(element.file)`）、前端「声明位置」、`frontend` 测试里 13 处 `modelFile: '.dev-team/architecture/graph/model/01-core.toml'` 假数据 | 值本身变短变语义化（`models/Backend/Core/Archi.toml`），字段/形状零改 |
| 知识面 | `infra/agent/src/archi-knowledge.rs`（拼 `archi_graph_model_rel_dir()` 与 `archi_models_rel_dir()` 两段目录串）、`archi-knowledge.md` 第 27/42/43/44 行 | 两段目录合并成一段；「冷启动单段 FQN + file + create」的口径可能变 |
| 锁面 | `infra/agent/src/compose.rs` `model_write_lock`（两条 protect rule：`graph/model/**` 与 `models/**`，reason 不同）、`sdk/preclose.rs` `touched`（两前缀数组） | 合并为一条 `models/**` 锁；两个 reason 模板（model lock / contract lock）的语义区分消失——要在文案或 spec 上给一个说法 |
| 契约面 | `api/paths.rs`、`api/diff.rs`（孤儿扫描 `*.schema.json`）、`api::paths::directory`（= `archi_models_dir`） | 逻辑不动（按后缀筛选，不会把 `.toml` 当契约），**但**「models 目录只住文档」这类 spec 断言要改 |
| spec / 文档 | `openspec/specs/desktop-archi-model`（第 169 行「一级 + 后缀、MUST NOT 递归、models 下 toml 不被解析」是**反向**判据）、`repo-archi-model`（六文件表 + 「关系归属」+ `modelHash`）、`desktop-archi-api` 第 28/30 行「models 只容纳文档、graph 只住 model」、`decisions/0001`（六文件）、`decisions/0002`（models 只住 md/schema） | 全要改；可能新增 `decisions/0003` |
| 测试/语料 | `tests/perf.rs`（合成模型写 `graph/model`）、`crates/core/archi/tests/corpus/**`、`scan/mod_test.rs` 里 `.dev-team/architecture/graph/model/01-test.toml` 字面量、前端 13 处 | 语料与 fixture 换路径 |
| 数据 | 全仓 `git rm graph/model/*.toml` + 新建 64 份 | 见线索 E 的 release-gated 纪律 |

## 线索 B · 文件名字面与 `graph/` 的退役

- 文件名天然 `<叶段>.toml`（与 `<叶段>.md`、`<叶段>.schema.json` 同前缀，对称）。
- 冲突检查：`Backend/Core.toml`（文件）与 `Backend/Core/`（目录）**同名共存于文件系统**（macOS/Windows 都行，因为文件有 `.toml` 后缀不撞目录名）——6 个无 md 的容器正好都走这条路径（`Backend/Core.toml`、`Backend/Infra.toml`、`Backend/Tools.toml`、`Desktop/Views.toml`、`Desktop/Components.toml`、`Desktop/Components/Standard.toml`）。
- `graph/` 目录若退役：`foundation::layout` 要删 4 个 `archi_graph_*` 函数（公开契约 `lib.i.rs` 有 4 个对应条目）+ 改 `desktop-*` 系 spec 的「graph/ 一级只住 model」。另一选项：把 `graph/` 保留为「模型根」别名不做迁移（不合「伴生」）。
- 「六文件」隐含的分组语义（01-app … 06-frontend）在目录里由 FQN 前缀自然恢复（`Backend/Core/`、`Backend/Infra/` = 原 `02`/`03` 的容器）；没有信息丢失。

## 线索 C · 语法的三种收敛度（投入 vs 自含性）

```
方案 1（最小改动）          方案 2（file 即身份）            方案 3（from 隐含）
────────────────          ───────────────────             ───────────────────
[element."Backend.Core.Archi"]   [element] 或直接顶层键        [element."Backend.Core.Archi"] 同方案1
kind = "module"            kind = "module"                  [[relation]]
…                          …                               to = "Backend.Core.Foundation"
[[relation]]               [[relation]]                     desc = "..."
from = "…" (显式)          to = "…"                         # from = 本文件元素，省略
to   = "…"                 …                                
```
- 方案 1：parser **零改动**（`TomlParser::parse` 签名不变，`SourceParser` trait 不变）；只改 `parse_dir` 的收集面。代价：FQN 与文件路径「可能」不一致（没有机械判据）。
- 方案 2：路径即身份 ⇒ 「重复 FQN 声明」天然消失、`Element.fqn` 由路径派生；但 `SourceParser::parse(source: &str)` 看不见路径，trait 签名/自证链/`edit` 回读断言都要改；文件不再自含 FQN（`grep Backend.Core.Archi` 找不到它自己的文件）——与「方便查找对比」的初衷相反，故不推荐但值得记一笔。
- 方案 3：`from` 省略 ⇒ 文件内 `[[relation]]` 语义 = 「本元素的依赖项」，对读者最直白；代价：`parse` 需「同文件恰 1 个 element 时 `from` 可省，否则必填」（或「`from` 若写必须 == 本文件元素」的四条新诊断）；这是唯一要动 `toml.rs` 字段面的地方。
- 正交的一条：要不要新增 **`misfiledElement` 判据**（`file` 路径段链 ≠ FQN 段链 ⇒ 诊断/警告）？有它，目录才真是身份镜像，`models/` 的目录结构「一眼可见分层」；无它，方案 1 的 `file` 与 FQN 可以悄悄不一致。

## 线索 D · 「出边归本文件」带来的结构性收益与代价

收益：
- 一条依赖（`A → B`）的可见性**局部化**：开 `A.toml` 看到 A 的定义和 A 的依赖，旁边是 A 的 md（理由）与 `.schema.json`/`.i.*`（接口）——「读一个元素只看一个目录」。
- 写面所有落点变成**纯函数**：`element_file(fqn)`、`relations_file(from_fqn)`，`file` 参数的语义退化成「= 派生路径」或直接退役；`RelationOwnedElsewhere`、`多处声明 fail-closed`、E1/E2/R1 规范化都随之消失（见线索 A）。
- 「按 from 分组」的模型内规则由文件布局机械保证（人随便写也拆不到别的文件里去）。

代价 / 要拍板的：
- **入边不可见**：看 `B.toml` 看不到「谁依赖 B」（要 grep `to = "B"` 或 `archi_trace`）。这是「出边归属」的固有代价。
- **父子关系跨文件**：现模型里父子通常同文件（E1/E2 的由来），拆开后「父元素 toml」与「子元素 toml」分离，删除父元素时子元素的 `orphanHierarchy` 语义需要一个明确的删除故事（`cascade` 重定义，见线索 A）。
- `reordered` / `changed` 等写面回执的形状（spec 里是字段级冻结的）：若 `layout.rs` 退役，`reordered` 字段是保留恒零还是删除？这会影响 `archi_element` 响应 DTO / 绑定点 / spec 三处。

## 线索 E · 迁移路径与 AGENT.md 的 release-gated 纪律

AGENT.md 写着：**「When a change alters the rules of a file type (format, schema, parser or validation logic), do not rewrite existing data in the same batch — ship the rule change first, and change the data in a later change」**。本改造恰好同时改了「解析收面（parse 扫描规则）」和「数据（64 份文件的落位）」——按仓库纪律需要拆两批，候选节拍：

```
批 1（规则先行）                    批 2（数据迁移）                    批 3（清旧）
parser 同时扫 graph/model + models/**  git rm 六个 toml、新建 64 份     删 graph/model 收集分支
→ 发版、用户更新                     modelHash 变化（无害）             删 4 个 archi_graph_* layout
                                     (旧 app 读不到新位置 —— 无碍)       spec/decisions 定稿
```
反向顺序（先迁数据再发版）会让**旧版 app 在更新前的窗口里读出空模型**（`graph/model` 目录不存在 → `parse_dir` 返回空模型零诊断），所以「先兼容双面」是必要节拍——这是本次探索里最容易被忽略的一处约束。

另一个迁移细节：64 份 toml 由一次性脚本按 `from` 归并切分（含那 2 条 from 不在原文件的 relation），脚本不入产品；`git mv` 无法用（内容被切开），是 64 个新文件 + 6 个删除。

## 未决 / 可以继续挖的

1. `layout.rs`（写序不变量）退役到什么程度：整个 `edit/layout.rs` 删掉，还是留 R1 的空壳？`reordered` 回执字段（spec 冻结形状）留恒零还是删？
2. `cascade` 的删除语义如何在新布局下重述（或无 `cascade`）？
3 `ElementSpec.file` / `create` 是否还保留？「单段 FQN 省略 file 必须拒绝」在新布局里自然消失（落点可推），「首元素冷启动」一节（`archi-knowledge.md` 43 行）要重写。
4. 要不要 `misfiledElement` 判据（路径 vs FQN 镜像校验）？
5. `from` 省略（方案 3）要不要做？parser 字段面与 `validate` 的代价到底多大？
6. `models/` 目录里现在有三类住户（`.md` / `.toml` / 残存 `.schema.json`），`desktop-archi-api` 的「models 只容纳文档」与 `api::paths::directory`（= `archi_models_dir`）的语义要如何重述？
7. 锁面合并（`compose.rs` 两条 protect rule → 一条）后，原「模型锁」与「契约锁」两段 reason 文案怎么定？

---

# 深入 · 删除 / cascade 语义 + edit 落点（per-element 布局下的写面）

> 前提修正：`.schema.json` 已退役（残存死文件不谈）。`models/<FQN 段链>/` 里真正的住户只有 `<叶段>.md` 与新布局的 `<叶段>.toml`。

## 1. 现状：写面契约是「一次计划 = 一个文件 = 一次原子写」

```
WriteOutcome
├─ write: ModelWrite { file, content, hash }      ← 必在、单文件
├─ warnings / changed / created / relations / counts(本文件) / model(全模型)
└─ reordered: Reorder { moved, blocks }           ← 规范化搬迁块，恒在场

plan_*  ──►  finish(): 渲染→重解析自证→表头计数回填→重解析→回读校验
commit  ──►  protect.evaluate_target → create_dir_all(parent) → atomic::write_atomic(唯一写盘点)
```

- **写盘面没有「删文件」能力**：`write_atomic` 只有写；`WriteOutcome.write` 恒在场。
- `check_target` 是**四分支**判断（`edit/mod.rs:1625`）：既有元素 → 落声明文件（给了不同 `file` 即 `TargetInvalid`）；新建省略 `file` → 落**父元素文件**；单段 FQN 省略 `file` → `TargetInvalid`；给了 `file` → 必须 `is_single_model_file_name`（模型目录一级 `*.toml`）+ 目标缺失须 `create = true`。
- `plan_relation_upsert/delete`：落点 = 既有 `(from,to)` 的声明文件，缺席落 `from` 元素声明文件；`check_relation_unique` 跨全模型查重。
- `plan_element_delete(root, fqn, cascade, expect)`：
  - `cascade=false`：有子元素 → `DeleteHasChildren`；**被任一关系引用（出边 ∪ 入边）** → `DeleteHasRelations`。
  - `cascade=true`：闭包 = 子树 ∪ 触及闭包的出入边，**全在声明文件内**才删，跨文件 → `CascadeCrossFile`。
- 删除的文本操作 = `apply_element_delete(source, &DeleteSet)`——删关系条目 + 删 `element` 表项，**文件还在**（删光后是空串/仅表头）。

## 2. per-element 后的落点：从「四分支判断」变成纯函数

```
element_file(fqn) = archi_models_dir(root) / <FQN 段链去叶段…> / <叶段>.toml
                    └─ 复用 api::paths 既有单点：dir_segments → dir_of → leaf_name
```

| 现状（6 文件） | per-element |
|---|---|
| `check_target` 四分支 | 落点 = `element_file(fqn)`，**零分支** |
| `ElementSpec.file`（`Option<String>`） | 退役（或退化为「等于派生路径」的校验）；工具 schema 的 `file` 参数、`mount.rs` 文案、`archi-knowledge.md:43` 冷启动句随动 |
| `ElementSpec.create` | 退役：新建必定新建文件；`commit` 已有 `create_dir_all(parent)` ⇒ 冷启动自动建目录 |
| `is_single_model_file_name` | 退役 |
| `TargetInvalid` 判据 | 缩到「既有元素 `element.file` ≠ 派生路径」一臂（misfiled），或升级成模型级诊断 |
| `plan_relation_*` 落点三选一 | 恒 = `element_file(from)` |
| 内联边「已声明在他处」⇒ `RelationOwnedElsewhere` | 失效（内联边只可能落在 `from` 的派生文件） |
| `new_file_content` 表头 `# <stem>（1 元素 / 0 关系）` | stem 是叶段（`Archi`）——新文件头要定：`# Backend.Core.Archi` 还是留 stem |
| `backfill_header_counts` | 可原样保留（无 `（N 元素 / M 关系）` 括号即不改文本），或随表头一起退役 |

**一个容易忽略的副作用**：`archi_element` 工具现在**不写 `file` 也能建元素**吗？不能（`TargetInvalid`）。改后连参数都不需要 → 工具参数面少两键（`file` / `create`），`archi-knowledge.md` 的冷启动指引、`desktop-archi-agent` spec 的「坏文本例」（`file` 相关）都要改。

## 3. 删除：文件即闭包（这是本次最深的一处语义改写）

数据事实（64 元素 / 183 边，现算）：

```
有子元素   11 个   有入边 53 个   有出边 49 个
「无子无入无出」0 个
「无子无入、只有出边」2 个：Backend.Tools.ExportBindings / Desktop.Shell
```

per-element 下，删 `A` 的闭包：

```
A.toml = [element A] + A 的全部出边 (A → X)        ── 删文件 ⇒ A 与 A 的出边一起消失
                        
其余文件里还留着：
  ① 子元素（各自 toml 还在）        —— 删父留子 = orphanHierarchy 诊断
  ② 入边 B → A（声明在 B.toml 里）  —— 删 A 留边 = unknownReference 诊断（graph.rs:431）
```

⇒ **阻塞面从「出边 ∪ 入边」缩成「子元素 ∪ 入边」**（出边随文件同生共死）。按新语义可无阻删的元素从 0 个变为 2 个（上表那两个）；其余 62 个仍要让调用方先清子/清入边。

### cascade 在新布局下「自然死亡」

`cascade=true` 的闭包（子树 ∪ 出入边）在 per-element 布局下**只要元素有子或有入边就必然跨文件**（62/64）；只有上面 2 个「无子无入」的元素 cascade 能成功——恰与 `cascade=false` 的放行集重合。也就是说 `cascade` 参数失去区分度。三条路：

```
(A) 退役 cascade                        (B) 升级多文件事务                     (C) 自动摘入边（无参数）
──────────────────────                  ──────────────────────                ──────────────────────
删参数 + CascadeCrossFile 变体          WriteOutcome → Vec<ModelWrite>        (B) 的隐式版：
+ spec 条款                            （+ 删文件标志）                       删 A 顺便把 B.toml 里
「先删子元素与入边，再删」              一次 plan 写 N 个文件                  B→A 那条边删掉
工具文案 / mount.rs / spec             原子性从「一次原子写」退化             同 (B) 的多文件写，
全要改                                 为「N 次原子写，中间可能半成功」        且判据变隐式
—— spec 现行裁决「多文件事务无解，
   拒绝并点名优于半成功」正是挡 (B)/(C) 的那句话
```

### 真删文件还是写空壳：`WriteOutcome` 要动形态

现状删除是「改写同文件文本」，删光后文本 = 空串（或仅表头注释）。per-element 下删元素后该 toml 没人住了：

- **选项 i：写空内容**（`write_atomic(file, "")`）→ `models/` 里留一个空 `.toml` 空壳。`parse_dir` 零诊断（空文件=空模型）、`model_hash`/`assets_hash` 照读，但目录里从此多一份无主文件。
- **选项 ii：真删文件** → `WriteOutcome` 需要表达「这次不是写而是删」：`write: Option<ModelWrite>` 或加 `removed: bool`；`commit` 侧要多一条 `fs::remove_file` 分支（写盘单点的第二形态）；`ModelWrite.hash` / `expect` 在删除后没有「写后哈希」可给——而 `element_response` 现在恒带 `hash`。附带问题：删掉最后一份文件后 `models/Backend/Core/` 这类空目录要不要一起收？空目录不影响解析（`parse_dir` 递归收集 `.toml`，空目录无产出）。

> `WriteOutcome` 是 `lib.i.rs` 的公开契约类型（`specta::Type`，但 **没进** `src/types/generated/bindings.ts`——只在 archi crate 的 `lib.i.rs` + agent 工具响应 JSON 里），改形态不牵前端绑定，但要同批改 `lib.i.rs` 的契约条目。

## 4. `edit/layout.rs`（写入序规范化）整块失去意义

三条不变量在「1 元素 + 1 个 from 组」的文件上**恒成立**：E1「父先于子」/ E2「子树连续」没有兄弟可排，R1「同一 from 组连续」本来就只有一组。⇒ `layout::normalize` 永走快路径，`Reorder` 恒 `{moved:0, blocks:[]}`。

```
删掉：layout.rs(360) + layout_test.rs(1237) + Reorder + WriteOutcome.reordered
      连带 archi_tool.rs 响应键 reordered、mount.rs 文案、
      spec「写入序不变量」整节 + 「reordered 恒在场」冻结条款
留恒零：接口契约零变化，但工具响应里永远是一个恒 0 的字段（agent 会读它）
```

## 5. `EditErrorKind` 23 值面的去留

| 变体 | 去留 |
|---|---|
| `CascadeCrossFile` | 随 `cascade` 退役消失（选 (A) 时） |
| `RelationOwnedElsewhere` | 内联边永远同文件 → 消失 |
| `DeleteHasChildren` | 留（语义不变） |
| `DeleteHasRelations` | 留，模板「被任一关系引用」→「被入边引用」 |
| `TargetInvalid` | 四情形缩到 misfiled 一臂（或随 misfiled 诊断整个消失） |
| `ElementKindMissing` / `RelationshipEndpointMissing` / `ParentMissing` 等 | 不动 |

`ALL` 与 `criterion()` 的穷尽 `match` 同批改（机械判据：长度 == 分支集合）；`lib.i.rs` 里也有 `EditErrorKind` 的契约条目。

## 6. 改动体量参考（测试面）

```
edit/mod.rs        1781 行    edit/mod_test.rs    5950 行（187 个 fn；file: 32 处、create: true 11 处、cascade 9 处）
edit/layout.rs      360 行    edit/layout_test.rs 1237 行（整体是否保留取决于第 4 节）
edit/warnings.rs    303 行    edit/warnings_test.rs 1704 行（不涉及落点，基本零动）
```

## 7. 要你拍板的三件事（按决定下游改动的分叉）

1. **cascade**：退役（(A)，最省）还是升级多文件事务（(B)/(C)，要翻转 spec 里「多文件事务无解」的裁决）？
2. **删除形态**：写空文件（`WriteOutcome` 不变）还是真删文件（`WriteOutcome` 改形 + `commit` 多一条 remove 路径）？
3. **layout.rs / Reorder**：整块删（`reordered` 字段与工具文案随动）还是留恒零？

另可顺带定：要不要加 `misfiledElement`（`element.file` ≠ 派生路径）诊断——加了以后「目录即 FQN 镜像」由机器守，写面也能放心假设 `element.file == element_file(fqn)`。

---

# 定案与展开（用户裁决后）

**裁决**：
1. `cascade` → **(A) 退役**（删参数 + `CascadeCrossFile` 变体 + spec 条款）
2. 删除 → **真删文件**；「存量」（旧六文件 / 删后的空目录）不自动清，留给用户手动删
3. `layout` → **保留**（toml 要元素在前、关系在后），**`reordered` 删掉**

新问题：**工具能否自动按写入的模块路径（FQN）寻址？** → 能，下面是展开。

## A · 自动寻址：写面落点 = FQN 的纯函数

```
element_path(root, fqn) = archi_models_dir(root) / <FQN 段链去叶段…> / <叶段>.toml
                          └─ 与 contract_path 同款：is_fqn 闸 → dir_segments → dir_of → leaf_name
```

`api::paths` 现有 `contract_path`（`.md`）与私有 `dir_of` / `leaf_name` / `dir_segments` / `is_fqn`（全 `pub` except `dir_of`）——**加一个 `element_path`（或 `element_file`）函数即可**，与 `contract_path` 并排、共用一个 `dir_of`。**现在没有**这个函数（`schema_path` 已随 schema 退役删掉），所以是新增不是复用。

### check_target 会缩成什么

```
现状（四分支，edit/mod.rs:1625）              自动寻址后
──────────────────────────────────            ────────────────────────────────────
既有元素：落 element.file，给了不同 file 即拒   既有元素：落 element.file（= 其声明处）
新建省略 file：落父元素文件                   新建：落 element_path(fqn)
单段 FQN 省略 file：Err                        （消失——派生路径恒可算）
给 file：模型目录一级 + 缺失须 create           （消失——file / create 参数一起退役）
```

- `ElementSpec.file`（`Option<String>`）与 `ElementSpec.create` 退役；`is_single_model_file_name` 退役。
- **`ParentMissing` 保留**：父元素须先声明（否则 `orphanHierarchy`）是结构性要求，与落点无关。
- **「新建」的判定** = `element_path(fqn)` 的文件不存在 ∧ FQN 不在模型。`read_source(path, creating=true)` 允许缺文件；`commit` 里 `create_dir_all(parent)` 已经在（冷启动建目录不需要 `create` 开关了）。
- `archi_element` 工具参数面：`file` / `create` 两键删；`element` 成为唯一寻址入参。`archi_relation` 本来就没有 `file` 参数，落点 = `element_path(from)`（与今天 `from_element.file` 同值）。
- `archi-knowledge.md:43` 的冷启动句「`archi_element(upsert, 单段 FQN, kind, file, create=true)`」→「`archi_element(upsert, 单段 FQN, kind)`」；`mount.rs` 的 `file` / `create` 描述删。

### 一个收不进去的缝：`element.file` 与派生路径不一致时

写面按 FQN 派生落点，读面（parser）认的是「声明在哪个文件里」。两者可以不一致（手改搬文件 / 过渡期双扫 / 同文件塞两元素）。三种处理：

```
(a) 既有元素仍按 element.file 落（声明处是真相）   ← 对过渡期最友好，自动寻址只对「新建」生效
(b) 不一致即 Err（TargetInvalid + 文案点名两路径）  ← fail-closed，但过渡期（旧 6 文件）全量命中 → 工具瘫痪
(c) 加 misfiledElement 结构诊断                     ← 同上：一旦有诊断 load_model 就 Err，过渡期全挂
```

**推荐 (a) + 可选 (c)（(c) 放数据迁移之后才开）**：既有元素落 `element.file`（今天的行为），新建元素落 `element_path(fqn)`。过渡双扫期（旧元素在 `graph/model`，新元素可落 `models/`）两边都能写；数据迁移做完后 `element.file == 派生` 自然成立，`misfiledElement` 诊断彼时才上线。

**另一个要定的约束**：一个文件恰好 1 个元素——要不要机械判据（解析期诊断 `multipleElementsInFile`）？不加则手改能塞两元素，`layout` 的 DFS 排序与「文件即闭包」都松一角。

## B · 真删文件：`WriteOutcome` 与 `commit` 的两种形态

```
现在：plan_* 产出 WriteOutcome.write: ModelWrite{file,content,hash}（必在）
      commit：evaluate_target → create_dir_all(parent) → atomic::write_atomic
删除后：写不再发生、文件消失，但 hash 字段（element_response 恒带）无「写后」可言
```

三个候选形态（`WriteOutcome` 只在 `lib.i.rs` 契约与 `archi_tool.rs` 响应里，**没进前端 bindings**，改形面不大）：

| 形态 | 内容 | 代价 |
|---|---|---|
| W1 `removed: bool` | `write` 照旧（删除时 content 空串），加 `removed` | `write.hash` 对删除是编出来的值；`commit` 按 `removed` 分叉 |
| W2 `write: Option<ModelWrite>` + `removed: bool` | 删除时 `write: None` | 调用点/139 处 `write.file` 测试引用要加 `unwrap` |
| W3 `enum Change { Write(ModelWrite), Remove }` | 强类型 | 响应装配/测试面改动最大 |

`commit` 的删除分支：`evaluate_target(tool, &file)` 照旧（保护闸不能绕）→ `fs::remove_file(file)`；**不做** `remove_dir`（空目录留给用户）。

### 删元素时的计数与阻塞（per-element 语义）

```
删 A（A.toml = [element A] + A 的 out 边）
  出边随文件消失：blocking 只看「子元素」+「入边（depended_by）」
  数据事实：64 元素里 11 个无子、53 个有入边 ⇒ 无子无入边的可删者只有 2 个
  （Backend.Tools.ExportBindings / Desktop.Shell）——其余 62 个要先从叶子往上删
```

- `DeleteHasChildren` 留；`DeleteHasRelations` 判据句「被任一关系引用（出边或入边）」→ 只剩**入边**（出边与文件同生共死）。
- `WriteOutcome.relations` 删除时现在恒 `RelationTally::default()` → 可计出边删除数。
- `model` 增量：元素 −1，关系 −out_degree（现在用 `set.relations.len()` 一并算，per-element 下 = 该文件里的 `[[relation]]` 条数）。
- 删除后 `counts` = 该文件重解析 = (0,0)；响应 `hash` 需说法（`None` / 空串 / 省略键）。
- **过渡兼容**：若被删元素的文件里还有别的元素（过渡期六文件仍有多元素 / 手改多元素），应回落为「重写文件（删块）」而不是删文件——判据 = 写后重解析 `elements.len() == 0` 才走 remove 分支。

## C · layout 瘦身：留「section 序」，删「报告」

```
保留：normalize 的核心作用——目标序 = 元素区全部在前，关系区全部在后
      （一行 `[element."FQN"]` + 若干 `[[relation]]` 的规范形态；手改把 [[relation]] 写前面会被归位）
删除：Reorder / REORDER_BLOCKS_CAP / WriteOutcome.reordered / 响应键 reordered
      —— 连带 LCS 最小移动（minimal_moved）、块归组（blocks_of / moved_root）都只为报告存在
保留但可能退化：element_order（DFS，1 元素恒等）/ relation_order（from 分组，1 组恒等）
      —— 代码留着无害（多元素手改文件仍吃得消），不删更稳
```

- `normalize` 签名：`normalize(&mut DocumentMut) -> Reorder` → `()`（或 `bool`）；四条 `apply_*` 的 `Result<(String, Reorder)>` → `Result<String>`。
- 快路径判据：`minimal_moved` 空 ⇔ `source_order == target_order`，删掉 LCS 后直接用 `source == target` 比较即可（`Slot` 已有的 `PartialEq`）。
- 触点：`reordered` 在 spec 29 处（`desktop-archi-agent` 20 / `desktop-archi-model` 9）、`mount.rs` 3 处文案、`lib.i.rs` `WriteOutcome.reordered` + `Reorder` 结构、`archi_tool.rs` 两处响应键、`layout_test.rs` 55 处、`mod_test.rs` 60 处、`archi_tool_test.rs` 34 处、`mount_test.rs` 6 处、`lib_test.rs` 3 处。
- 删 `Reorder` 须同批改 `lib.i.rs` 契约（`WriteOutcome` 字段面 / `Reorder` 结构体）。

## D · 落地面清单（合并三项裁决后）

| 文件 | 改什么 |
|---|---|
| `api/paths.rs` | 新增 `element_path(root, fqn) -> Option<PathBuf>`（与 `contract_path` 同款） |
| `edit/mod.rs` | `check_target` → 自动寻址（新建走派生、既有走 `element.file`）；删 `ElementSpec.file` / `create`；`plan_element_delete` 删 `cascade` 参数、删 `cascade_set` / `collect_subtree`；阻塞改只看入边；删文件分支；四 `apply_*` 返回去 `Reorder`；`finish` / `new_file_content` 表头定案（stem 还是 FQN） |
| `edit/layout.rs` | 删 `Reorder` / `REORDER_BLOCKS_CAP` / `minimal_moved` / `blocks_of` / `moved_root`；`normalize` 去返回值 |
| `edit/messages.rs` | 删 `CascadeCrossFile`（23→22，`ALL` 与 `criterion()` 同批）；`DeleteHasRelations` 文案改「入边」；`TargetInvalid` 文案重定 |
| `lib.i.rs` | `EditErrorKind` 变体面；`WriteOutcome` 形态（去 `reordered`、`write` 可能 Option/removed）；`ElementSpec` 字段面 |
| `infra/agent/src/sdk/archi_tool.rs` | 响应去 `reordered`；`element_response` / `relation_payload` 的 `file` / `hash` 对删-file 臂的处理；删 `file` / `create` / `cascade` 三入参；`commit` 加 remove 分支 |
| `infra/agent/src/sdk/mount.rs` | `archi_element` 描述（cascade 句、reordered 句、file/create 两参数删）；`archi_relation` 描述（reordered 句） |
| `infra/agent/src/archi-knowledge.md` | 冷启动句（去 `file` / `create`） |
| `openspec/specs/desktop-archi-model` | 删除与级联条款（cascade 退役、真删文件）、落点四情形、写入序不变量（只留 section 序）、`reordered` 冻结条、`WriteOutcome` 形状 |
| `openspec/specs/desktop-archi-agent` | `archi_element` 参数面（去 file/create/cascade）、响应键面（去 reordered）、cold start scenario、cascade scenario |
| 测试 | `edit/mod_test.rs`（`write.file` 139 处、`file:` 32、`create: true` 11、cascade 9）、`layout_test.rs`（55 处 reordered）、`archi_tool_test.rs`（34）、`mount_test.rs`（6）、`lib_test.rs`（3） |

## E · 仍待定的小口

1. 每文件恰 1 元素要不要解析期机械判据？
2. `misfiledElement`（`element.file` ≠ 派生）诊断：过渡期后开不开？
3. 删文件臂的响应 `hash` 字段怎么给（`null` / 省略键 / 空串）？
4. 新文件表头 `# <stem>（1 元素 / 0 关系）`：stem = 叶段（`Archi`）还是 FQN（`Backend.Core.Archi`）？
5. 过渡双扫期（`graph/model` + `models/**` 同扫）时，新建元素落派生路径（`models/...`）而旧元素仍在 `graph/model` —— 两边共存是否可接受（前面 release-gated 节拍已推过一次）？

---

# 收口（第二轮四条回答落地）

**回答**：① 每文件恰 1 元素的机械判据 → **要**；② 过渡期 → **不考虑**（变更结束后一次性手工修 toml；变更期间绝不按新规则改写数据）；③ 删除响应的 hash → 我定；④ 新文件表头 → **FQN**。

> 这一轮推翻了前文「批 1 规则先行 + 批 2 数据迁移」的双扫节拍：**没有双扫**，代码一步切到 `models/**/*.toml`，仓库自己的 64 个元素 toml 由人后补。

## 1 · 新诊断：`multipleElementsInFile`（DiagnosticKind 11 → 12）

```
dto.rs  ArchiDiagnosticKind  + 变体（线词 multipleElementsInFile）+ as_str 分支
        DiagnosticsKind::ALL: [..; 11] → [..; 12]（长度锚断言）
        「封闭十一值：parser 免费五 + 自实现六」→ 十二值（新值归自实现组）
产生点  parse/toml.rs  to_model()：raw.element 的 BTreeMap 键带 span ⇒
        取第 2 个元素表头的 line/column，message 列全部 FQN
        （或 parse_dir 聚合层——那里有 file 身份；两者同批，建议 to_model 出位置）
```

**连带改的面**：
- `lib.i.rs`：「结构诊断种类（封闭十一值…）」doc
- spec `desktop-archi-model`：Requirement 标题「结构诊断十一类分工」、分组图（自实现组 6→7）、`DiagnosticKind::ALL` 十一值四处（360 / 369 / 408 / 694 行附近）
- `dto_test.rs`：`诊断all长度锚十一值`、期望线词表（12 项）、「ALL 去重后仍为 11」
- `drift/report_test.rs:379`：`ALL.len() == 11` 锚
- `drift/report.rs` 模块 doc「诊断十一类」
- `tests/vocabulary_test.rs`：`DIAGNOSTIC_KINDS: [&str; 11]` → 12 + `all_vocabulary_corpus` 加一条坏点（两元素同文件）

**语料/夹具要拆**（`multipleElementsInFile` 一开，现有单文件多元素夹具全成坏模型）：
- `tests/corpus/**`：36 个 toml，**23 个多元素**（`01-app.toml` 里 `App` + `App.Billing` 这类）→ 每元素一文 + 目录镜像 FQN
- `vocabulary_test.rs` 的 `all_vocabulary_corpus` / `healthy_vocabulary_corpus` 全是「多元素同文件」写法 → 推倒重排
- `golden_test.rs` 的 `StagedRoot`：现在把 `<case>/*.toml` 平铺拷到 `graph/model/` → 改成递归拷到 `models/`；**22 份金样 JSON**（`corpus/drift/expected/*.json`）含 `modelHash` → 必变，`DESKTOP_GOLDEN_REWRITE=1` 重生
- `tests/perf.rs`：**300 元素写在同一个 `01-perf.toml`** → 300 个文件；「1 文件读盘」变「300 文件读盘」，perf 的 1.5s / 3s 阈值要重测

**建议同批加的两条「布局类」诊断**（都属「文件即身份」的必要护栏，不加则有些保证做不到）：
- **`relationNotOwned`**（暂名）：本文件 `[[relation]]` 的 `from` ≠ 本文件元素 ⇒ 判。它是「删文件 = 删该元素及其出边」这一删除语义成立的前提——若别处文件的边能住在 A.toml，删 A.toml 就静默删掉了别人的出边。写面永远写 `element_path(from)`，所以只有手改会触发。
- **`misfiledElement`**：元素 FQN ≠ 路径派生 FQN（`models/Backend/Core/Archi.toml` 里写了 `Backend.Core.X`）⇒ 判。工具自动寻址后，手改错位会让写面按派生路径另建一份同 FQN 文件 ⇒ 跨文件 `duplicateElement` 停摆（能拦住但文案难懂）；有 misfiled 诊断就一眼。

## 2 · 无过渡期，「变更期间不动数据」的含义

- **不双扫**：`parse_dir` 只扫 `<archi_models_dir>/**/*.toml`（递归，按 repo 相对路径字典序）；`graph/model` 不再被读。
- **`graph/` 整族退役**：`foundation::layout` 删 4 个函数（`archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir`）+ 2 个段名常量；`lib.i.rs` 对应 4 条契约条目同删。
- **`drift` 面**：`model_files()` / `model_hash()` 改扫 `models/**/*.toml`；`collect_assets` 的 keep 判据 `ends_with(".md") || ends_with(".schema.json")` **要加 `.toml`**（否则 `assets_hash` 不把模型改动算进去，preclose 自检漏检）。
- **锁面**：`compose.rs` `model_write_lock` 两条 protect rule（`graph/model/**` + `models/**`）合并成一条 `models/**`（模型 toml 与契约 md 同目录，锁面不再可分）；`preclose.rs` `touched` 的两前缀数组缩成一个。
- **知识面**：`archi_knowledge.rs build()` 的两段目录串（模型目录 + 资产目录）并成一段。
- **变更后仓库的自有模型读出来 = 空**（`models/**/*.toml` 还不存在）：`archi_check` / `archi_drift` 对仓库自身跑都是零元素。**这不是 bug，是节拍**——数据在变更结束后由人一次性补齐（64 份 toml + 2 条错位 relation `Desktop → Ui` / `Desktop → GeneratedBindings` 归位到 `Desktop.toml` + `git rm graph/model`）。
- 代码不含任何「自动把旧 toml 迁到新布局」的迁移器（「不按新规则重写 toml」）；`archi_element` 在手改数据补齐前若被调用，读到的是空模型（`ParentMissing` / 建首元素冷启动——`create_dir_all` 已有）。
- 测试夹具里的 `.dev-team/architecture/graph/model/...` 字面量（大量 `model_file` 断言、`write_model` helper、`StagedRoot`）要按新路径逐处改。

## 3 · 删除响应 `hash` 的裁决（我定）

**响应 `hash: null`**（其余键恒在场：`file` = 被删文件路径、`created: false`、`changed: []`、`counts: {0,0}`、`model` = 前值 −1 元素 −该文件关系数）。

内部形态：
```
WriteOutcome
  + file: PathBuf          ← 目标文件（写与删共用，committer 要它做 protect 判定）
  + removed: bool          ← 本次是否真删文件
  write: ModelWrite → Option<ModelWrite>   ← 删除时 None（没有待写文本 / 没有写后哈希）
```
- `commit` 分叉：`removed` ⇒ `evaluate_target` 照旧 → `fs::remove_file`；否则 `create_dir_all + write_atomic` 原样。
- `expect` 乐观锁照旧（删前读源校验哈希）。
- **连锁简化**：真删文件后删除不再改写文本 ⇒ `apply_element_delete` 与 `DeleteSet` 整个可以退役（删 `edit/mod.rs:285`、`lib.rs` 导出、`lib.i.rs` 的 `DeleteSet` 契约条目、`mod_test` 里相关用例）；`plan_element_delete` 变薄：存在性 → 阻塞（子元素 / 入边）→ `read_source` → `check_expect` → 装 `WriteOutcome { removed: true, ... }`（无渲染、无自证链）。
- 删光后**不删目录**（空目录留盘；用户的存量清理口径）。

## 4 · 新文件表头 = FQN

`new_file_content(file, body)` 现在从文件名剥 `.toml` 取 stem → 改成收 `fqn` 参：
```
# Backend.Core.Billing（1 元素 / 0 关系）

[element."Backend.Core.Billing"]
kind = "module"
...
```
`backfill_header_counts` 不动（重写时括号内数字照旧回填）。顺带可议：每文件恒 1 元素后「1 元素」是常量，括号部分可以简化成只写关系数或整个退休（那就是删 `backfill_header_counts` / `header_block_end` / `digit_end` 三个函数），**默认保留现状**。

---

# 末轮：两条伴生诊断同批加 + `apply_element_delete`/`DeleteSet` 退役

**回答**：a. `relationNotOwned` / `misfiledElement` **都加**；b. `apply_element_delete` + `DeleteSet` **退役**。

## 1 · 结构诊断 11 → 14（三条新增）

| 新变体 | 线词 | 产生点 | 判据 |
|---|---|---|---|
| `MultipleElementsInFile` | `multipleElementsInFile` | `parse/toml.rs` `to_model()`（`raw.element` 的 `Spanned` 键带位置） | 单文件元素表 > 1 ⇒ 取第 2 个表头位置，message 列全部 FQN |
| `MisfiledElement` | `misfiledElement` | `graph.rs` `diagnostics()`（新 private fn，有 `element.file`） | `element.file` ≠ `<archi_models_rel_dir>/<dir_segments>/<leaf_name>.toml` |
| `RelationNotOwned` | `relationNotOwned` | `graph.rs` `diagnostics()` | 某 `relation.file != model.element(relation.from).file`（`from` 须在案；缺席归 `unknownReference`） |

**分组**（dto / lib.i 文档措辞）：`parser 免费五 + parse 自实现一（multipleElementsInFile）+ graph 自实现八（原六 + misfiled、notOwned）` = 十四值。

- `graph.rs::diagnostics()` 现在「六类、固定顺序」，变八类（追加顺序待定；`graph_test` 的顺序对拍要随动）。
- 三者都是 **halt 级**（`graph_view` 有诊断即清空 elements/relations）——符合既有 DiagnosticKind 全线 halt 的惯例；代价：手改错位即全图停摆（写工具 `load_model` 也会 Err）。
- **`MisfiledElement` 的派生**：`graph.rs` 需 `use foundation::layout::archi_models_rel_dir`（archi crate 已依赖 foundation）——对 `element.file`（如 `.dev-team/architecture/models/Backend/Core/Archi.toml`）比尾段段链。单段 FQN（`Backend`）目录段为空 ⇒ 期望 `models/Backend.toml`。

### 计数锚点全清单（11 → 14 要改的地方）

```
实现 / 契约
  dto.rs:62        doc「封闭十一值：parser 免费五 + 自实现六」
  dto.rs:118       const ALL: [DiagnosticKind; 11]
  dto.i.rs:133     doc（协议手写真相里同一句）
  dto.i.rs:136     pub enum ArchiDiagnosticKind { … }   ← 真身是 api_gen（dto.rs 顶部 #[path = "dto.i.rs"] pub mod api_gen;）
                    ⇒ 新变体要两处同批（dto.i.rs 是契约，lib.rs 从 dto::api_gen 再导出）
  lib.i.rs:903     doc「封闭十一值…」
  drift/report.rs:11 doc「诊断十一类」
测试
  dto_test.rs      935 / 1040 / 1041 DIAGNOSTIC_LINES [&str; 11] / 1055 / 1067 / 1070 长度锚 / 1074 / 1083 / 1091（去重仍 11）/ 4236 / 4245 / 4236-4245
  drift/report_test.rs:369, 379   ALL.len()==11
  graph_test.rs:1142              include_str 自证「pub const ALL: [DiagnosticKind; 11]」
  vocabulary_test.rs:65           DIAGNOSTIC_KINDS [&str; 11] → 14
  vocabulary_test.rs:91, 255      「十一类 / 覆盖十一值」
  vocabulary_test.rs:755          ALL.len()==11「两停摆诊断末位追加」
  vocabulary_test.rs all_vocabulary_corpus  追加 3 条坏点
前端（生成物）
  bindings.ts / bindings.zod.ts  ArchiDiagnosticKind → 14 值（bindings:export 重生成）
  lib/ipc.test.ts:1856-1859      toHaveLength(11) + slice(9)==[outsidePath, duplicatePath] ⇒ 改 14 与新尾序
spec
  desktop-archi-model spec.md:5（Purpose 句「结构诊断十一类分工」）
  :211 Requirement 标题「结构诊断十一类分工与不 panic 纪律」+ 分组图（自实现 6→7）+ ALL 十一值四处
  :360 / :369 / :408 / :694     十一值锚
```

### 语料连锁（`multipleElementsInFile` 面世后）

| 位置 | 现状 | 改法 |
|---|---|---|
| `tests/corpus/**` | 36 个 toml，**23 个多元素** | 每元素一文 `models/<段链>/<叶段>.toml`；`golden_test.rs` 的 `StagedRoot` 递归拷到 `models/` |
| `tests/corpus/drift/expected/*.json` | 22 份金样含 `modelHash` | `DESKTOP_GOLDEN_REWRITE=1` 重生 |
| `tests/vocabulary_test.rs` `all_vocabulary_corpus` | 全部贴「单文件多元素」 | 重排：一 element 一文件 + 额外造一条同文件两元素坏点 |
| `tests/perf.rs` | 300 元素落 `01-perf.toml` | 300 文件；「1 文件读盘」→「300 文件读盘」，阈值重测 |
| `tests/dsl/**`（14 个） | 需查是否多元素 | 同上检查 |

## 2 · `apply_element_delete` / `DeleteSet` 退役的连锁

```
edit/mod.rs
  - mod doc 首段「删除与级联：删除纯函数只有一个形态 apply_element_delete …」
  - pub struct DeleteSet + impl DeleteSet::of（160–176 行）
  - pub fn apply_element_delete（~285 行，整个函数）
  - fn cascade_set / fn collect_subtree
  - plan_element_delete：改薄 = 存在性 → 子元素/入边阻塞 → read_source → check_expect → WriteOutcome{removed:true, write:None}
      （无渲染、无 finish 自证、无 recount）
lib.rs:83-85   pub use edit::{ apply_element_delete, …, DeleteSet, … }  → 删两名
lib.i.rs:1391  pub struct DeleteSet 契约条目 → 删
edit/mod_test.rs  46 处引用（apply_element_delete / DeleteSet）→ 删/改写
spec desktop-archi-model「模型写回原语族」：
  「八函数两面」→ 七函数：3 apply（apply_element_spec / apply_relation_upsert / apply_relation_delete）+ 4 plan
  「删除侧只有一个纯函数形态 apply_element_delete(source, &DeleteSet)…MUST NOT 保留第二个」→ 整句退役
  apply_* 产出「交付文本 + Reorder」对 → 删 reordered 后改「交付文本」
```

### `EditErrorKind` 23 → 20

| 变体 | 去留 |
|---|---|
| `CascadeCrossFile` | 删（cascade 退役） |
| `RelationOwnedElsewhere` | 删（自动寻址后内联边只可能落在 from 自己的文件；错位由 `relationNotOwned` 诊断挡） |
| `TargetInvalid` | **可退**：四臂（改落点 / 单段缺 file / file 非一级 / 缺 create）全消失；若保留仅剩残余形态（如「既有元素 `element.file` ≠ 派生路径」——但那已是 `misfiledElement` 停摆，到不了写面）⇒ 建议整条删 |
| `ElementNotFound` / `ElementKindMissing` / `ParentMissing` / `RelationEndpointMissing` / `RelationNotFound` / `RelationDuplicated` / `FqnInvalid` / … | 留 |
| `DeleteHasChildren` / `DeleteHasRelations` | 留（`DeleteHasRelations` 判据句改「被入边引用」） |

- `FqnInvalid` 的形态检查要接到 `api::paths::is_fqn`（自动寻址后 FQN 直接拼路径，含 `/` 或 `..` 会逃出 models 目录——原来 `check_create` 只挡空白/引号/方括号/`#`，要补 `/` `\` 与空段）。
- `messages.rs` 的 `ALL: [EditErrorKind; 23]` → 20；`criterion()` 同步；`edit/mod.i.rs`（契约副本）doc「二十三值」同改。

## 3 · 最终裁决汇总（本次探索落定的全量决定）

1. 每元素一份 toml，与 `<叶段>.md` 同目录（`models/<FQN 段链>/`）；`graph/` 与 `graph/model/` 整族退役，不双扫。
2. 语法：`[element."<FQN>"]` + `[[relation]]`（from 显式）原样不变——parser 字段面不动，只动「收面（递归扫 models/**）+ 三条新诊断」。
3. 写面自动寻址：`element_path(root, fqn)`（新增于 `api::paths`）；`file` / `create` 参数退役；新建必落派生路径。
4. 每文件恰 1 元素（`multipleElementsInFile`）；`misfiledElement`；`relationNotOwned` → DiagnosticKind 11 → 14，全部 halt 级。
5. `cascade` 退役；删除 = 真删文件（`WriteOutcome{file, removed, write: Option<ModelWrite>}`）；响应 `hash: null`；不删空目录；`apply_element_delete` / `DeleteSet` 退役；`EditErrorKind` 23 → 20。
6. `layout` 保留 section 序（element 全在前、relation 全在后），`Reorder` / `reordered` / LCS / 块归组全删。
7. 新文件表头 = FQN：`# Backend.Core.Billing（1 元素 / 0 关系）`。
8. 无过渡期：代码一步切 `models/**/*.toml`；数据（64 份 toml + 2 条错位 relation 归位 + `git rm graph/model`）变更结束后人工一次性修；期间不按新规则重写 toml。

## 4 · 未决的小口（留给实施时定，不阻塞）

1. `diagnostics()` 八类的输出顺序（`misfiledElement` / `relationNotOwned` 插在哪）。
2. 新文件表头括号的「1 元素 / 0 关系」是否留（可简化成只写关系数或整段退）。
3. `backfill_header_counts` 是否随表头简化退役。
4. 数据补齐后是否重开 `archi_check` 的模型门禁/CI 相关断言。

---

# 闭口（最后一轮四条裁决）

**回答**：① 诊断顺序由我定；② 表头括号不留；③ `backfill_header_counts` 退役；④ 不关任何门禁——变更只改功能，桌面端更新后门禁即按新规则跑，资产迁移是之后单独一次修改。

## 1 · 诊断输出顺序（我定）

`graph.rs::diagnostics()` 的固定顺序 = **声明位置组在前 + 原有六类在后**（八类）：

```
1. misfiledElement      element.file ≠ 派生路径（文件身份错位，先报）
2. relationNotOwned     relation.file ≠ from 元素文件（from 缺席时跳过——那归 unknownReference）
3. orphanHierarchy      原有
4. cycle                原有
5. dependsOnAncestor    原有
6. unknownReference     原有
7. outsidePath          原有
8. duplicatePath        原有
```

- 理由：前两条是 O(n) 单趟的「声明位置」不变量（不依赖图构建），且它们错了后面的图判据（成环 / 祖先）是在一个身份不可信的新模型上判；同 `multipleElementsInFile` 属「文件即身份」族的同源检查。
- `multipleElementsInFile` 仍归 `parse/toml.rs`（反序列化期的免费+1），不在这八类里。
- 措辞定稿：`dto.rs` / `dto.i.rs` doc 改为「封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八」。
- **夹具冲击提示**：`graph_test.rs` 的 `element(fqn)` helper 固定 `file: ".dev-team/architecture/graph/model/01-core.toml"`——一旦 `graph.diagnostics()` 带 misfiledElement，凡经 `ModelGraph::build(...).diagnostics()` 的测试全中（全 crate 56 处 `.diagnostics()` 调用，`dto_test` / `graph_test` / `lib_test`）。helper 改成**按 FQN 派生 file**（`format!(".dev-team/architecture/models/{segments}/{leaf}.toml")`）一处修完；其余 22 处 `file: "…graph/model…"` 结构体字面量逐处改。

## 2 · 表头 = 只有 FQN 一行

```
新文件：  # Backend.Core.Billing
          （空行）
          [element."Backend.Core.Billing"]
          kind = "module"
          …
```

- `new_file_content`：不再要文件名/计数，直接 `format!("# {fqn}\n\n{body}")`（`finish` 已自证过 body，加一行注释不可能产诊断；可省重解析）。
- `check_create` 保留旧的可渲染性检查（空白 / `"` / `[` / `]` / `#` / 换行——FQN 要进 `[element."…"]` 键）；**另加** `api::paths::is_fqn`（`/` `\` 空段盘符——FQN 直接当路径拼）。

## 3 · `backfill_header_counts` 退役的连锁

```
删 edit/mod.rs：backfill_header_counts（724）/ header_block_end（763）/ digit_end（776）
finish() 简化：渲染 → 重解析一次 → 诊断空 → verify(&model) → 返回
               （原「回填 → 再解析」第二趟消失；被交付文本 = 被自证文本仍成立）
recount() 仍留（plan_* 取 counts 用；与 finish 可能重复解析一次，可接受）
```

- `WriteOutcome.counts` **仍留**（响应 `counts: {elements, relations}` 照给）；只是表头不再写它。spec 句「`counts` SHALL 等于写后该文件的重解析计数（表头回填的同一来源）」→ 去括号。
- **spec 删除/改写**（`desktop-archi-model`）：
  - `:411` 产出顺序链 → 去「表头计数回填」步
  - `:412` 「表头计数回填」整条 Requirement 要点
  - `:424` 「例外仅两处…计数括号按重解析结果回填」→ 只留「块相对位置」
  - `:444` 「新建文件且表头为 `# <名>（1 元素 / 0 关系）`」→ `# <FQN>`
  - `:466–469` Scenario「表头计数由重解析回填」→ 删
  - `:952` 「`finish` / 自证 / 回读 / 表头回填 …」→ 去回填
- **spec 改写**（`desktop-archi-agent`）：
  - `:904` 「计数（`（N 元素 / M 关系）`）在写工具面…响应 `counts`（工具重算并回填表头）」→ 只留响应 `counts`
  - `:906` 「响应 `counts` + 表头回填（计数）」→ 响应 `counts`
  - `:1138` 冷启动 scenario 表头 `# 01-backend（1 元素 / 0 关系）` → `# Backend`
- **测试**：`edit/mod_test.rs` 的 `backfill_header_counts` 直调用例（3042 / 3072 / 3112…3190 一带整组）删；表头含 `（N 元素 / M 关系）` 的夹具（291 / 327 / 385 / 420 / 427 / 1564 / 1864 / 3038 …）变成**惰性注释**（不影响任何断言，可原样留也可顺手清）；`layout_test.rs` 三处表头（311 / 418 / 866 / 881）保留无碍（注释不参与排序）。

## 4 · 门禁：零改动

- 不开/关任何门禁，不写任何兼容或双扫代码；桌面端更新后 `archi_check` / `archi_drift` 直接按新规则（`models/**/*.toml` 递归 + 三条新诊断）读盘。
- 更新后仓库自身的旧 `graph/model/*.toml` 不被读 ⇒ 模型读数为空（零元素零诊断）——**无害**：空模型合法；资产（64 份元素 toml + 2 条错位 relation 归位 + `git rm graph/model`）在后续单独的变更里一次性修。
- `archi_element` / `archi_relation` 在资产未补前写的是派生路径（`models/…`），与旧 `graph/model` 并存无冲突（新代码不读旧目录）。测试夹具内的旧路径字面量随测试一并改（不走真实仓库模型）。

## 5 · 全量裁决（最终版）

| # | 事项 | 裁决 |
|---|---|---|
| 1 | 布局 | 每元素一 toml：`models/<FQN 段链去叶段>/<叶段>.toml`，与 `<叶段>.md` 同目录；`graph/` 族退役，不双扫 |
| 2 | 语法 | `[element."<FQN>"]` + `[[relation]]`（显式 `from`）原样；只动收面 + 诊断 |
| 3 | 自动寻址 | 新增 `api::paths::element_path(root, fqn)`；`file` / `create` 参数退役；新建必落派生路径；既有落 `element.file` |
| 4 | 诊断 | +`multipleElementsInFile`（parse 层）+`misfiledElement` +`relationNotOwned`（graph 层最前两条）→ **14 值**，全 halt 级 |
| 5 | 删除 | `cascade` 退役；真删文件；`WriteOutcome{file, removed, write: Option<ModelWrite>}`；响应 `hash: null`；不删空目录；`apply_element_delete`/`DeleteSet` 退役；`EditErrorKind` 23 → 20 |
| 6 | 布局序 | `layout::normalize` 留 section 序（element 前、relation 后）；`Reorder`/`reordered`/LCS/块归组删 |
| 7 | 表头 | `# <FQN>` 一行、无括号；`backfill_header_counts` 退役（+`header_block_end`/`digit_end`） |
| 8 | 节拍 | 无过渡期、无兼容；门禁零改动；资产后补（单独变更） |
