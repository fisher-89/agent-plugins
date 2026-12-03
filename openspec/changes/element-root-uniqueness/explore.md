# 元素根唯一：写面提示 / 生成前置 Err / 漂移升档
workflow_type: requirement

> 从 `module-definition-test-unit-alignment.md` 拆出（该篇 §12–§15、§17 是本文的调研来源）。
> 本篇只做一件事：**两个元素不得声明同一条 `path`**，在三个时刻各自给出反馈。
> 测试单元粒度那件事不在此篇范围。
>
> **2026-12-02 整篇重梳**：`archi-assets-phase-responsibility` 归档（代码 `937ca69`、spec `970d4128`）换了判据面的**绑轴**——档位从「人写的 `gate`」变成「判据类别 × 元素是否有代码」的纯函数，检查点从两处扩到四处，`path` 归入「登记簿」。本文据此重写全部论证；被替换的旧说法集中记在 §14。

## 0 · 一句话

重复的元素根有三个可观测时刻，各配一种手段：

```text
写模型时     archi_element upsert        warnings[] 多一条 ambiguousOwner（warn，不阻断）
             （高频动作，零 drift::check、零 scan）

契约冻结时   ApiGenerate 步              workspace_render 前置闸 Err ⇒ FeedbackLoop{3}
             dev-design / code-analyze   ⇒ 反馈边当场修模型 —— 这两个相位都有 path 写权

开工与收工时 ArchiCheck（四处挂载）      ambiguousOwner 由 P2 改 P1 ⇒ errors ⇒ 硬闸 + backtrack
```

一句话的分工依据：**写面是提示、生成面是硬闸、门禁面是定性**；三者共用同一个判据（下面 §1.1 的「唯一命中」），但反馈强度按「此刻能不能改模型」递增。

## 1 · 现象

### 1.1 两条成因（穷举验证，不是推演）

`OwnerIndex::owner_of` 对 `.i.<ext>` 生成物走**三候选并集**（`scan/owner.rs:101` + `strip_candidates:219`）：整组剥离 / 替换扩展名比元素 `path` 归一前缀，主干对齐比**文件型 `path` 的去扩展名形态**。两个不同量纲的比对目标落进同一张 `merged` 表，取最大长度后仍并列 ⇒ `Owner::Ambiguous`（`scan/owner.rs:33`）。

```text
成因 1  重复 path（模型错误）                       ← 本篇处理这一条
        A.path = "src/aa/"      B.path = "src/aa"
        查询 src/aa/x.ts  →  两侧 length 都是 7  →  Ambiguous

成因 2  目录型元素与同主干文件型元素共存（模型合法）  ← 不在本篇范围
        A.path = "views/welcome-view"      (目录)
        B.path = "views/welcome-view.tsx"  (文件，stem 同长)
        生成物 views/welcome-view.i.ts:
          整组剥离候选 → A 命中；替换扩展名候选 views/welcome-view.ts 对 .tsx 不匹配；
          主干对齐候选 → B 命中  ⇒ Ambiguous
        精确条件：generated_kind 只分 Rust / TypeScript，.tsx/.js/.jsx 元素的生成物
                  恒为 .i.ts，替换扩展名候选拼 .ts 所以对不上
```

穷举（2 符号字母表、path 长度 ≤ 3、扩展名 `{ts,tsx,rs}`）：

| 查询形态 | 非重复 path 却 `Ambiguous` 的构造数 |
|---|---|
| 源文件（非 `.i.*`） | **0** —— 源文件面歧义 ⟺ 重复 path |
| `.i.<ext>` 生成物 | **280** —— 成因 2 真实可达 |

⇒ **成因 2 是真分支，`Owner::Ambiguous` / `FileTreeMark::ambiguous` / `ArchiDriftKind` 全部保留**（`tree.rs:131` 的两条 `ambiguous` 来源同走一条分支、源码零特判，本次零改动）。本篇只处理成因 1。

### 1.2 本仓现状：零存量红

| 读数 | 实测（`graph/model/*.toml`） |
|---|---|
| 元素 / 关系 | **54 / 127** |
| `path` 数组 | 48 条 |
| `path` 串 | **52 条**（33 目录型 + 19 文件型） |
| 归一后重复根 | **0 处** |

与 spec「本仓预期恒 0」一致 ⇒ 本变更落地时零存量红。

### 1.3 多 path 是存量形态（判据必须逐条入表）

`Desktop.Shell` 有 **5 条** `path`（实测 `06-frontend.toml:5` 起的 `path` 数组）：

```text
./packages/desktop/src/app.tsx
./packages/desktop/src/routes.tsx
./packages/desktop/src/main.tsx
./packages/desktop/src/components/app-sidebar.tsx
./packages/desktop/src/components/notification-bell.tsx
```

`repo-archi-model:31` 明写「`path` 可多条 = 若干根的清单」。⇒ 判据必须**逐条**入表，且同元素内部重复声明不得误报。

### 1.4 真实后果：不是覆盖，是「双双失明」

曾设想「重复 path ⇒ `render_all` 产出两个同路径 `GeneratedFile` ⇒ 后者覆盖前者」。**验证后不成立**：

```text
生成物路径 = f(入口)                    paths::generated_path(root, entry, kind)
入口有跨元素唯一判据                     paths::duplicate_of（paths.rs:552）
                                       ↑ 生成面与检查面共用同一个 resolve
同 path + 同约定入口 ⇒ 候选集相同 ⇒ 互相判 Duplicated
⇒ EntryState::Invalid ⇒ render_all 双方都 continue（api/mod.rs:412 的 else 分支）
⇒ 双方都不产生成物
```

症状：契约面看起来在，实际零 `.i.*`、零生成物，报告里只有两条 `apiEntryMissing`（`warn`，不阻断）。**比冲突更隐蔽**——这正是本篇要修的东西。

### 1.5 升档后是 N 条，不是 1 条（旧版漏评）

`ambiguousOwner` 在扫描循环里**逐文件** push（`scan/mod.rs:197`，同处也 push `unmatchedFiles`），不是逐元素对：

```text
A.path = "src/aa/"   B.path = "src/aa"     ← 重复根
src/aa/x.ts / y.ts / … （N 个源文件）
  → owner_of 每个都 Ambiguous ⇒ N 条 ambiguousOwner + N 条 unmatchedFiles
  → 生成面仍零 .i.*（§1.4）
```

旧世界 `gate` 全 `off` 把归属面整体排除，所以只看得到间接症状；新世界**归属面全量**（`gate` 不再排除匹配），一次模型笔误即 N 条。⇒ C 落地必须同批决定**条目聚合**（见 §6.3）。

## 2 · 判据面现状（设计的地基）

### 2.1 档位是函数，不是数据

```text
                    report.rs 私有 tier(principle, element_has_code)      ← 唯一实现（:176）
                    ┌──────────────────┬─────────────────────────────────┐
   P1 Contradiction │ 恒 Error          │ 结构 / 自相矛盾                  │
   P2 Implementation│ 恒 Warn          │ 有实现无声明                     │
   P3 DeclaredUnbuilt│ 有代码 Error / 无代码 Warn │ 声明有、实现无           │
   P4 AssetMissing  │ 恒 Warn           │ 声明有、资产无                   │
   Unavailable      │ 恒 Warn           │ 判不了                           │
                    └──────────────────┴─────────────────────────────────┘
            两张薄壳：severity(ArchiApiFindingKind, has_code)   :191
                      drift_severity(ArchiDriftKind, has_code)  :211
```

- **没有 `off` 档、没有 `gate` 读面、没有配置键 / 环境变量 / flag 可改档位。**
- `ArchiDriftEntry.gate` 字段仍在，但只是**事实投影（零定级语义）**，随 `archi-model-field-shrink` 退役。
- `passed = errors.is_empty() && structuralErrors.is_empty() && error 档 apiFindings 为空`（`gate:56`），**四处挂载完全相同**。

### 2.2 检查点四处，`ApiGenerate` 排在 `ArchiCheck` 之前

```text
initialize    [Clean → StaticCheck → ArchiCheck(Terminal)]
proposal      —（拓扑定稿；无机械步）
dev-design    [Executor → ApiGenerate → ArchiCheck(FeedbackLoop 3) → Evaluator]   ★本次新增
code-analyze  [Executor → ApiGenerate → ArchiCheck(FeedbackLoop 3) → Evaluator]   ★本次新增（test-only）
test-design   —
implement     [Executor → StaticCheck → ArchiCheck(FeedbackLoop 3) → Evaluator]
test-gen / test-execution / code-review / acceptance  —
archive       [Preflight → … → Seal → Finalize]
```

这个顺序是 D 的**全部意义**所在：生成闸（D）在 ArchiCheck 之前，重复根会在渲染处被点名两个 FQN，而不是让 agent 从门禁报告的一堆间接症状里反推。

### 2.3 `path` 是「登记簿」字段：两个相位本相位可写

`desktop-phase-prompts:95` 的字段二分（判据句：**该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记，不能 ⇒ 拓扑**）：

| | 拓扑（人的决策） | 登记簿（代码与磁盘事实） |
|---|---|---|
| 字段 | 元素存在 / `kind` / 父子层级 / 关系存在 + 方向 / `desc` / `summary` / `metadata` | **`path`** / `entry` / `relation.apis` |
| 写权 | proposal 定稿 | dev-design / code-analyze **定稿（本相位可写）** |
| 其余相位 | R | R |

⇒ 本篇所有「改模型」的话术都要落到这条上：重复根的修复点是**登记面**，不是拓扑面；`implement` 及之后写权锁，只能 backtrack 或转告用户。同一句判据也编译进了知识骨架（`archi-knowledge.md:7`，`include_str!` 进二进制）——§7 会用它把「写权矩阵」与「处置提示」钉在同一根轴上。

## 3 · 为什么是这三个时刻

### 3.1 否决结构诊断（`DiagnosticKind` 第十类）

| 理由 | 事实 |
|---|---|
| 写面拦不住跨文件冲突 | `apply_element_spec(source: &str, spec)` 是**纯单文件**（`edit/mod.rs:230`）；`finish()` 的自证链只跑 `TomlParser::parse` 的单文件诊断，**不含** `graph.rs` 的四类自实现诊断 ⇒ 一次 upsert 就能把模型写成停摆态而写工具不知道 |
| 爆炸半径过大 | 结构诊断非空 ⇒ `elements_of` 停摆（`api/mod.rs:940`）⇒ `archi_module` / `archi_api` / `archi_drift` / `archi_generate` / 文件树**全挂**；一个模型笔误让所有 change 流程停摆 |
| 词表代价 | `DiagnosticKind::ALL` 九 → 十，连带 `report_test.rs` 长度断言、`desktop-archi-model` 词表与 scenario（`dto.rs:160` 现恰九值） |

对比既有先例：关系重复在写面 fail-closed（`check_relation_unique`），但**同源单文件**；跨文件有 `CascadeCrossFile` 退路。`path` 唯一性是全局属性，没有退路。

### 3.2 否决「给 dev-design 加前置检查步」——旧理由已作废，结论仍成立

旧版的否决理由是「会误红契约先行态：元素声明了 `path`、目录还没建 ⇒ `pathNotFound`，其定级按元素 `gate`，一转 `warn`/`strict` 就当场变红」。**这条现在不成立**：`pathNotFound` 已是 P4 **恒 warn**，且 `gate` 零定级消费者。

新理由只有一条，但更硬：**不需要新步**。dev-design / code-analyze 已经各挂了一个 `ArchiCheck`，而 D 的闸表面（`workspace_render`）与它们的 `ApiGenerate` 步是同一相位内的相邻步——再加一个「前置检查步」只是把同一份判据跑两遍。

### 3.3 为什么不把 D 落到 `elements_of` / `render_all`

| 落点 | 覆盖 | 代价 |
|---|---|---|
| `elements_of`（`api/mod.rs:940`） | render_all + artifact_check + bootstrap + api_ref（降级） | **爆炸半径过大**：`bootstrap` 也 Err，起草契约被阻断 |
| `render_all`（`api/mod.rs:412`） | render_all + 全部上层 | 判在 `load_contracts` **之后**（白读一遍 schema）；且失去纯函数可测性 |
| **`workspace_render`（`api/render.rs:15`）** | **全部消费路径** | 零 |

`render_all` 全仓只有 `api/render.rs:18` 一个调用方 ⇒ `workspace_render` 就是唯一批入口。**这一条在归档后零变化**（三行装配仍是 `elements_of` → `load_contracts` → `render_all`）。

## 4 · B · 写面提示（`archi_element` upsert）

### 4.1 数据来源已经有

`plan_element_upsert` 已持有全模型：`edit/mod.rs:425-426` 就是 `let graph = load_model(root)?; let model = graph.model();`（`load_model` 走 `parse::parse_dir` 跨全部模型文件聚合，`:1543`；诊断非空即 `ModelHasDiagnostics` fail-closed）。

⇒ 只需给 `upsert_warnings` 多一个 `&Model` 参数（现签名四参，`edit/warnings.rs:48`）：

```rust
pub fn upsert_warnings(
    root: &Path,
    model: &Model,        // ← 新增：调用方已持有的全量元素表
    element: &Element,
    changed: &[String],
    created: bool,
) -> Vec<EditWarning>
```

| 面 | 改动 |
|---|---|
| `apply_element_spec`（纯文本层） | **零改动**（它本就只该碰文本） |
| `archi_tool.rs` | **零改动**（不需要构造 peers 表） |
| `scan/owner::normalize` | 提 `pub(crate)` 供判据复用（现 `:59` 私有；禁止第二份 trim） |
| `edit/mod.rs` | 只改 `:466` 的调用实参 |
| 调用点 | **37 处**（实测：`warnings_test.rs` + `mod_test.rs`，逐处补 `model` 实参） |
| `EditWarning.kind` / `severity` | `ArchiDriftKind::AmbiguousOwner.as_str()` + `warn`——**零新词表**（`warnings.rs:1-10` 只准复用既有词表） |

### 4.2 诱发面（降噪不变式）

归进既有 `path_induced`（`created` ∨ `changed` 含 `path` / `kind`）——只改 `summary` / `gate` / `metadata` / `doc` / `api` 恒不产本条。

### 4.3 档位分叉要写进注释（C 的连带义务）

`edit/warnings.rs:160` 的本地助手现在长这样：

```rust
fn drift_severity() -> &'static str { ApiFindingSeverity::Warn.as_str() }
```

注释给的理由是「drift 侧两值恒落报告的 `warnings` 桶 ⇒ 恒 `warn`」。**C 一落地这句就成假话**：同一个 `ambiguousOwner` 在报告面是 `error`、在写面是 `warn`。必须同批改注释与 spec 表述——写面只提示不阻断是**设计选择**，不是「因为报告也 warn」。

### 4.4 与 spec 纪律的咬合（`desktop-archi-model:558-594`）

1. `:572`「MUST NOT 读 parser 之外的第二套模型」——传 `&Model` 进来**没有读**，只消费调用方已装载的那一份。
2. `:574`「这五条 MUST NOT 进入 `ArchiDriftReport`」不是「同 kind 不许两侧都产」——既有五条里 `noPath` / `pathNotFound` / `docMissing` / `apiUnexpected` **全部**同时是报告面的词。第 6 条照此模式：写面一条提示、报告一条 `error`，两侧独立产出、互不引用。
3. 表格第 6 行是**唯一非零成本判据**（要 model），表头「零成本事实」括注要同批改。

## 5 · D · 生成前置 Err

### 5.1 落点与覆盖

```text
workspace_render(root)                          api/render.rs:15
  ├─ elements_of(root)?                         ← 既有：parser 结构诊断 fail-closed
  ├─ paths::duplicate_root(&elements)?          ← 新增：根唯一闸
  ├─ load_contracts(root, &elements)?           ← 只在闸过之后才读 schema
  └─ render_all(root, &snapshot)                ← 保持纯函数
```

**消费路径四条**（都经 `workspace_render`）：

| 消费方 | 位置 |
|---|---|
| `archi_generate` 工具 | `infra/agent/src/sdk/archi_tool.rs:341` |
| ApiGenerate 步 | `infra/archi/src/runner.rs:141` |
| `diff::compare` → `artifact_check` → `archi_api check` | `api/diff.rs:33` → `api/mod.rs:288` |
| 命令层生成 | `src/commands/archi/mod.rs:279` |

**故意不进闸**：`bootstrap`（`:615`，起草契约不需要生成物）、`api_ref` / `api_ref_of`（投影不 `Err`）、`index_entries`（经 render_all）。

### 5.2 判据定义

```rust
// api/paths.rs（pub(crate)，不计入公共 API——先例见 desktop-archi-api 的 is_rust_keyword）
pub(crate) struct RootConflict {
    pub path: String,        // 归一后的根
    pub fqns: Vec<String>,   // 字典序去重
}

pub(crate) fn duplicate_root(elements: &[ArchiElement]) -> Vec<RootConflict>
```

算法：逐元素逐条 `path` → `checked_root`（`paths.rs:674`）→ 归组（`root → BTreeSet<fqn>`）→ 收集 `len >= 2` 的项，按 `path` 字典序。

| 口径 | 决定 | 理由 |
|---|---|---|
| 归一 | 复用 `paths::normalize_root`（`paths.rs:138`） | `\`→`/` + 剥前导 `./` + 去尾 `/`；与 `OwnerIndex` / `within_path` 同源，禁止第二份 trim |
| 非法形态（`checked_root` 为 `None`） | **跳过** | 派生不出入口 ⇒ 不产生成物、不产歧义；报它超射程 |
| 同元素重复声明同一条 `path` | **不报** | `OwnerIndex` 按 FQN 去重 ⇒ 不产 `Ambiguous`；报它零收益 |
| 前缀嵌套（`a/` 与 `a/b/`） | **不报** | 合法父子形态，最长前缀本就能裁决 |
| 同 `path` 但两元素声明**不同** `entry` | **仍报** | 归属坏了 design / test-design 就判不出模块，该拦 |

### 5.3 错误面与文案

复用 `ApiError::Element(String)`——**零新变体**（`api/mod.rs:58` 封闭三值，`:63` 的 doc 明写「不新增第四变体」）。doc 补一句「元素表不可得（模型结构性错：parser 诊断 ∨ 元素根重复）」。

文案形状对齐 `dto.rs:976` 的 `diagnostics_lines`：

```text
元素根重复（共 1 处）：
- packages/.../crates/core/x 由 Backend.Core.A / Backend.Core.B 同时声明
两个元素不得声明同一条 path——重复的根会让双方都拿不到生成物；改模型，不要改实现
```

不截断（重复根罕见，且 §5.2 已保证「同元素多 path」不误报）。

### 5.4 spec 落点是 `desktop-archi-api:203`，不是 `:21`

`:203` 已有的「`entry` 的四条判据」最后一条正是「**跨元素**任何两个元素 MUST NOT 解析到同一入口文件」——元素根唯一是它的**存储层前提**，应紧邻该条新增，而不是去改 `:21`（那是 schema 装载停摆）。`desktop-archi-api-check` 里**没有** `artifact_check`（零命中），Err 面实际记载在 `desktop-archi-contract-panel:278/289` 与 `desktop-archi-api:1193`。

## 6 · C · 漂移升档

### 6.1 落点从「分桶」搬到「档位表」

旧版设计是在 `drift/mod.rs` 里给 findings 加 `match entry.kind`。**现在有更该改的地方**：

```text
report.rs:211   drift_severity
   ArchiDriftKind::AmbiguousOwner => Principle::ImplementationUndeclared   ← 改 Contradiction(P1)
                                     （它在 P2 是因为「有实现无声明」，见 §6.2 的反驳）

drift/mod.rs:177
   let mut warnings: Vec<ArchiDriftEntry> = outcome.findings.clone();
   →
   for entry in outcome.findings {
       push_by_tier(&mut errors, &mut warnings, report::drift_severity(entry.kind, false), entry);
   }
   （push_by_tier 是既有助手 :452；outcome.findings 目前只含 AmbiguousOwner 一种
     —— scan/mod.rs:197 —— 所以这条循环是面向未来的通用接法，不是过度抽象）
```

- **不做** `ArchiDriftKind::severity()` 方法：档位是 `drift_severity(kind, has_code)` 的函数值，做成方法会让读者以为每条 kind 有固定档位。
- `passed` 判据零改动（`errors.is_empty() && structuralErrors.is_empty() && error 档 apiFindings 空`，`gate:56`）。
- 零词表变化：`ArchiDriftKind` 仍七值（`ALL` 长度不变，`report.rs:119`）。

### 6.2 论证换措辞：它是 P1，不是 P2

`ambiguousOwner` 现在是归档后 P2 表格的一行（`desktop-archi-drift:111` 逐字「**P2**：恒 `warnings[]`」）。C 等于给刚定的四原则开例外，所以要给比旧版更硬的论证：

> 重复 `path` 是**两个元素对同一条根各自声称真值**——模型自相矛盾（P1），不是「有实现无声明」（P2）。P2 的定义是「代码有、声明无」，而重复根与代码无关：两个元素都在声明，冲突在声明本身。

旧版的说法是「唯一无 owner 可依的归属类判据」——不如上面这条贴新词汇表，弃用。

### 6.3 同批必做：条目聚合

见 §1.5：升档后一次笔误产 N 条 `errors`。建议把 `ambiguousOwner` **按候选集（或按根）聚合成一条**，`occurrences` 承载命中文件——与既有「同元素对聚合、不按行铺开」的纪律一致。不聚合的后果：反馈文本按条目渲染会冲破 `MAX_REPORT_CHARS`（`runner.rs` 的 `clip`）。

### 6.4 反馈文本：旧方案作废，落点是 `FixScope`（§7）

旧版推荐「errors 全为 `ambiguousOwner` 时换专项文案」，省事方案是「接受一轮误导」。**两条都不成立**，因为取段机制本身在今天就有缺陷：

```text
runner.rs:247  fix_hint 的取段判据（代码注释自称「零类别词表、零逐条分类」）
   拓扑段出现 ⟺ errors 非空 ∨ warnings 非空     →「回 proposal 补拓扑声明」
   登记段出现 ⟺ apiFindings 非空                →「改登记字段（本相位可写）」

今天就会错的形态（与元素根无关）：
   报告只有 pathNotFound（warnings 非空、apiFindings 空）⇒ 只出拓扑段
   ⇒「若真实设计如此，应回 proposal 补拓扑声明」  ← path 是登记簿字段，dev-design 本相位可写
同病：noPath、undeclaredApi（apis 也是登记字段）

C 之后新增的错法：
   errors = N 条 ambiguousOwner、apiFindings 空 ⇒ 只出拓扑段 ⇒ 同样是拓扑指路
```

而 `desktop-archi-gate:63` 的字面要求其实是**按判据类别**分落点（「按报告里出现的判据类别给不同落点」）——是**实现比 spec 保守**，不是 spec 允许含糊。⇒ C 与提示机制的同批修法见 §7。

## 7 · `FixScope`：把「写权矩阵」与「处置提示」钉在同一根轴上

### 7.1 两边现在不一致的三处（实测）

| 维度 | 写权矩阵 `desktop-phase-prompts:95` | 修复提示 `gate:63` / `runner.rs:30` |
|---|---|---|
| 判据句 | 「值能否从代码或磁盘事实读出 ⇒ 登记」 | **无** |
| 拓扑列 | 元素存在 / `kind` / **父子层级** / 关系存在 + 方向 / **`desc` / `summary` / `metadata`** | 「缺元素 / 缺边 / `kind` 错」⇒ 少四项 |
| 登记列 | `path` / `entry` / `relation.apis`（**字段**） | 「entry / path / apis / schema / doc」⇒ 资产混入字段清单、缺生成物 |
| 层级归属 | 拓扑 | 无处安放（`apiNestedCrossCrate` 正是它） |

根因：两边各自**从自己的维度直接跳到「拓扑 / 登记」**——矩阵从字段跳、提示从 kind 跳，中间缺「对象」这一层。

### 7.2 结构：一根轴，一层对象，一个派生

```text
FixScope（封闭九值，进程内，零 serde / 零 specta / 零 bindings）
  Topology: ElementExists · Kind · Hierarchy · Relation · RelationApis
  Registry: Path · Entry · Schema · Doc
        │
        ├─ layer() 唯一派生点（判据句与骨架 archi-knowledge.md:7 同一句）
        │
        ├─ 写权矩阵（prose，不代码化；其两列列名 MUST ⊆ FixScope 名字集）
        │
        └─ 修复提示（FIX_HINT 仍一个常量两行；由 kind → scope → layer 取段）
```

**刻意不收进九值的三个字段**：`desc` / `summary` / `metadata` 是自由文本、当前**零判据**（无任何 kind 因它们产出）。MUST NOT 为「凑齐矩阵」塞进枚举；将来某条判据点名它们时，与「新增 kind ⇒ `match` 编译期红」同批扩。这条要写进 spec 括注，否则读者会以为是漏项。

### 7.3 kind → scope 全表（18 行，每行有 kind 自身 doc 作客观依据）

| `ArchiDriftKind`（7） | scope | `ArchiApiFindingKind`（11） | scope |
|---|---|---|---|
| `undeclaredDependency` | `Relation` | `apiEntryMissing` | `Entry` |
| `unfulfilledDeclaration` | `Relation` | `apiMissing` | `Schema` |
| `unusedDeclaration` | `RelationApis` | `apiUndeclared` | `Schema` |
| `undeclaredApi` | `RelationApis` | `apiSignatureMismatch` | `Schema` |
| `pathNotFound` | `Path` | `apiUnexpected` | `Schema` |
| `noPath` | `Path` | `apiShadowing` | `Schema` |
| **`ambiguousOwner`** | **`Path`** | `apiRefMissing` | `Schema` |
| — | — | `apiNestedCrossCrate` | `Hierarchy` |
| — | — | `apiConstructorDeclared` | `Schema` |
| — | — | `docMissing` | `Doc` |
| — | — | `schemaMissing` | `Schema` |

由 `RelationApis → Registry`、`Hierarchy / Relation / ElementExists / Kind → Topology` 即得两段结论（`ambiguousOwner` 走 `Path → Registry`），**不需要第三段**。

两处判断值得记（都是「按字段归属定档，不按桶」）：

- `unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶但**分属两段**：前者「relation 存在、代码没有」（relation 是拓扑）⇒ 拓扑；后者「`apis` 名字没出现」（`apis` 是登记字段）⇒ 登记。按桶永远分不开。
- `ambiguousOwner → Registry`：重复根的处置就是「改其中一侧的 `path` 声明」，与登记段原文「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」逐字吻合。

### 7.4 形态与线面

```text
crates/core/archi/src/drift/report.rs
  pub enum FixScope { ElementExists, Kind, Hierarchy, Relation, RelationApis,
                      Path, Entry, Schema, Doc }            ← 九值 + ALL + as_str
  impl FixScope { pub fn layer(self) -> FixTarget }
  pub enum FixTarget { Topology, Registry }                 ← 二值 + ALL + as_str
  pub fn drift_fix_scope(kind: ArchiDriftKind) -> FixScope  ← 与 severity / drift_severity 同形
  pub fn api_fix_scope(kind: ArchiApiFindingKind) -> FixScope

crates/infra/archi/src/runner.rs
  const FIX_HINT: &str  ← 仍一个常量两行；括注改为与 FixScope 名字集一致
  fn fix_hint(report)   ← 收集 fix_scope(kind).layer() 集合 → 固定序取段
```

**两者都是进程内派生态**——零 `Serialize`、零 `specta::Type`、零 bindings、零报告 JSON 键（先例：私有 `Principle`、`ArchiApiFinding.tier` 的 `#[serde(skip)]`）。故 `desktop-archi-drift:281` 的「三组封闭词汇」**不改**。

### 7.5 一致性的机械锚（三条测试）

| 位置 | 断言 |
|---|---|
| `drift/report_test.rs` | `FixScope::ALL` 恰九值；`layer()` 五/四分组逐值；`drift_fix_scope` ×7 与 `api_fix_scope` ×11 逐行对表（§7.3 即用例） |
| `infra/archi/runner_test.rs` | `FIX_HINT` 两段括注出现的对象名集合 **==** `FixScope::ALL` 的 `as_str` 集；取段四态——① 只 `pathNotFound` ⇒ 只登记段（**今天会红，缺陷证据**）② 只 `undeclaredDependency` ⇒ 只拓扑段 ③ 只有 `ambiguousOwner` ⇒ 只登记段 ④ 混合 ⇒ 各一次 |
| `infra/agent/src/archi_knowledge_test.rs` | 骨架 `:7` 的字段清单与 `FixScope` 名字集一致（跨 crate 用 `include_str!` 的文本断言，与既有骨架测试同形） |

第 3 条是「两边标准一致」的落锤点：矩阵 prose（`phase-prompts:95`）与骨架 `:7` 已由 `phase-prompts:186` 的 scenario 钉住三份 planner md 的措辞，而 planner md 与骨架共享同一句判据 ⇒ 链成一条（矩阵 → planner md → 骨架 → `FixScope` → `FIX_HINT`），无需把矩阵代码化。

### 7.6 这层抽象的三个新风险

1. **`FixScope` 会被当成「写权矩阵第二副本」**：枚举名与矩阵列几乎同形。防线——`layer()` 只有两值、**零相位名**，spec 明写「本枚举 MUST NOT 表达相位」。
2. **`RelationApis` 与 `Relation` 拆开看着不齐**：前者是 `apis` 字段（登记）、后者是关系存在与方向（拓扑）。同一张 `[[relation]]` 表里两类键分属两层，正是矩阵原样；合并会让 `undeclaredApi` 误判成拓扑。
3. **`apiMissing` / `apiSignatureMismatch` 归 `Schema` 反直觉**：事实在代码里，处置却可能只是补资产。按矩阵的字段判定，契约资产由登记相位写 ⇒ 登记段正确；措辞保留「或补资产」即可，不开第三段。

## 8 · 变更范围

### 8.1 实现文件（9 个；末位是 C 的同批件，可随 §10.2 拆出）

| 文件 | 改动 |
|---|---|
| `crates/core/archi/src/api/paths.rs` | 新增 `pub(crate) fn duplicate_root` + `RootConflict`（归一复用 `normalize_root`） |
| `crates/core/archi/src/api/render.rs` | `workspace_render` 在 `elements_of` 之后、`load_contracts` 之前插闸 |
| `crates/core/archi/src/api/mod.rs` | `ApiError::Element` 的 doc 补「∨ 元素根重复」（**零新变体**） |
| `crates/core/archi/src/drift/report.rs` | `AmbiguousOwner` 的 principle 改 P1；新增 `FixScope` / `FixTarget` / 两个 `*_fix_scope` |
| `crates/core/archi/src/drift/mod.rs` | `:177` findings 走 `push_by_tier`；`ambiguousOwner` 按候选集聚合（§6.3） |
| `crates/core/archi/src/edit/warnings.rs` | `upsert_warnings` 加 `model` 参数 + 第 6 条判据 + 档位分叉注释；文档头「五条」→「六条」 |
| `crates/core/archi/src/edit/mod.rs` | `:466` 调用实参加 `model` |
| `crates/core/archi/src/scan/owner.rs` | `normalize`（`:59`）提 `pub(crate)` |
| `crates/infra/archi/src/runner.rs` | `fix_hint` 取段改为 `fix_scope(kind).layer()`；`FIX_HINT` 括注与 `FixScope` 名字集对齐 |

（表列 9 行；其中 `runner.rs` 属 C 的同批件，若 C 拆出则它随之拆出——见 §10.2。）

### 8.2 测试

| 文件 | 用例 |
|---|---|
| `api/paths_test.rs` | `duplicate_root` 六例：① 两元素同根（FQN 字典序）② 多 path 元素逐条入表 ③ 同元素重复声明同根不报 ④ 空 path（容器）跳过 ⑤ 三写法（`./x/` / `x\` / `x`）归一后同根 ⑥ 非法形态跳过 |
| `api/render_test.rs` | `workspace_render重复元素根即err`（同形于既有「结构诊断非空即 err」）：`Err(ApiError::Element)`、文案含「元素根重复（共」+ 两侧 FQN + path；**零生成物落盘 + 前后字节与 mtime 快照相等** |
| `api/render_test.rs` | 边界：**单元素多 path 不 err**（`Desktop.Shell` 五条形态），确认闸只判跨元素 |
| `drift/report_test.rs` | 分桶：`ambiguousOwner` 进 `errors`、`passed = false`；`FixScope` 全表（§7.3）+ `layer()` 分组 |
| `drift/mod_test.rs` | `ambiguousOwner` 按候选集聚合后条目数（N 文件 → 1 条 + N 个 `occurrences`） |
| `edit/warnings_test.rs` | 第 6 条正 / 反例：命中产一条 `ambiguousOwner` / 无冲突零条 / 非 `path` 改动不诱发 / 多 path 元素自身不误报；**37 处调用点各补 model 实参** |
| `infra/archi/src/runner_test.rs` | 取段四态（§7.5）；`FIX_HINT` 单源锚与有界性断言逐字保留 |
| `infra/agent/src/archi_knowledge_test.rs` | 骨架 `:7` 字段清单 == `FixScope` 名字集 |
| `sdk/archi_tool_test.rs` | `archi_generate` 在重复根模型下 `is_error` 且零写盘、`written` 键缺席（不是空数组） |

### 8.3 spec delta（7 本 + 1 可选）

| spec | 改动要点 |
|---|---|
| `desktop-archi-api` | `:203`「`entry` 四条判据」旁新增「元素根唯一」；`workspace_render` 的 fail-closed 从「来自 `elements_of`」→ 两处；`paths.rs` 增量按 `is_rust_keyword` 先例登记为 `pub(crate)`、不计入公共 API |
| `desktop-archi-drift` | `:37` 归属条款（歧义记 warning → 恒 `errors`）、`:80` scenario 反转、`:102-130` 漂移表（`:111` 的 P2 行改 P1）、判据表旁加「处置层派生单点」一句；`FixScope` / `FixTarget` 登记为**进程内派生态**（与 `tier` 同类，不进线面） |
| `desktop-archi-gate` | `:63` 重写：两句保留，但「按报告里出现的判据类别」落实为**封闭九值 `FixScope` + 完备性对拍 + 派生单点在 `drift/report.rs`**；「零类别词表」字样改写；scenario 补「只含 `pathNotFound` ⇒ 只出登记段」与「只有 `ambiguousOwner` ⇒ 只出登记段」两例；`:5` 的「两个挂载点」顺手改为四处 |
| `desktop-archi-model` | 写面「五条」→ 六条：标题（`:558`）/ 表格 / `:572` 零成本括注 / `:574` 两侧独立产出 / `:576`「五条逐条可绿」scenario 加重复根一例 / `:586` 降噪 scenario 加「只改 summary 不复查既有冲突」；`:591`「判据面零变化」零改动；**顺手修 `:571`**（`severity()` 已删除） |
| `desktop-archi-agent` | `archi_element` 响应 `warnings[]` 语义（多一条判据）；`archi_generate` 的「坏模型 → `is_error`」一支点名「元素根重复」（落点 `:190` / `:89-92`）+ scenario 加一例（含 §1.4 的「双双失明」症状，值得留一例戒） |
| `desktop-change-orchestration` | ApiGenerate 失败成因「契约过不了写闸或 IO 失败」→「∨ 元素根重复」（落点 `:1162-1176`） |
| `desktop-phase-prompts` | 矩阵段（`:95`）加交叉引用：**处置分界与提示分界共用同一句判据与同一份对象清单**（`FixScope`）；矩阵列名 MUST ⊆ `FixScope` 名字集；`desc` / `summary` / `metadata` 标为「零判据对象，不入枚举」 |
| （可选）`desktop-archi-file-tree` | `:65` / `:116` 的「同长不同前缀」校正为「跨候选不同量纲等长」——**半数作废**：`:65` 已含「同一归一路径被多元素声明」，只剩措辞缺陷待校 |
| （不在本变更）`desktop-archi-contract-panel` | 若坚持在 `artifact_check` 的 Err 面加一句，落点是 `:289`；但 Err 面已由 `api` 管，**建议不动** |

## 9 · 零变化面（同批断言，不是省略）

| 断言 | 实测 |
|---|---|
| `DiagnosticKind` 仍**九值** | ✅ `dto.rs:160` `ALL: [DiagnosticKind; 9]` |
| `ArchiDriftKind` 仍**七值**（本变更零 delta） | ✅ `report.rs:119` `ALL: [ArchiDriftKind; 7]` |
| `ArchiApiFindingKind` 仍**十一值** | ✅ `ALL: [...; 11]` |
| `ApiError` 仍**三值** | ✅ `api/mod.rs:58` |
| `Owner::Ambiguous` / `FileTreeMark::ambiguous` 逐字保留 | ✅ `scan/owner.rs:33`、`dto.rs:246`；`tree.rs:131` 两条来源同走一分支 |
| `FixScope` / `FixTarget` 不出线 | 进程内派生态：零 serde / 零 specta / 零 bindings / 零报告键 |
| 本仓架构模型 | 零元素 / 零关系改动（54 / 127 不动）；52 条 path 零改 |
| DTO / `src/types/generated/**` | 零改动 ⇒ **不需要 `bindings:export`** |
| `packages/desktop/package.json` | patch +1；`src-tauri/Cargo.toml` 不动 |

## 10 · 实施顺序

### 10.1 一条交付（C 含在内）

```text
1  api/paths.rs        duplicate_root + 六例单测           （纯函数，零依赖）
2  api/render.rs       前置闸 + render_test                （D 到位）
3  drift/report.rs     AmbiguousOwner 的 principle P2→P1
                       FixScope / FixTarget / 两个 *_fix_scope
4  drift/mod.rs        findings 走 push_by_tier + 按候选集聚合   （C 到位）
5  scan/owner.rs       normalize 提 pub(crate)
6  edit/warnings.rs    加 model 参数 + 第 6 条 + 档位分叉注释    （B 到位）
7  edit/mod.rs         :466 实参 + 37 处调用点补 model
8  infra/archi/runner  fix_hint 换判据 + FIX_HINT 括注对齐      （§7 到位）
9  spec delta 七本（+ 可选的 file-tree 措辞）
10 package.json patch；bindings 零变化
```

顺序的两条约束：① 第 3 步必须早于第 8 步（`fix_hint` 要消费 `FixScope`）；② 第 6 步必须晚于第 3 步（写面的档位注释要引用新的分叉事实）。

### 10.2 若要拆成两条变更

`FixScope` 与 `fix_hint` 的缺陷**与元素根无关**（§6.4：`pathNotFound` / `noPath` / `undeclaredApi` 今天就给错指路）⇒ 可作为独立的「处置指路」修复先行交付：

```text
变更 A（处置指路）  report.rs 的 FixScope/FixTarget + runner 取段 + gate:63 重写
                    其中 `ambiguousOwner → Registry` 这一行**不依赖 C**，先落也无害
变更 B（元素根唯一） paths/render/warnings/drift 四处 + 其余 spec
```

代价：`gate` 与 `drift` 两本 spec 会被两条变更各改一次；收益：A 的回归用例（`pathNotFound`-only ⇒ 只登记段）能立刻证明缺陷存在，不必等元素根实现。

## 11 · 风险与取舍

| 风险 | 处置 |
|---|---|
| `archi_api check` 在重复根模型下整体 `Err`，implementation / code-review 相位无写权只能停 | 接受。spec 写清「Err 的处置是转告用户 / backtrack 到契约写权相位」；且 D 在 dev-design / code-analyze 已先拦一次，走到 implement 时重复根应已消失 |
| B 的 warning 在「同元素重复声明同一条 `path`」上不报 | 有意。`OwnerIndex` 按 FQN 去重 ⇒ 不产歧义，报它零收益 |
| D 拦「同 path 但两元素声明不同 `entry`」（归属坏、生成面侥幸能跑）是否过严 | 不过严。归属坏了 design / test-design 就判不出模块，该拦 |
| 手改模型（`write` / `edit` 改 `graph/model/*.toml`）绕开 B | 接受。手改后的机械可见点是 D（下一次 ApiGenerate）与 C（下一次门禁） |
| 架构页会话（`source = "archi"`）不跑相位步 | 靠 `archi_generate` 工具侧的 D 捕获 |
| C 升档后 N 条 errors 冲爆反馈文本 | §6.3 聚合成一条；`clip` 兜底 |
| `FixScope` 变成写权矩阵的第二副本 | `layer()` 零相位名 + spec 明文禁令（§7.6） |
| 读者把「登记段」读成「只需改文档」 | 登记段原文已含「或补资产」；不开第三段 |
| 存量红 | 本仓 0 例重复 path、0 例成因 2 ⇒ 零存量红（§1.2） |

### 11.1 顺带发现的既有 spec-code 漂移（不在本变更必修，但会被评审当反例）

| 位置 | 现状 | 与 HEAD 代码的矛盾 |
|---|---|---|
| `desktop-archi-model:571` | `severity` 取自 `ArchiApiFindingKind::severity()` | 方法已删（现 `drift::report::severity(kind, has_code)`） |
| `desktop-archi-drift:5`（Purpose） | 「两模式观察根 … `observations` 与 `warnings` 分界 … 纳管子集」 | 三项全退役 |
| `desktop-archi-drift:202` | Requirement 标题「全量与增量**两模式**与观察根」 | `ArchiDriftMode` 已删 |
| `desktop-archi-drift:544` | 「`off` 元素覆盖 → unmatched」 | 归属面已不看 `gate` |
| `desktop-archi-gate:5`（Purpose） | 「**两个**挂载点」 | 实为四处（`:56` 自陈「四处挂载」） |
| `desktop-archi-api:1163` | 「`enabled(root, elements)` … `gating_findings`」 | 两者均删 |
| `desktop-archi-contract-panel:338` | 「`artifact_check` 经 `elements_of` 调 `enabled`」 | 现经 `diff::compare → workspace_render → elements_of` |

建议：`model:571` **在本变更内顺手修**（§8.3 已列）；其余六处在 proposal 的「已知存量漂移」段点名不修。

## 12 · 验收方式

判据类改动的证据两层：

1. **静态**：`duplicate_root` 六例 + `workspace_render` Err + 分桶与聚合断言 + warnings 第 6 条四例 + `FixScope` 全表 + 取段四态 + `archi_generate` `is_error`，全部可 `cargo test -p archi` / `-p archi-runtime` / `-p agent-runtime` 机械验证。
2. **演练**（可选、成本高）：构造真含重复根的工作区，跑 `archi_generate` 与一次 ApiGenerate 步，确认 `is_error` 文案与反馈边拉起行为。若不演练，需在 proposal 的「不含」段写明「反馈边拉起行为未做端到端演练，只由 `failed(vec![...])` 分支的单测背书」。

## 13 · 明确不做的事

- 不新增 `DiagnosticKind`（否决结构诊断，§3.1），`DiagnosticKind::ALL` 仍九值。
- 不动 `Owner::Ambiguous` / `FileTreeMark::ambiguous` / `ArchiDriftKind` 词表（成因 2 真实可达，§1.1）。
- 不判前缀嵌套（合法父子）、不判目录与文件主干重叠（成因 2，归归属面不是根唯一面）。
- 不加「前置模型检查步」（§3.2：不需要新步，dev-design / code-analyze 已有 ArchiCheck）。
- 不把 D 落到 `elements_of`（`bootstrap` 会被误伤）或 `render_all`（失去纯函数、白读 schema）。
- 不覆盖手改模型与架构页会话的即时反馈（§11）。
- 不把写权矩阵代码化（§7.5 的链式机械锚已够；矩阵带工具面，代码化会牵动 phase 表与 prompt 生成）。
- 不把 `desc` / `summary` / `metadata` 塞进 `FixScope`（零判据对象，§7.2）。
- 不为反馈文案开第三段（`ambiguousOwner → Path → Registry` 已落对）。

## 14 · 与旧版的差异（作废项索引）

本轮重梳换掉了下列结论；记在这里是为了让后来者知道**为什么现在这么写**，不必重走。

| 旧写法 | 状态 | 现处 |
|---|---|---|
| §2.2「D 不放前置检查步，因为 `gate` 是 ratchet 会误红契约先行态」 | **理由作废**（`pathNotFound` 已 P4 恒 warn、`gate` 零定级消费者、dev-design 已有 ArchiCheck）；结论保留 | §3.2 |
| §3.4「`findings` 按 kind 分流，落点 `drift/mod.rs:172`」 | **落点作废**（改到 `drift_severity` 档位表 + 既有 `push_by_tier`） | §6.1 |
| §3.4「不做 `severity()` 方法，因为三条 kind 的档位是数据决定的」 | **论证作废**（档位已是纯函数 `drift_severity(kind, has_code)`） | §2.1 / §6.1 |
| §3.5「反馈文案按 errors 全为 `ambiguousOwner` 分叉」 | **作废**（取段机制本身有缺陷；落点改为 `FixScope`） | §6.4 / §7 |
| §3.5「省事方案：接受一轮误导」 | **作废**（同一缺陷今天已在 `pathNotFound` / `noPath` / `undeclaredApi` 上发生） | §6.4 |
| §3.4 表格「定级依据 = 元素 `gate`」整列 | **作废** | §2.1 / §6.2 |
| §4.3「`desktop-archi-api-check` 的 `artifact_check` Err 面加一条」 | **投错文件**（该 spec 零 `artifact_check` 命中） | §5.4 |
| §4.3「`desktop-archi-api` 的 fail-closed 来自 `elements_of` → 两处」 | 目标改成 `:203` 的「`entry` 四条判据」旁 | §5.4 |
| §4.3「file-tree 的 `:65` / `:116` 同长不同前缀校正」 | **半数作废**：`:65` 已含「同一归一路径被多元素声明」，只剩措辞缺陷 | §8.3 |
| §4.4「`ArchiDriftKind` 五值 / `ArchiApiFindingKind` 十值」 | **数字过期**（现七值 / 十一值） | §9 |
| §4.4「`Owner::Element { fqn, gate }`」 | **字段已去 `gate`** | §9 |
| §4.4「写面 29 处调用点」 | **实测 37 处** | §4.1 |
| §5 实施顺序 | 重排（`FixScope` 早于 `runner`、写面晚于 `drift`） | §10.1 |
| §6「反馈文本误导一轮」风险行 | 升级为「取段机制缺陷 + N 条爆文本」两条 | §11 |
| §11.6「等 archive-move 落地再动 spec」 | **已落地**（`970d4128`，主库 10 本重写 +785/−534） | 本节上方说明 |

## 15 · 相关文件（行号为 HEAD `970d4128` 实测）

| 文件 | 关键符号 |
|---|---|
| `crates/core/archi/src/api/paths.rs` | `normalize_root:138` / `entry_candidates:416` / `resolve:470` / `duplicate_of:552` / `checked_root:674` / `is_rust_keyword:230` |
| `crates/core/archi/src/api/render.rs` | `workspace_render:15`（唯一批入口） |
| `crates/core/archi/src/api/mod.rs` | `ApiError:58` / `artifact_check:288` / `findings:307` / `load_contracts:344` / `render_all:412` / `bootstrap:615` / `elements_of:940` |
| `crates/core/archi/src/api/diff.rs` | `compare:33`（→ `workspace_render`） |
| `crates/core/archi/src/drift/report.rs` | `ArchiDriftKind:86` / `ALL:119` / `tier:176`（私有） / `severity:191` / `drift_severity:211` / `ArchiApiFinding.tier`（`#[serde(skip)]`） |
| `crates/core/archi/src/drift/mod.rs` | `:177` findings 全量下落到 warnings / `push_by_tier:452` / `derive_status:476` |
| `crates/core/archi/src/drift/fact.rs` | `ElementFacts`（`has_code` 的唯一数据源） |
| `crates/core/archi/src/scan/mod.rs` | `:197` `ambiguousOwner` 逐文件 push |
| `crates/core/archi/src/scan/owner.rs` | `Owner:33` / `normalize:59` / `OwnerIndex::build:70` / `owner_of:101` / `strip_candidates:219` |
| `crates/core/archi/src/edit/warnings.rs` | `upsert_warnings:48` / 本地 `drift_severity:160` / `contract_severity` |
| `crates/core/archi/src/edit/mod.rs` | `plan_element_upsert:423` / `load_model:1543`（`model()` 在 `graph.rs:74`）/ `upsert 调用:466` |
| `crates/core/archi/src/dto.rs` | `DiagnosticKind::ALL:160` / `FileTreeMark:246` / `graph_diagnostics_error:967` / `diagnostics_lines:976` |
| `crates/core/archi/src/tree.rs` | `mark_of`（两条 `ambiguous` 来源同走一分支，`:131` 注释） |
| `crates/infra/archi/src/runner.rs` | `FIX_HINT:30` / `compose_text` / `fix_hint:247` / `append_fix_hint:262` |
| `crates/infra/archi/src/api_artifacts.rs` | `write_artifacts`（写盘单点） |
| `crates/infra/agent/src/sdk/archi_tool.rs` | `archi_generate` → `workspace_render:341` / `artifact_check:202` |
| `crates/infra/agent/src/archi-knowledge.md` | `:7` 拓扑与登记两层（判据句，`include_str!` 编译期嵌入） |
| `openspec/specs/desktop-archi-api/spec.md` | `:21` schema 停摆 / **`:203` entry 四条判据** / `:666` / `:1193` |
| `openspec/specs/desktop-archi-drift/spec.md` | `:37` 归属条款 / `:80` scenario / `:102-130` 定级表（`:111` P2 行） / `:260` / `:281` 三组词汇 / `:702` |
| `openspec/specs/desktop-archi-gate/spec.md` | `:5` Purpose（stale）/ `:45` / `:56` passed / `:57` error 档成员 / `:63` FIX_HINT 两句 |
| `openspec/specs/desktop-archi-model/spec.md` | `:558` 写面五条 / `:571` stale / `:572` / `:574` / `:576` / `:586` |
| `openspec/specs/desktop-phase-prompts/spec.md` | `:95` 字段二分判据句 / `:183-201` handoff scenario / `:186` planner md 措辞锚 |
| `openspec/specs/desktop-archi-agent/spec.md` | `:89-92` 坏模型可辨 / `:190` / `:235` |
| `openspec/specs/desktop-change-orchestration/spec.md` | `:1162-1176` ApiGenerate 步 |
| `openspec/specs/desktop-archi-file-tree/spec.md` | `:65` / `:116` ambiguous 两来源 |
| `openspec/specs/desktop-archi-contract-panel/spec.md` | `:278` / `:289` / `:338`（stale） |

## 16 · 来源

- 从 `module-definition-test-unit-alignment.md` 拆出：该篇 §12（歧义成因）、§13（B + C 裁决）、§14（更早暴露）、§15（D 设计定稿）、§17（B 不需 peers 注入的更正）；§16.3 记录拆成两条变更的理由。
- 本轮重梳依据：`openspec/changes/archive/2026-12-02-archi-assets-phase-responsibility/`（explore / proposal / design / test-design / 10 本 spec delta）与归档提交 `970d4128` 的主库 spec 重写。
