## MODIFIED Requirements

### Requirement: `write` / `edit` 的接口定义写闸（坏文本不可产出）

`write` 与 `edit` 两个内建工具 SHALL 在落盘前对**协议文件**做一次内存校验，失败即 `Err` 且零落盘：

```text
落盘前：目标路径文件名满足协议命名判据（<主干>.i.rs / <主干>.i.ts；scan::is_generated_file_name 单点）
  ├─ 否 → 原样落盘（零改动、零额外 IO）
  └─ 是 → 调 archi::api::naming::verify_protocol(<语言>, <候选文本>)
           ├─ Err → 工具 Err（第一行自足：文件 + 期望 + 一条出路），零落盘
           └─ Ok  → 落盘，响应追加「协议已校验」一行
```

- **同一实现**：写闸 SHALL 调 `desktop-archi-api`「接口定义文件的装载校验与写闸（零第二份校验）」定义的**同一个** `verify_protocol`（语法 + 命名，单文件）；抽取 / 装载期也调它。MUST NOT 在本层另写一份 Rust / TS 语法或命名判据，MUST NOT 只校验部分面。
- **射程封闭（换面）**：进校验面的只有**文件名满足 `<主干>.i.rs` / `<主干>.i.ts` 判据**；（**不按 TOML 收录集判、不读模型**——写闸是逐文件即时面）；其余一切路径（普通源码 / 文档 / 模型 TOML / `.schema.json` / 其他 `*.rs` / `*.ts`）**写前零校验** 的既有承诺逐字不变。判据是命名单点（`scan::is_generated_file_name`），MUST NOT 在写闸内联第二份正则。
- **判据恰两族**：① **语法**——Rust `syn::parse_file` / TS oxc `Parser`（与 `api/extract/**` 同一 parser）；② **命名**——trait 名必须 `Ops` / 有 `fn` 声明必须有 `pub trait Ops` / 类型 `PascalCase` 与方法 `snake_case` / TS 成员写 `public` 且 constructor 不写 `public` / 文件内不得重名。**不查跨文件**（`use` 指向非协议文件 / 未在 relation 声明 / 未接线 / 与代码对账 / 头注释块新鲜度）——那些归轮末 `archi_check` 与 `archi_api_check`。
- **`root` 穿参不变**：`write` / `edit` 的执行体 SHALL 接收会话执行根（`tools::execute(root, name, input)` 已持有）；对外签名 MUST NOT 改动。语言判据由文件名后缀（`.i.rs` / `.i.ts`）给出，MUST NOT 读模型或目录名。
- **`edit` 校验替换后的正文**：校验对象 SHALL 是 `old_string` → `new_string` 替换后的完整候选文本。
- **失败语义**：`Err` 文案第一行自足（含文件、期望、出路之一）；`Err` 由模型在同一 turn 内自纠重试，**run 不中断**（与既有工具 `Err` 同构）。
- **回执**：写闸成功的响应行 SHALL 为「协议已校验」（旧「接口已校验」零命中）。
- **不属保护面**：本闸判「文件级自洽」，MUST NOT 触碰 `ProtectRules`、`policy` 三档、路径沙箱或写入保护的任何判定；写权仍只由相位锁表达（见 `desktop-write-protection`）；**协议文件落在源目录（入口同级），本闸不因相位锁而改判**。工具档位不变。

#### Scenario: 三类坏输入各一条 Err 且零落盘

- **WHEN** 分别以「语法坏的 `.i.rs`（缺分号）」「trait 名写 `Protocol`」「文件内两个同名 `pub struct`」经 `write` 落 `<主干>.i.rs`
- **THEN** 三次均 `Err`（文案分别点名解析位置、期望 trait 名 `Ops`、重名位置），盘上字节零变化（新建文件不产生、既有文件不被截断或半写）

#### Scenario: 合法落盘并回执

- **WHEN** 以 `write` 落一份语法 + 命名合法的 `.i.rs`
- **THEN** 落盘成功，响应含「协议已校验」；随后抽取能装载该协议声明集

#### Scenario: edit 校验候选正文

- **WHEN** 以 `edit` 把一份合法协议的 `pub trait Ops` 改成 `pub trait Ops2`
- **THEN** `Err`（命名闸），盘上字节零变化；改回 `Ops` 后落盘成功并回执

#### Scenario: 非协议路径零校验

- **WHEN** 以 `write` 落一份内容含坏语法的 `*.md` / `*.ts`（非 `.i.ts`）/ `*.toml`（模型）/ `foo.schema.json` / 普通 `*.rs`
- **THEN** 五者均原样落盘、零校验、零「协议已校验」行（射程 = 文件名判据）；坏模型仍由读取面报结构诊断

#### Scenario: 写闸不越权判跨文件

- **WHEN** 以 `write` 落一份 `use crate::other::api_gen::Missing;` 的协议（目标不在盘 / relation 未列）
- **THEN** 写闸放行（跨文件事实不属文件级自洽）；该问题由后续 `archi_check` 以 `protocolUndeclaredDep` / `protocolForeignDep` / `protocolUnlinked` 报出——MUST NOT 在写闸里产出第二份跨文件判据

#### Scenario: 不按 TOML 收录集判

- **WHEN** 在任意目录写一份文件名合命名判据的 `.i.rs`（不在任何元素的协议地址上、模型未收录）
- **THEN** 写闸仍校验（语法 + 命名）并回执「协议已校验」（射程只看文件名，不读模型）；是否孤儿由 `orphaned` 报告

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/infra/agent/src/sdk/tools.rs` | 写闸执行体 | 射程判据换 `scan::is_generated_file_name`（文件名 `<主干>.i.rs` / `<主干>.i.ts`）；校验换 `api::naming::verify_protocol(语言, 候选文本)`（语法 + 命名）；回执「协议已校验」；`write` / `edit` 其余语义不变（`root` 穿参 / `edit` 校验替换后正文 / `Err` 第一行自足 / 不越权保护面） |
| `crates/core/archi/src/api/naming.rs` | 判据单点（同批引） | `verify_protocol` 被写闸与抽取 / 装载期共用（零第二份判据）；`ApiError::Syntax` / `Contract` 两错面 |
| `crates/core/archi/src/scan/mod.rs` | 命名判据单点 | `is_generated_file_name`：`.i.rs` / `.i.ts`（`ext ∈ {rs, ts, tsx, js, jsx}`，标记段恰 `i` 且模块名非空） |
| `crates/infra/agent/src/sdk/tools_test.rs` | 语料 | 三类坏输入 Err 零落盘 / 合法回执「协议已校验」/ 非协议路径零校验 / 写闸不判跨文件 / 不按收录集判 |
