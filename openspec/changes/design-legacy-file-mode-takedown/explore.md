# 设计环节 legacy 文件模式能否下线

workflow_type: requirement

## 0. 结论摘要

**能下线。** 范围双模式全部活在 9 份 prompt 文本（26 行 `legacy`）+ 1 份 spec（约 13 行）+ 1 份测试（约 15 处断言）里，**运行期代码零分支**——没有 mode 枚举、没有路由分支、没有 DTO 字段。下线 = 删文本 + 改断言 + 处理一个硬前置。

**唯一的运行期前置是产品问题**：没有架构模型的 workspace 以后走哪条路（现状由 legacy 文件模式兜底）。它决定唯一的代码级改动（`archi_element` 写面代建目录，让冷启动能建出第一个元素）。

### 决策状态

| # | 决策 | 状态 | 取值 |
|---|---|---|---|
| D1 | 空模型工作区的出口 | 默认假定（待裁） | **A1 冷启动建模型**（写面代建目录，§5.4 改法 A） |
| D2 | 下线射程 | 默认假定（待裁） | 整链 9 份 prompt（§4） |
| D3 | 「模式」概念存废 | 默认假定（待裁） | 模式概念一起删：`### 涉及模块` 成 proposal 固定章节；R2 改为「必须含 `### 涉及模块` 且不得含 `### 实现文件`」 |
| D4 | 判据句 / spec 口径打架怎么办 | **已裁** | **直接删**（`withPath` 判据句 + 5347 断言），不对齐 coverage |
| — | 本仓既有数据 | **已裁** | 不碰本仓既有架构数据、不做数据修复、不迁移 legacy change 记录（发布后对新 workspace 生效） |
| — | 交付形态 | **已裁** | 单个变更处理（一个 change 两段：批一 → 批二，同 change 内先后生效；见 §9.4） |

### 待裁项明细（D1 / D2 / D3）

**D1 · 空模型工作区（无 `.dev-team/architecture` 或无 `path` 元素）的出口选哪条**（详见 §5.1）

| 选项 | 内容 | 代价 |
|---|---|---|
| **A1 冷启动建模型**（默认） | 「无主锚点 → 声明新元素」；`archi_element` 写面代建模型目录（§5.4 改法 A：`check_target` 放行 + `commit` 前 `create_dir_all`） | 唯一运行期代码改动 + 测试反转（§9.1 #1–6）+ `archi-knowledge.md` 冷启动句 + 体量锚重冻（§9.1 #7–9）+ spec 3 行（§9.1 #10–12） |
| **A2 前置拦截** | `create` / 开相（initialize）报错 + 引导「先到架构页建模型」 | 需新增拦截点；`initialize` 的 archi-check 空模型现在是 `Skipped`（不拦），要在别处加 |
| **A3 不在支持范围** | 只服务有架构模型的仓（如本仓），无模型工作区明确报错 | 零代码工作量，但要确认产品上可接受 |

**D2 · 下线射程选哪档**（详见 §4）

| 选项 | 内容 | 备注 |
|---|---|---|
| ① 单相位（dev-design / code-analyze） | 只删 4 份 prompt 的 legacy 分支 | **不成立**：上游 proposal 仍是双模式，design 的 legacy 分支删不掉 |
| ② 设计族（① + proposal + test-design） | 加判据源头与下游 T11/T6 | 半套——code-review 的 C8/C9 还引用 proposal「实现文件」 |
| **③ 整链**（默认） | ② + code-review ≈ 全部 9 份 prompt 一起去 legacy | §3.1 的 9 份 / 26 行即此档 |

**D3 · 「模式」概念存废**（§7.3 #4 的「模块模式下，」前缀去留取决于它）

| 选项 | 内容 | 落点 |
|---|---|---|
| **连模式概念一起删**（默认） | `### 涉及模块` 从「二选一之一」变 proposal 固定章节；R2 改为「必须含 `### 涉及模块` 且不得含 `### 实现文件`」；`proposal-planner.md` 41–44 行的「模块模式下，」前缀去掉 | proposal-evaluator R2 / spec / §7.3 #4 |
| 只删 legacy 分支、留「模块模式」称谓 | prompt 仍讲「模块模式」，但另一模式不再存在——语义空转 | 不改前缀，改动更小但不自洽 |

**可选 D5**：首建 `noPath` 文案「纯分组容器请改 composite」对首个包根是否误导（§5.5 实测）。

---

## 1. 正名：仓库里有两套「legacy」，别混

| 说法 | 含义 | 住哪 | 与本问题 |
|---|---|---|---|
| **legacy change 记录** | `ChangeRecord.worktree = None`（worktree 机制之前的旧 change），整相位短路 / 跳过 git 步 | orchestration / workflow / store / 一堆 spec | ❌ 不相干 |
| **legacy 文件模式** | proposal 的「范围双模式」之一：**无架构资产**时退化为 `### 实现文件` / `### 测试文件` / `### 不要修改` 的文件级清单 | 仅 prompt 文本 + spec + 测试断言 | ✅ 本问题 |

下架时精确只动第二套。两套在 prompt / spec 里同名都是 "legacy"——写测试断言、残留校验时极易误伤（`legacy` 一词还住在 worktree 记录语义 / store 迁移 / archi ignore 例句里，**不算残留**）。
`grep` 残留校验的推荐口径：精确匹配「legacy 文件模式」「### 实现文件」「无架构资产」三串，不要泛搜 `legacy`。

---

## 2. 现状：legacy 文件模式是什么、分叉在哪

### 2.1 定义（desktop-phase-prompts spec）

「变更范围」在 proposal 里**二选一、MUST NOT 混写**：

- **模块模式（有架构资产）** → `### 涉及模块`（模块 FQN + 处理 + 预期 path + graph / doc / api）+ 可选 `### 禁止修改模块`
- **legacy 文件模式（无架构资产）** → `### 实现文件` / `### 测试文件` / `### 不要修改`，并注明「无架构资产，legacy 文件级范围」

### 2.2 分叉结构：分叉源在 proposal，下游按模式取不同的「覆盖权威」

```
                     proposal.md 的范围模式（唯一分叉源）
                     ┌──────────────────────────────┐
   archi_resolve →   │ 有架构资产 → 模块模式          │
   model.elements=0  │ 无架构资产 → legacy 文件模式   │
   或 withPath=0     └──────────────┬───────────────┘
                                    │
        ┌───────────────────────────┼───────────────────────────┐
        ▼                           ▼                           ▼
  proposal 「### 涉及模块」     proposal「### 实现文件」     （同一份 dual 分支
        │                           │                        还下渗到下游判据）
        ▼                           ▼
  dev-design / code-analyze 的变更清单覆盖「涉及模块」 vs 覆盖「实现文件」
        ▼                           ▼
  test-design T6/T11、code-analyze CA2/CA9、code-review C8/C9、proposal R2/R11…
```

### 2.3 判据只有一句 prompt 文本，没有代码

`proposal-planner.md:16`：

> 先判模式——`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy；否则从 explore 提代码锚点……

全仓（`src-tauri/crates` + `src`）**零**非 prompt 的「范围模式」代码。这句的来历与问题见 §6。

---

## 3. 分叉落点地图（全部随动面）

### 3.1 prompt：9 份、26 行 `legacy` 字样

| 文件 | 行 |
|---|---|
| `proposal-planner.md` | 16（判据句）、23（legacy 文件模式定义）、40（测试文件按文件计） |
| `proposal-evaluator.md` | 41（R2 二选一判据）、50（R11） |
| `dev-design-planner.md` | 22（legacy 范围覆盖）、43（约束）、49（无架构资产不登记） |
| `dev-design-evaluator.md` | 52（D10） |
| `code-analyze-planner.md` | 24、51、61 |
| `code-analyze-evaluator.md` | 44（CA2）、51（CA9） |
| `test-design-planner.md` | 5、10、42 |
| `test-design-evaluator.md` | 12、19、47（T6）、52（T11） |
| `code-review-evaluator.md` | 8、14、19、48（C8）、49（C9） |

（`implementation-*` / `test-gen-*` / `acceptance-evaluator` 已不按模式分支，直接读 `design.md` 变更清单。）

### 3.2 spec：`desktop-phase-prompts/spec.md` 约 13 行带 legacy

行 32 / 112 / 113 / 117 / 118 / 124 / 127 / 168 / 213 / 270 / 296 / 314 / 320（另 115 / 218 是「模式判定」句，见 §6）。其他 spec 文件零命中。

### 3.3 测试：`phase_table_test.rs` 锁死了 legacy 措辞

- legacy 字样断言：5270 / 5275 / 5277 / 5278 / 5281–5282 / 5320 / 5329 / **5347**
- 「实现文件」字样：5011 / 5019 / 5330 / 5561 / 5568 / 5641 / 5649 / 5832 / 5847 / 6350

其中 5347 行断言的就是那句判据原文：`` `archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy ``（D4 已裁删除）。

规律：每删一句 prompt 的 legacy 分支，至少有 1 条 `phase_table_test.rs` 断言和 1 句 `desktop-phase-prompts/spec.md` 绑定它（「三层锚点环」式的一处改、多处跟）。

---

## 4. 射程：为什么「设计环节」不能单独下线

**模式的分叉源在 proposal，不在 design。** proposal 一旦还允许写 `### 实现文件`，design 就必须留 legacy 分支去覆盖它；反过来只删 design 的 legacy，proposal 写出的 `### 实现文件` 会让 design 的「覆盖权威」落空（D10 判 fail 一片）。

所以实际射程是三选一：

```
① 单相位 ─── dev-design / code-analyze（2 份 planner + 2 份 evaluator）
② 设计族 ─── ① + proposal（判据源头）+ test-design（下游 T11/T6）
③ 整链   ─── ② + code-review（C8/C9）≈ 全部 9 份 prompt 一起去 legacy
```

- ① 不成立：上游仍是双模式，design 的 legacy 分支删不掉。
- ② / ③ 都是「撤销范围双模式」这个机制，只是要不要顺手把 code-review 的 C8/C9 也收成单权威。
- 默认假定 D2 = ③。

另有一条**自相矛盾的现状**（说明 legacy 分支已开始腐烂）：
`dev-design-planner.md` 的「模块分组 / 无归属」段与 `dev-design-evaluator.md` D10 的「**两种模式**下……模型已声明入口的模块必须写出该入口」是**无条件**写在两种模式上的——但 legacy 的前提是「工作区没有模型」，此时「模型已声明入口的模块」不存在、所有文件都只能落「无归属」。即 legacy 模式在当前文案里已内嵌不自洽。

---

## 5. 前提一 · 空模型工作区的出口（D1；唯一的运行期改动）

### 5.1 三个选项

现状：**没有 `.dev-team/architecture` 的工作区是合法冷启动态**——多个 spec 明说「空模型不是错误」「模型目录缺席是合法起点」；`archi_resolve` 空模型返回 `Ok`（`elements=0` / `withPath=0`，全部 `matches[].element = null`）；`initialize` 的 archi-check 在空模型下是 `Skipped`（"未检查（无模型）"），**不会拦**。

legacy 文件模式就是这类工作区的唯一逃生口。下线它，就必须先回答：

```
            无架构模型（或零 path 元素）的 workspace
                          │
        ┌─────────────────┼──────────────────┐
        ▼                 ▼                  ▼
   A1 冷启动建模型     A2 前置拦截        A3 不在支持范围
   「无主锚点 →       create / 开相        （只服务有模型
    声明新元素」       报错 + 引导         的仓，如本仓）
        │                 │                  │
        ▼                 ▼                  ▼
   见 §5.2 的缺口      需新增拦截点      零工作量，但要确认
```

**A1 路上有一个已存在的代码缺口**：`archi_element` 写面**不代建目录**（见 §5.2）。

### 5.2 `archi_element` 冷启动现状：只差「模型目录在场」这一寸

冷启动（`.dev-team/architecture/graph/model/` 不存在）时调 `archi_element(upsert)` 走一遍链路：

```
archi_element(action=upsert, element=X, kind=…, file="01-app.toml", create=true)
  │
  ├─ ensure_model_clean → dto::graph_view → load() → parse::parse_dir(root)
  │     parse_dir: fs::read_dir(model_dir) 失败 ⇒ 空模型、零诊断  ✅ 通过
  │       （dto.rs:1024 graph_view；parse/mod.rs:36 parse_dir：目录缺席/空目录合法）
  ├─ plan_element_upsert → load_model(root) → parse_dir 同上 → ModelGraph::build(空模型) ✅
  ├─ check_create(fqn, kind)  —— FQN 形态 + kind 必填                                   ✅
  ├─ check_target(root, fqn, file, create, …)  edit/mod.rs:1620
  │     ├─ 在案元素 → 落其声明文件
  │     ├─ 新建 + 省略 file + 多段 FQN → 落父元素文件（冷启动无父 → ParentMissing）
  │     ├─ 新建 + 省略 file + 单段 FQN → Err（"单段 FQN（无父元素）——新建必须给出 file"）
  │     └─ 新建 + 给了 file → is_single_model_file_name ✅ → 然后：
  │            let dir = archi_graph_model_dir(root);
  │            if !dir.is_dir() → Err TargetInvalid  edit/mod.rs:1677–1681
  │              "…不存在（写面不代建目录）"       ◀── 唯一阻断点
  ├─ …（apply_element_spec / new_file_content / recount 都还没轮到）
  └─ commit → write_atomic(path, content)   sdk/atomic.rs:15
        fs::write(parent.join("<名>.archi-tmp"))  → 父目录缺席 ⇒ 报「写入临时文件失败」
```

**精确边界**（两条测试事实钉住）：

- **目录在但为空 ⇒ 已支持**：`edit/mod_test.rs` 的 `空白与不存在root均err`（约 2070 行）里 `fs::create_dir_all(archi_graph_model_dir(...))` 建空目录 + 单段 FQN + `create=true` ⇒ `Ok`，且断言产物里有 `App` 元素。自证链（`new_file_content` 表头 + 重解析）对空源可用。
- **目录缺席 ⇒ `TargetInvalid`**：`edit/mod_test.rs:1843` 与 `:3211` 两处断言 `facts.contains("不存在") && facts.contains("不代建目录")`。

**冷启动的第一个元素只能是单段 FQN + 显式 `file` + `create=true`**（多段 FQN 先撞 `ParentMissing`，省略 `file` 撞「单段 FQN 无父元素」）。当前没有「自动补声明祖先」的语义，也不该有。

措辞出处：`EditErrorKind::TargetInvalid` 的「（写面不代建目录）」只在实现 + 两处测试里出现，**spec 里没有这条纪律**（全 spec grep 零命中）；spec 里对应的是 `desktop-archi-agent:1072` 的 E4 落点行：`file 不在模型目录一级 / 无 create 而目标文件缺席 / 目录缺席 | EditError` ——「目录缺席」列在 E4 错误表里，所以改行为要同批改这行。

### 5.3 第二处把关：`write_atomic` 的「父目录缺失即 Err」

`crates/infra/agent/src/sdk/atomic.rs` 文件头注释：「父目录缺失即 `Err` 且**不代建目录**——写面只在既有目录内替换文件」。
它是全仓**唯一落盘实现**，两个消费面：

| 消费面 | 调用点 | 若改 `write_atomic` 会波及 |
|---|---|---|
| 模型写面 | `sdk/archi_tool.rs:543` `commit` → `:550 write_atomic` | 目标 |
| 壳层配置写面 | `src/commands/atomic.rs:13`（`workspace_config_apply` 等经壳层委托） | ⚠ `src/commands/atomic_test.rs:65–73` 断言「父目录缺失 ⇒ Err」会反转 |

**现成先例**：生成物写面 `crates/infra/archi/src/api_artifacts.rs:40` 就是 `std::fs::create_dir_all(parent)` 再 `fs::write`——「写面代建目录」在本仓有先例（且它自述「建目录 + 写文件」是唯一危险动作、有越根复核）。所以这不是新发明的语义。

### 5.4 改法：A（局部，默认）vs B（全局）

| | A · 局部（推荐） | B · 全局改 `write_atomic` |
|---|---|---|
| 改点 1 | `edit/mod.rs:1677–1681` `check_target`：`dir.is_dir()` 只在 `create=false` 时拒（或删掉检查，交给落盘面）；`TargetPlan` 可加 `make_dir: bool` | 同左 |
| 改点 2 | `sdk/archi_tool.rs::commit` 在 `write_atomic` 前 `create_dir_all(parent)`（或仅当 `outcome.write.file` 的父目录缺席） | `sdk/atomic.rs::write_atomic` 自己 `create_dir_all(parent)` |
| 波及 | 模型写面 + `edit/mod_test.rs` 两断言 + spec E4 行 + 工具描述 | 另 + 壳层配置写面语义 + `src/commands/atomic_test.rs:65–73` 两条测试 |
| 语义 | `write_atomic` 的「只在既有目录内替换文件」纪律不动 | 「不代建目录」这条公共行为被删 |

**已确认零改动面**（走改法 A 时，省排查时间）：

- `ProtectRules::evaluate_target`（`sdk/protect/mod.rs:113`）是纯字符串 `normalize → glob match → deny`，**不碰盘**——目录是否存在不影响判定；`model_write_lock` 锁的是 `**/graph/model/**` 文件 glob，新建目录落同一模式内，不需要新规则。
- `parse_dir` / `graph_view` / `load_model`：目录缺席已是空模型合法态（§5.2）。
- `new_file_content` 表头生成、`recount`、`write_of` 哈希：全在内存，不依赖目录。
- `sdk/atomic.rs` `write_atomic`（改法 A 不动它）→ `src/commands/atomic_test.rs:65–73` 不受影响。
- 壳层 `src/commands/archi`、IPC 面、bindings：零改动（无 DTO 变化）。

两个改法的共同点：**谁有权建目录 = 谁有权写模型**（`model_write_lock` 的 None 集合：archi 臂 + change 通用会话 + proposal / dev-design / code-analyze 的 executor）——写权语义不新增口子。

### 5.5 实测：空模型目录 fixture 的 `plan_element_upsert`（warnings 真值）

> 方法：临时集成测试直调 `archi::plan_element_upsert`（`TempDir` 自建，跑完已删——探索期临时文件已清）；既有单测 `空白与不存在root均err` / `created放行全集` 均 PASS。

| 场景 | 入参 | 结果 |
|---|---|---|
| **A** 空模型目录 + 单段 package 无 path | `fqn=Backend, kind=package, file=01-backend.toml, create=true` | **Ok**，`created=true, changed=["kind"]`，warnings **2 条** |
| **B** 空模型目录 + module 给盘上存在的 path | `fqn=Core, kind=module, path=["./src/"], file=01-core.toml, create=true` | **Ok**，`changed=["kind","path"]`，warnings **1 条** |
| **C** 空模型目录 + module 给不在盘的 path | `path=["./missing/"]` | **Ok**，warnings **2 条** |
| **D** 模型目录缺席 | 同 A | **Err `TargetInvalid`**：`落点非法：<root>\.dev-team\architecture\graph\model 不存在（写面不代建目录）` |
| **E** 多段 FQN 首建（无父） | `fqn=Backend.Core, file=…, create=true` | **Err `ParentMissing`**：`父元素不在案：Backend.Core 的父 Backend 未声明——祖先须显式声明，先声明父元素` |
| **F** 单段 FQN 省略 file | `fqn=Backend, kind=package, create=true` 无 `file` | **Err `TargetInvalid`**：`Backend 是单段 FQN（无父元素）——新建必须给出 file（模型声明目录一级的 *.toml）` |

**A 的两条 warn 原文**：
```
[warn] noPath     :: Backend 是 package 但 path 为空——纯分组容器请改 composite
[warn] docMissing :: Backend 已创建但派生文档 .dev-team/architecture/models/Backend.md 不在盘——新建元素待补文档：理由写 `.md`、接口写 `.schema.json`（`bootstrap` 取双草稿）
```

**B 的一条 warn 原文**：只剩 `docMissing`（path 在盘 ⇒ 无 `noPath` / `pathNotFound`）。
**C 的两条 warn 原文**：`pathNotFound :: Core 的 path 不在盘：./missing/——先行声明可忽略` + `docMissing`。

**落盘文本（A）**：
```toml
# 01-backend（1 元素 / 0 关系）

[element.Backend]
kind = "package"
```
（单段 FQN 无点 ⇒ 不引号；多段会是 `[element."A.B"]` 形态——写面渲染，非手拼。）

**结论**：

1. **warnings 对冷启动不是墙**——B 场景（「module + 一个真实存在的覆盖目录」）只剩一条 `docMissing`，其文案恰好把下一步指向 `archi_contract(action = "bootstrap")`，与「冷启动建模型 → 引契约」链路顺接；A 的 `noPath` 是第二条噪声（首个 `package` 无 path 时必然命中「纯分组容器请改 composite」——对真的首个包根是误导性文案，值得在 `path_warnings` 措辞上审一眼或首建时允许）。
2. **确切的墙只有 D 这一处**（`check_target` 的 `dir.is_dir()`；改法 A 的落点）。
3. E / F 是 FQN 形态约束，不是 bug：冷启动首元素**只能单段 FQN + 显式 `file` + `create=true`**——工具描述目前没把这条写成冷启动指引（§5.7 的 `archi-knowledge.md` 补句就是为它）。
4. 之前推的「`api` 默认 `declared` 会诱出 `schemaMissing` 族」**被实测否定**：`api_warnings` 只在 `api = none` 且 schema 在盘时开火，与 `declared` 无关。

### 5.6 冷启动之外没有别的墙（排查结论）

- `archi_relation`：需要两端点已在案 → 冷启动不适用。
- `archi_contract(bootstrap)`：需要 FQN 已声明（走 `archi_detail`）→ 不适用；`generate` 需要 schema 在盘 → 不适用。
- 读四件（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）：空模型全部合法（`desktop-archi-agent:266`「空模型合法」；`resolve空模型合法` 测试；`archi_check` 空模型 `Skipped`）。
- `initialize` 相位 archi-check：空模型 → `Skipped`（不拦）——所以「建模型」不会在流程入口被自动要求。
- 壳层命令面（`src/commands/archi`）：零 `create_dir_all`、零「初始化模型」入口。唯一有 `create_dir_all` 的是生成物写面 `api_artifacts` 与配置写回面。

### 5.7 连带要同批改的文本面（走改法 A 时）

| 位置 | 现状 | 需改 |
|---|---|---|
| `crates/core/archi/src/edit/mod_test.rs:1843` / `:3211` | 断言「目录缺席应拒」+「不代建目录」 | 反转为「`create=true` 且目录缺席 ⇒ Ok 且目录被建出」；补一条「目录缺席 + `create=false` ⇒ 仍 `Err`」 |
| `openspec/specs/desktop-archi-agent/spec.md:1072` E4 行 | 「目录缺席」列为 `EditError` | 拆出「`create=true` 时自动建目录」语义；E4 的其余两态（`file` 不在模型目录一级 / 无 `create` 而文件缺席）保留 |
| `crates/infra/agent/src/sdk/mount.rs:467` `archi_element_definition` | `file` 描述「新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件」；`create` 描述「file 指向的文件不存在且无 create 即 Err」 | 补冷启动句：目录不存在时首个元素（`create=true` + `file`）会建出模型目录 |
| `crates/infra/agent/src/archi-knowledge.md` | 「工具表达不了的才手改」「MUST NOT 手拼 TOML」；**零冷启动措辞** | 补「无模型 → `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素」一句（否则 agent 只能回到手拼 TOML，与骨架自相矛盾） |
| `crates/core/workflow/src/prompts/proposal-planner.md` | 「无架构资产（legacy）不登记，按文件级范围执行」 | 属 legacy 下线正文（§3.1），改「无主锚点 → 声明新元素」时同步（§7.3） |

### 5.8 小口子（待决）

1. **`create` 的语义扩展**：把 `create=true` 解释为「文件不存在就新建（含建目录）」，还是「只放行文件新建，目录缺席隐式建」？前者不用新增参数；后者要说明「目录总会被建」。
2. **目录建不出来（权限 / 只读盘）时的错误文案**：现在 `write_atomic` 会报「写入临时文件失败」；`create_dir_all` 失败应有独立文案（对齐 `api_artifacts` 的「目录创建失败（路径）：错误」）。
3. **首个元素的 FQN 要不要强约束为单段**：现状「单段 FQN + file」是唯一走法，但工具描述未明说「冷启动第一步只能是单段 FQN」。
4. **首建 `noPath` 文案**：「纯分组容器请改 composite」对首个包根是否误导（实测见 §5.5）——可单独议（D5 候选）。

---

## 6. 前提二 · 判据句 / spec / explore 三处口径打架（D4 已裁：直接删）

### 6.1 三处原文

**prompt**（`proposal-planner.md:16`，0.7.73 由 `bb03b80e` 改写；改前是「薄概览无元素或没有任何元素的 `path` 非空即 legacy」）：

> **架构盘点（模块模式，先于「变更范围」执行）**：先判模式——`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy；否则从 explore 提代码锚点，……

**测试锁定**（`phase_table_test.rs:5347`，`提案规划者架构盘点与三面表` 的 needle）：

> `` "`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy" ``

**spec**（`desktop-phase-prompts/spec.md:115` 与 `:218`）：

> 「模式判定读 `coverage` / `gaps.unowned` 事实（**MUST NOT** 再以「元素列表里有无 `path`」推断）」

**explore 原文**（`2026-12-11-archi-graph-agent-tools/explore.md` §十二 Step 1）：

```
model.withPath > 0 且覆盖到锚点  → 模块模式
model.withPath == 0             → 冷启动（仍可按 legacy 过渡）
model.withPath > 0 但锚点无主    → 模块模式 + 新增元素（gaps.unowned）
```

三处三个口径：prompt = `model.elements==0 ‖ withPath==0`；spec = coverage/gaps.unowned；explore = 三分支。

### 6.2 拆开看是四个问题（一个句子捆了四件事）

| # | 问题 | 证据 |
|---|---|---|
| ① **读数与 spec 打架** | prompt 读的是 `model.elements` / `withPath`（模型计数），spec 说读 `coverage` / `gaps.unowned` | `proposal-planner.md:16` vs `spec.md:115/218` |
| ② **判据自己冗余** | `elements == 0` ⇒ `withPath == 0`（`resolve.rs:191` 的 `with_path` 是对 `elements` 的 `filter(!path.is_empty()).count()`）⇒ 析取式塌缩为单一条件 `withPath == 0` | `crates/core/archi/src/resolve.rs:191` |
| ③ **词不对物** | 判据点名的 `withPath == 0` 命中的其实是 explore 说的「**冷启动**」（探索把它与 legacy 分开写），prompt 一律叫 legacy——冷启动与 legacy 在句子里被合并成一个词 | explore §十二 vs prompt:16 |
| ④ **连带：`coverage` 的引用纪律自相矛盾**（与①②③独立，见 §8） | spec 的引用纪律禁用表把 `coverage` 列为 prompt 零命中（`spec.md:91` 正文 + `:144` scenario），可 prompt `:41` 真写着 `coverage / gaps 事实`，测试 `phase_table_test.rs:6428` 的注释明文开了豁免——**spec 与测试已不一致** | `spec.md:91/144` vs `phase_table_test.rs:6428` vs `proposal-planner.md:41` |

### 6.3 为什么选「直接删」而不是「先对齐 coverage」

- **若先补 Step 1 的对齐**：prompt 得改成 spec 的字面口径（coverage）——但 **coverage 是 `archi_resolve(files=锚点)` 的输出**：「先判模式再提锚点」的顺序下根本拿不到 coverage（只能拿到 `model.*`）。要对齐就得把顺序改成「先提锚点 → 一次 resolve → 再读 coverage / gaps.unowned」。而这套「模式判定」在批二里整体要消失（只剩一种模式），**推倒重来一遍等于白改**。
- **直接删**：①②③ 自动消失——整句（「先判模式——…即 legacy；否则」+ `:5347` needle）随 legacy 分支一起删，**不需要**任何「对齐 coverage」的动作。
- **与 D1 的耦合**：若 D1 不是 A1，批二就不能把这句删空——得留一句给「无模型 workspace」的出口。D1 = A1 时，冷启动由「无主锚点（`gaps.unowned`）→ 声明新元素」这条统一句承接（见 §7.3）。

### 6.4 D4 = 直接删 的落点表

| # | 位置 | 改法 |
|---|---|---|
| 1 | `proposal-planner.md:16` | 整句「先判模式——…即 legacy；否则」删掉，段首直接「从 explore 提代码锚点，经 `archi_resolve`（文件 → 元素）…」；标题「（模块模式，先于「变更范围」执行）」去掉「模块模式」字样；段末「无归属锚点、未定拓扑写入「风险」」的改写见 §7.3 |
| 2 | `phase_table_test.rs:5347`（needle） | **删**该 needle；同测试 `:5346` 的 `"架构盘点（模块模式"` 随标题改 |
| 3 | `spec.md:115` | 「模式判定读 `coverage` / `gaps.unowned` 事实（**MUST NOT** 再以「元素列表里有无 `path`」推断）」→ 换成正面陈述（措辞见 §7.3 #5） |
| 4 | `spec.md:218` | 「模式判定读 `coverage` / `gaps.unowned` 事实（对「元素列表有无 `path`」的旧判据零命中）」同步换（§7.3 #6） |
| 5 | `spec.md:91` + `:144` | 禁用表里删 `coverage`（§8） |
| 6 | `phase_table_test.rs:6428` 注释 | 「proposal-planner 模式判定与全局视角的设计指定读数」→「全局视角的指定读数」（「模式判定」随批二消失） |

**不做的事**：不对齐 Step 1 的 coverage 判据（批二之后不存在模式可判）；不动 `archi_resolve` 的响应结构（`model.withPath` 是契约字段，照旧）。

---

## 7. 前提三 · 无归属锚点的去向打架（冷启动是放大器）

### 7.1 三句话的现状（都在 `proposal-planner.md`）

- **16 行末句**：「无归属锚点、未定拓扑写入「风险」」（**有 needle**：`phase_table_test.rs:5356`）
- **42 行**：「`### 涉及模块` 的 FQN MUST 能在检索结果或 `archi_resolve` 的 `matches` 中指认，**或显式标为新增并给出父元素与 `kind`**；预期 path 对既有模块取模型声明值、对新增模块写规划值」（**无 needle**）
- **43 行**：「每个 explore 锚点 MUST 映射到模块或记入风险（无归属 / 模型未覆盖）；新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用，**MUST NOT 新建元素**」（**无 needle**）
- 另：**41–44 行** 4 条都以「模块模式下，」开头（D3 下是空限定词，随改）；**40 行**「模块模式不在本相位列测试文件；legacy 模式的 `### 测试文件` 按文件计」属 §3.1 的 legacy 正文。

### 7.2 四处打架（冷启动是放大器，但根子在「无归属」的两个相反去向）

```
explore 锚点（文件）  ──archi_resolve──►  matches[] / gaps.unowned
                                              │
       ┌──────────────────────────────────────┼──────────────────────────────────┐
       ▼                                      ▼                                  ▼
  命中的元素（既有模块）                 无归属锚点（element = null）           未定拓扑
  42 行：写成模块 FQN                     16 行：「写入风险」                  16 行 →「风险」
  43 行：映射到模块                       42 行：「显式标为新增」（出口）
                                           43 行：「记入风险（无归属/模型未覆盖）」
```

**打架 ①（无归属两条相反指令）**：16 / 43 行说无归属 → 风险；42 行说可显式标为新增。同一份无归属锚点，三句话给了两种处置。**0.7.73 的 explore §十二 Step 1 三分支原文是「`model.withPath > 0` 但锚点无主 → 模块模式 + 新增元素（gaps.unowned）」——「新增元素」是裁定，不是风险。** 即 16 / 43 的「一律风险」与 explore 的原意相反，是 0.7.52（`933fabc5`，proposal 架构盘点那批）留下的旧句，0.7.73 换了工具名没换这句。

**打架 ②（冷启动时「映射到模块」不可能）**：模型空（`elements == 0` / `withPath == 0`）时 `archi_resolve` 的 `matches[].element` 全部为 `null`、`archi_search` 零候选、`archi_detail` 无元素可查——「映射到模块」的字面路径全线不通。**唯一出口就是 42 行的「显式标为新增」**；但 16 / 43 行没有给它让路（全进风险 ⇒ `### 涉及模块` 空 ⇒ 写不出提案）。**这就是 D1 = A1 落地后必须松的一句话**。

**打架 ③（42 行的「给出父元素」在顶层没有父）**：冷启动第一个元素只能是单段 FQN（顶层）——`check_target` 对多段 FQN 无父直接拒（§5.5 场景 E），模型层面 `orphanHierarchy` 也拒绝无父的非顶层。**「给出父元素与 `kind`」按字面要求，冷启动首元素给不出父元素** → 要写成「嵌套新增给父元素；顶层新增无父」。

**打架 ④（43 行末句「MUST NOT 新建元素」在冷启动变成死循环）**：没有既有模块 ⇒ 无 `path` 可判覆盖 ⇒ 没有东西可「沿用」；按字面「MUST NOT 新建元素」就永远声明不了第一个元素。这句的前提是「模型已有元素」，冷启动下必须让路（或限定措辞）。

### 7.3 逐句改法（D4 直接删后；spec 同步）

| # | 位置 | 现文 | 改后（建议，逐字可粘） |
|---|---|---|---|
| 1 | `proposal-planner.md:16` | 「**架构盘点（模块模式，先于「变更范围」执行）**：先判模式——…即 legacy；否则从 explore 提代码锚点，…；无归属锚点、未定拓扑写入「风险」。」 | 「**架构盘点（先于「变更范围」执行）**：从 explore 提代码锚点，经 `archi_resolve`（文件 → 元素）与 `archi_search` 找候选、`archi_detail` 核对覆盖，只为锚点命中的元素展开一跳邻域。逐涉及模块填 `### 涉及模块`：graph 与 doc 只对已确定的部分落笔，api 只记影响、不写接口定义；**无归属锚点视为候选新模块（显式标为新增，见下条），只有未定拓扑才写入「风险」**。」 |
| 2 | `proposal-planner.md:42` | 「…`matches` 中指认，**或显式标为新增并给出父元素与 `kind`**；…」 | 「…`matches` 中指认，**或显式标为新增并给出 `kind`（嵌套新增另给父元素 FQN；顶层新增无父）**；预期 path …（余同）」 |
| 3 | `proposal-planner.md:43` | 「…每个 explore 锚点 MUST 映射到模块或记入风险（无归属 / 模型未覆盖）；新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用，MUST NOT 新建元素。」 | 「每个 explore 锚点 MUST 映射到既有模块、**显式标为新增模块**，或记入风险（模型未覆盖 / 归属不明）；**模型已有元素时**，新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用、MUST NOT 为其新建元素；**模型为空时全部锚点都是候选新模块**。」 |
| 4 | `proposal-planner.md:41–44` 的「模块模式下，」前缀（4 条） | 4 条都以「模块模式下，」开头 | 去掉前缀（D3：只剩一种模式）。`41` 的「全局视角 = `archi_resolve` 的 `coverage` / `gaps` 事实 + …」原样保留 |
| 5 | `desktop-phase-prompts/spec.md:115` | 「模式判定读 `coverage` / `gaps.unowned` 事实（**MUST NOT** 再以「元素列表里有无 `path`」推断）；」 | 「**无归属锚点（`coverage.unowned` / `gaps.unowned`）是候选新模块——显式标为新增并给 `kind` 与预期 `path`（模型为空时全部锚点皆如此）；未定拓扑写入风险**；」 |
| 6 | `desktop-phase-prompts/spec.md:218` | 「模式判定读 `coverage` / `gaps.unowned` 事实（对「元素列表有无 `path`」的旧判据零命中）；」 | 同 5 的语义（scenario 的 THEN 面） |

**测试 needle 随动**（`phase_table_test.rs`，`提案规划者架构盘点与三面表`）：

| # | needle | 处置 |
|---|---|---|
| 7 | `5346` `"架构盘点（模块模式"` | 改 `"架构盘点（"` 或整句新标题（去「模块模式」） |
| 8 | `5347` `` "`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy" `` | **删**（D4） |
| 9 | `5356` `"无归属锚点、未定拓扑写入「风险」"` | 换成新句的定格（如 `"无归属锚点视为候选新模块"` + `"未定拓扑才写入「风险」"`）；或两 needle |
| 10 | `5357` 全局视角 needle（含 `coverage` / `gaps` 字样） | 保留原样，不动 |

**不动**：`proposal-evaluator.md` 的 R2 / R11 在批二另一张表里（改成「必须含 `### 涉及模块` 且不得含 `### 实现文件`」）；本节只是 `proposal-planner` 的句子与对应两行 spec / 三处 needle。

---

## 8. 前提四 · `coverage` 引用纪律的连带核查

**问题**：spec 的引用纪律禁用表把 `coverage` 列为 prompt 零命中（`spec.md:91` 正文表 + `:144` scenario 表），可 prompt `:41` 真写着 `coverage / gaps 事实`，测试 `phase_table_test.rs:6428` 的注释明文开了豁免（「`coverage` 不在本禁令面：它是 `proposal-planner` 模式判定与全局视角的设计指定读数」）——**spec 与测试已不一致**，`gaps` 反而不在禁用表里。

**结论：只动 spec 两处枚举词，零测试连带。** 查证项：

1. **全 spec 里 `coverage` 的 4 处**（`desktop-phase-prompts/spec.md`）：`91`（正文禁用表）、`115`（模式判定句——归 §7.3 改）、`144`（scenario 禁用表）、`218`（模式判定句——归 §7.3 改）。**没有别处**把 `coverage` 当禁词。
2. **无任何测试读 `openspec/specs/desktop-phase-prompts/spec.md` 的文本**：`grep -rn "desktop-phase-prompts" --include="*.rs"` 在 `packages/desktop/src-tauri` **零命中** ⇒ 改 spec 不会红任何测试。
3. **测试侧实际的禁词表本来就不含 `coverage`**：`phase_table_test.rs` 的 `八份命中md引用纪律零字段复述`（约 6406 行起）的 `repeated` 数组 = `["modelFile", "modelLine", "contractPath", "schemaPath", "generatedPath", "fileHash", "region", "frontier"]` —— **没有 `coverage`**，`gaps` / `matches` 也不在；其上方注释（6428）已明文豁免。**spec 与测试对 coverage 的态度早已不一致——删 spec 的 `coverage` 就是把 spec 对齐到测试**（测试不动）。
4. **prompt 实际写 `coverage` 的只 1 处**：`proposal-planner.md:41`（全局视角句）；`matches` 只在 `42`；`gaps` 只在 `41`。**其它 8 份 md 里 `coverage` 零命中**（`grep -ln coverage prompts/*.md` → 只 `proposal-planner.md`）⇒ 删禁令后不会「解锁」别处新写 coverage。
5. **旁支**：`spec.md:432` 表格行也有「MUST NOT 复述工具响应字段 / 参数结构 / 返回形状 / 路径键」的泛词——**无枚举项**（不含 `coverage` 字面），不动。
6. **`desktop-archi-agent/spec.md` 的 `coverage`**（`:236` / `:275` / `:295` / `:440`）都是响应字段描述、`archi_resolve` 的契约面，**不是禁词**，不动。

**两处具体改法**（在 `desktop-phase-prompts/spec.md`）：

- `:91` 的枚举 `… / `fileHash` / `coverage` / `region` / `frontier` 等一律不进 prompt` → 删 `coverage`（可加括注：`coverage` / `gaps` 是全局视角句的指定读数，不属此列）。
- `:144` 的枚举 `` `fileHash`、`coverage`、`region`、`frontier` 等零命中 `` → 同上删 `coverage`（同一句括注）。
- `phase_table_test.rs:6428` 的注释已对齐（它已经写着豁免），**不用改**——除非按 §6.4 #6 把「模式判定与」删掉。

**风险**：删后 `spec.md:91` 的「MUST NOT 复述工具响应字段」原则还在（列表是「等」的举例态），没问题；若未来想收紧，只需往测试 `repeated` 数组加词并同步 spec 即可。

---

## 9. 合并前置准备清单（冷启动建模型 × legacy 下线）

> 口径：本次下线是桌面端通用行为、发布后生效；**不碰本仓既有架构数据**、不做数据修复、不迁移 legacy change 记录。
> 清单所有行号以当前 master 为准。决策表见 §0（D4 已裁；D1/D2/D3 按默认假定）。

### 9.1 批一 · 冷启动建模型（唯一的运行期改动；改法 A）

**代码（3 处，均为小改）**

| # | 位置 | 改法 |
|---|---|---|
| 1 | `crates/core/archi/src/edit/mod.rs` `check_target` 1677–1681 | `dir.is_dir()` 的拒绝只在 `create == false` 时生效（或删检查）；`TargetPlan` 可按需加 `make_dir: bool` |
| 2 | `crates/infra/agent/src/sdk/archi_tool.rs` `commit`（543–550） | `write_atomic` 前 `std::fs::create_dir_all(file.parent())`（或仅父目录缺席时）；失败文案参考 `api_artifacts.rs:40` 的「目录创建失败（路径）：错误」 |
| 3 | `edit/mod.rs` 注释：`check_target` 的 doc（落点四情形）与 `EditErrorKind::TargetInvalid` 的「目录缺席」列举 | 语义句子改成「`create=true` 时目录缺席 ⇒ 建出」 |

（已确认零改动面见 §5.4；`sdk/atomic.rs` 走改法 A 不动，壳层 `src/commands/atomic_test.rs:65–73` 的「父目录缺失 ⇒ Err」不受影响。）

**测试（同批）**

| # | 位置 | 内容 |
|---|---|---|
| 4 | `crates/core/archi/src/edit/mod_test.rs:1843` 与 `:3211` | 两处「目录缺席应拒 + 不代建目录」断言反转（`create=true ⇒ Ok`）；补一条「目录缺席 + `create=false` ⇒ 仍 `Err`」 |
| 5 | `edit/mod_test.rs` 新增 | 空模型目录 + 单段 FQN + `file` + `create=true` ⇒ `Ok`、产物正确（§5.5 的 A/B 场景可直接转正）；目录缺席 + 同参 ⇒ `Ok` 且 `file` 的父目录被建出 |
| 6 | `crates/infra/agent/src/sdk/archi_tool_test.rs`（若有夹具） | 目录缺席经 `archi_element` 全程绿（保护闸 + `commit` 建目录 + 落盘） |

**知识骨架 / 工具描述（同批，且牵体量锚）**

| # | 位置 | 内容 |
|---|---|---|
| 7 | `crates/infra/agent/src/archi-knowledge.md` | 补一句冷启动指引：「无模型（`.dev-team/architecture/graph/model/` 为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素」——否则骨架的「MUST NOT 手拼 TOML」在冷启动是死路 |
| 8 | `crates/infra/agent/src/sdk/mount.rs:467` `archi_element_definition` 的 `file` / `create` 参数描述 | 补「模型声明目录不存在时也自动建出（冷启动首个元素）」；`create` 描述其余不变（实查 `mount_test` 只有 `maxLength` 与键名覆盖断言，无描述文本断言，改描述不红） |
| 9 | `crates/infra/agent/src/archi_knowledge_test.rs` **体量锚重冻** | 精确值锚 6 处：`:188`（`assert_eq!(skeleton_bytes, 8237)`）、`:189` 文案、`:199`（`full_bytes, 8426`）、`:200` 文案、`:664`（`tests.contains("8237") && contains("8426")`）、`:796–797`（`体量冻结重冻实测值与门限一致` 内两断言）。**门限 9020 / 9209 与派生段 189 B 不动**（余量 783 B，一句话放得下）；新实测数按跑出来的值填 |

**spec（3 行 + 1 处可选）**

| # | 位置 | 内容 |
|---|---|---|
| 10 | `openspec/specs/desktop-archi-model/spec.md:379` | 「模型声明目录缺席 ⇒ 一律 `Err`；**写面 MUST NOT 代建目录**」改为「`create = true` 时目录缺席 ⇒ 建出目录并新建文件；`create = false` 仍 `Err`」 |
| 11 | `openspec/specs/desktop-archi-model/spec.md:409` | scenario 的枚举项「模型声明目录缺席 … 返回 `Err`」按新语义拆分 |
| 12 | `openspec/specs/desktop-archi-agent/spec.md:1072`（E4 行） | 「`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 目录缺席」→ 目录缺席仅 `create=false` 时拒，`create=true` 自动建出 |
| 13（可选） | `openspec/specs/desktop-archi-agent/spec.md:762` 附近「架构会话的系统知识注入」的体量锚条款 | 规则文字不用改（条款本就规定「按重测值同批冻结」），执行时重冻即可 |

### 9.2 批二 · legacy 文件模式下线（纯文本 + 断言）

三张行号表在 §3，此处只给作业面：

| 面 | 数量 | 位置 | 备注 |
|---|---|---|---|
| prompt | 9 份 / 26 行 `legacy` | §3.1 表 | 含 `proposal-planner.md:16` 判据句（D4 直接删）、`:23`、`:40`；`proposal-planner` 的逐句改法见 §6.4 与 §7.3 |
| spec | `desktop-phase-prompts/spec.md` 约 13 行 | §3.2 行号表（32/112/113/117/118/124/127/168/213/270/296/314/320）＋ 115/218 模式判定句（§7.3）+ 91/144 coverage 禁令（§8） | 每条在 §3.3 有对应断言 |
| 测试 | `crates/core/workflow/src/write/phase_table_test.rs` 约 15 处 | §3.3 行号表 | `:5347` 判据句断言随 D4 删；`:5270`/`:5329` 等 legacy 句断言随句删；`:5346`/`:5356` 随 §7.3 换；`:5357` 不动 |
| 其他 | `archi-knowledge.md` 零 legacy 字样；`implementation-*` / `test-gen-*` / `acceptance-evaluator` 三族 prompt 零 legacy 字样 | — | 无需改 |

**残留校验**（改完应全零命中；**勿泛搜 `legacy`**，见 §1）：
```
git grep -n "legacy 文件模式" packages/desktop openspec/specs
git grep -n "### 实现文件"   packages/desktop/src-tauri/crates/core/workflow/src/prompts
git grep -n "无架构资产"     packages/desktop/src-tauri/crates/core/workflow
```

### 9.3 验证跑道

- `cargo nextest run -p archi -p agent -p workflow`（批一：`edit::mod_test` / `warnings` / `archi_knowledge_test` / `mount_test` / `archi_tool_test`；批二：`phase_table_test`）
- 仓库级：`pnpm run -C ./packages/desktop check`
- 若有 Golden 语料涉及 `plan_element_upsert` 行为（`crates/core/archi/tests/`）——`golden_test.rs` / `corpus/` 需跑一遍确认未被「create=true 放行目录缺席」触动。

### 9.4 交付形态与发布纪律（AGENT.md 口径）

- **单个变更处理**（一个 change，两段：批一「冷启动建模型」→ 批二「legacy 下线」）——单 change 内先落批一代码与行为改，再把批二文本/断言改在同批内做完；不分两个 change。
- **批一必须先于批二生效**（同 change 内的落地顺序）：无模型 workspace 的 legacy 模式被删、第一个元素又建不出来 → 死路。同批提交即同时生效，不存中间态。

- **版本纪律**：一个 change ⇒ 一次 patch bump（`packages/desktop/package.json` 的 `version` 加一 patch）；`tauri.conf.json` 跟随；`Cargo.toml` 不动。
- **发布门控**：本次改的是 prompt 规则文本 + 写面行为，**不改任何文件格式/数据** ⇒ 不触发「先发规则、后改数据」两段式；发布即生效，无数据迁移（与用户裁定一致）。
- **spec 语料面**：不改 capability 清单、不删 spec——只删各 spec 内的 legacy 分支条款（AGENT.md「Spec corpus scope」不触发）。

### 9.5 明确不在清单内

- 本仓既有 legacy change 记录 / 既有 `openspec/changes/archive` 的 legacy 形态 proposal —— 不迁移、不修（用户裁定）。
- `ChangeRecord.worktree=None` 那套 legacy 记录语义（orchestration / store / archive 跳步）—— 完全不相干，**不动**。
- 不去对齐 Step 1 的 coverage 判据（D4 = 直接删；见 §6.3）。
- 首建 `noPath` 文案（D5 候选）—— 可选项。

---

## 10. 依据：为什么可以说「可以下线」

- **近期全部走模块模式**：`openspec/changes/archive` 里 2026-12-07 起的 6 个 change（`archi-module-fuzzy-fallback` → `agent-grep-scan-guard`）proposal **全部**用 `### 涉及模块`，`### 实现文件` 零命中；更早的（11-24…12-06 约 20 个）全是 legacy 文件模式。即双模式自 0.7.45（`7a50aa74`，12-07 上线）以来，已有 6 个「样本」在模块模式下跑通。
- **没有在飞存量**：`openspec/changes/` 下只有 `archive`，active 为空 → 不存在「存量 legacy 形态的 change 被新 prompt 拒绝」的问题。
- **既有裁定原文**（12-11 explore §十二）：「legacy 不是因为『模型不完整』，而是因为『没有工具把不完整讲清楚』。`archi_resolve` 正是把『不完整』变成可执行事实的那个工具。」
- **legacy 分支已开始腐烂**：见 §4 末的「模块分组 / 无归属」无条件条款。
- **实测支持**（§5.5）：空模型目录下 `plan_element_upsert` 的 warnings 不阻断（B 场景只剩 `docMissing` → 指向 `bootstrap`）；唯一的墙是目录缺席（D 场景）——改法 A 的落点。
- **关键提交**：`7a50aa74`（0.7.45，引入范围双模式）、`933fabc5`（0.7.52，proposal 架构盘点 + 「无归属 → 风险」旧句）、`bb03b80e`（0.7.73，archi 工具重组 + 判据句换 `withPath`）、`6bd31fcb`（归档 archi-graph-agent-tools，把 coverage 口径合入 phase-prompts spec）。
