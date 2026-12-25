# 架构模型 toml 拆分为「每元素一份、与 md 伴生」的布局改造

## 问题

- **模型声明面与契约资产面按目录分家**：模型在 `<archi_dir>/graph/model/` 的六个 `NN-<域>.toml`（64 元素 / 183 关系），文档在 `<archi_dir>/models/<FQN 段链>/<叶段>.md`（58 份）。读一个元素要跨两个目录；`models/` 下的 `.toml` 被明令 MUST NOT 解析（反向判据）；文件路径与 FQN 无机械对应。
- **「关系归属 = 声明文件」只是约定而非事实**：数据里已有 2 条关系的 `from` 不在其声明文件（`06-frontend.toml` 里的 `Desktop → Desktop.Components.Ui`、`Desktop → Desktop.GeneratedBindings`，而 `Desktop` 元素在 `01-app.toml`）；拆分时这 2 条需「回位」到 `Desktop.toml`。
- **写面为「多元素同文件」背着一整族复杂度**：`check_target` 四分支（既有元素 / 新建给 `file` / 新建省略 `file` 落父文件 / 单段 FQN 缺 `file` 拒）、`ElementSpec.file` / `create` 参数与 `is_single_model_file_name`、写入序三条不变量（E1 父先于子 / E2 子树连续 / R1 `from` 组连续）与最小移动规范化、`Reorder` / `reordered` 回执、`RelationOwnedElsewhere`、同一 `(from,to)` 多处声明 fail-closed、`cascade` 同文件闭包与 `CascadeCrossFile`——全是「同一文件塞多个元素」造成的结构性分支。
- **语法收敛度已裁决**：`from` 隐含（方案 3）与「file 即身份」（方案 2）均不做——`[element."<FQN>"]` + `[[relation]]`（显式 `from`）**原样不变**，只动布局与收面。

## 提案

1. **布局：每元素一份 `.toml`，与 `<叶段>.md` 同目录伴生**——`models/<FQN 段链去叶段>/<叶段>.toml`（如 `models/Backend/Core/Archi.toml` 与 `models/Backend/Core/Archi.md` 并排）。文件内容 = 该元素定义（`[element."<FQN>"]`）+ 以它为 `from` 的全部出边（`[[relation]]`）。`graph/` 与 `graph/model/` 整族退役：`foundation::layout` 删 4 个 `archi_graph_*` 函数（`archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir`）+ 2 个段名常量；`lib.i.rs` 对应契约条目同删。
2. **解析收面**：`parse_dir` 改扫 `<archi_models_dir>/**/*.toml`（递归、按 repo 相对路径字典序）；**不双扫、无过渡期、无迁移器**。
3. **「文件即身份」三条新护栏（结构诊断 11 → 14，全部 halt 级）**：
   - `multipleElementsInFile`（`parse/toml.rs` `to_model`，parse 层）：单文件元素表 > 1，取第 2 个元素表头位置、`message` 列全部 FQN；
   - `misfiledElement`（`graph.rs::diagnostics()`，输出第 1）：元素 FQN ≠ 路径派生 FQN（期望 `<archi_models_rel_dir>/<dir_segments>/<leaf_name>.toml`；单段 FQN 期望 `models/<FQN>.toml`）；
   - `relationNotOwned`（`graph.rs::diagnostics()`，输出第 2）：`relation.file` ≠ `from` 元素声明文件（`from` 缺席归 `unknownReference`，跳过）。
   - `graph.rs::diagnostics()` 固定输出序八类：`misfiledElement` / `relationNotOwned` / `orphanHierarchy` / `cycle` / `dependsOnAncestor` / `unknownReference` / `outsidePath` / `duplicatePath`（前两条为 O(n) 单趟的声明位置不变量）。
4. **写面自动寻址**：`api::paths` 新增 `element_path(root, fqn)`（与 `contract_path` 同款，共用 `dir_of` / `leaf_name`）；**新建元素恒落派生路径**（父目录由 `commit` 的 `create_dir_all` 建出，冷启动无需开关），**既有元素仍落其 `element.file`**（声明处是真相）。`archi_element` 的 `file` / `create` 参数退役；`is_single_model_file_name` 退役；`FqnInvalid` 形态检查接 `api::paths::is_fqn`（拦 `/`、`\`、空段——FQN 直接当路径拼）。
5. **删除语义重写**：`cascade` 参数退役（`CascadeCrossFile` 删）；**删除 = 真删文件**——`WriteOutcome { file, removed, write: Option<ModelWrite> }`，`commit` 增 remove 分支（`evaluate_target` 照旧 → `fs::remove_file`）；**阻塞只看子元素 + 入边**（出边住 `from` 自己的文件、随文件同生共死；`DeleteHasRelations` 判据句改「被入边引用」）；响应 `hash: null`（其余键恒在场）；**不删空目录**；`apply_element_delete` / `DeleteSet` / `cascade_set` / `collect_subtree` 退役（`plan_element_delete` 变薄：存在性 → 阻塞 → 读源 → `check_expect` → 装结果）；`EditErrorKind` 23 → 20（删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`）；被删文件里仍有别的元素（手改多元素残留）时回落为「重写文件删块」（判据 = 写后重解析 `elements.len() == 0` 才走 remove）。
6. **写入序规范化瘦身**：`layout::normalize` 只保留 **section 序**（元素区恒在关系区之前）；删 `Reorder` / `reordered` 响应键 / LCS 最小移动 / 块归组（1 元素 + 1 个 `from` 组上恒等）。
7. **表头与计数回填**：新文件表头 = `# <FQN>` 一行（无括号、无计数）；`backfill_header_counts` 退役（连带 `header_block_end` / `digit_end`）；`finish` 简化为一趟自证；`WriteOutcome.counts` 照留。
8. **周边面**：
   - **drift**：`model_files` / `model_hash` 改扫 `models/**/*.toml`；`assets_hash` 的 keep 判据加 `.toml`；`sdk/preclose.rs` 的 `touched` 两前缀数组缩为单前缀 `models/**`。
   - **锁面**：`compose.rs` `model_write_lock` 两条 protect rule（`graph/model/**` + `models/**`）合并为一条 `**/{archi_models_rel_dir}/**`；两份拒串模板（模型串 / 契约串）合为一份（四要素，② 改「架构模型与契约资产在本会话相位不可写」）。
   - **知识面**：`archi_knowledge.rs` 两段目录方位并成一段（`<archi_models_rel_dir>`）；`archi-knowledge.md` 冷启动句改「`archi_element(upsert, 单段 FQN, kind)`」。
   - **契约面**：`api::paths` 增 `element_path`；`api::diff` 孤儿扫描逻辑不动（按后缀筛，不会把 `.toml` 当契约）。
9. **节拍**：无过渡期、无兼容代码、**门禁零改动**；仓库自身资产（64 份元素 toml + 2 条错位 relation 归位到 `Desktop.toml` + `git rm graph/model`）与 `repo-archi-model` / `decisions/0001`·`0002` 同步在**变更之后的单独变更**里人工一次性完成。期间仓库自身模型读数为空（零元素零诊断）是节拍而非 bug。

## 能力

无新增能力；受影响能力全部为「修改」：

| 能力 | 分类 | 变更要点 |
|---|---|---|
| `desktop-archi-model` | 修改 | 布局与收面（`models/**/*.toml` 递归 + 每文件 1 元素）、诊断 11→14、写回原语族（自动寻址 / 真删文件 / cascade 退役 / section 序 / 表头 FQN / EditErrorKind 20 / WriteOutcome 形态） |
| `desktop-archi-agent` | 修改 | `archi_element` 参数面（去 `file` / `create` / `cascade`）、响应面（去 `reordered`、删除 `hash: null`）、冷启动重写、知识文本方位与冷启动句 |
| `desktop-archi-api` | 修改 | `models/` 从「只住文档」改为「模型 toml 与文档同目录伴生」；`element_path` 单点 |
| `desktop-archi-drift` | 修改 | `modelHash` / `assets_hash` 覆盖面（`models/**/*.toml`）、`DiagnosticKind` 计数锚 |
| `desktop-archi-gate` | 修改 | 观察根下模型读取路径 |
| `workspace-layout-resolution` | 修改 | `archi_graph_*` 整族退役、`archi_models_*` 语义扩容 |
| `desktop-write-protection` | 修改 | 相位锁合并一条 `models/**`、拒串单模板、锁面表合并 |
| `desktop-agent-execution` | 修改 | `model_write_lock` 的 `protect` 位 `Some(一条)` |
| `desktop-archi-chat` | 修改 | 架构页会话写面路径与入口措辞 |

不动（不在本变更射程）：`repo-archi-model`（本仓模型资产数据迁移归后续单独变更）、`desktop-archi-canvas`、`desktop-archi-file-tree`、`desktop-archi-contract-panel`、`desktop-archi-api-check` 等。

## 变更范围

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 改：包根再导出随动（删 `apply_element_delete` / `DeleteSet` 等导出） | `./packages/desktop/src-tauri/crates/core/archi/` | 沿用（父子与子元素边零改） | 无（既有文档不在本相位更新） | 受影响：包根出口面（`lib.i.rs` 契约条目随动） |
| `Backend.Core.Archi.Api` | 改：`api::paths` 新增 `element_path(root, fqn)`（与 `contract_path` 同款） | `./packages/desktop/src-tauri/crates/core/archi/src/api/` | 沿用（→Foundation 等） | 无 | 受影响：paths 新函数 |
| `Backend.Core.Archi.Parse` | 改：`parse_dir` 递归收 `models/**/*.toml`；`to_model` 产 `multipleElementsInFile` | `./packages/desktop/src-tauri/crates/core/archi/src/parse/` | 沿用（→Foundation / →Model） | 无 | 受影响：解析收面与诊断产出 |
| `Backend.Core.Archi.Graph` | 改：`diagnostics()` 八类固定序（+`misfiledElement` / +`relationNotOwned` 前置） | `./packages/desktop/src-tauri/crates/core/archi/src/graph.rs` | **新增边：`Backend.Core.Archi.Graph → Backend.Core.Foundation`**（`misfiledElement` 的期望路径经布局单点派生） | 无 | 受影响：诊断产出（既有类型面） |
| `Backend.Core.Archi.Dto` | 改：`ArchiDiagnosticKind` 11→14 与 doc 措辞；`model_diff` 的模型目录源换 `archi_models_dir` | `./packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | 沿用 | 无 | 受影响：`ArchiDiagnosticKind`（封闭词汇线面） |
| `Backend.Core.Archi.Edit` | 改（最大面）：自动寻址 / 真删文件 / cascade 退役 / layout 只留 section 序 / `EditErrorKind` 23→20 / 表头 FQN / backfill 退役 / `DeleteSet` 退役 | `./packages/desktop/src-tauri/crates/core/archi/src/edit/` | 沿用（→Api / →Graph / →Model / →Parse / →Drift / →Foundation） | 无 | 受影响：`ElementSpec`（去 `file`/`create`）、`WriteOutcome`（去 `reordered`、+`removed`、`write` 可空）、`EditErrorKind`（20 值）、`DeleteSet` 退役 |
| `Backend.Core.Archi.Drift` | 改：`model_files` / `model_hash` 扫 `models/**/*.toml`；`assets_hash` keep 加 `.toml` | `./packages/desktop/src-tauri/crates/core/archi/src/drift/` | 沿用（→Foundation） | 无 | 受影响：哈希覆盖面（`model_hash` / `assets_hash`） |
| `Backend.Core.Foundation` | 改：删 4 个 `archi_graph_*` 函数 + 2 个段名常量；`archi_models_*` 语义扩容为「模型 + 契约同目录」 | `./packages/desktop/src-tauri/crates/core/foundation/` | 沿用（本元素为新边终点） | 无 | 受影响：布局函数族（`lib.i.rs` 契约条目删） |
| `Backend.Infra.AgentRuntime` | 改：`archi_tool`（删 `file`/`create`/`cascade` 入参、响应去 `reordered`、删文件臂 `hash: null`、`commit` remove 分支）/ `mount` 描述 / `archi-knowledge.md` / `compose`（锁面并一条）/ `preclose`（单前缀） | `./packages/desktop/src-tauri/crates/infra/agent/` | 沿用 | 无 | 受影响：`archi_element` / `archi_relation` 参数面与响应面 |
| `Desktop.GeneratedBindings` | 改（生成物重生成）：`bindings.ts` / `bindings.zod.ts` 的 `ArchiDiagnosticKind` 14 值 | `./packages/desktop/src/types/generated/` | 沿用 | 无 | 接口面留白（`api = "none"`，生成物零协议）；本相位不写协议文件 |

### 关系变更

- **新增**：`Backend.Core.Archi.Graph → Backend.Core.Foundation` — `misfiledElement` 的期望路径比对需经 `foundation::layout::archi_models_rel_dir` 派生（方向：依赖方 `Graph` → 被依赖方 `Foundation`）。名字清单本相位留空（登记预测归下游）。无删除 / 无移动。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Archi.Scan` | 依赖事实扫描（遍历 / 归属 / 抽取 / 跨元素边聚合）零改动 |
| `Backend.Core.Archi.Resolve` / `Trace` / `Search` / `Suggest` / `Relation` / `Tree` / `Diff` | 只消费模型 AST / 图，布局变更不触及其判定面 |
| `Backend.Shell` | 七个 IPC 命令签名与语义不变（命令层零领域规则） |
| `Backend.Infra.ArchiRuntime` | 门禁 runner 与生成物写盘面零改动（「门禁零改动」裁决） |
| `Desktop.Views.Architecture` | 画布 / 面板呈现规则零改动（`modelFile` 与诊断值域形状不变；前端测试夹具随生成物值域更新属测试面，不在本相位列） |

### 不属于本相位 / 后续变更

- 测试文件与语料夹具（`tests/corpus/**` 每元素一文、golden 重生、`vocabulary_test` 14 值、`perf` 阈值重测、前端 `ipc.test.ts` 长度锚与 `modelFile` 假数据）由 test-design 与实现声明；
- 协议文件（`.i.*`）本相位不写；
- 仓库自身架构模型资产迁移（64 份元素 toml + 2 条错位 relation 归位 + `git rm graph/model`）与 `repo-archi-model` / `decisions` 同步在变更之后的单独变更。

## 验收标准

1. **解析**：`parse_dir` 只扫 `<archi_models_dir>/**/*.toml`（递归、repo 相对路径字典序）；`<archi_dir>/graph/model/` 下 `.toml` 不再被读（不双扫）；`models/` 缺席或零 toml ⇒ 空模型零诊断。
2. **诊断 14 值**：`DiagnosticKind::ALL` 长度 14 且与 `as_str` 逐值对拍；`multipleElementsInFile` 出自 parse 层（第 2 个元素表头位置、message 列全部 FQN）；`misfiledElement` / `relationNotOwned` 出自 `graph.rs::diagnostics()` 且居输出序前两位；三条均 halt 级；`graph.rs::diagnostics()` 输出序固定八类。
3. **写面自动寻址**：新建元素落 `models/<FQN 段链>/<叶段>.toml`（经 `api::paths::element_path` 单点）；`file` / `create` 不再是 `archi_element` 参数；既有元素仍落 `element.file`；`is_single_model_file_name` 退役；`FqnInvalid` 拦 `/`、`\`、空段。
4. **删除**：`archi_element(action = "delete")` 恒为真删文件（`WriteOutcome { file, removed, write: Option<ModelWrite> }`）；响应 `hash = null`；阻塞只看子元素 / 入边（`DeleteHasRelations` 判据句改「被入边引用」）；`cascade` 参数、`CascadeCrossFile`、`apply_element_delete`、`DeleteSet`、`cascade_set`、`collect_subtree` 零命中；空目录不删。
5. **布局序与表头**：`layout` 仅保留 section 序（元素区前、关系区后）；`Reorder` / `reordered` / `REORDER_BLOCKS_CAP` / LCS 零命中；新文件表头恒 `# <FQN>`；`backfill_header_counts` / `header_block_end` / `digit_end` 退役。
6. **错误面**：`EditErrorKind` 恰 20 值（`ALL` 与 `criterion()` 同步）；`CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid` 零命中。
7. **布局**：4 个 `archi_graph_*` 函数与 2 个段名常量在产品源码与 `lib.i.rs` 契约条目零命中；`archi_models_dir` / `archi_models_rel_dir` 返回值不变、语义扩容为「模型 + 契约同目录」。
8. **drift**：`model_hash` 覆盖 `models/**/*.toml`；`assets_hash` 覆盖面含 `.toml`（改任一元素 toml 即变）；`file_hash` / `file_hash_of` 语义不变。
9. **锁面与知识**：`model_write_lock` 挂锁格恰一条 `**/{archi_models_rel_dir}/**`、单份拒串模板；preclose `touched` 单前缀；知识文本目录方位并成一段、冷启动句去 `file` / `create`。
10. **生成物与前端**：`bindings:export` 重生成后 `ArchiDiagnosticKind` 14 值与执行期 `ALL` 一致；前端长度锚与 `modelFile` 假数据随动。
11. **节拍**：代码零迁移器、零双扫 / 兼容分支；门禁相关代码零改动；资产后补前仓库自身模型读数为空是预期。

## 风险

- **数据迁移窗口**：代码一步切到 `models/**/*.toml` 后，仓库自身 64 份元素 toml 由人后补——期间 `archi_check` / `archi_drift` 对自身跑是空模型（零元素零诊断），`archi_element` 新建会落 `models/…` 与旧 `graph/model` 并存（新代码不读旧目录）；旧版 app 在资产迁移后读不到新位置（无过渡期的既定代价）。
- **新增边 `Graph → Foundation` 未兑现**：`archi_check` 现报一条 `unfulfilledDeclaration`——实现需在 `graph.rs` 引入 `foundation::layout` 派生兑现（archi crate 已依赖 foundation）；实现落盘前该条是计划读数而非缺陷。
- **诊断 halt 级加严**：`misfiledElement` / `relationNotOwned` 是停摆级——手改错位即全图停摆（写工具 `load_model` 也会 Err），这是「文件即身份」的既定代价。
- **锁面文案合并**：模型串 / 契约串两份模板合一份后，契约侧的专用指路（三条出路）失去机械配对；提案把补救路径并入单模板，**散文定稿属实现**，spec 只锚定四要素与单模板。
- **夹具与金样大面随动**：`tests/corpus/**`（36 个 toml 中 23 个多元素）、22 份含 `modelHash` 的 golden、`vocabulary_test` 全词汇语料、`perf` 300 元素 300 文件（阈值重测）、`graph_test` helper 的 `file` 字面量（56 处 `.diagnostics()` 调用面）、前端 13 处 `modelFile` 假数据。
- **未决小口**（探索留档、不阻塞）：`diagnostics()` 八类输出序的测试对拍顺序；存量首部注释里的 `（N 元素 / M 关系）` 括号成为惰性文本（不改不删）；数据补齐后是否重开 `archi_check` 的 CI 断言（裁决为不关任何门禁）。
- **模型未覆盖锚点**：无——所有代码锚点都落在既有元素；`openspec/specs/**`、`decisions/**` 与测试语料为文档 / 测试面，不属元素。
