## MODIFIED Requirements

### Requirement: 测试生成按 test-design 章节落点执行

`test-gen-generator.md` SHALL 以 `test-design.md` 的章节标题 `### <左侧> -> <测试文件>` 的**右侧为唯一测试文件落点**：模块级章节的测试文件与入口同级；章节标题是落点，也是测试文件清单的唯一表达，MUST NOT 按源文件自行拆文件。生成器 SHALL 只生成 `#### 用例` 表列出的用例（按 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` 五列解析，无 `测试文件` 列），读源码只用于实现 / 校验用例（断言以 `预期` 列为准）；唯一例外——`design.md` 无 `## 实现结构测绘` 节时，可读源码按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例，describe 标题带 `[白盒]`；任何情况下 MUST NOT 按源码公开导出枚举另立用例（白盒补用例亦同）；模块级测试只 import 入口公开面，MUST NOT 直接 import 模块内文件；`## 间接覆盖` 表列出的内部文件不生成测试文件。

白盒补用例许可 SHALL 自足：MUST NOT 引用未落地批次（C1）的白盒词表（`白盒词表` 字样在 `test-gen-generator.md` 内零命中），且只以 `design.md` 无 `## 实现结构测绘` 节为前置条件（C1 落地后该条件自动收紧）。同文件过程 3 的「MUST NOT 按源码公开导出枚举或新增 `用例` 表之外的用例」SHALL 同批改为「MUST NOT 按源码公开导出枚举另立用例」——`test-gen-generator.md` 内 MUST NOT 残留「`用例` 表之外的用例」的绝对禁令（过程 3 与 `## Rules` 同口径）。

`test-gen-evaluator.md` 的 Check List SHALL 为 G1–G9：G1 由「源码每个公开方法覆盖」改为「test-design `待测功能` / `用例` 全覆盖」；G2 由「与源码共存同目录」改为「落点等于章节标题右侧，模块级与入口同级，文件级仅降级」；G3 由「`测试文件` 列」改为「章节右侧文件 + 用例行有对应 describe / it + 断言覆盖 `预期` 列」；G9 新增「内部文件零直接测试（不生成测试文件、不被本次新增 / 修改测试文件直接 import）」。G4–G8 逐字保留。

#### Scenario: 模块级章节只生成入口级测试文件

- **WHEN** `test-design.md` 含 `[模块 FQN] -> [入口同级的测试文件]` 章节
- **THEN** generator 只写该右侧文件，不生成模块内源文件旁的测试文件；evaluator G2 判 pass
- **AND** 测试文件只 import 入口公开面；G9 对模块内文件零直接 import 判 pass

#### Scenario: 内部文件不生成测试

- **WHEN** `test-design.md` 的 `## 间接覆盖` 表列出某内部文件
- **THEN** generator 不生成该文件的测试文件，也不把该文件加入 `用例` 表；evaluator G9 判 pass
- **AND** 既有测试文件保留，不因本条被删改

#### Scenario: 用例表五列与章节右值

- **WHEN** 读取 `test-gen-generator.md` / `test-gen-evaluator.md`
- **THEN** 两者均按五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` 解析 `用例` 表，`测试文件` 列零命中；generator 的落点句含 `章节标题` 与 `唯一落点`、断言句含「断言以 `预期` 列为准」，evaluator 的 G2 含 `章节标题右侧` 与 `入口同级`、G3 含「断言覆盖 `预期` 列」

#### Scenario: 白盒补用例以缺 `## 实现结构测绘` 节为条件

- **WHEN** 读 `test-gen-generator.md` 的「只生成 test-design `用例` 表列出的用例」那条 Rule
- **THEN** 该条含「`design.md` 无 `## 实现结构测绘` 节时」这一前置条件、「按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例」、「describe 标题带 `[白盒]`」与「仍 MUST NOT 按源码公开导出另立用例」；`## 间接覆盖` 表列出的内部文件不生成测试文件的禁令逐字保留
- **AND** 同文件过程 3 的同一禁令同为「MUST NOT 按源码公开导出枚举另立用例」，`test-gen-generator.md` 内「`用例` 表之外的用例」绝对禁令零残留（过程 3 与 `## Rules` 同口径）

#### Scenario: 与未落地批次解耦

- **WHEN** 对 `test-gen-generator.md` 做词表检查
- **THEN** 「白盒词表」零命中；白盒补用例句只以 `## 实现结构测绘` 节之有无为条件（C1 落地后该条件自动收紧）

## ADDED Requirements

### Requirement: 用例表的 `预期` 列（真值独立面）

`test-design-planner.md` 的 `#### 用例` 表列 SHALL 为五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`，并 SHALL 含句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」——真值独立（`[spec]` 及以上），MUST NOT 下沉到读实现推。`test-design-evaluator.md` 的 T8-U4 判据 SHALL 以同一五列表头为准（无 `测试文件` 列）。`test-gen-generator.md` SHALL 按同一五列解析 `用例` 表，逐行实现时断言以 `预期` 列为准；`test-gen-evaluator.md` 的逐表对照 SHALL 增 `预期`，G3 SHALL 增「断言覆盖 `预期` 列」。列名在四份 md 内逐字一致（分隔符 ` | `、次序同上），MUST NOT 出现「四列」口径的残留。

#### Scenario: 五列表头在四份 prompt 内一致

- **WHEN** 对 `test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` 做列名字面检查
- **THEN** 四份内「`测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`」逐字在场；旧四列串「`测试对象 | 路径类型 | 测试条件 | 迭代类型`」零命中；「四列」字样四份内零命中
- **AND** `测试文件` 列的禁令（无 `测试文件` 列）逐字仍在

#### Scenario: `预期` 真值来源句在场

- **WHEN** 读 `test-design-planner.md` 的 `#### 用例` 表列定义句
- **THEN** 该节含「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」；用例条件句（用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述）逐字保留

#### Scenario: 判定面随列名同批随动

- **WHEN** 读 `test-design-evaluator.md` 的 T8-U4 与 `test-gen-evaluator.md` 的 G3 / 逐表对照句
- **THEN** T8-U4 的列名为五列；逐表对照句含 `预期`；G3 含「断言覆盖 `预期` 列」
- **AND** `.rs` 语料对四列列名字串零命中 ⇒ 0 条既有 Rust 断言必改

### Requirement: 边界用例由协议类型形态派生（T3 / T10 同形同序）

`test-design-evaluator.md` 的 T3 判断依据 SHALL 扩写为：每个测试对象至少有一个异常用例；每个参数按数据类型选择边界用例——有协议文件时，边界取**协议类型形态**：`Option<bool>` / `x?: boolean` → 三态（显式开 / 显式关 / 缺省未传），`bool` / `x: boolean` → 两态（MUST NOT 要求「缺省未传」），`Option<T>` → 补 null 态，`enum` 变体 / 字面量 union → 每枚举值 + 非法值，`Vec<T>` / `T[]` → 空 / 单 / 多，返回 `Result<T, E>` 或抛错签名 → 至少一条异常用例；无协议或无该形态，按下方「参数类型边界映射参考」兜底。T3 SHALL 另带两格：「**每个非法条件独立成例**（一条用例不得并列两个及以上独立非法条件）」与「**负向路径**（拒绝 / 无变更 / 空输入）显式断言**零副作用**（零写盘、零计数、零广播、不改脏原对象）」。

`test-design-evaluator.md` 的 T10 判断依据 SHALL 增「协议文件原文的类型形态亦各自有边界行」，其形态清单（`Option<bool>` / `x?: boolean` 三态（显式开 / 显式关 / 缺省未传）、`bool` / `x: boolean` 两态、`Option<T>` 可空 null 态、枚举变体每值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、`Result<T, E>` 或抛错签名至少一条异常用例）SHALL 与 T3 的清单**同形同序**（同一组形态、同一次序）；T10 既有四条字面（「协议的每个 `trait Ops` 方法 / `export declare` 与类型声明」「在 `#### 待测功能` 里有条目」「在 `#### 用例` 里有用例」「判据取引擎的接口面读数」）与 `| T10 | 契约面覆盖 |` 整串 SHALL 逐字保留。

`test-design-evaluator.md` 读协议文件的授权 SHALL 从 T14 扩到 **T10 类型形态 + T14**（T11 仍只核存在性与明示的目标声明）；过程 3 的读取句 SHALL 同批改为「按 T10 / T14 读取协议文件」。

#### Scenario: T3 判据行含协议类型形态与两格

- **WHEN** 读 `test-design-evaluator.md` 的 `| T3 |` 行
- **THEN** 该行含六形态清单（`Option<bool>` / `x?: boolean` 三态、`bool` / `x: boolean` 两态且 MUST NOT 要求缺省未传、`Option<T>` null 态、enum 变体每值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、`Result<T, E>` 或抛错签名至少一条异常用例）
- **AND** 该行含「每个非法条件独立成例」与「负向路径…零副作用（零写盘、零计数、零广播）」；无协议时回落「参数类型边界映射参考」的兜底句在场

#### Scenario: T10 同形同序且四条既有 needle 保留

- **WHEN** 读 `test-design-evaluator.md` 的 `| T10 |` 行
- **THEN** 该行含「协议文件原文的类型形态」与跟 T3 同形同序的六形态清单；四条既有字面（「协议的每个 `trait Ops` 方法 / `export declare` 与类型声明」「在 `#### 待测功能` 里有条目」「在 `#### 用例` 里有用例」「判据取引擎的接口面读数」）逐字在场
- **AND** `| T10 | 契约面覆盖 |` 整串仍在；`phase_table_test.rs` 的 T10 needle 数组零改动亦全绿

#### Scenario: evaluator 读协议文件授权覆盖 T10

- **WHEN** 读 `test-design-evaluator.md` 的输入段授权句与过程 3
- **THEN** 授权句为「读取协议文件用于 T10 类型形态与 T14 一致性核对」，并注明 T11 只核存在性与明示的目标声明、T10 核协议类型形态在 `#### 用例` 表有对应边界行；过程 3 写成「按 T10 / T14 读取协议文件…并核 T10 的类型形态边界行」

#### Scenario: T3 与 T10 的形态清单同形同序

- **WHEN** 对 T3 与 T10 两行的六形态清单做并排比对
- **THEN** 形态次序一致（`Option<bool>` / `x?: boolean` → `bool` / `x: boolean` → `Option<T>` → enum → `Vec<T>` / `T[]` → `Result<T, E>` / 抛错）；任一侧改动 MUST 同批随动另一侧

### Requirement: test-gen-generator 的诚实红灯

`test-gen-generator.md` 的 `## Rules` SHALL 增一条（置于「只生成 test-design `用例` 表列出的用例」一条相邻）：不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突。

#### Scenario: 诚实红灯句在场

- **WHEN** 读 `test-gen-generator.md` 的 `## Rules`
- **THEN** 含「不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突」

### Requirement: 参数类型边界映射表三表同口径

`test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` 三份 md 的边界映射表 SHALL 同口径（表名各沿既有，行文一致）：`bool` 行 SHALL 标三态（`True` / `False` / `None（缺省未传）`）；`number` 行 SHALL 补齐 `NaN`、`±Infinity`、`-0`。三表同类型行的边界值集合与「最少用例数」列 SHALL 一致，MUST NOT 出现仅一份表改了的口径分叉。

#### Scenario: bool 行标三态

- **WHEN** 读三份 md 的边界表 `bool` 行
- **THEN** 三表均标出 `True` / `False` / `None（缺省未传）` 三态且逐字同文

#### Scenario: number 行补 NaN / ±Infinity / -0

- **WHEN** 读三份 md 的边界表数值行
- **THEN** 数值行的边界值集合含 `NaN`、`±Infinity`、`-0`（既有 `0` / `-1` / `MAX_INT` / `None` 边界保留）；三表「最少用例数」列同值

#### Scenario: 三表零分叉

- **WHEN** 并排比对三份 md 的同名类型行
- **THEN** 边界值集合与最少用例数逐行一致；`str` / `list` / `dict` / `Optional[T]` / `Enum` 各行逐字保留

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-design-planner.md` | `#### 用例` 表列五列（含 `预期`）；`预期` 真值来源句（取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推）；下方边界表 `bool` / `number` 行对齐 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-design-evaluator.md` | T3 扩写（协议类型形态 + 每非法条件独立成例 + 负向零副作用）；T10 增「协议文件原文的类型形态」与同形同序清单；读协议文件授权扩到 T10 类型形态 + T14（输入段授权句与过程 3）；T8-U4 五列；边界表对齐 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-gen-generator.md` | 五列解析 + 断言以 `预期` 列为准；`## Rules` 增诚实红灯、松「只生成用例表用例」一条（白盒补用例 + `[白盒]` 标题）；边界表对齐 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-gen-evaluator.md` | 逐表对照增 `预期`；G3 增「断言覆盖 `预期` 列」 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/write/phase_table_test.rs` | 语料守卫：0 条既有断言必改；新增 needle（`协议文件原文的类型形态`、T3 扩写三串、五列列名）可选 |
