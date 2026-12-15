# 提案: archi-config-ignore-check-scope

> **变更**: archi-config-ignore-check-scope（架构域配置 `ignore` 支持屏蔽元素检查与指定检查项（多个））
> **日期**: 2026-12-15
> **状态**: draft（requirement 轮 · v4 回溯修订：D9 改判「不迁移」——用户裁决本仓 `.dev-team/architecture/config.json` 零改动 + 4 个读本仓根 `resolve_test` 处置入 AC-7；保留 v3 的 `Backend.Shell` 窄例外 AC-9）
> **来源**: 本 change 目录 `explore.md` 全篇（现状速写 / 关键事实 / 四轮决策定案 / 21 值 × 锚点 arity 表 / 抑制生效点 / 下线波及面 / Agent 知识面）。架构盘点经 `archi_resolve` / `archi_search` / `archi_detail` 取模型声明值（55 元素 / 49 带 `path`），锚点映射见「变更范围」。
> **性质**: **看护配置形状换面**——`ignore` 从「元素对豁免、命中即全抑」改成「单元素 / 元素对两级锚点 × 必填非空 `checks` 检查项数组」的按检查项屏蔽；`pathRules` 第三键与行内豁免 `// archi-ignore-next-line:` 下线；报告 `suppressed[]` 按新结构重做、`REPORT_VERSION` 4 → 5；**零新增元素 / 零新增边 / 零新增命令**。

---

## 问题

1. **`ignore` 没有检查项维度**：`drift/config.rs` 的 `IgnoreRule { from, to, reason }` 只比元素对，`ignore_rule(&config, from, to)` 命中即把该元素对的检查**一视同仁**全部抑制——想「只免 `unfulfilledDeclaration`、`undeclaredDependency` 照报」现在做不到。`ArchiDriftKind` 十值里只有 3 值吃 ignore（`undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration`）。
2. **三类「完全没有豁免通道」的检查**：
   - `undeclaredApi` / `globImport` 语义上属元素对检查，却连现有 `(from,to)` 豁免都不吃（在 ignore 查表之前就 push）；
   - `noPath` / `pathNotFound` / `apiWithoutPath` 是**单元素检查**（`④` 段，无 `to`），没有任何豁免通道；
   - 契约判据 `apiFindings`（`ArchiApiFindingKind` 十一值）完全不吃配置——`api::check` 零配置。
3. **`pathRules` 只能按规则名全局关**：`siblingOverlap` / `ancestorContainment` 的唯一开关是 `pathRules.disabled[]`（封闭二值、全局关），不能按元素 / 元素对收窄；与 `ignore` 形成两套豁免写法。
4. **留痕缺检查项维度、锚点形状不兼容单元素**：`ArchiDriftSuppressedEntry { from, to, via, reason, file?, line? }` 没有 `kind` 字段——按检查项屏蔽后 `suppressed[]` 无法表达「免的是哪一种检查」；`to: String` 必填表达不了单元素检查。`via` / `file` / `line` 是内联豁免专属字段（`via = config` 时恒 null）。
5. **两套第二层豁免并存**：内联注释 `// archi-ignore-next-line: <reason>`（扫描期取注释、无法带检查项维度）与配置 `ignore` 语义重叠、概念分裂。

---

## 提案

一句话：**把 `ignore` 改成「单元素 / 元素对两级锚点 × 必填非空 `checks`（封闭 21 值 = 报告两组封闭词之和）」的按检查项屏蔽；`pathRules` 与行内豁免下线；`suppressed[]` 重做为 `{ kind, element?, from?, to?, reason }`，`REPORT_VERSION` 4 → 5；`api::check` 保持零配置，抑制统一在 `drift::check` 装配后、`derive_status` 前过滤。**

### 决策落定（四轮拍板，全部有代码事实支撑）

| # | 议题 | 结论 | 被拒备选与理由 |
|---|---|---|---|
| D1 | 锚点形态 | **两级并存**：能精确到某条关系的检查保持 `from` / `to` 元素对条目；无 `to` 的检查用 `element` 单元素条目。`element` 与 `from` / `to` **互斥**；`{element, from}` 混写、`{from}` 缺 `to`、`{to}` 缺 `from` → `Err` | ① **全量单元素化**（条目只写 `element` + `checks`、取消 `from` / `to`，第二轮定案的早稿）→ 拒：成对检查失去对端维度，条目语义从「该元素对」放大到「该元素对所有目标」（explore 待定 1 点名该放大）；② **`to: Option<String>` 隐式区分形态**（省略 `to` 即单元素）→ 拒：「缺 `to` 的元素对」与「单元素」不可分辨，形态不完整时无法点名报错；③ **锚点放宽到 glob / 任一侧匹配** → 拒：粒度封闭（glob 豁免 = 永久后门，ratchet 语义失效） |
| D2 | `checks` 必填 | 禁止隐式屏蔽全部：**`checks` 必填、非空**（缺 `checks` 或 `[]` → `Err`，不是「全免」） | ① **缺省不写 = 全抑**（explore 方向 A 的缺省语义，旧配置零迁移）→ 拒：隐式全抑复辟「无检查项维度」的旧行为，配置一写即吞掉该锚点全部检查、用户不知道免了什么；② **`checks: []` 放行（视作全抑）**（explore 待定 4）→ 拒：空数组与「没写」语义混淆，无法区分「没配」与「没免任何项」；③ **缺 `checks` 时兜底 `["undeclaredDependency"]`**（保存量兼容）→ 拒：隐式默认仍是隐式屏蔽，且把旧配置无声升格为语义漂移 |
| D3 | 词表 | `checks` 收**全部异常类型** = 漂移 `ArchiDriftKind` 十值 + 契约 `ArchiApiFindingKind` 十一值 = **21 值**（无重名；由两组 `ALL` 拼出，MUST NOT 另造枚举）。未知值 `Err` 并列全合法值；**形态 × checks 不匹配 → `Err`**（并列「本形态可用检查项」）。结构诊断 `DiagnosticKind`（11 值，无元素锚点）**不进词表** | ① **只收现吃 ignore 的 3 值子集**（explore 方向 A 子集案）→ 拒：本变更目标正是给无通道的检查项（元素级三值 / `undeclaredApi` / `globImport` / 契约 11 值）开豁免，收子集则缺口原样保留；② **只收漂移 10 值** → 拒：契约判据（`ArchiApiFindingKind` 11 值）同样是违例面，漏收即漏通道；③ **另造第二份枚举 / 开放值集** → 拒：报告已有两组封闭 `ALL`（单点真值），另造即第二份词表且拼错静默失效；④ **收 `DiagnosticKind`（11 值）**（explore 待定 6）→ 拒：装载期事实、无元素锚点，无法按元素 / 元素对匹配；⑤ **形态 × checks 不匹配放行并按锚点匹配**（第三轮剩余分叉 1）→ 拒：`element` 条目写 `undeclaredDependency` 会把豁免扩到 `from == element` 的全部对、pair 条目写 `pathNotFound` 无从匹配；⑥ **未知值静默忽略** → 拒：拼错无声失效（沿用 `parse_path_rules` 封闭词表 `Err` 并列合法值先例） |
| D4 | `pathRules` | **下线**第三键：`siblingOverlap` / `ancestorContainment` 迁到 `ignore` 成对条目的 `checks` 按元素对屏蔽；旧配置写 `pathRules` 即未知键 `Err` | ① **保留 `pathRules.disabled` 全局开关 + `ignore` 按元素收窄**（explore 方向 C）→ 拒：两套豁免写法并存、同一件事两种语法；② **保留 `pathRules` 作为兼容别名 / 迁移期过渡** → 拒：破 `deny_unknown_fields` 严格性，三键旧形状与两键新形状并存；③ **另留「规则名维度全局关」的等价物** → 拒：与按元素粒度、单一 `ignore` 写法相悖（逐对写是接受的代价，见 REMOVED Migration 与风险表） |
| D5 | 行内豁免 | **下线** `// archi-ignore-next-line:`：`INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` 删除；`ArchiSuppressVia` 二值枚举退役；豁免序变「声明 > 配置」 | ① **原样保留**（explore 待定 5）→ 拒：注释无法携 `checks` 维度（与按检查项屏蔽目标冲突），与配置 `ignore` 构成两套第二层豁免、概念分裂；② **给注释升级 checks 语法** → 拒：扫描期注释解析扩面、豁免真值分裂在两处（agent 知识也讲不清）；③ **保留 `via` 字段区分两来源** → 拒：内联下线后 `via` 恒 `config`、`file` / `line` 是内联专属，三字段全是死重量 |
| D6 | `suppressed[]` 终形 | `{ kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }`；`kind` 为开放值集 String（21 值线格式词，`ResolveElement.kind` 先例）；锚点恰一种形态（元素级 `element` 有值、对级 `from`+`to` 有值）；`via` / `file` / `line` 删除；`REPORT_VERSION` **4 → 5** | ① **单元素锚点塞进 `from`**（`from = element`、`to = null`，第三轮剩余分叉 2）→ 拒：`from` 语义是「引入方 / 定级依据侧」，元素自查类检查塞进去让审计读不出锚点形态；② **`kind` 用新增联合类型枚举**（分叉 3）→ 拒：21 值跨两组前缀、无 untagged 先例，specta 出线会多造一份 DTO 枚举；取 `String` 开放值集（`ResolveElement.kind` 先例，词表文档化）；③ **`version` 留 4（按 additive 字段处理）** → 拒：本批「−3 字段 +3 字段」是字段面删改 + 报告语义变化（kind 维度、锚点双形态），须显式兼容说明；④ **锚点不约束（允许两侧同有 / 同无）** → 拒：两形态互斥是真值，构造点保证恰一种（struct 字段松与 `ArchiDriftEntry` 同风格）；⑤ **旧字段 Option 化保留（`via?` / `file?` / `line?`）** → 拒：永久死字段（`via` 恒 config、`file` / `line` 恒 null） |
| D7 | 前端 | 显示 `kind` 清单替代 `via`；`exempt` 边标记看**所有** `suppressed` 条目（不按 `kind` 过滤；成对锚点条目按 `(from, to)` 置边 `exempt`，单元素条目不命中任何边、自然跳过） | ① **`exempt` 边标记按 `kind` 过滤**（第三轮剩余分叉 4）→ 拒：「被任一检查项豁免」已足以把边置 `exempt`，按 kind 过滤会让有豁免的边看起来未豁免（误导）；② **沿用 `via` 文案 / 文案写「未知来源」** → 拒：`via` 字段已删，新形唯一可呈现的抑制身份是 `kind`；③ **为单元素锚点新建画布呈现通道（节点标记复活）** → 拒：与 `desktop-archi-canvas`「节点标记不呈现」定案冲突，元素级条目只在 `suppressed[]` 与 agent 视图可查；④ **`relation-info` 空态③只显 `reason` 不显 kind** → 拒：审计不出「免了哪种检查」，留痕本意落空 |
| D8 | 匹配侧 | 单元素条目只认 `element`（不做任一侧模糊匹配）；`from` + `to` 语义保持现状（`from` = 引入方 / 定级依据侧，`to` = 被引入方 / 目标侧；`siblingOverlap` 的 `from` / `to` 取模型声明序的左 / 右） | ① **单元素条目任一侧命中（`element == from ∨ element == to`）**（explore 待定 2）→ 拒：把豁免模糊扩到所有相邻对、豁免面失控，且与 `from` = 引入方 / 定级依据侧的既有语义冲突；② **`siblingOverlap` 对称匹配（无视声明序）** → 拒：同一 kind 出现两套匹配规则；写反不命中的代价由「对照报告条目抄写」缓解（已入风险表）；③ **放宽 `element` 条目命中成对检查** → 拒：同 D3 拒案 ⑤（arity 不匹配必须 `Err`） |
| D9 | 存量配置迁移（v4 回溯改判 · 用户裁决） | **不迁移**：本仓 `.dev-team/architecture/config.json` 在本 change **零改动**（保持无 `checks` 旧 pair 形态：`{from: Desktop.Views.Changes.Agent, to: Desktop.Components.Ui, reason}`）；迁移延后至桌面端含新解析器后另办（届时补 `checks: ["unfulfilledDeclaration"]`——该关系已声明、扫描面无该 import，是旧条目实际抑制的检查项，补后语义等价：`suppressed` 一条、`status = warnings` 不翻 `errors`）。新严格解析下读本仓根配置的既有 4 个 `resolve_test` 处置见 AC-7（改读夹具根） | ① **同批迁移**（v3 方案：旧 pair 条目补 `checks: ["unfulfilledDeclaration"]`）→ 拒（**环境约束**）：变更内门禁的旧版桌面端解析器（尚未包含本次变更）读含 `checks` 的新形态配置直接 `unknown field checks, expected one of from, to, reason` 解析失败、门禁无法通过（预期环境约束，非代码缺陷）——迁移延后；② **补 `checks: ["undeclaredDependency"]`**（原稿括注的等价写法）→ 拒：该条目抑制的是 `unfulfilledDeclaration`（关系已声明、扫描面无该 import），补 `undeclaredDependency` 会让该边立刻产出 error 档 `unfulfilledDeclaration`、`status` 从 `warnings` 翻成 `errors`，不是旧语义等价；③ **同批删旧条目** → 拒：抹掉真实豁免意图与审计痕迹，同样令该边报 error 档；④ **同批删模型边** → 拒：改模型越出本 change「零模型 delta」范围，且同样抹掉审计痕迹；⑤ **兼容旧条目（缺 `checks` 按旧语义反译）** → 拒：同 D2 拒案 ③（隐式默认）；⑥ **不迁移且不动 4 个读本仓根的 `resolve_test`（放任其 `Err`）** → 拒：与 AC-7「`cargo test --workspace` 全绿」硬冲突；处置见 AC-7（改读夹具根） |

> 每条决策的被拒备选编号对应 explore 的四轮定案与「待定问题 / 剩余分叉」原文条目；被拒备选与上述结论一一锚定，后续相位不得在不回到本表重开议题的前提下改判。

### 21 值 × 锚点 arity 表

```
单元素锚点（10 值）—— 条目写 element
  漂移 3：pathNotFound / noPath / apiWithoutPath
  契约 7：apiEntryMissing / apiMissing / apiUndeclared / apiUnexpected /
          apiConstructorDeclared / docMissing / schemaMissing
          （锚点只认 finding.element；target 或 null、或为本元素内符号名 / 名字清单，不是元素 FQN，不参与匹配）

元素对锚点（11 值）—— 条目写 from / to
  漂移 7：undeclaredDependency / unfulfilledDeclaration / unusedDeclaration /
          undeclaredApi / globImport / siblingOverlap / ancestorContainment
  契约 4：apiShadowing / apiNestedCrossCrate / apiRefMissing / apiRelationMismatch
          （映射：条目 from = finding.element，条目 to = finding.target）
```

### 线面草案（两键）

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
  "exclude": ["src/legacy/**"]
}
```

- `checks` 必填、非空；未知值 `Err` 并列全合法值（沿用 `parse_path_rules` 的封闭词表错误形态，合法值从 2 个变 21 个）；形态 × checks 不匹配 `Err` 并列「本形态可用检查项」。
- `element` / `from` / `to` 均须模型内元素 FQN（沿用 `known` 校验）；`reason` 必填非空白。
- `deny_unknown_fields` 保留 → 旧配置写 `pathRules` 即 `Err`（未知键）；`CheckConfig` 从三键变两键（`ignore` / `exclude`）。

### 抑制生效点（改后 8 处，全部逐条留痕）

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

- 过滤在 `drift::check` 装配之后、`derive_status` 之前 → **被抑的 error 档不进 `passed` / `status`**（`status == errors ⟺ passed == false` 不变量保持）。
- 被抑条目 MUST NOT 出现在 `errors[]` / `warnings[]` / `model.warnings[]` / `apiFindings[]`，逐条进 `suppressed[]`。
- 「配置了但无违例」的死豁免不报（现状口径逐字不变）。

### `suppressed[]` 终形与版本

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

- 删掉的字段：`via`（内联下线后恒 config）、`file` / `line`（内联专属）→ `ArchiSuppressVia` 枚举退役。
- `REPORT_VERSION` **4 → 5**；余 22 份既有金样（`tests/corpus/drift/expected/*.json`，`inline-suppressed` 摘除后）全量重录（`DESKTOP_GOLDEN_REWRITE=1`）。
- `specta::Type` 出线 ⇒ `bindings.ts` / `bindings.zod.ts` 随动（`ArchiSuppressVia` 消失、`element: ?string` 出现），经 `bindings:export` 再生成、MUST NOT 手改。

### 下线波及面（explore 已盘，摘要）

- `drift/config.rs`：`RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` 全删；`IgnoreRule` 换面。
- `drift/mod.rs`：`path_range_entries` 去 `rules` 参数、恒算两判据并接 checks 过滤；`ignore_rule` 带 `kind`；元素级三值新挂点；`undeclaredApi` / `globImport` 新通道；`api::check` 产出后过滤；第 3 层内联分支整段删。
- `scan/mod.rs`：`INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` / 抽取调用点删除。
- `drift/report.rs`：`ArchiDriftSuppressedEntry` 换面、`ArchiSuppressVia` 删除、`REPORT_VERSION` 5。
- 语料 / 测试面：`config_test.rs` 形状锚（三键 → 两键）与 pathRules 用例；`mod_test.rs`；`report_test.rs`；`fact_test.rs`；`scan/mod_test.rs` 内联用例；`tests/vocabulary_test.rs` 的 `PathRule` / `PathRules` 可命名断言；`infra/archi/src/runner_test.rs:3116` 的 `pathRules.disabled` 夹具；`tests/corpus/drift/inline-suppressed` 摘除 + `config-suppressed` 改新形态 + 金样重录。
- 前端：`architecture-panel.tsx`（`exemptVias: Map<string, 'config' | 'inline'>` → `kind` 清单）、`architecture-dashboard.tsx` / `architecture-node.tsx` / `relation-info.tsx`（联合类型 → kinds；空态③「已豁免（kind 清单）」）、`lib/drift-marks.ts`（迭代全部 `suppressed`）；对应测试与 `src/lib/ipc.test.ts`。
- Agent 面：`sdk/archi_drift_view.rs`（scope 过滤从 `[from,to,file]` 改 `[from,to,element]`）、`archi_drift_view_test.rs`（六字段 → 五键）、`archi-knowledge.md:53`（工具面 `config.json` 句：两键 + `checks` 必填 + 两形态，`pathRules` 整句删）、`archi_knowledge_test.rs`（`知识config三键…` 改两键 + `checks` 必填断言；体量四数重冻）。
- 模型资产（随实现相位同步，**本相位不动**）：`Archi.md`（「豁免三层…行尾内联注释是第三层」「MUST NOT 单边」）、`ArchiRuntime.md:52`（pathRules）、`Views/Architecture.md:128`（`config` / `inline` 来源）、`Archi.schema.json:1289`（`ArchiDriftKind` doc 提 pathRules）——描述旧语义的段落须与实现同批改写（本相位不写 `.schema.json`、不改既有文档）。

**明确不做**（逐条挂决策，并写明备选取舍）：

| # | 明确不做 | 关联决策 | 备选取舍（被拒备选与理由） |
|---|---|---|---|
| N1 | 不改 `api::check`（保持零配置；过滤只在 `drift::check` 装配处） | D3 / 抑制生效点 ⑧ | 备选「`api::check` 接 `&CheckConfig` 自行过滤」→ 拒：`api` 模块零配置是既有面（跨 crate 接口不变），且抑制是报告装配层的事——放在 `drift::check` 装配 `api_findings` 之后、`derive_status` 之前单点过滤，才能同时保证被抑 error 档不进 `passed` / `status`；下沉到 `api::check` 会造出两个过滤点、语义易漂移 |
| N2 | 不收 `DiagnosticKind`（结构诊断 11 值）进 `checks` 词表（无元素锚点） | D3 | 备选「11 值一并纳入，按元素 / 元素对屏蔽结构错」→ 拒：结构诊断是装载期事实、无元素锚点（`model.structuralErrors`），且结构错使结论不通过——能被配置屏蔽等于允许「带病装载 + 静默放行」（explore 待定 6 倾向不收） |
| N3 | 不支持 glob 豁免（粒度仍封闭到元素锚点） | D1 / D8 | 备选「`ignore` 接受 `src/legacy/**` 一类 glob」→ 拒：glob 豁免 = 永久后门、ratchet 语义失效；锚点只留两种元素形态，配套拒绝任一侧模糊匹配（D8 拒案 ①） |
| N4 | 不做「死豁免」检测（配了 `checks` 却无违例不报） | D2（现状口径） | 备选「把未命中的条目产出为 warning / 新 finding」→ 拒：超本变更目标（现状逐字不报）；新增判据会牵动报告词汇组与 `status` 面，记入风险表即可 |
| N5 | 不新增节点标记 / 元素级 suppressed 的画布呈现通道（节点标记不呈现仍成立；元素级条目只在 `suppressed[]` 与 agent 面板可查） | D7 | 备选「复活节点标记承载元素级 suppressed」→ 拒：节点标记不呈现已定（`desktop-archi-canvas`「节点标记不呈现」），画布侧仅在报告的 `suppressed[]` 与 agent 视图可查；要呈现另提 change |
| N6 | 不为「全局关一条范围判据」保留等价物（`pathRules` 下线后只能逐元素对写条目） | D4 | 备选「`ignore` 之外另留规则名维度的全局开关」→ 拒：同 D4 拒案 ①/③（双语法并存）；逐对写的代价记入风险表与 REMOVED Migration |
| N7 | 不新增元素 / 边 / IPC 命令 / DTO 类型 | 范围面（D6） | 备选「为 `suppressed` 新形新增 `ArchiSuppressedKind` 等专用 DTO / 新命令」→ 拒：`suppressed` 经既有报告 DTO 换面出线（`specta::Type` + `bindings:export` 随动）、零新命令零新类型；21 值词表是两组既有 `ALL` 之并，不另立 enum（D6 拒案 ②） |
| N8 | 不为 `apiRefMissing` 的「模型里没有该元素」子形态放宽 `to` 的 FQN 校验（该子形态无配置豁免通道） | D1 / D3 | 备选「`to` 放宽为非 FQN 字符串，容纳 `$ref` 解出的缺失目标名」→ 拒：`to` 的 `known` 校验是 D1 / D3 的 FQN 严格性（防拼错与 glob 后门）；该子形态的修复动作本就是改 `$ref` 或把目标元素补进模型，`ignore` 不应掩盖它；spec 已写明该边界 |
| N9 | 不在本 change 迁移本仓 `.dev-team/architecture/config.json`（保持无 `checks` 旧 pair 形态；迁移延后至桌面端含新解析器后另办） | D9 | 备选「同批补 `checks: ["unfulfilledDeclaration"]`」→ 拒（**环境约束**）：变更内门禁的旧版桌面端解析器读含 `checks` 的新形态会 `unknown field checks` 解析失败、门禁无法通过；新严格解析下读本仓根配置非法属预期残余（本仓 `archi_check` 暂 `CheckError::Config`），4 个读本仓根的既有 `resolve_test` 处置见 AC-7（改读夹具根） |

---

## 能力

### 新增能力

- 无（全部为既有能力的修订）

### 修改的能力

- **desktop-archi-drift** — MODIFIED「三类漂移与定级只看引入方」（两条范围判据的开关措辞从 `pathRules` 换为 `ignore` 成对条目 `checks` 屏蔽）；MODIFIED「豁免两层与留痕」（重写：第 2 层仅配置忽略规则、内联注释下线；两级锚点并存与 arity 约束；锚点须为模型内元素 FQN（`apiRefMissing` 的非模型目标子形态无配置豁免通道）；`checks` 必填非空 + 21 值封闭词表；八处抑制生效点；`suppressed[]` 新形与 `via` / `file` / `line` 删除；被抑 error 档不进 `passed` / `status`）；MODIFIED「报告结构与 status 五值」（`suppressed` 条目新形、`version` 4 → 5、绑定面后果换面）；MODIFIED「架构域看护配置（豁免与扫描排除）」（两键封闭、`ignore` 双形态互斥、`checks` 必填非空 + 21 值 + arity 匹配、`pathRules` 删除为未知键、缺失即空）；MODIFIED「运行期预算与语料」（语料清单措辞「内联与配置豁免」→「配置按检查项豁免（元素级与成对锚点）」）；REMOVED「`path` 范围治理开关」（Reason + Migration）。
- **desktop-archi-agent** — MODIFIED「archi_check 只读工具的判定契约」（`suppressed` 必留痕改新形 `kind` / `element?` / `from?` / `to?` / `reason`；响应骨架注释与场景断言随动；错误面文案示例换新形态「缺 `checks` / 混写」）；MODIFIED「架构会话的系统知识注入」（工具面段 `config.json` 句：两键 + `checks` 必填 + 两形态 + `reason` 必填，`pathRules` 零残留；骨架与全文四数按新实测同批重冻）。
- **desktop-archi-canvas** — MODIFIED「漂移标记呈现契约（只认标记，不认判定）」（`suppressed[]` 派生换新形：成对锚点条目按 `(from, to)` 置 `exempt`、不按 `kind` 过滤；单元素锚点条目跳过）；MODIFIED「关系信息面板（RelationInfo）与边点击」（空态③「已豁免」显示 `kind` 清单替代 `via`）。
- **desktop-archi-gate** — MODIFIED「ArchiCheck 步结论语义与反馈边」（`Err` 臂看护配置非法示例从「`pathRules` 非法」换为新 `ignore` 严格性：缺 `checks` / 空 `checks` / 未知检查项 / 形态混写 / 未知键含旧 `pathRules`）。
- **workspace-layout-resolution** — MODIFIED「架构域路径派生（archi_dir 族）」（`archi_config_path` 条目的括注「豁免元素对 / 扫描排除 glob / `pathRules` 开关」改为「`ignore` 按检查项屏蔽 / 扫描排除 glob」；路径派生函数与语义零改动）。

### 规格增量文件

- `openspec/changes/archi-config-ignore-check-scope/specs/desktop-archi-drift/spec.md`
- `openspec/changes/archi-config-ignore-check-scope/specs/desktop-archi-agent/spec.md`
- `openspec/changes/archi-config-ignore-check-scope/specs/desktop-archi-canvas/spec.md`
- `openspec/changes/archi-config-ignore-check-scope/specs/desktop-archi-gate/spec.md`
- `openspec/changes/archi-config-ignore-check-scope/specs/workspace-layout-resolution/spec.md`

---

## 变更范围

### 涉及模块

| 模块 FQN | 处理 | 预期 path（模型声明值） | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 改：`drift/config.rs` 两键 + `ignore` 双形态 + `checks` 必填非空（21 值由两组 `ALL` 拼出）+ `pathRules` 三件套删除；`drift/mod.rs` 八处抑制点（元素级三值新挂点、范围判据迁入 checks、`undeclaredApi` / `globImport` 新建通道、契约 11 值在 `api::check` 装配后按锚点过滤，`api::check` 保持零配置）、`derive_status` 前过滤；`drift/report.rs` `ArchiDriftSuppressedEntry` 换面 + `REPORT_VERSION` 5 + `ArchiSuppressVia` 删除；`scan/mod.rs` 内联豁免（前缀 / 函数 / `DependencyEdge.inline_ignore`）删除；`drift/{config,mod,report,fact}_test.rs`、`scan/mod_test.rs`、`resolve_test.rs`（4 条读本仓根用例改读夹具根，AC-7）、`tests/vocabulary_test.rs`、`tests/corpus/drift/**` 与金样随动 | `./packages/desktop/src-tauri/crates/core/archi/` | 沿用：零新元素、零新边（改动全在既有元素 `path` 内） | 无（既有文档不在本相位更新；描述旧语义的段落随实现相位同步） | 受影响类型：`ArchiDriftSuppressedEntry`（字段面换面）、`ArchiSuppressVia`（删除）、`REPORT_VERSION`（4→5）；`ArchiDriftKind` / `ArchiApiFindingKind` 零变化；**本相位不写 `.schema.json`** |
| `Backend.Infra.ArchiRuntime` | 改（夹具）：`runner_test.rs` 的跨 crate 嵌套夹具由 `pathRules.disabled` 改新形态 `ignore` 成对条目（`checks: ["ancestorContainment"]`）；runner 本体零逻辑改动（`Err` 臂透传不变，`passed` 口径经 `drift::check` 单点传导） | `./packages/desktop/src-tauri/crates/infra/archi/` | 沿用：零新边 | 无（既有文档不在本相位更新） | 无：接口面不受影响（既有 schema 在盘，本相位不写） |
| `Backend.Infra.AgentRuntime` | 改：`sdk/archi_drift_view.rs` 的 `suppressed` 范围过滤改用 `from` / `to` / `element`（`file` 字段已删、三锚点皆 `Option`）；`sdk/archi_drift_view_test.rs` 六字段断言 → 新五键；`archi-knowledge.md` 工具面 `config.json` 句改写（两键 + `checks` 必填 + 两形态 + `reason` 必填，`pathRules` 零残留）并重冻体量；`archi_knowledge_test.rs` 三键断言改两键 + `checks` 必填、四数重冻；`sdk/mount.rs` 描述可顺带补「suppressed 每条带 `kind`」（非必需） | `./packages/desktop/src-tauri/crates/infra/agent/` | 沿用：零新边 | 无（`AgentRuntime.md` 缺盘属既有缺口，不在本相位） | **接口面留白 / 无可用契约**（`AgentRuntime.schema.json` 不在盘，既有 `schemaMissing` 缺口；本相位不写 `.schema.json`） |
| `Desktop.Views.Architecture` | 改：`lib/drift-marks.ts` 迭代全部 `suppressed`（成对锚点条目按 `(from, to)` 置 `exempt`，不按 `kind` 过滤；单元素条目跳过）；`architecture-panel.tsx` 的 `exemptVias: Map<string, 'config' \| 'inline'>` → `kind` 清单（`Map<string, string[]>`，`from`/`to` 缺失的条目跳过）；`architecture-dashboard.tsx` / `architecture-node.tsx` / `relation-info.tsx` 的 `'config' \| 'inline'` 联合类型 → kinds、空态③ 文案改「已豁免（kind 清单）：reason」；对应组件 / lib 单测随动 | `./packages/desktop/src/views/architecture/` | 沿用：零新边 | 无（既有文档不在本相位更新） | 受影响类型：组件内部 props（`exemptVia` → kind 清单，非导出接口面）；`Architecture.schema.json` 在盘，本相位不写 |
| `Desktop.GeneratedBindings` | 改（生成物）：`bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`（`ArchiDriftSuppressedEntry` 新五键、`ArchiSuppressVia` 消失）；MUST NOT 手改 | `./packages/desktop/src/types/generated/` | 沿用：零新边 | 无（`api = none` 元素，无契约资产） | 无：生成物是命令面投影，不是本批接口面 |
| `Desktop` | 改（测试面）：绑定面词汇 / 结构断言随动（`ARCHI_DRIFT_KINDS` 与 suppressed 形状断言）；无产品代码变更 | `./packages/desktop/src/` | 沿用：零新边 | 无（`Desktop.md` 不在盘，既有缺口） | 无（无产品接口变化） |
| `Backend.Shell` | 改（**窄例外**，Q-1 裁决：仅两份测试文件的断言随动）：`src/bindings/mod_test.rs` 的 `DTO_TYPES` 名单删 `"ArchiSuppressVia"` 并下调计数（121 → 120）、`ARCHI_DRIFT_DTO_TYPES` 删 `"ArchiSuppressVia"` 并 `[&str; 12]` → `[&str; 11]`（上方注释旧数同批校正）；`src/commands/change_flow/mod_test.rs` 两处 `report["version"] == 4` 断言 → 5。其余 `Backend.Shell` 文件（命令面 / `all_commands!` 注册表 / `lib.rs` 等）零改动 | `./packages/desktop/src-tauri/src/` | 沿用：零新边 | 无（`Shell.md` / `Shell.schema.json` 缺盘属既有缺口，不在本相位） | 无：`Backend.Shell` 接口面（schema 不在盘，既有缺口）不受本变更影响，本相位不写 `.schema.json` |
| `Backend.Core.Foundation` | 零代码改动（仅规范措辞）：「架构域路径派生（archi_dir 族）」的 `archi_config_path` 括注由「豁免元素对 / 扫描排除 glob / `pathRules` 开关」改为「`ignore` 按检查项屏蔽 / 扫描排除 glob」；路径派生函数与消费者零变化 | `./packages/desktop/src-tauri/crates/core/foundation/` | 沿用：零新边 | 无（既有文档不在本相位更新） | 无：接口面不受影响 |

**关系变更**：无（`from` → `to` 集合逐条沿用；本变更不改任何元素的依赖关系，各模块方向均为依赖方沿用既有边）。

**未归属锚点 / 待定拓扑**：

- `packages/desktop/package.json`（版本号 patch +1，沿 AGENT.md 版本纪律）不落在任何元素 `path` 内（`archi_resolve` 映射 `element = null`，非源码文件）——不属任何模块面，记入风险表；
- `.dev-team/architecture/config.json`（本仓看护配置）不属任何元素 `path`（非源码文件，`archi_resolve` 无主）：按 D9（v4 改判）**不迁移、零改动**——保持无 `checks` 旧 pair 形态（环境约束：变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败；迁移延后另办）；新严格解析下读本仓根配置非法属预期残余（本仓 `archi_check` 暂不可用、出 `CheckError::Config`），既有 4 个读本仓根的 `resolve_test` 处置见 AC-7（改读夹具根，不动本仓配置）；非源码文件，不为它新建元素；
- 其余 explore 锚点（`drift/config.rs` / `drift/mod.rs` / `drift/report.rs` / `scan/mod.rs` / `drift/{config,mod,report,fact}_test.rs` / `tests/vocabulary_test.rs` / `tests/corpus/drift/**` / `infra/archi/src/runner_test.rs` / `infra/agent/src/{archi-knowledge.md,archi_knowledge_test.rs,sdk/archi_drift_view.rs,sdk/archi_drift_view_test.rs}` / `views/architecture/**` / `src/lib/ipc.test.ts` / `src/types/generated/**`）全部落在上表模块的 `path` 内，零新增拓扑、零无人认领的源码锚点。

**待定（design 定稿）**：

- `IgnoreRule` 的 Rust 形状：枚举锚点（`Element(String) | Pair { from, to }`）还是扁平结构 + 互斥校验（线面 `RawIgnoreRule` 的字段形态由后者承载）——两者都满足线面契约，由 design 定稿；
- `suppressed[]` 条目的 `kind` 取值在 Rust 侧用 `String`（本提案 D6 已裁）后的构造点常量 / 类型别名形态；
- 错误文案的最终措辞（并列 21 值的排序与句式、arity 不匹配时「本形态可用检查项」的呈现）；
- `checks` 词表由两组 `ALL` 拼出时的去重 / 顺序实现细节；
- 前端 `kind` 清单的聚合顺序（字典序 vs 报告序）与同一元素对多条 `suppressed` 时的 `reason` 取舍（现行为「后条覆盖」）；
- 4 个既有 `resolve_test`（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）改读夹具根的具体夹具形态——临时根对本仓 `.dev-team/architecture` 语料副本的覆盖面（`graph/model` + 三资产）、`exists` 断言所需源文件在夹具根的同路径建立、以及是否附「本仓根在新解析下 `Err` 点名缺 `checks`」对账断言——归 design / 测试相位定稿（断言面逐条保留、MUST NOT 改本仓配置，见 AC-7）。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Desktop.Views.Changes` | change 详情页复用共享画布组件（`Desktop.Views.Architecture`）；suppressed 形状变化在共享组件内消化，复用方源码零改动 |

> **`Backend.Shell` 已移出本表（Q-1 裁决 · 窄例外）**：`ArchiSuppressVia` 退役与 `REPORT_VERSION` 4 → 5 令 `src/bindings/mod_test.rs`（5 测）与 `src/commands/change_flow/mod_test.rs`（2 测）的既有断言必红，AC-7 要求工作区全绿 ⇒ 为 `Backend.Shell` 开一条**窄例外**：仅允许上述两份测试文件去掉 `"ArchiSuppressVia"` 两处名单项并改计数（`DTO_TYPES` 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`）、两处 `report["version"] == 4` 断言 → 5。`Backend.Shell` 的其余文件（`archi_drift` 等命令面、`all_commands!` 注册表、`lib.rs`）仍属禁止修改面，零改动。

---

## 验收标准

| ID | 变更实现 | 验收条件 |
|----|---------|----------|
| AC-1 | 看护配置两键 + 双形态 | `CheckConfig` 恰两键（`ignore` / `exclude`）；`ignore` 条目两形态互斥（`element` vs `from`+`to`：混写 / 缺 `to` / 缺 `from` 均 `Err`）；`checks` 必填非空（缺 / `[]` 均 `Err`）；未知检查项 `Err` 并列 21 合法值；形态 × checks 不匹配 `Err` 并列「本形态可用检查项」（单元素 10 值 / 成对 11 值）；`element` / `from` / `to` 须模型内 FQN；`reason` 必填非空白；`pathRules` 成未知键 `Err`；缺失即空配置（冷启动零豁免、零报错）；本仓 `.dev-team/architecture/config.json` **零改动**（保持无 `checks` 旧 pair 形态，D9 不迁移；新严格解析下读本仓根配置非法属预期残余，见风险表） |
| AC-2 | 按检查项屏蔽语义 | 只有「锚点命中 ∧ `kind` ∈ `checks`」才抑制；未列检查项照常报出；八处抑制点全部生效（元素级 `noPath` / `apiWithoutPath` / `pathNotFound`；范围判据 `siblingOverlap` / `ancestorContainment` 从 `pathRules` 迁入；`undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration` 带 kind 过滤；`undeclaredApi` / `globImport` 新通道；契约 11 值在 `api::check` 装配后按锚点过滤，`api::check` 源码零 config 读取）；被抑条目不入 `errors` / `warnings` / `model.warnings` / `apiFindings`、逐条入 `suppressed`；过滤在 `derive_status` 前 ⇒ 被抑 error 档不进 `passed` / `status` |
| AC-3 | 内联与 `pathRules` 下线 | `INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` / `ArchiSuppressVia` / `RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` 全仓零命中；`// archi-ignore-next-line:` 形态无抑制效果（按普通注释处理）；`tests/vocabulary_test.rs` 的 `PathRule` / `PathRules` 可命名断言删除 |
| AC-4 | 报告形状与版本 | `REPORT_VERSION` = 5；`ArchiDriftSuppressedEntry` 恰五键 `kind` / `element` / `from` / `to` / `reason`（锚点恰一种形态：`element` 有值或 `from`+`to` 有值，另一形态字段为 null）；零 `via` / `file` / `line`；`config-suppressed` case 改新形态；`inline-suppressed` case 从 `DRIFT_CASES` 摘除并删目录与金样；余 22 份金样 `version` 4 → 5 全量重录（`DESKTOP_GOLDEN_REWRITE=1`） |
| AC-5 | 绑定与前端呈现 | `bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`（`ArchiSuppressVia` 消失、新五键出线），生成物零手改；`drift-marks` 只看成对锚点条目置 `exempt`（不按 `kind` 过滤），单元素条目跳过不崩；`relation-info` 空态③ 显示 `kind` 清单 + `reason`；`architecture-panel` / `dashboard` / `node` 联合类型退役；前端单测与 `src/lib/ipc.test.ts` 随动 |
| AC-6 | Agent 面与知识体量 | `archi_check` 响应 `suppressed` 每条新五键、零 `via` / `file` / `line`；`archi_drift_view` 范围过滤用 `from` / `to` / `element`；`archi-knowledge.md` 工具面 `config.json` 句含两键 + `checks` 必填 + 两形态 + `reason` 必填，`pathRules` 在知识全文零残留；`archi_knowledge_test.rs` 两键 + `checks` 必填断言在场、`pathRules` 逐键断言删；骨架与全文四数按新实测同批重冻（两处精确 `assert_eq!` + 两门限） |
| AC-7 | 语料与门禁回归 | `runner_test.rs` 夹具改新形态 `ignore` 条目（`checks: ["ancestorContainment"]`）；**本仓 `.dev-team/architecture/config.json` 不迁移、零改动**——既有 4 个读本仓根配置的 `resolve_test`（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`；均经 `slice(&repo_root(), …)` → `resolve` → `load_config(本仓根)`）在新严格解析下读缺 `checks` 的旧 pair 条目会 `Err` ⇒ 测试相位将它们**改读夹具根**：临时根承载本仓模型语料副本（`.dev-team/architecture/graph/model` + `models`）并在该根写新形态 `config.json`（两键；成对条目带 `checks: ["unfulfilledDeclaration"]`），四条断言面逐条保留（换根不换断言、不删用例），MUST NOT 用改本仓配置绕过；既有测试夹具 / 源码自证与金样随动（`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 的源码自证与夹具、余 22 份金样 `version` 5 重录）归测试相位执行；`cargo test --workspace` 全绿；前端 `vp test` 全绿；`bindings:export` 后 diff 仅预期变化（`ArchiSuppressVia` 消失 / 新字段 / 必填面），逐项复核 |
| AC-8 | 版本交付（归档时执行） | `packages/desktop/package.json` `version` patch +1（0.7.86 → 0.7.87）；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随；`src-tauri/Cargo.toml` 版本不随动 |
| AC-9 | `Backend.Shell` 窄例外（Q-1 裁决） | 仅两处测试文件改动：`src/bindings/mod_test.rs` 删 `"ArchiSuppressVia"` 两处名单项并改计数（`DTO_TYPES` 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`）、`src/commands/change_flow/mod_test.rs` 两处 `report["version"] == 4` 断言 → 5；`Backend.Shell` 其余文件（`commands/**` 除 `change_flow/mod_test.rs`、`bindings/**` 除 `mod_test.rs`、`lib.rs` 等）零 diff；`all_commands!` 注册表与命令面零变化 |

---

## 风险

| 风险 | 影响 | 概率 | 缓解措施 |
|---|---|---|---|
| **本仓看护配置不迁移（D9 v4 改判 · 用户裁决）**：`.dev-team/architecture/config.json` 在本 change **零改动**（保持无 `checks` 旧 pair 形态） | 新严格解析下读本仓根配置一律 `CheckError::Config`（缺 `checks`）——本仓 `archi_check` / `archi_resolve` / `resolve` / `tree` / `relation` 在新代码下对仓库根不可用，直至补 `checks` 迁移（延后至桌面端含新解析器后另办）；4 个既有 `resolve_test` 读本仓根会 `Err`（与 AC-7「`cargo test --workspace` 全绿」冲突） | **高**（已发生） | AC-1 / AC-7 钉住：本仓配置零改动（不改即变更内门禁的旧版解析器可过——反过来，含 `checks` 新形态会被旧版解析器 `unknown field checks` 拒，这是不迁移的硬约束）；AC-7 处置 4 条 `resolve_test` 改读夹具根（临时根语料副本 + 新形态 `config.json`；随附一条对账可选）；迁移步骤与等价语义（补 `checks: ["unfulfilledDeclaration"]` ⇒ `suppressed` 一条、`status = warnings` 不翻 `errors`）留档本行，供后续 change 照做 |
| **全局关规则能力消失**：`pathRules` 下线后想「一把关掉所有元素的 `siblingOverlap`」只能逐元素对写 `ignore` 条目 | 存量全局关的配置无法一键迁移 | 中 | 按 D4 有意为之；REMOVED「`path` 范围治理开关」的 Migration 写明逐对声明路径；`reason` 必填仍保可审计 |
| **`siblingOverlap` 的声明序**：成对条目按 `(from, to)` 精确匹配，`siblingOverlap` 的 `from` / `to` 取模型声明序的左 / 右——写反不命中 | 用户照元素名字面顺序写条目可能不生效 | 中 | spec 写明「成对条目按 `(from, to)` 精确匹配，`siblingOverlap` 取模型声明序左 / 右」；对照报告条目抄写；不新增「任一侧命中」模糊规则（D8） |
| **单元素锚点条目无画布呈现通道**：节点标记已退役（`desktop-archi-canvas`「节点标记不呈现」）；元素态 `ExemptSection` 只按关系 `reason` 过滤 | 元素级 `suppressed[]` 条目（`noPath` / `pathNotFound` / 契约单元素 7 值）在画布上不可见，只在报告 `suppressed[]` 与 agent 视图可查 | 中 | 按 explore 定案「当前决定只看边」；非阻塞小项记入本表，后续要呈现另提 change |
| **报告字段面 / 绑定面连锁**：`ArchiDriftSuppressedEntry` 形状变化经 `specta::Type` 出线 → `bindings.ts` / `bindings.zod.ts` / 前端断言 / `ipc.test.ts` / agent 视图测试 / 余 22 份金样 / `runner_test` 夹具 / `Backend.Shell` 两份测试断言全部随动 | 漏改任一面即红 | **高**（必然发生） | AC-4 / AC-5 / AC-6 / AC-7 / AC-9 兜底；`bindings:export` 后再生成并复核 diff；golden 走 `DESKTOP_GOLDEN_REWRITE=1` 显式重写 |
| **`Backend.Shell` 窄例外越界**：Q-1 裁决把 `Backend.Shell` 移入「涉及模块」，改动可能扩散到命令面 / 注册表 | 命令面或 `all_commands!` 被动改到，超出裁决授权 | 低 | AC-9 限定仅两份测试文件（`src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs`）且只删名单项 / 改计数 / 改版本断言；其余 `Backend.Shell` 文件零 diff（收口自查逐文件核对） |
| **知识体量冻结**：`archi-knowledge.md` 工具面段改写后，`archi_knowledge_test.rs` 的两处精确 `assert_eq!`（现 8164 / 8353）与两门限（8970 / 9159）必须同批按新实测重冻 | 漏改即测试红；改动句过长则超门限 | 中 | AC-6 明写四数同批更新；改写按 explore 草案保持一句、控制在预算内；超限压缩同段冗余表述（不删七段结构） |
| **既有模块文档 / schema 描述位仍写旧语义**：`Archi.md`（豁免三层 / 内联第三层 / 「MUST NOT 单边」）、`ArchiRuntime.md`（`pathRules`）、`Views/Architecture.md`（`config` / `inline` 来源）、`Archi.schema.json`（`ArchiDriftKind` doc 提 `pathRules`） | 文档与实现不一致，产品面渲染旧口径 | 中 | 本相位不写 `.schema.json`、不改既有文档；随实现相位同批改写（spec 的「报告结构」与「架构域看护配置」已把新口径写死） |
| **「配置了但无违例」的死豁免**：配了 `checks` 却没命中 | 无法审计死条目（现状同样不报） | 低 | 逐字不变（非本变更目标）；记入本表 |
| **词表边界**：`DiagnosticKind`（11 值，模型结构诊断）不进 `checks` 词表 | 若评审要求按元素屏蔽结构诊断，需另裁并扩词表 | 低 | 已裁「不收（无元素锚点）」；spec 写明 21 值 = 两报告词之并 |
| **`apiRefMissing` 的「模型里没有该元素」子形态无配置豁免通道**：其 `target` 由 `$ref` 前缀解出、不是模型内 FQN；成对条目 `to` 须模型内 FQN（`known` 校验）⇒ 该子形态写不出成对条目（配置 `Err`） | 该子形态的 `apiRefMissing`（error 档）无法被 `ignore` 抑制；其余 `apiRefMissing` 形态与另外三个成对契约判据照常可配 | 低 | 按 D1 / D3 的 FQN 严格性保留（不为它放宽 `to` 校验）；修复动作是改 `$ref` 或把目标元素补进模型；spec 已写明该边界；测试夹具屏蔽 `apiRefMissing` 时须用模型内 FQN 的 target |
| **未归属锚点**：`packages/desktop/package.json`（版本号）与 `.dev-team/architecture/config.json` 不在任何元素 `path` 内 | 不属模块面，可能被误判为范围外改动 | 低 | 前者按 AGENT.md 版本纪律归档时 patch +1；后者按 D9（v4 改判）**不迁移、零改动**（环境约束见上）；两者在「未归属锚点」登记，不为它们新建元素 |
| **既有模型缺口**：`Backend.Infra.AgentRuntime` 的 doc / schema / generated 缺盘，`Desktop.Views.Architecture` 的 `entry` 未声明 | 本相位只处理拓扑类欠账，不补这些 | 低 | 本变更零新增拓扑；缺口按 `archi_resolve` 的 `gaps` 原样保留，属 doc / api 相位 |
