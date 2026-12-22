# 模块模型与粒度判定

有模块 / 无模块两种场景的判定依据、落点派生与 import 约束。阶段 0 探测、阶段 1 定范围、阶段 3 设计、阶段 4 生成都会读取本文件。

## 模型来源与默认位置

| 资产 | 默认位置（相对项目根） | 说明 |
|---|---|---|
| 模块模型 | `.dev-team/architecture/graph/model/*.toml` | 每个 `[element."FQN"]` 一个模块；读取 `kind` / `path` / `entry` / `api` / `summary` |
| 接口契约 | `.dev-team/architecture/models/**/*.schema.json` | schema 的 `title` 与模块 FQN 对齐；`properties` 中带 `x-function` 的键为 op，`$defs` 的键为具名类型 |
| 模块文档候选 | `.dev-team/architecture/models/**/<叶段>.md` | 仅作参考路径提示，不参与判定 |

模型目录或契约目录位置不同时，通过脚本参数 `--model-dir <rel>` / `--contracts-dir <rel>` 指定（相对项目根）。

### 模型字段语义

| 字段 | 语义 | 缺失 / 取值 |
|---|---|---|
| `kind` | 元素类型：`package` / `module` / `composite` | 以模型为准，不自行推断 |
| `path` | 覆盖范围（文件或目录，可多条） | 空表示不持有文件（容器） |
| `entry` | 实现入口（单值三态） | 路径字符串 = 已声明；`"none"` = 显式无入口；缺省 = 未声明（不得编造默认入口） |
| `api` | 契约状态 | 缺省 `declared`；`"none"` = 无契约面 |

## 探测步骤

阶段 0 执行：

```
Bash: node <skill>/scripts/module-model.mjs --root <项目根> --format json
```

| 退出码 | 含义 | 后续 |
|---|---|---|
| `0` | 有模块模式，且识别到至少一个模块 | 进入阶段 1，按模块清单定范围 |
| `2` | 未发现模型目录，或模型内零 `[element]` | 无模块模式，按文件级执行 |
| `3` | 模型文件解析失败 / 项目根不存在 | 把报错原样告知用户，询问是否按无模块继续 |

输出 JSON 字段：

| 字段 | 说明 |
|---|---|
| `mode` | `module` 或 `none` |
| `modelDir` / `contractsDir` | 实际使用的目录（POSIX，相对项目根） |
| `modules[]` | `fqn` / `kind` / `api` / `summary` / `paths` / `entry: { state, path }` / `contract: { schemaPath, valid, ops, types }` / `docCandidates` / `testFile` / `sourceFiles` |

按范围收敛：

```
Bash: node <skill>/scripts/module-model.mjs --root <项目根> --scope <FQN 或路径> --format json
```

- `--scope` 不含 `/` → 按 FQN 精确或子树前缀匹配
- `--scope` 含 `/` 或以 `.` 开头 → 按模块 `path` 重叠匹配
- 收敛后 `exit = 2` 表示范围内没有命中任何模块，回到用户澄清

### 无 Node 时的回退手查

| 要查的事实 | 手查方式 |
|---|---|
| 有没有模块模型 | `ls <项目根>/.dev-team/architecture/graph/model/*.toml` |
| 模块的 FQN / path / entry | `grep -n '^\[element\.' 与 ^entry = / ^path = / ^kind =` 对应 toml 段 |
| 契约是否存在/有效 | 读 `<契约根>/<FQN 分层路径>.schema.json` 的 `title`、`properties` 中 `x-function`、`$defs` 键数量 |
| 范围命中 | 模块 `path` 与范围的路径前缀重叠，或 FQN 精确/子树匹配 |

脚本不是硬依赖：以上手查结果与脚本章节输出等价即可继续。

## 模式判定与粒度映射

两个正交判据：**入口决定「测试单元与测试文件落点」**；**契约面决定「测什么」**。只看其一不得判出模块级测试。

| 场景 | 判定依据 | 测试单元 | 章节左侧 | 测试文件落点 |
|---|---|---|---|---|
| 有模块·入口已声明 | `entry.state = declared` | 模块级 | 模块 FQN | 入口同级 `<入口主干>.test.<ext>` |
| 有模块·入口未声明 | `entry.state = undeclared` | 文件级（被迫降级） | 源文件路径 | 同目录同主干 `.test.<ext>` |
| 有模块·无入口 | `entry.state = none` | 文件级（合法降级） | 源文件路径 | 同目录同主干 `.test.<ext>` |
| 无模块 | `mode = none` | 文件级 | 源文件路径 | 同目录同主干 `.test.<ext>` |

### 测试面优先级（模块级与降级文件级都适用）

```
有效契约（schema 可解析且 ops 或 types 非空）
  > design.md 的公共函数 / API 与类型定义表
    > 入口（或源文件）的公开导出
```

- **有效契约**：`contract.valid = true`；测试面为 `ops[]` 与 `types[]` 的全部条目（纯类型引用除外）
- **契约缺口**：schema 不存在、留白（ops 与 types 均为空）或不可解析时，登记到 `## 不测试项`，测试面退回下一级；不静默假装有契约面
- **契约与 `design.md` 一致性**：`design.md` 中新增 / 修改的公共 API / 类型条目应能在契约中找到同名项；找不到时在 `## 不测试项` 点名两侧条目，测试面以 `design.md` 现行设计为准
- **用例条件**（行为 / 场景 / 异常 / 边界）取 `design.md` 与项目规格文本，不从接口定义复述
- **生成物不入测试面**：`.i.*`、生成的 `bindings.ts` / `bindings.zod.ts` 等不作为 `待测功能` 的枚举来源；入口公开导出是源码手写面

## 落点派生

模块级测试文件由入口派生，与入口同目录、同主干：

| 入口 | 测试文件 |
|---|---|
| `src/index.ts` | `src/index.test.ts` |
| `src/app.tsx` | `src/app.test.tsx` |
| `src/foo/bar.js` | `src/foo/bar.test.js` |
| `crates/x/src/lib.rs` | `crates/x/src/lib_test.rs` |
| `crates/x/src/main.rs` | 例外：无库目标，不新建测试文件；改记 `## 不测试项` |

章节右侧允许 ` / ` 分隔多个测试文件（如本模块本次还需随动既有 sidecar / 集成测试），**首个是入口同级主落点**，其余须是测试文件命名。

`test-design.md` 章节标题中的路径一律相对项目根、POSIX 风格。无模块时的命名规则见 `test-file-conventions.md`。

## 模块级测试的 import 约束

- 测试文件只从**入口路径** import（如 `import { X } from './index'`），不直接 import 模块内实现文件
- 需要构造内部数据结构时，用入口公开的类型；不得为了测试穿过入口去 import 内部文件
- 模块内文件的行为由模块级用例经入口间接覆盖；被本次修改 / 新增的内部文件登记到 `## 间接覆盖` 表：

```markdown
| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| <FQN> | <相对路径> | <describe / it 标题或待测功能条目> | <入口调用链 / design.md 文件说明> |
```

- 未修改 / 未新增的既有内部文件不登记；既有测试文件保留即可
- 入口未落盘（模型先声明）时按声明路径派生落点，并在 `## 不测试项` 记缺口

## 降级处理

入口未声明或 `entry = "none"` 的模块：

- 不生成模块级章节；章节按源文件出（左侧源文件路径）
- 测试面仍按优先级取（有效契约 > `design.md` 公共 API > 文件公开导出）
- 在 `## 不测试项` 记一条：`建议补入口`，写明模块 FQN 与覆盖路径
- 本 skill 不修改模型文件、不伪造入口

无模块模式：

- 不探测、不读取架构模型；流程与文件级完全一致
- 画像的 `## 模块模型` 段写「无模块模型」

## 本次范围内「无归属」文件

不在任何命中模块 `path` 覆盖内的文件（如共享工具、配置、版本行）在 `design.md` 中归入 `### 无归属` 并写原因；按文件级规则处理其测试，或记入 `## 不测试项`。落在入口已声明模块 `path` 内的实现文件不得塞进 `无归属`。
