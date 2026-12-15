# 架构域配置 ignore 支持屏蔽元素检查与指定检查项（多个）

workflow_type: requirement

## 问题句
`.dev-team/architecture/config.json` 的 `ignore` 目前只有 `(from, to)` 元素对形态、且对同一元素对的多种检查一视同仁；需求方向：让它能**屏蔽元素检查**，并**指定屏蔽哪些检查项（多个）**。

## 现状速写（代码事实）

`drift/config.rs`：`CheckConfig` 三键封闭 → `ignore: Vec<IgnoreRule>` / `exclude: Vec<String>` / `path_rules: PathRules`。

```
config.json 线面
{
  "ignore":  [ { "from": "A.X", "to": "A.Y", "reason": "…" } ],   // 元素对豁免，无检查项维度
  "exclude": [ "src/legacy/**" ],
  "pathRules": { "disabled": [ { "rule": "siblingOverlap", "reason": "…" } ] }  // 只收两值，全局关
}
```

`ignore_rule(&config, from, to)` 是唯一查表点，被 `drift/mod.rs` **三处**调用：

```
判定链（drift/mod.rs::check）                  ignore 是否作用
─────────────────────────────────────────────  ────────────────
④  noPath / apiWithoutPath（元素级）            ✗ 从不查 ignore
④  pathNotFound（元素级，按 path 条）           ✗ 从不查 ignore
④ᵃ siblingOverlap / ancestorContainment        ✗ 只看 pathRules.disabled（全局，按规则名）
②  undeclaredDependency（元素对）              ✓ ignore #1（无 kind 过滤）
①  unfulfilledDeclaration（元素对）            ✓ ignore #2（无 kind 过滤）
①ᵃ undeclaredApi / globImport（元素对）        ✗ 在 ignore 查表之前就 push，连 (from,to) 豁免也不吃
①ᵃ unusedDeclaration（元素对）                 ✓ ignore #3（无 kind 过滤）
apiFindings（ArchiApiFindingKind 十一值）       ✗ api::check 完全不读 config
```

## 关键事实 / 陷阱

- **无检查项维度**：`ignore_rule` 只比 `from`/`to`，命中即把该元素对的检查全抑——想「只免 `unfulfilledDeclaration`、`undeclaredDependency` 照报」现在做不到。
- **十值 `ArchiDriftKind` 中只有 3 值吃 ignore**：`undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration`；`undeclaredApi` / `globImport` 语义上属元素对检查却完全不查 ignore（连现有豁免都不吃）；`noPath` / `pathNotFound` / `apiWithoutPath` 是单元素检查、无任何豁免通道；`siblingOverlap` / `ancestorContainment` 只有全局 `pathRules.disabled`。
- **留痕缺 kind**：`ArchiDriftSuppressedEntry { from, to, via, reason, file?, line? }` 没有 `kind` 字段——按检查项屏蔽后，`suppressed[]` 无法表达「免的是哪一种检查」。（文件头注释 "`via = config` 时 file / line 为 null"，`to` 目前是必填 String，单元素形态还要面对 `to` 类型问题。）
- **形状锚测试会碰**：`config_test.rs::范围开关类型形状锚` 断言源码字面量 `ignore: Vec<RawIgnoreRule>` / `exclude: Vec<String>` / `path_rules: RawPathRules` 与 `deny_unknown_fields`。
- **既有校验先例两块**：`ignore` 走 known-FQN 存在性 + `reason` 必填；`pathRules.disabled` 走封闭词表（用 `ArchiDriftKind::as_str` 拼合法值）+ `reason` 必填，非法值 `Err` 并列全合法值。
- **仓内真实配置**：`.dev-team/architecture/config.json` 现有一条 `{from: Desktop.Views.Changes.Agent, to: Desktop.Components.Ui, reason: …}`（仅测试文件引用）——向后兼容的真实存量。

## 可能的设计方向（供选择）

**A. `ignore` 条目加可选检查项数组**（如 `checks` / `rules`）：
```jsonc
{ "from": "A.X", "to": "A.Y", "checks": ["unfulfilledDeclaration", "unusedDeclaration"], "reason": "…" }
```
- 缺省（不写）＝全部（保持存量配置语义不变）→ `IgnoreRule.checks` 空集合代表「全抑」。
- 词表取值可收「吃 ignore 的 3 值」子集（同 `pathRules.disabled` 的封闭二值先例），也可放全 10 值再按适用性拒绝。

**B. `ignore` 支持单元素形态（屏蔽元素检查）**：
- 例如 `{ "element": "A.X", "checks": ["pathNotFound", "apiWithoutPath"], "reason": "…" }` 或省略 `to` 当单元素。
- 作用面：元素级检查（`noPath` / `pathNotFound` / `apiWithoutPath`）——这些正是当前完全没有豁免通道的三类。
- 问题：`to` 由 `Option<String>` 区分「元素对 vs 单元素」，还是另开 `element` 键？`suppressed[]` 的 `to: String` 必填要不要变？

**C. 把 `pathRules.disabled`「按元素收窄」**：范围判据的全局开关之外，允许按元素/元素对关某条规则。这跟 B 共享「指定屏蔽检查项」的机制，可合并讨论。

## 待定问题（可跟进的线索）

1. 「屏蔽元素检查」指 **单元素**（如 `noPath` / `pathNotFound` / `apiWithoutPath` 这类无 `to` 的条目）还是「屏蔽某元素/元素对上的检查项」？两条路的落点差别在：是否放开 spec 的「**粒度封闭**」纪律（`ignore` 只允许 (元素, 元素) 元素对、MUST NOT glob）。
2. 「指定屏蔽的检查项」词表：全 10 个 `ArchiDriftKind`，还是子集？`undeclaredApi` / `globImport` / `apiFindings` 要不要一并纳入（现在是连旧豁免都不吃的路径，牵一发动多）？
3. `suppressed[]` 留痕要不要加 `kind`（`ArchiDriftSuppressedEntry` derive `specta::Type` → 动 bindings 生成物；报告 `REPORT_VERSION` 现为 4，字段面变化按 spec 要走显式兼容说明）。
4. 既有语义保持：无 `checks` 的旧条目仍全抑？`ignore` 条目校验仍要求 `from`/`to` 在模型内 FQN（单元素形态对应 `element` 也要 FQN 存在性校验）。

## 落点速览（若落地）

| 文件 | 现状 | 会动什么 |
|---|---|---|
| `core/archi/src/drift/config.rs` | `IgnoreRule {from,to,reason}`；`RawIgnoreRule`；`load_config` 校验；`parse_path_rules` 是封闭词表先例 | 新字段 + 校验 + 错误文案 |
| `core/archi/src/drift/mod.rs` | `ignore_rule` 三处查表点；④ 段元素级循环无抑制点；`config_suppressed` | 查表带 kind；给元素级条目加抑制通道 |
| `core/archi/src/drift/report.rs` | `ArchiDriftSuppressedEntry` 无 kind；`REPORT_VERSION = 4` | 若留痕加字段：报告版本 + bindings 生成物 |
| `core/archi/src/drift/config_test.rs` | `范围开关类型形状锚` 断言三键字面量 | 形状锚随动 |
| `core/archi/src/drift/mod_test.rs` + `tests/corpus/drift/**` | 语料金样（`config-suppressed` case 在册） | 新增 case / 金样重录 `DESKTOP_GOLDEN_REWRITE=1` |
| `openspec/specs/desktop-archi-drift/spec.md` | 「豁免两层与留痕」粒度封闭 + 「架构域看护配置」严格性条款 | requirement 改写 |

---

## 决策（用户口径，第二轮定案）

1. **单元素豁免**：`ignore` 条目从 `(from, to)` 元素对改为**单元素**（一个元素 + 一组检查项）。
2. **`checks` 必填**：禁止隐式屏蔽全部规则（不写 checks = 非法，不是「全抑」）。
3. **`checks` 收所有异常类型**：不是只收现役「吃 ignore 的那 3 值」，全词表开放。
4. **下线 `pathRules`**：第三键删除；`siblingOverlap` / `ancestorContainment` 归到 `ignore` 的 checks 里按元素屏蔽。

### 线面草案

```jsonc
{
  "ignore": [
    {
      "element": "App.Billing",
      "checks": ["undeclaredDependency", "unfulfilledDeclaration"],
      "reason": "迁移期临时直连，见 ADR-0007"
    }
  ],
  "exclude": ["src/legacy/**"]
}
```

- `checks` 必填、非空（`[]` → Err）；未知值 → Err 并列全合法值（沿用 `parse_path_rules` 的封闭词表错误形态，只是合法值从 2 个变 21 个）。
- `element` 必填、必须是模型内元素 FQN（沿用 `known` 校验）。
- `reason` 必填非空白（不变）。`deny_unknown_fields` 不变 → 旧配置写 `pathRules` 即 Err（未知键）。
- `IgnoreRule` 形状：`{ element: String, checks: Vec<…>, reason: String }`；`CheckConfig` 从三键变两键。

### 21 值词表 × 锚点映射

「所有异常类型」= 报告两组封闭词汇之和：

```
ArchiDriftKind（10 值，漂移条目）             锚点（条目上的元素位）
──────────────────────────────────────────  ─────────────────────────────
undeclaredDependency                        from（引入方）
pathNotFound                                from（元素自己）
noPath                                      from（元素自己）
undeclaredApi                               from（引入方）  ← 现无 ignore 通道
unfulfilledDeclaration                      from（引入方）
unusedDeclaration                           from（引入方）
siblingOverlap                              from=左 / to=右（模型声明序，对称对）⚠
ancestorContainment                         from=子 / to=祖先
apiWithoutPath                              from（元素自己）  ← 现无 ignore 通道
globImport                                  from（引入方）  ← 现无 ignore 通道

ArchiApiFindingKind（11 值，契约判据）        finding.element / target
──────────────────────────────────────────  ─────────────────────────────
apiEntryMissing / apiMissing /              element（元素自己），target = null
apiUndeclared / apiUnexpected /
apiConstructorDeclared / docMissing /
schemaMissing
apiShadowing / apiNestedCrossCrate          element = 父，target = 子 FQN
apiRefMissing                               element = 引用方，target = 目标 FQN
apiRelationMismatch                         element = relation.from，target = relation.to
```

- 21 值无重名（drift 词 camelCase 与 api 词不重叠）。
- 不收的候选：模型结构诊断 `DiagnosticKind`（11 值，`model.structuralErrors`）——装载期事实、无元素锚点，倾向不可按元素屏蔽。

### 抑制生效点（改后挂点）

```
④  元素级（无 to）          noPath / apiWithoutPath      → model.warnings  ← 新挂点
                            pathNotFound                 → model.warnings + warnings ← 新挂点
④ᵃ 范围判据（pair）         siblingOverlap /             → warnings          ← 从 pathRules 迁到 checks
                            ancestorContainment
②  未声明依赖（pair）        undeclaredDependency         → warnings/errors   ← 已有，加 checks 过滤
①  声明未兑现（pair）        unfulfilledDeclaration       → errors/warnings   ← 已有，加 checks 过滤
①ᵃ 名字两桶（pair）          undeclaredApi / globImport   → warnings          ← 新建通道（现连旧豁免都不吃）
                            unusedDeclaration            → errors/warnings   ← 已有，加 checks 过滤
⑧  契约判据（11 值）         api::check 产出后过滤        → apiFindings       ← 新建通道（现 api::check 不读 config）
```

要点：`api::check` 保持零配置（过滤放在 `drift::check` 装配之后、`derive_status` 之前）→ 被抑的 error 档不再进 `passed`/`status`。

### 下线 `pathRules` 波及面

- `drift/config.rs`：`RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` 全删。
- `drift/mod.rs`：`path_range_entries` 去 `rules` 参数，恒算两判据；改为可被 checks 过滤。
- `drift/config_test.rs`：`范围开关类型形状锚`（三键字面量 → 两键）；`pathRules` 相关 6+ 用例。
- `drift/mod_test.rs`：`open_rules` / `closed` helper + `pathRules` 三组用例（5154+ / 5361+ / 5424+）。
- `tests/vocabulary_test.rs`：`PathRule` / `PathRules` 可命名断言（1038-1085）。
- `crates/infra/archi/src/runner_test.rs:3116`：fixture 里 `pathRules.disabled`。
- `archi-knowledge.md:53` + `archi_knowledge_test.rs:379-391`：「`ignore` / `exclude` / `pathRules`」三键句断言。
- `.dev-team/architecture/models/Backend/Core/Archi.schema.json:1289`（`ArchiDriftKind` doc 提 pathRules）→ 重生成 `lib.i.rs` / `bindings.ts` / zod。
- `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md:52`（提 pathRules）。
- `.dev-team/architecture/models/Backend/Core/Archi.md:123-124`（「粒度只到元素对，MUST NOT 单边」——与新单元素形态冲突，必改）。
- `openspec/specs/desktop-archi-drift/spec.md`：豁免 requirement、看护配置 requirement、范围判据开关 requirement 三处。

### 待定问题

1. **存量元素对配置怎么迁**：`.dev-team/architecture/config.json` 现有一条 pair（`Desktop.Views.Changes.Agent → Desktop.Components.Ui`）。单元素后落成 `{element: "Desktop.Views.Changes.Agent", checks: ["undeclaredDependency"], reason}` → 语义从「该元素对」放大到「该元素对所有目标」。接受吗？
2. **pair 检查的匹配侧**：单元素条目只匹配 `from`（或 finding.element），还是任一侧命中？`siblingOverlap` 的 from/to 由模型声明序决定，写 A 的豁免很可能不命中（若 A 排右）。
3. **`suppressed[]` 留痕**：要加 `kind`（否则审计不出「免了哪种检查」）；`to` 要变 `Option<String>`（元素级检查没有 to）。→ 动 specta/bindings、`REPORT_VERSION` 4→5、前端 `drift-marks.ts` 的 `from->to` key、agent 视图 `archi_drift_view.rs:103` 的 `entry.to.as_str()`、金样重录。还是另有形状？
4. **`checks: []`** 空数组：拒收（倾向）还是放行？
5. **内联豁免** `// archi-ignore-next-line:` 是否原样（只免 `undeclaredDependency`、无 checks 语法）？
6. **结构诊断 `DiagnosticKind`（11 值）** 是否进 checks 词表？（倾向不收：无元素锚点。）
7. **全局关规则能力消失**：`pathRules` 下线后想一把关掉所有元素的 `siblingOverlap` 只能逐元素写 —— 是否有意？

---

## 决策（第三轮定案）

1. **两级锚点形态并存**：能精确到某条关系的检查保持 `from` / `to` 元素对条目；无 `to` 的检查用 `element` 单元素条目。
2. **单元素只认 `element`**（不做任一侧模糊匹配）；`from` + `to` 语义保持现状（`from` = 引入方 / 定级依据侧，`to` = 被引入方 / 目标侧）。
3. **`suppressed[]` 按新结构重做**（加检查项维度 + 锚点形状适配）。
4. **`checks: []` 空数组拒收**；**内联注释 `// archi-ignore-next-line:` 下线**；`pathRules` 下线确认。

### 最终线面草案（两键）

```jsonc
{
  "ignore": [
    // 元素对条目（成对检查）
    { "from": "App.Billing", "to": "App.Auth",
      "checks": ["unfulfilledDeclaration", "unusedDeclaration"],
      "reason": "迁移期临时直连，见 ADR-0007" },
    // 单元素条目（无 to 的检查）
    { "element": "App.Billing",
      "checks": ["pathNotFound", "noPath"],
      "reason": "存量：path 待补" }
  ],
  "exclude": ["openspec/**"]
}
```

- 形态判据：`element` 与 `from` / `to` **互斥**；`{element, from}` 混写、`{from}` 缺 `to`、`{to}` 缺 `from` → `Err`（形态不完整）。
- `checks` 必填、非空（`[]` → `Err`）、封闭 21 值（未知值 `Err` 并列全合法值或按形态并列可选项）。
- `element` / `from` / `to` 均须模型内 FQN（沿用 `known` 校验）；`reason` 必填非空白；`deny_unknown_fields` 保留 → 旧配 `pathRules` 即 `Err`。
- `IgnoreRule` 从 `{from, to, reason}` 变为形如 `{ anchor: Element | Pair, checks: Vec<Kind>, reason }`（Rust 侧可用 enum 或扁平结构 + 互斥校验）。

### 21 值 × 锚点 arity 表（10 单 + 11 对）

```
单元素锚点（10）—— 条目写 element
  漂移 3：pathNotFound / noPath / apiWithoutPath
  契约 7：apiEntryMissing / apiMissing / apiUndeclared / apiUnexpected /
          apiConstructorDeclared / docMissing / schemaMissing        （finding.element 有、target = null）

元素对锚点（11）—— 条目写 from / to
  漂移 7：undeclaredDependency / unfulfilledDeclaration / unusedDeclaration /
          undeclaredApi / globImport / siblingOverlap / ancestorContainment
  契约 4：apiShadowing / apiNestedCrossCrate / apiRefMissing / apiRelationMismatch
          （映射：条目 from = finding.element，条目 to = finding.target）
```

- 契约 pair 的 from/to 映射：`apiShadowing` / `apiNestedCrossCrate` 的 `element` = 父、`target` = 子；`apiRefMissing` 的 `element` = 引用方、`target` = 目标 FQN；`apiRelationMismatch` 的 `element` = `relation.from`、`target` = `relation.to`。
- 结构诊断 `DiagnosticKind`（11 值，`model.structuralErrors`）无元素锚点 → 不进词表（除非另有裁决）。

### 抑制生效点（改后 8 处）

```
④  元素级（无 to）    noPath / apiWithoutPath   → model.warnings        ← 新挂点（element 条目）
                     pathNotFound              → model.warnings+warnings ← 新挂点（element 条目）
④ᵃ 范围判据（pair）   siblingOverlap /          → warnings              ← 从 pathRules 迁到 checks（pair 条目）
                     ancestorContainment
②  未声明依赖（pair）  undeclaredDependency      → warnings              ← 已有，加 checks 过滤
①  声明未兑现（pair）  unfulfilledDeclaration    → errors/warnings       ← 已有，加 checks 过滤
①ᵃ 名字两桶（pair）    undeclaredApi / globImport → warnings             ← 新建通道（现连旧豁免都不吃）
                     unusedDeclaration         → errors/warnings       ← 已有，加 checks 过滤
⑧  契约判据（11 值）   api::check 产出后过滤      → apiFindings           ← 新建通道（api::check 仍零配置）
```

- 过滤在 `drift::check` 装配之后、`derive_status` 之前 → 被抑的 error 档不进 `passed` / `status`。

### 内联豁免下线波及面

- `scan/mod.rs`：`INLINE_IGNORE_PREFIX` / `inline_ignore()` 函数（312-330）/ `DependencyEdge.inline_ignore` 字段 / 抽取调用点（278）。
- `drift/mod.rs`：第 3 层内联分支（232-243）整段删；豁免序变「声明 > 配置」。
- `report.rs`：`ArchiSuppressVia`（`Config` / `Inline` 二值）与 `suppressed` 的 `via` / `file` / `line` 三字段——内联下线后 `via` 恒 config、`file`/`line` 是内联专属 → 可整组删（`ArchivSuppressVia` 枚举随之退役）。
- 测试面：`scan/mod_test.rs`（inline_ignore 8 个用例 723-820）、`drift/mod_test.rs`（883-953 内联用例）、`drift/fact_test.rs:115`、`drift/report_test.rs`；语料 `inline-suppressed` case 从 `DRIFT_CASES` 摘除 + 删目录与金样。
- 前端：`'config' | 'inline'` 联合在 6 个文件（architecture-panel / architecture-dashboard / architecture-node / relation-info + 各自的 test）与 `lib/ipc.test.ts:1169,1436`、`drift-marks.test.ts:84,318`。
- agent 侧：`archi_drift_view.rs:104` 用 `entry.file` 做 scope 过滤（file 删除后要改写）；`archi-knowledge.md:53` 与 `archi_knowledge_test.rs:379-391` 的「`ignore` / `exclude` / `pathRules`」三键句。
- spec：`desktop-archi-drift` 「豁免两层与留痕」整节（第 2 层含内联、scenario「内联豁免不报且留痕」、语料/预算两处提「内联与配置豁免」）。
- 模型文档：`Archi.md:123-124`（「豁免三层…行尾内联注释是第三层」「MUST NOT 单边」）、`Views/Architecture.md:128`（`config` / `inline` 来源）、`Archi.md` 其余提及。

### suppressed 新形状（草案）

```rust
pub struct ArchiDriftSuppressedEntry {
    pub kind: ???,                 // 21 值词表（跨 ArchiDriftKind / ArchiApiFindingKind）
    pub from: Option<String>,      // pair 条目 → from；element 条目 → element（或另立 element 字段）
    pub to: Option<String>,        // pair 条目 → to；element 条目 → null
    pub reason: String,
    // via / file / line 随内联下线删除
}
```

- `REPORT_VERSION` 4 → 5（字段面增删 + 报告语义变化）。
- 消费面：`drift-marks.ts` 的 `` `${from}->${to}` `` 键（to 可 null）；`architecture-panel.tsx` 的 `exemptVias`；`relation-info.tsx` 的「已豁免（来源）：理由」文案；`archi_drift_view.rs` 的 scope 过滤；全量金样重录。

### 第三轮后的剩余分叉

1. **形态 × checks 不匹配的处置**：pair 条目写 `pathNotFound`（单元素检查）或 element 条目写 `undeclaredDependency`（成对检查）——拒收 `Err`（并列「本形态可用检查项」），还是放行并按锚点匹配（element 条目命中 `from == element` 的成对检查）？
2. **suppressed 锚点字段名**：沿用 `from` / `to`（单元素 → `from: element, to: null`，与 `ArchiDriftEntry` 同形）还是单元素另用 `element` 字段？
3. **suppressed.kind 类型**：`String`（开放值集文档化，有 `ResolveElement.kind` 先例）还是新联合类型（无 untagged 先例）？
4. **前端豁免呈现**：`via` 删除后 relation-info 的「已豁免（来源）：理由」显示什么（`kind` 清单？）；`drift-marks.ts` 的 `exempt` 边标记——只看 pair 条目抑制、还是仍对所有 suppressed 生效？
5. **存量配置迁移**：`.dev-team/architecture/config.json` 的 pair 条目补 `checks: ["undeclaredDependency"]`（旧语义的等价）；且这批旧条目缺 `checks` 将在新校验下 `Err`（**破坏性变更**，需同批改本仓配置）。

---

## 决策（第四轮定案 — 全部拍完）

1. **形态 × checks 不匹配 → `Err`**（并列「本形态可用检查项」）。
2. **`suppressed` 锚点另立字段**：单元素条目用 `element`，`from` / `to` 只属成对条目。
3. **`suppressed.kind` 为 `String`**（开放值集文档化，`ResolveElement.kind` 先例）。
4. **前端**：显示 `kind`；`exempt` 边标记看**所有** `suppressed` 条目（不按 kind 过滤）。
5. **存量破坏性断裂接受**：本仓 `.dev-team/architecture/config.json` **不补** `checks`（同批不动）。

### `suppressed[]` 终形

```rust
pub struct ArchiDriftSuppressedEntry {
    /// 被抑制的检查项（21 值词表线格式词；String / 开放值集）
    pub kind: String,
    /// 单元素锚点（element 条目；与 from / to 互斥）
    pub element: Option<String>,
    /// 成对锚点：from（引入方 / 左侧）
    pub from: Option<String>,
    /// 成对锚点：to（被引入方 / 右侧）
    pub to: Option<String>,
    /// 理由（必填非空白）
    pub reason: String,
}
```

- 删掉的字段：`via`（内联下线后恒 config）、`file` / `line`（内联专属）→ `ArchiSuppressVia` 二值枚举随之退役。
- 约束「恰一种锚点形态」由构造点保证（struct 层面字段松，与 `ArchiDriftEntry` 的 `from/to: Option` 同风格）。
- `REPORT_VERSION` **4 → 5**（两字段删、三字段加）。
- **23 份金样**含 `"version": 4` → 全量重录（`DESKTOP_GOLDEN_REWRITE=1`）；`mod_test.rs` 的 `assert_eq!(report.version, 4)` 面（1612 / 1995 / 2232 / 2275 / 2479 / 2685 / 3013-3026 / 4558）随动。

### 前端（`via` 删 → `kind` 顶位）

- `architecture-panel.tsx:38`：`exemptVias: Map<string, 'config' | 'inline'>` → 存 `kind` 清单（如 `Map<string, string[]>`，迭代全部条目，`from`/`to` 缺失的 element 条目跳过——**无对应边**）。
- `architecture-dashboard.tsx:20/50/75`、`architecture-node.tsx:36`、`relation-info.tsx:17`：联合类型 `'config' | 'inline'` → 改指 kinds。
- `relation-info.tsx:169`：「已豁免（{exemptVia ?? '未知来源'}）：{reason}」→「已豁免（**kind 清单**）：{reason}」。
- `drift-marks.ts:25`：迭代全部 `suppressed`（不过滤 kind）——pair 条目置边 `exempt`，element 条目无边可标自然跳过。
- 测试面：`ipc.test.ts:1169,1436`、`drift-marks.test.ts:84,318-338`、`relation-info.test.tsx:83,336,403`、`architecture-panel.test.tsx:1211`。
- 生成物：`bindings.ts` / `bindings.zod.ts` 重导出（`via` / `ArchiSuppressVia` 消失，`element: ?string` 出现）。

### agent 侧消费面

- `archi_drift_view.rs:97-108`：scope 过滤用 `[entry.from, entry.to, entry.file]` → 改 `[entry.from, entry.to, entry.element]`（`file` 删除、`to` 变 `Option` → `as_deref()`）。

### 断裂后果（明确记录）

- 本仓 `.dev-team/architecture/config.json` 现有 pair 条目缺 `checks` → 改后本仓 `archi_check` **`CheckError::Config` → 检查不执行、不产出报告**；门禁 runner（`crates/infra/archi/src/runner.rs:88`）`Err(error.message())` → step 失败，直到有人补 `checks`。
- 影响形状锚：`config_test.rs:645` 的 `ignore: Vec<RawIgnoreRule>` 字面量断言、`范围开关类型形状锚`（三键 → 两键）。

### 仍可留意（非阻塞小项）

- element 锚点的 suppressed 条目在画布/元素面板**无呈现通道**（节点标记已退役，`desktop-archi-canvas「节点标记不呈现」`）。元素态 `model-info.tsx::ExemptSection` 只按关系的 `reason` 过滤 —— 是否要扩展为也读 element 锚点 suppressed？（当前决定只看边。）
- 「配置了但无违例」的死豁免（配了 checks 却没命中）——现状同样不报，逐字不变。

---

## Agent 知识面（补漏：方案里原先只点到 2 处，未单列）

「Agent 知识」= `source = "archi"` 会话与 change 三写权相位注入的**同一份 preamble**（`archi_knowledge.rs` 的 `SKELETON = include_str!("archi-knowledge.md")`）。文件 60 行 / 8164 B，**有体量冻结**（骨架 ≤ 8970 B / 全文 ≤ 9159 B，精确断言 8164 / 8353 须同批重冻）。agent 是改 `config.json` 的人（架构目录内，`write` / `edit` 可写）——新形状必须在知识里讲清。

| 位置 | 现状 | 改什么 |
|---|---|---|
| `crates/infra/agent/src/archi-knowledge.md:53`（「工具面」小节末句） | `` `config.json` 管 `ignore` / `exclude` / `pathRules`（最后一个按规则名关闭范围判据，值仍是「声明写得不够严」的提示，不是放行） `` | 改写：两键 + `checks` 必填（缺即非法）+ 两形态（`element` ／ `from`+`to`）+ `reason` 必填；`pathRules` 整句删（全仓零 `pathRules`）；**内联豁免本就不在知识里**（知识面零「archi-ignore-next-line」） |
| `crates/infra/agent/src/archi_knowledge_test.rs:379-391`（`知识config三键且索引与入口三态链零命中`） | 断言 `` `ignore` / `exclude` / `pathRules` `` 同句 + 三键逐键在场（`pathRules` 在内） | 改「两键同句」+ `checks` 必填断言；三键 `pathRules` 断言删 |
| `crates/infra/agent/src/archi_knowledge_test.rs:182-205` / `783-808`（体量冻结） | 精确断言骨架 8164 B / 全文 8353 B，门限 8970 / 9159 | 改写后**重冻**（重算字节，改精确值；门限内即可） |
| `crates/infra/agent/src/sdk/mount.rs:444`（`archi_check_definition` 描述） | 「modelWarnings 含 noPath / pathNotFound / apiWithoutPath；suppressed 给被压制的问题与理由（豁免不等于不存在）」 | 形状不点名，仍成立；可顺带补「每条带 `kind`」（可选） |
| `crates/infra/agent/src/sdk/archi_drift_view.rs:97-108` | scope 过滤用 `entry.file` 与 `entry.to.as_str()` | 改 `[entry.from, entry.to, entry.element]`（`file` 删、三锚点皆 `Option`） |
| `crates/infra/agent/src/sdk/archi_drift_view_test.rs:313-378`（`逐条给原因且抑制面带六字段`） | 断言 suppressed 六字段 `from/to/via/reason/file/line` + `via == "config"` | 改新五字段 `kind/element/from/to/reason` |
| `crates/infra/agent/src/sdk/archi_tool_test.rs:4241` | 键集含 `suppressed`（键名本身） | 零改动 |
| `openspec/specs/desktop-archi-agent/spec.md:396` | `` `suppressed` 必留痕：每一项 SHALL 含 `from` / `to` / `via`（`config` \| `inline`）/ `reason` / `file` / `line` `` | 改写为新形状（`kind` / `element?` / `from?` / `to?` / `reason`） |
| `openspec/specs/desktop-archi-agent/spec.md:745`（「架构会话的系统知识注入」· 工具面段） | 「契约资产 `config.json` 管 `ignore` / `exclude` / `pathRules`，非法由 `archi_check` 点名」 | 与骨架同口径改写：两键 + `checks` 必填 + 两形态；`pathRules` 零残留 |
| 同上 · 「体量锚」条款（spec 745 段内） | 「骨架与全文的字节门限 SHALL 按改写后的重测值同批冻结……两处精确 `assert_eq!` 与三处门限文案同批更新」 | 照条款走：改句后重测并同批冻结（骨架 8164 → 新值） |
| `openspec/specs/desktop-archi-agent/spec.md:401` | 错误面文案示例「`ignore` 第 N 条缺 `to`」 | 仍是合法错误文案（pair 形态缺 `to` 照旧 Err），但示例可换更贴切的新形态（缺 `checks` / `element` 与 `from` 混写） |
| `crates/infra/agent/src/config-knowledge.md`（工作区 `.dev-team/config.json` 知识） | 未提架构域配置 | 零改动（确认：grep 零命中 `archi` / `ignore` / `豁免`） |
| `crates/core/workflow/src/prompts/*.md`（角色 prompt） | grep 零命中 `config.json` / `pathRules` / `suppressed` | 零改动 |

**知识句改写草案**（保持一句、控制在预算内）：

> `config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填。

（原文「最后一个按规则名关闭范围判据，值仍是『声明写得不够严』的提示，不是放行」整段删——`pathRules` 已下线。）

**新句要交代的三件事**（避免 agent 犯新错）：① `checks` 必填、不写即配置非法（不是「全免」）；② 两形态互斥（`element` vs `from`+`to`）；③ `pathRules` 与内联注释都不存在了（知识里只要零 `pathRules` 即可；内联注释不在知识里，但 spec 的「豁免两层」要改）。

**自检结论**：原方案在「内联豁免下线波及面」里写了两句（`archi-knowledge.md:53` + `archi_knowledge_test.rs:379-391`），但**没单列 Agent 知识面、没提体量冻结重冻、没列 `desktop-archi-agent` spec 的 suppressed 形状与 `archi_drift_view_test` 六字段断言**。现已补全到上表。
