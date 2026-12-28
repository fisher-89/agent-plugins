# 测试环节 prompt-only 第一批开工单（A1–A5）
workflow_type: requirement

来源：`.dev-team/explores/systematic-testing-insights.md` §2 的 **A1–A5**（ROI 序前五项）。
本文**自足**：每项给出 文件:行 / 改前原文 / 改后文本 / 守卫成本，按此开一个 change 即可。

一句话：**这个测试环节不缺覆盖率，缺的是「预期从哪来」和「写错谁说」** ——
A1–A5 全是 md 文本改写（4 份 prompt + 2 处 spec + 1 行 Rust 常量），**0 条 Rust 守卫必改**。

## 0. 范围

| 做（in scope） | 不做（out of scope，另议） |
| --- | --- |
| A1 用例表加「预期」列 | B1 `skipped` 进结论 · B2 code-review C12（第二批） |
| A2 T3 + T10 边界从协议类型形态取 | C1 实现结构测绘 / CA10 / T15（第三批） |
| A3 test-gen 诚实红灯两句 Rules | D 档（Tracer Bullet / audit 步 / 风险分档 / M4） |
| A4 decision prompt 归因补 F1~F6 | 改 `.dev-team/config.json` 的阈值（否决：降阈值有意图） |
| A5 spec 陈旧数字 + 缺省对齐 + 边界表对齐 | 划掉 `.dev-team/todo.md:13` 的快照行（另议） |

### 一句话摘要（可直接贴进 proposal）

测试环节 prompt-only 第一批（A1–A5）：① test-design 的 `用例` 表加 `预期` 列，test-gen 按 `预期` 断言；
② 边界用例从协议类型形态派生（`Option<bool>` 三态 / `bool` 两态 / `Option<T>` null / enum 每值 + 非法 /
`Vec<T>` 空·单·多 / `Result` 异常），T3 判据写死 + T10 判据随访 + evaluator 授权读协议文件；
③ test-gen 加诚实红灯 Rules（不改断言迁就实现）；④ decision prompt 归因段补「测试代码自身」一格（F1~F6）；
⑤ spec 的阈值陈旧数字改现行值（85/75/80 与 60/60）、边界表对齐。全部为 md 文本改写，0 条 Rust 守卫必改。

## 1. 改动总表（一页看全）

| # | 文件 | 行 | 改什么 |
| --- | --- | --- | --- |
| A1-a | `core/workflow/src/prompts/test-design-planner.md` | 39 | 用例表列加 `预期`；加一句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」 |
| A1-b | `.../prompts/test-design-evaluator.md` | 66（T8-U4） | 列名加 `预期` |
| A1-c | `.../prompts/test-gen-generator.md` | 13 / 25 | 解析 5 列；断言以 `预期` 列为准 |
| A1-d | `.../prompts/test-gen-evaluator.md` | 22 / 49（G3） | 核对增「断言覆盖 `预期` 列」 |
| A1-e | `openspec/specs/desktop-phase-prompts/spec.md` | 392 / 408 / 411 | 四列 → 五列（含 scenario 标题） |
| A2-a | `.../prompts/test-design-evaluator.md` | 44（T3） | 扩写四格 + 边界取协议类型形态 |
| A2-b | `.../prompts/test-design-evaluator.md` | 51（T10） | 增「协议文件原文的类型形态亦各自有边界行」 |
| A2-c | `.../prompts/test-design-evaluator.md` | 12 | 授权句：T14 → **T10 类型形态 + T14** |
| A2-d | `.../prompts/test-design-evaluator.md` | 19 | 过程 3：按 **T10 / T14** 读取协议文件 |
| A3-a | `.../prompts/test-gen-generator.md` | `## Rules` 段（38 行附近） | 加 2 条、松 1 条 |
| A4-a | `core/orchestration/src/protocol/prompt.rs` | 94 行前（test-execution 段末） | 加 F1~F6 归因格 |
| A5-a | `openspec/specs/desktop-test-execution/spec.md` | 300 | 阈值 90/85/90 → 85/75/80 |
| A5-b | `openspec/specs/desktop-mutation-testing/spec.md` | 79 / 86-88 | 阈值 80/70 → 60/60（scenario 数字随之） |
| A5-c | `crates/infra/checks/src/testexec/mod.rs` | 632 | 末位兜底 80/70/75 → 70/60/65（对齐 config 默认） |
| A5-d | 4 份边界表 | 见 §6 A5-d | `number` 补 NaN / ±Infinity / -0；`bool` 补「缺省未传」 |

**全批守卫成本：0 条 Rust 断言必改**（逐条 grep 过，见 §7）；建议同批补 5 条 needle（§7）。

## 2. A1 —— 用例表加「预期」列（真值独立）

**动机**：ST 的 Oracle Problem —— 真值五级 `[tool] > [spec] > [golden] > [prop] > [infer]`，
`[infer]`（读源码推）占比 > 30% 必告警。桌面端 `用例` 表 4 列没有「预期」，test-gen 是 **Low 档**，
只能读源码自己推 ⇒ **`[infer]` 100%**。

### A1-a `test-design-planner.md:39`（改 1 行）

改前：
```
   c. 设计测试用例 → 填 `#### 用例` 表（列：`测试对象 | 路径类型 | 测试条件 | 迭代类型`）：覆盖**契约声明的场景**（每个操作 / 具名类型的接口面描述所述行为）、场景异常与边界，三类齐全；`待测功能` 每个条目（含 class 每个公开方法）至少被一行覆盖。用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述。
```

改后：
```
   c. 设计测试用例 → 填 `#### 用例` 表（列：`测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`）：覆盖**契约声明的场景**（每个操作 / 具名类型的接口面描述所述行为）、场景异常与边界，三类齐全；`待测功能` 每个条目（含 class 每个公开方法）至少被一行覆盖。`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推。用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述。
```

### A1-b `test-design-evaluator.md:66`（T8-U4）

改前：
```
| T8-U4 | `#### 用例`表列名为 `测试对象 | 路径类型 | 测试条件 | 迭代类型` | 无 `测试文件` 列 |
```
改后（列名加 `预期`，其余不动）：
```
| T8-U4 | `#### 用例`表列名为 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` | 无 `测试文件` 列 |
```

### A1-c `test-gen-generator.md:13` 与 `:25`

`13` 改前（节选）：
```
...每个章节的 `用例` 表（列为 `测试对象 | 路径类型 | 测试条件 | 迭代类型`）与 `Mock策略` 表...
```
改后：
```
...每个章节的 `用例` 表（列为 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`）与 `Mock策略` 表...
```

`25` 改前：
```
   - **正向 / 异常 / 边界用例**——依 `用例` 表的 `路径类型` 与 `测试条件` 逐行实现；边界用例另按下方映射系统性推导。
```
改后：
```
   - **正向 / 异常 / 边界用例**——依 `用例` 表的 `路径类型` 与 `测试条件` 逐行实现，断言以 `预期` 列为准；边界用例另按下方映射系统性推导。
```

### A1-d `test-gen-evaluator.md:22` 与 `:49`（G3）

`22` 改前（节选）：
```
逐行检查 `测试对象` / `路径类型` / `测试条件` 是否出现在该测试文件中；
```
改后：
```
逐行检查 `测试对象` / `路径类型` / `测试条件` / `预期` 是否出现在该测试文件中；
```

`49`（G3）改前：
```
| G3 | `单元测试 > 用例` 表格每行已生成对应测试 | 逐行对照 `用例` 表（过滤 `迭代类型 = 废弃`），验证：`测试对象`（describe）已生成、`测试条件`（it）已生成、`路径类型` 分类正确；落点取章节标题右侧，不依赖 `测试文件` 列 |
```
改后：
```
| G3 | `单元测试 > 用例` 表格每行已生成对应测试 | 逐行对照 `用例` 表（过滤 `迭代类型 = 废弃`），验证：`测试对象`（describe）已生成、`测试条件`（it）已生成、`路径类型` 分类正确、断言覆盖 `预期` 列；落点取章节标题右侧，不依赖 `测试文件` 列 |
```

### A1-e spec `desktop-phase-prompts/spec.md` 三处（392 / 408 / 411）

- `:392` 改前：`...（按 `测试对象 | 路径类型 | 测试条件 | 迭代类型` 四列解析，无 `测试文件` 列）...`
  → 改后：`...（按 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` 五列解析，无 `测试文件` 列）...`
- `:408` Scenario 标题：`#### Scenario: 用例表四列与章节右值` → `#### Scenario: 用例表五列与章节右值`
- `:411`：`两者均按四列 `测试对象 | 路径类型 | 测试条件 | 迭代类型` 解析 `用例` 表` → `两者均按五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` 解析 `用例` 表`

**守卫**：`.rs` 零命中 `测试对象` / `路径类型` / `测试条件` / `迭代类型` 四串（grep 过）→ 0 必改。

## 3. A2 —— T3 + T10：边界从协议类型形态取（黑盒反掩盖）

**动机**：ST 认知隔离 —— 「顺着源码只能测出『写了但写错』，永远测不出『需求要校验而源码漏写』」。
三格（**每个非法条件独立成例** / **布尔·可选三态** / **负向零副作用**）+ 它们的真值来源。
协议已换成原生 i 文件（`retire-schema-json-for-native-protocol`）：`Option<bool>` / `x?: boolean` → 三态直接可读；
`bool` / `x: boolean` → 两态；`Option<T>` → null 态；`enum` → 每枚举值 + 非法值；`Vec<T>` → 空/单/多；
`Result<T, E>` → 至少一条异常用例。**数值范围不在协议里**（`minimum/maximum` 实测 0 次）→ 回落 `///` doc / 边界表兜底。

### A2-a `test-design-evaluator.md:44`（T3 整行替换）

改前：
```
| T3 | `单元测试`充分覆盖`异常`和`边界` | 每个测试对象至少有一个异常用例，每个参数根据数据类型选择边界用例（参考下方「参数类型边界映射参考」） |
```
改后（426 字符，竖线 4 个 = 3 列 + 边界；反引号偶数）：
```
| T3 | `单元测试`充分覆盖`异常`和`边界` | 每个测试对象至少有一个异常用例；每个参数按数据类型选择边界用例——有协议文件时，边界取**协议类型形态**：`Option<bool>` / `x?: boolean` → 三态（显式开 / 显式关 / 缺省未传），`bool` / `x: boolean` → 两态（MUST NOT 要求「缺省未传」），`Option<T>` → 补 null 态，`enum` 变体 / 字面量 union → 每枚举值 + 非法值，`Vec<T>` / `T[]` → 空 / 单 / 多，返回 `Result<T, E>` 或抛错签名 → 至少一条异常用例；无协议或无该形态，按下方「参数类型边界映射参考」兜底。**每个非法条件独立成例**（一条用例不得并列两个及以上独立非法条件）；**负向路径**（拒绝 / 无变更 / 空输入）显式断言**零副作用**（零写盘、零计数、零广播、不改脏原对象） |
```

### A2-b `test-design-evaluator.md:51`（T10 整行替换）

改前：
```
| T10 | 契约面覆盖 | 有契约面时，协议的每个 `trait Ops` 方法 / `export declare` 与类型声明都在 `#### 待测功能` 里有条目、在 `#### 用例` 里有用例（判据取引擎的接口面读数，证据给条目与用例行） |
```
改后（330 字符，四条既有 needle 全保留）：
```
| T10 | 契约面覆盖 | 有契约面时，协议的每个 `trait Ops` 方法 / `export declare` 与类型声明都在 `#### 待测功能` 里有条目、在 `#### 用例` 里有用例；协议文件原文的类型形态亦各自有边界行——`Option<bool>` / `x?: boolean` 三态（显式开 / 显式关 / 缺省未传）、`bool` / `x: boolean` 两态、`Option<T>` 可空 null 态、枚举变体每值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、`Result<T, E>` 或抛错签名至少一条异常用例（判据取引擎的接口面读数 + 协议文件原文的类型形态，证据给条目与用例行） |
```

### A2-c `test-design-evaluator.md:12`（授权句）

改前：
```
- 核对架构契约资产是否在盘：读 `design.md` 变更清单中的契约资产；并读取协议文件用于 T14 一致性核对（read / glob，只读；T11 只核存在性与明示的目标声明，T14 核 `design.md` 公共 API / 类型变更与协议文件是否一致）。
```
改后：
```
- 核对架构契约资产是否在盘：读 `design.md` 变更清单中的契约资产；并读取协议文件用于 T10 类型形态与 T14 一致性核对（read / glob，只读；T11 只核存在性与明示的目标声明，T10 核协议类型形态在 `#### 用例` 表有对应边界行，T14 核 `design.md` 公共 API / 类型变更与协议文件是否一致）。
```

### A2-d `test-design-evaluator.md:19`（过程 3）

改前：
```
3. 按 T11 核对契约资产落盘情况与模型声明目标状态（读 design.md 变更清单）；按 T14 读取协议文件，核对 `design.md` 的公共 API / 类型变更是否与之一致。
```
改后：
```
3. 按 T11 核对契约资产落盘情况与模型声明目标状态（读 design.md 变更清单）；按 T10 / T14 读取协议文件，核对 `design.md` 的公共 API / 类型变更是否与之一致，并核 T10 的类型形态边界行。
```

**注意（成对约束）**：T3 与 T10 的类型形态清单必须**同形同序**（改一处跟着改另一处）；
可加同源字面守卫（先例 `OWNERSHIP_CRITERIA` `phase_table_test.rs:4696`）。
**A2-c / A2-d 是同批必改**：evaluator 现在读协议文件的授权只到 T14，不改成 T10 就没有硬对账依据。

**守卫**：0 必改 —— T10 四条既有 needle 在新行里仍全是子串（`协议的每个 \`trait Ops\` 方法 / \`export declare\` 与类型声明` ·
`在 \`#### 待测功能\` 里有条目` · `在 \`#### 用例\` 里有用例` · `判据取引擎的接口面读数`）+ 整串 `| T10 | 契约面覆盖 |` 在；
T3 判据文字 `.rs` 零命中；`:12` / `:19` 授权句 `.rs` 零命中。

## 4. A3 —— test-gen-generator 诚实红灯（两句 Rules + 松一条）

**动机**：ST 铁律 5 / F5 产码缺陷熔断 —— 补测暴露真实产码 Bug 时**保持诚实红灯**，**严禁改断言迁就**；
`js-unit-test` 有等价硬约束，桌面端 test-gen-generator 的 Rules 没有；而 backtrack 白名单里 test-gen 恰好可选
（`backtrack_options` 取 `table[..=idx]`，`phase_table.rs:659-680`）—— **Low 档被回退一次后最容易把红断言改绿**。

### A3-a `test-gen-generator.md` 的 `## Rules` 段

**加 1 条**（新 bullet，放在 Rules 段「只生成 test-design …」那条旁）：

```
- 不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突。
```

**松 1 条**（原句在 `:38`）：

改前：
```
- 只生成 test-design `用例` 表列出的用例；MUST NOT 按源码公开导出补用例。`## 间接覆盖` 表列出的内部文件不生成测试文件。
```
改后：
```
- 只生成 test-design `用例` 表列出的用例；`design.md` 无 `## 实现结构测绘` 节时，可读源码按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例，describe 标题带 `[白盒]`，仍 MUST NOT 按源码公开导出另立用例。`## 间接覆盖` 表列出的内部文件不生成测试文件。
```

> **⚠ 与 C1 的解耦**：C1（实现结构测绘 + 白盒词表）**不在本批**。若照抄「按白盒词表（见 C1）」
> 会指向一个还不存在的词表——上面这版改后文本**不引用 C1**，只提「按 T3 的类型形态」自足。
> 等 C1 落地后，再把「按白盒维度」细化成「按 `## 实现结构测绘` 维度」即可（同一句再改一次）。
> 若不想有悬空引用，也可**只做「诚实红灯」那一条**，把「白盒补用例」整句留到 C1 批次。

**守卫**：0 —— grep `只生成 test-design` 在 `.rs` 零命中。

## 5. A4 —— decision prompt 加 F1~F6 归因格（判红归因）

**动机**：ST 的 **F1~F6 归因序**（F1 编译 → F2 基建 → F3 Arrange / 时序 → **F5 产码违约** → F4 测试期望笔误 → F6 规范存疑）；
关键：**F5 排在 F4 之前**。本仓 `core/orchestration/src/protocol/prompt.rs:66-100` 的「覆盖率不足的归因框架」
**三分支全指上游**（① 用例设计遗漏 → test-design；② 文档落后 → 契约写权相位；③ 接口设计不合理 → 同），
**没有「测试代码自身写错」这一格**。

### A4-a `prompt.rs` 的 `phase_attribution_section` 的 `"test-execution"` 段

插入点：`:94` 的 `MUST NOT 擅自动范围外的代码。"` 之前，`③` 之后（同一字符串字面量内，用 `\n\` 行接续风格）。
**新增文本**（一段，保持 prompt 现有 `\n\` 续行风格）：

```
**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序；F4 测试期望笔误）→ \
再疑**产码违约**（F5）→ 最后是规范存疑（F6）。\n\
F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。
```

**守卫**：0 必改 —— `prompt_test.rs:1591-1601` 的 9 条 needle（`① **用例设计遗漏**`、`回溯 \`test-design\``、
`② **文档落后于代码**`、`③ **模块间依赖 / 接口设计不合理**`、`回溯 **契约写权相位**`、
`test-only 的 \`code-analyze\``、`\`proposal\` 亦可承接`、`\`stop\`，\`reason\` 写清根因 / 影响面 / 建议`、
`\`ask_user_question\``）与 `MUST NOT 擅自动范围外的代码` 都在原处，**没有一条会被删改**；
其它相位的「零注入」断言（`prompt_test.rs:1610-1638`，leak 串 = `用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`）
不受影响（新增文本不含这三串）。
**建议同批 +1 条 needle**：`assert!(prompt.contains("测试代码自身"))` 或 `"F5"`。

## 6. A5 —— spec 陈旧数字 + 缺省对齐 + 边界表对齐（契约修订）

**动机**：`e031df28c875`（2026-11-26 `refactor(desktop): lower test threshold`）把
coverage 90/85/90 → **85/75/80**、mutation 80/70 → **60/60**，**spec 没随动**。
**结论：改 spec，不改 config**（降阈值有意图，且 3 天后 `3350dea7f10f` 才把覆盖采集面收窄到 test-design 模块）。

### A5-a `openspec/specs/desktop-test-execution/spec.md:300`

改前（子串）：
```
阈值保持 lines 90 / branches 85 / functions 90
```
改后：
```
阈值保持 lines 85 / branches 75 / functions 80
```

### A5-b `openspec/specs/desktop-mutation-testing/spec.md`

`:79` 改前（子串）：
```
（`.dev-team/config.json` 既有字段：desktop 80 / src-tauri 70）
```
改后：
```
（`.dev-team/config.json` 既有字段：desktop 60 / src-tauri 60）
```

`:88-89` scenario 改前：
```
- **WHEN** 一次 MutationTest 覆盖 desktop（阈值 80）与 src-tauri（阈值 70）两 suite，得分 82 / 68
- **THEN** 门禁结论 fail（src-tauri 未达标），反馈携未达标 suite 的 score / threshold 与报告路径清单
```
改后（阈值 60/60 下 82/68 会双过 → 换一组「一过一不过」的数）：
```
- **WHEN** 一次 MutationTest 覆盖 desktop（阈值 60）与 src-tauri（阈值 60）两 suite，得分 52 / 68
- **THEN** 门禁结论 fail（desktop 未达标），反馈携未达标 suite 的 score / threshold 与报告路径清单
```

### A5-c `crates/infra/checks/src/testexec/mod.rs:632`（两套缺省对齐；可选）

改前：
```
        .unwrap_or((80.0, 70.0, 75.0));
```
改后（对齐 `core/config` 的 `CoverageThresholds::default()` 70/60/65；`checks::CoverageThresholds` 自身无 `Default`，故写字面量）：
```
        .unwrap_or((70.0, 60.0, 65.0));
```
> 兜底不可达（`suites` 来自 config，正常非空），也没单测依赖它；**嫌麻烦可跳过本条**，只做 A5-a / A5-b。

### A5-d 四份边界表对齐

| 文件 | 行 | 现行 |
| --- | --- | --- |
| `test-design-planner.md` | `62-75`（`### Parameter Type → Edge Case Systematic Mapping`） | `int / number` 0, -1, MAX_INT, None/undefined；`bool` True, False, None |
| `test-design-evaluator.md` | `76-87`（`### 参数类型边界映射参考`） | 同上（与 planner 逐字同表） |
| `test-gen-generator.md` | `47-59`（`### 参数类型 → 边界用例映射`） | 同上 |
| `skills/js-unit-test/references/edge-cases.md` | 映射表 | `number` 0、-1、MAX_SAFE_INTEGER、NaN、Infinity；`boolean` true、false |

**对齐目标**（三份桌面表 + skill 表同口径）：

- `bool` 行三态补齐：`True, False, None（缺省未传）`（或写成 `true / false / 缺省未传`，三份逐字同文）；
- `number` 行补 `NaN`、`±Infinity`、`-0`（desktop 现在拆成 `int/number` 与 `float` 两行、缺 NaN/Inf；
  js-unit-test 有 NaN/Infinity 但缺 `-0` 与「缺省未传」）。

**守卫**：0 —— 表名 / 表头 / 列文字在 `.rs` 零命中（grep 过：`参数类型边界映射参考` / `参数类型 → 边界用例映射` / `Edge Case Systematic`）。

## 7. 同批建议新增的守卫（防回退；可选，但推荐）

全批 0 条必改；下列 needle 是**新增**断言，写在现有测试函数里即可：

```rust
// phase_table_test.rs :4247 `测试设计评估者清单第十项在场且前九项保留` —— needle 数组（:4250-4257）加一条
"协议文件原文的类型形态",

// 同文件：新增 T3 扩写断言（可并入同函数或新增测试）
for needle in ["每个非法条件独立成例", "显式开 / 显式关 / 缺省未传", "零写盘、零计数、零广播"] {
    assert!(text.contains(needle), "T3 扩写缺「{needle}」：{text}");
}

// prompt_test.rs 的 decision prompt 归因段测试（:1591-1601 的 needle 数组）加一条
"测试代码自身",
```

可选（A1 / A3）：
```rust
// test-design-planner / test-gen-generator / test-gen-evaluator 各一句「预期」needle
assert!(prompt_text("test-design-planner").contains("测试条件 | 预期 | 迭代类型"));
assert!(prompt_text("test-gen-generator").contains("不得为了让测试通过而修改断言迁就实现"));
```

## 8. 验证

```bash
cd packages/desktop/src-tauri
cargo test -p workflow -p orchestration                 # A1–A4 的 prompt 面 + phase_table_test + prompt_test
cargo test -p checks -p checks-runtime -p config        # A5-c（若做）
```
静态分析（workspace 配置）：`pnpm run -C ./packages/desktop check`。
版本纪律（AGENT.md）：`packages/desktop/package.json` patch +1。

**预期**：以上 test 全绿、零 diff（0 断言必改）。

## 9. 决策记录（别踩）

| 决策 | 依据 |
| --- | --- |
| **不改 `.dev-team/config.json` 的阈值**（mutation 60 / coverage 85/75/80 不动） | `e031df28c875`（11-26）是有意降阈值；`3350dea7f10f`（11-29）修了「结构性不可达的覆盖采集面」——要抬先有实测 |
| **不动 `.dev-team/todo.md:13` 的快照行** | 那是独立议题（快照测试从未落地），本批不碰 |
| **A3 与 C1 解耦** | A3 的「白盒补用例」句不引用 C1 的白盒词表；C1 落地后再细化 |
| **A2 的 T3 与 T10 必须同批** | T3 设计面、T10 核对面，两份类型形态清单要同形同序；`T3` 措辞变了而 `T10` 不改，evaluator 核的会是另一组形态 |
| **不拆 T15** | 拆新 checklist 行要付 T 项数 14→15 / total 73→74 / `T1–T14`→`T1–T15` 等 ~6 处守卫 |

## 10. 参考锚点（复核过，2026-12-24 之后）

- `test-design-evaluator.md`：`12` / `19` / `44`（T3） / `51`（T10） / `66`（T8-U4） / `76-87`（边界表）
- `test-design-planner.md`：`39` / `46` / `62-75`
- `test-gen-generator.md`：`13` / `25` / `38` / `47-59`
- `test-gen-evaluator.md`：`22` / `49`（G3）
- `prompt.rs:66-100`（归因段）、`prompt_test.rs:1577-1601`（9 needle）、`:1610-1637`（其它相位零注入）
- `phase_table_test.rs:4247-4262`（T10 守卫）、`:3419-3426`（T 14 项）、`:3470`（total 73）、`:4239`（`T1–T14`）、`:3476-3502`（集合相等守卫）、`:4696`（`OWNERSHIP_CRITERIA`）
- `desktop-test-execution/spec.md:300`；`desktop-mutation-testing/spec.md:79` / `:86-88`；`desktop-phase-prompts/spec.md:392` / `:408` / `:411`
- `infra/checks/src/testexec/mod.rs:605-636`（`suite_thresholds`）、`:632`（兜底）；`core/config/src/lib.rs:37-43`（默认 70/60/65）、`:46`（`MUTATION_SCORE_DEFAULT=60`）
- 完整推导与守卫体检：`.dev-team/explores/systematic-testing-insights.md` §2（A1–A5）与 §6
