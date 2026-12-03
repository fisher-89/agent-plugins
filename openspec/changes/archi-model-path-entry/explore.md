# 架构模型 path / entry 定义重塑（单一 change）

workflow_type: requirement

> 本笔记按 **openSpec 单一 change** 组织：一个 change 同时交付①`path` / `entry` 的定义重塑、
> ②判据与检查机制、③`INDEX.toml` 删除。数据面只含 6 行机械适配，架构整改全部留给后续。

---

# 一 · 提案

## 1.1 一句话

把 `path` 收敛为**元素的覆盖范围**、`entry` 收敛为**元素的唯一出入口**（三态），并删除
歧义源 `INDEX.toml`；这两件事一起做，才能让「`entry`」在本域只剩一个能指。

## 1.2 现状的三处病

```
病一  两个字段互相越权
      entry 未声明时由「语言约定候选」推导入口（文件型根 / src/lib.rs / mod.rs / index.ts(x)）
      ⇒ 入口是「猜出来的」，同一份模型在不同盘面下解析出不同入口；
      path.first() 同时兼任「归属根」与「入口根锚」，多根元素的顺序成了隐性契约。

病二  一个字段回答两个问题
      api = none 同时表示「无公共 API」与「无入口」——check.rs 的 match element.api
      把入口判据整支 continue，spec 场景也逐字写着后者零 apiEntryMissing。
      而 EntryState 的 doc 明禁此事：「MUST NOT 用 api = none 冒充」。

病三  entry 一词有四个能指
      Element.entry（字段）/ INDEX.toml 的 [[entry]]（索引一行）/
      apiFindings[].category = "entry"（判据分类）/ FixScope::Entry（修复对象）。
      只有第二个是「一条记录」义，且整个文件只写不读。
```

## 1.3 变更范围（用户裁定）

```
本次 change ─── 规则（spec 文本）+ 检查机制（代码）
                │
                ├─ 规则面：path / entry 定义、不变式表、判据表、entry 三态、domain 合并
                └─ 机制面：解析（三态 + kind 三值）、判据（停摆 vs warn）、
                           入口解析链塌缩、.i 归属 entry-keyed、Ambiguous 三值退役、
                           INDEX.toml 全套删除

数据面 ─── 6 行机械适配（去掉即红，不是治理）

不做 ─── 41 个待处理元素（其中 Backend / Desktop 走吞并 Shell，余 39 补 entry）、容器绑 path、
         目录整改、测试文件位置（归 test-design 软提示）
```

## 1.4 为什么「6 行适配」无法避免

`.i.rs` 是 `entry` 的函数。`entry` 语义一改为「未声明 ⇒ 零实体」，盘上 4 份 `.i.rs` 立刻失去定义：

```
crates/core/archi/src/lib.i.rs
crates/core/foundation/src/lib.i.rs
crates/core/notification/src/lib.i.rs
crates/infra/archi/src/lib.i.rs
```

⇒ 全部落 `orphaned`，生成物检查变红。补 4 行 `entry` 是**让现有生成物继续合法**，不是治理。

---

# 二 · 定义

## 2.1 `path` = 元素的覆盖范围

| 维度 | 定义 |
|---|---|
| 类型 | `Vec<String>`，缺省 `[]` |
| 基数 | `package` ≤ 1 条（Cargo：一个包一个根）；`module` / `composite` 不设上界 |
| 形态 | repo 相对 POSIX；条目以源扩展名结尾 ⇒ **文件型**，否则 **目录型** |
| 归一层 | `normalize_root`：`\`→`/`、剥 `./`、去尾 `/`，**MUST NOT 去扩展名**（扩展名是型态判据） |
| 语义 | 「这个元素持有 / 覆盖哪些代码」，**不再承担入口推导** |

调用链上的六个作用（重塑后）：

| # | 作用 | 单点 |
|---|---|---|
| ① **归属** | `scan::owner::OwnerIndex` 最长前缀 | 全部条目 |
| ② **落位边界** | `paths::within_path`：`entry` 必在范围内 | 全部条目 |
| ③ **存在性** | `drift`：`pathNotFound` / `noPath` | 全部条目 |
| ④ **根唯一** | `paths::duplicate_root` ⇒ 停摆（I8） | 全部条目 |
| ⑤ **观察面** | `archi_relation` 只扫 `from` 元素的 `path` | 全部条目 |
| ⑥ **写面** | `edit` 回读比对 + 三态 | 全部条目 |

**退出项**：`entry_candidates` 的根锚不再用 `path.first()`（`entry` 必填后无约定候选）。残留消费者只有一个——`paths::module_name(path.first())`，服务 Rust 透传模块路径（`crate::<末段>`）与 crate 名诊断。**须在 spec 正名**，否则留下第二处隐性契约。

## 2.2 `entry` = 元素的唯一出入口（三态）

| 态 | 写法 | 语义 | 判据 | 实体产出 |
|---|---|---|---|---|
| **未声明** | 省略 | 设计阶段 | `apiEntryMissing` **warn** | 零（`.i` / 入口级测试 / 架构-代码检查全不做） |
| **明说无入口** | `entry = "none"` | 合法终态 | 零 warn | 零 |
| **有入口** | `entry = "<repo 相对路径>"` | 正常 | 四条判据（见下） | 正常 |

值形态（有入口时）：单值、repo 相对 POSIX、**必须以源文件扩展名结尾**（`rs` / `ts` / `tsx` / `js` / `jsx`）。

四条判据（级别与 §3.2 的不变式对应）：

```
① 基准   repo 相对 POSIX + 源扩展名（`"none"` 是唯一非路径字面量）  ← warn  (I2)
② 落位   entry ∈ path：等于某条文件型，或落在某条目录型之下          ← 停摆 (I4)
③ 存在   文件在盘                                                    ← warn  (契约先行合法)
④ 唯一   不与任何其他元素的 entry 同值                               ← 停摆 (I8)
```

`EntryState` 与 entry 三态的完整映射：

```
entry 未声明        →  Absent(Undeclared)        （apiEntryMissing warn，零实体）
entry = "none"      →  Absent(Disabled)           （零判据、零实体）
entry 有值 + ①违反   →  Invalid(Malformed)         （warn）
entry 有值 + ③违反   →  Invalid(NotOnDisk)         （warn）
entry 有值 + ②/④违反 →  **装载期停摆**，不进 EntryState（②→entryOutsidePath、④→duplicatePath）
entry 有值 + 全通过   →  Resolved { form, entry }
```

> ②④ 之所以不进 `EntryState`：停摆发生在装载期，检查期根本看不到那样的图。这也是 `EntryProblem` 从四值收缩到两值的原因（§3.3）。

## 2.3 两者的关系

```
      path（覆盖范围，多值）                        entry（唯一出入口，单值）
      ┌──────────────────────────┐                ┌─────────────────────┐
      │  root0/  （目录型）       │◄── 落位边界 ────│  root0/src/lib.rs   │
      │  root1.ts（文件型）       │◄── 可全等 ──────│  root1.ts           │
      └──────────────────────────┘                └─────────────────────┘
              │                                              │
              ├─ 归属：谁持有文件                            └─ 生成物落点
              └─ 停摆判据：交叉 / 不包含                        <entry 目录>/<entry 主干>.i.<ext>
```

两者**同属「登记层」**（`FixTarget::Registry` 逐字列 `apis` / `path` / `entry` / 接口定义 / 文档；`archi-knowledge.md:7` 同一分层），差别是「覆盖范围」vs「出入口」——不是「拓扑 vs 登记」。

## 2.4 五条支撑原则（用户提出，本 change 落地为不变式）

```
P1  entry 是唯一入口，必填；.i 文件与 entry 伴生
    （测试文件位置移出本 change，归 test-design 软提示）
P2  path 代表模块的覆盖范围，数量不限，可以是目录或文件地址
P3  entry 未必等于 path，但一定在 path 范围内
P4  同级模块间 path 不能交叉
P5  父模块 path 一定包含子模块
P6  特例：composite 可选绑定 path（实体或虚拟层级），有 path 时必须遵守父子包含
```

**机械校准**：P2–P5 在现有 6 个模型文件上**已 0 违例**（含最强形式「任意两元素范围相交 ⇒ 必存在 FQN 祖先关系」）。所以它们不是改数据，而是把既成事实升格为不变式——收益是禁止「挖洞」、让三个 `Ambiguous` 值结构不可达、把 `noPath` 语义收紧。

P1 与 P6 是真正的新增项。

---

# 三 · 不变式与判据

## 3.1 分级尺子：唯一判据是「此刻能否算出唯一答案」

> 原则上的禁令不代表问题级别，要考虑实际半成品状态。

```
矛盾（算不出唯一答案）  →  停摆 / error
未完成（半成品）        →  warn
待治理（存量不合理）    →  warn + 开关
```

分级的依据不是「规则重不重要」，而是「此刻能不能算出唯一答案」。归属函数无定义的场合必须停摆（否则任何文件属于谁都是任选的），其余一律 warn。

## 3.2 不变式表

| # | 不变式 | 违反时能算出唯一答案吗 | 级别 | 判据机制 |
|---|---|---|---|---|
| **I1** | `entry` 三态之一必须显式给出（值 / `"none"` / 未声明） | 能（零实体） | **warn** | `apiEntryMissing`（未声明）；`"none"` 零判据 |
| **I2** | `entry` 单值、repo 相对、以源扩展名结尾（`"none"` 除外） | 能（零实体；派生面返回 `None`，安全边界不破） | **warn** | `apiEntryMissing`（经 `EntryProblem::Malformed`） |
| **I3** | `path` ≥ 1 条（`module` / `package`）；条目以源扩展名结尾 ⇒ 文件型 | 能（不归属） | **warn** | `noPath`（保持） |
| **I4** | `entry ∈ path`（等于文件型 / 落在目录型之下） | **不能**（落位无定义） | **停摆** | 新增 `DiagnosticKind` |
| **I5** | 同级 `path` 范围互不包含（含相等），**不分型态** | 能（最长前缀） | **warn + 开关** | drift 新值 `siblingOverlap` |
| **I6** | 子范围 ⊂ 最近持 `path` 祖先的范围（严格） | 能 | **warn + 开关** | drift 新值 `ancestorContainment` |
| **I7** | 同一归一路径被两元素声明（`duplicate_root`） | **不能**（同长同前缀，无最长） | **停摆** | 新增 `DiagnosticKind::duplicatePath` |
| **I8** | 跨元素 `entry` 唯一（两元素不同根却声明同一入口文件） | **不能**（两元素要写同一个 `.i.rs`） | **停摆** | 新增 `DiagnosticKind`（或并入 I7 的同一值） |
| **I9** | `composite` 可空 `path`；非空时受 I5/I6 | — | — | — |
| **I9′** | 容器持 `path` 的反向纪律 | — | spec 散文 | 非机械判据 |
| **I10** | `.i` 归属由 `entry` 派生，不经 `path` | — | — | entry 索引直接命中 |
| ~~I11~~ | ~~测试文件位置~~ | — | **本 change 不处理** | 归 test-design 软提示 |

**I8 为什么不能被 I4/I7 覆盖**（必须独立判据）：父元素持目录 `a/`、子元素持文件 `a/x.rs`，两者都声明 `entry = a/x.rs` ⇒ `entry ∈ path` 双方成立、根不同 ⇒ I4 / I7 全过，但生成物落点撞车（同一个 `a/x.i.rs`）。这种「父把子元素的入口当自己的入口」只能由 I8 抓。

**I9′ 的原文建议**：「容器持 `path` 只在『该范围内没有任何应被单独建模的东西』时成立——否则 `unmatchedFiles` 失去发现缺口的能力」。

## 3.3 `EntryState` 的三态改造

现在需要区分「未声明（warn）」与「显式 `none`（零 warn）」，两者在实体产出上相同、在判据上相反。逐字对齐 `api` 的既有二分：

```rust
pub enum EntryState {
    Resolved { form: EntryForm, entry: String },
    Invalid(EntryProblem),          // 只剩 warn 面的两值（见下）
    Absent(EntryAbsence),           // 新增载荷
}

pub enum EntryAbsence {
    Undeclared,   // 未声明 ⇒ apiEntryMissing（warn）
    Disabled,     // entry = "none" ⇒ 零判据、零产出
}

pub enum EntryProblem {
    Malformed { entry },            // I2：形态非法（warn）
    NotOnDisk { entry },            // 存在判据（warn，契约先行合法）
}
```

两处同时发生的**收缩**：

| 原 `EntryProblem` 变体 | 去向 |
|---|---|
| `Malformed` | 保留（I2，warn） |
| `OutsidePath` | **搬装载期**（I4，停摆）⇒ 从本枚举移除 |
| `Duplicated` | **搬装载期**（I8，停摆）⇒ 从本枚举移除 |
| `NotOnDisk` | 保留（warn） |

⇒ `EntryProblem` 四值 → **两值**，且剩下的两值同属「warn 面」。这不是巧合：**停摆的判据在装载期就断了，检查期永远见不到它们**。这也是「同一判据两处出线会分叉」这个担忧自动消解的原因——每条判据只归属一个机制。

理由（三态而非四变体）：`Undeclared` 与 `Disabled` 在**产出面完全相同**（零 `.i`、零入口级测试、跳过架构-代码检查），只在**判据面相反**。用载荷而非第四个变体，保持「三态」不变。

## 3.4 判据机制的三条候选与选择

| 机制 | 触发时机 | 后果 | 词汇成本 |
|---|---|---|---|
| A. 结构化诊断（`DiagnosticKind`） | 装载期 | **整图停摆** | +2 值（`entryOutsidePath` / `duplicatePath`，I8 并入后者） |
| B. 契约判据（`ArchiApiFindingKind`） | 检查期 | `error` 进 `passed` | 0（I1 复用 `apiEntryMissing`） |
| C. drift warn（`ArchiDriftKind`） | 检查期 | 只提示 | −1 +2（退役 `AmbiguousOwner`，加 I5/I6） |

⇒ **I4 / I7（含 I8）走 A，I1 / I2 走 B 的既有权重（warn），I5 / I6 走 C。**

## 3.5 `api = none` 的静默豁免必须删除

```rust
// 现状（check.rs）
match element.api {
    ApiStatus::None => { /* 只判 apiUnexpected + docMissing */ continue; }   // 入口判据根本不跑
    ApiStatus::Declared => {}
}
```

这个 `continue` 让「没有门」与「明说无公共 API」耦合在一个字段里。改法：

```
删除 ApiStatus::None 分支对入口判据的豁免
⇒ 入口判据对所有 path 非空元素一律执行
⇒ 想表达「无入口」现在只能写 entry = "none"（这就是 entry 三态存在的理由）
```

spec 场景「none 元素不再报入口缺失」需整条重写为「`entry = "none"` 的元素不再报入口缺失」。

## 3.6 I5 / I6 的开关

`architecture/config.json` 现为**两键封闭**（`ignore` / `exclude`，`deny_unknown_fields`）。新增第三键：

形状与 `ignore` 同族（带 `reason` 的条目数组），而不是字符串枚举——详见 §10.2-O3 的裁决：

```json
{
  "exclude": ["openspec/**"],
  "ignore": [ { "from": "…", "to": "…", "reason": "…" } ],
  "pathRules": {
    "disabled": [
      { "rule": "siblingOverlap", "reason": "存量：views/ 与 components/ 的历史划分待整改" }
    ]
  }
}
```

- **缺省全开**（`disabled` 空数组 = `warn`）；`off` 只关报告，不改判定（归属仍按最长前缀）。
- `rule` 值域封闭二值（`siblingOverlap` / `ancestorContainment`），非法值 `Err` 并列全合法值。
- `reason` 必填非空白——与 `IgnoreRule.reason` 同款，否则「关掉就不响了」会变成永久豁免。

---

# 四 · 词汇与契约变更

## 4.1 五个封闭枚举的增删

| 枚举 | 现值 | 变更 | 结果 |
|---|---|---|---|
| `ElementKind` | 4（`package` / `domain` / `module` / `composite`） | **退役 `domain`** | **3** |
| `DiagnosticKind` | 9 | **+2**（`entryOutsidePath` / `duplicatePath`） | **11** |
| `ArchiApiFindingKind` | 11 | 零改 | **11** |
| `ArchiDriftKind` | 7 | **−1** `ambiguousOwner` **+2**（`siblingOverlap` / `ancestorContainment`） | **8** |
| `FileTreeMark` | 5 | **−1** `ambiguous` | **4** |
| `Owner`（进程内） | 3（`Element` / `Ambiguous` / `None`） | **−1** `Ambiguous` | **2** |
| `EntryVia`（线面） | 2（`explicit` / `convention`） | **整枚举退役**（`Convention` 无产出者、`Explicit` 退化为 `path.is_some()`） | **0** |
| `EntryAbsence`（线面，新增） | — | **+1 枚举**（`undeclared` / `disabled`） | **2** |
| `EntryProblem`（进程内） | 4（`Malformed` / `OutsidePath` / `NotOnDisk` / `Duplicated`） | **−2**（`OutsidePath` → I4 停摆；`Duplicated` → I8 停摆） | **2** |

`domain` 退役的零信息损失论证：P6 让 `composite` 也能持 `path` 后，两者的原差别（「可持文件 / 可作端点」）消失，只剩「是不是编译单元」这句不可机械判断的描述。

### 4.1′ DTO 字段增删（三条，全部有消费者）

| DTO | 变更 | 消费者 |
|---|---|---|
| `ArchiResolvedEntry` | `via: Option<EntryVia>` → `absence: Option<EntryAbsence>` | `ArchiModuleDetail.resolved_entry` → agent 工具 `archi_module`（前端当前不读） |
| `ArchiInterfaceAsset` | **+`categories: BTreeMap<String, usize>`**（`$defs` 形状分布） | 同上（契约面板的接口段是其前端载体） |
| `ArchiApiCheck` | `missing` 的 doc 措辞改（冷启动态由「只 INDEX」变「空集」） | 契约面板状态词 |

## 4.2 契约（`models/**/*.schema.json`）变更

| 文件 | 变更 | 触发 |
|---|---|---|
| `Backend/Core/Foundation.schema.json` | `archi_graph_rel_dir` / `archi_models_rel_dir` 两段 description 重写（删「契约索引」措辞） | `INDEX.toml` 删除 |
| `Backend/Core/Foundation.schema.json` | **零 op 增删** | — |
| `Backend/Core/Archi.schema.json` | **零改动** | 入口解析链（`entry_candidates` / `entry_state` / `generated_path`）**未进契约**，只声明了 `is_identifier` / `is_fqn` |

⇒ **4 份 `.i.rs` 全部逐字节不变**（`foundation` 的 9 条见证行仍在），`apiSignatureMismatch` / `apiMissing` / `apiUndeclared` 全不触发。

⚠️ 仍需**契约写权相位**（`models/**` 在会话锁面内）：可写 ⟺ 架构页会话 ∨ (`change` ∧ `phase ∈ {proposal, dev-design, code-analyze}` ∧ `role = executor`)。

---

# 五 · 代码变更

## 5.1 解析面（`core/archi/src/parse` + `model.rs`）

| 文件 | 变更 |
|---|---|
| `parse/toml.rs` | `RawElement.entry: Option<String>` 保持（`"none"` 是合法字面量，仍在值面）；新增 `entry` 值面校验：`"none"` 或 repo 相对 + 源扩展名，否则 `invalidValue` |
| `parse/toml.rs` | `ELEMENT_FIELD_NAMES` 八项**不动**（字段面零增删） |
| `model.rs` | `Element.entry: Option<String>` 保持（三态由消费侧解释）；doc 重写为三态语义 |
| `dto.rs` | `ElementKind` 删 `Domain` 变体 + `as_str` + `ALL`（4→3）；新 `EntryAbsence` 若需出线则加 `specta::Type` |

**新形态判据（I2）**：`entry` 值面 = `"none"` ∨ (`is_repo_relative` ∧ 源扩展名)。放在解析期而非装载期，因为形态非法属「值不在值域」——复用 `invalidValue` 零扩容。

## 5.2 入口解析链塌缩（`api/paths.rs`，766 行 → 约 640 行）

| 符号 | 现状 | 变更 |
|---|---|---|
| `entry_candidates` | 四支（显式 / 文件型根 / 目录四候选 / 空） | **删至 `vec![entry]`**，或整体删除 |
| `resolve` | 显式分支 + 约定候选分支 + 生成面兜底 | **只余显式分支** |
| `entry_state` / `generation_entry` | 两面（差别 = `require_present`） | **保持两面**（差别只剩「是否查在盘」） |
| `EntryState::Absent` | 无载荷 | **改 `Absent(EntryAbsence)`** |
| `generated_kind(Language::Unknown) → Rust` | 「猜」的分支 | 不可达（entry 必带源扩展名）⇒ 可删分支；`language_of` 本体保留（`$ref` 目标过滤仍在用） |
| `duplicate_of`（跨元素唯一） | 靠候选交集近似 | 改为直接比对 `entry` 值（更精确，去掉「只多报不瞒报」的注记） |

净删约 **45 行**派生逻辑 + 2 处兜底分支。

## 5.3 归属面（`scan/owner.rs`，256 行）

| 符号 | 变更 |
|---|---|
| `strip_candidates`（三候选并集：整组剥离 / 替换扩展名 / 主干对齐，约 30 行） | **整段删除**——`.i` 落点恒为 `<entry 目录>/<entry 主干>.i.<ext>`，由 entry 索引直接命中（I9） |
| `OwnerEntry.stem` | 删除（只为「主干对齐」候选服务） |
| `Owner::Ambiguous` | **删除**（I7 停摆后不可达） |
| `OwnerIndex` 新增 entry 索引 | 约 20 行：`BTreeMap<生成物路径, FQN>` |

`<root>` 的三种落点形态消失原因：三候选之所以存在，恰恰因为 `.i` 落点跟 `entry` 走、归属却跟 `path` 走。两者都改为 entry 后，映射是恒等函数。

## 5.3′ 投影面（`dto.rs`）

| 变更 | 说明 |
|---|---|
| `resolve_entry` 三态映射重写 | `Resolved` → `path = Some`；`Absent(Undeclared)` → `absence = Some(Undeclared)` + `problem`；`Absent(Disabled)` → `absence = Some(Disabled)` + `problem = null`；`Invalid` → `problem` |
| 删 `EntryVia` 与 `resolved_entry.via` | `Convention` 无产出者（I10 删候选派生）；`Explicit` 退化为 `path.is_some()` |
| `interface_asset` 加形状分布 | 在既有 `$defs` 遍历内多算一次 `def_shape`，产出 `categories: BTreeMap<String, usize>`（§10.2-O4） |
| `def_shape` 可见性 | `fn` → `pub(crate)`（`dto.rs` 调它）；注释里「唯一消费者是 `categories_of`」改写为「消费者 = `dto::interface_asset`」 |

## 5.4 判据面（`api/check.rs`，757 行）

| 变更 | 说明 |
|---|---|
| 删 `ApiStatus::None` 分支对入口判据的豁免 | 「没有门」与「无公共 API」解耦（§3.5） |
| `entry_missing_message` 按三态重写 | `Undeclared` 的文案去掉「补约定入口」；`Disabled` 不产 finding |
| 新增 I4 / I7 的结构化诊断 | 归 `graph.rs` 的 `diagnostics()` 自实现组（与 `dependsOnAncestor` 同族） |

## 5.5 drift 面（`drift/mod.rs` + `config.rs`）

| 变更 | 说明 |
|---|---|
| 删 `AmbiguousOwner` 产出点（`scan/mod.rs`） | I7 停摆后不可达 |
| 新增 `siblingOverlap` / `ancestorContainment` | 纯字符串范围运算，零读盘 |
| `collect_assets` 删 INDEX 分支 | 四类资产 → 三类 |
| `CheckConfig` 加 `pathRules` 第三键 | 两键封闭 → 三键 |

## 5.6 `INDEX.toml` 删除（16 个符号）

| 位置 | 删除 |
|---|---|
| `api/schema.rs` | `ApiFormStatus` + `as_str` / `IndexEntry` / `build_index` / `comment_block` |
| `api/mod.rs` | `index_entries` / `categories_of` / `def_shape` / `generated_path_of` / `MAX_API_WALK_DEPTH` / `render_all` 末尾的 INDEX `files.push` |
| `api/paths.rs` | `INDEX_FILE_NAME` / `index_path` |
| `api/diff.rs` | `api_dir_artifacts` / `collect_artifacts` / `generated_files_on_disk` 的 `found.extend` |
| `drift/mod.rs` | `collect_assets` 的 INDEX 分支 |

**保留（易误删）**：`is_closed_enum` / `union_choices`（`emit::rust` / `emit::ts` 在用）、`short_digest`（`emit::notice_lines` 在用）、`ApiMeta` / `meta()`（`.i.*` 头注释的输入）。

## 5.7 代码净变化汇总

```
删：候选派生 ~45 行 + strip_candidates ~30 行 + Absent 分支 + resolve 两分支
    + INDEX 全套 ~165 行（build_index 50 + index_entries 45 + 递归 40 + 其余 30）
    合计 ≈ −260 行
增：不变式校验（I4 / I7，纯字符串零 IO）~60 行 + entry 索引 ~20 行 + 三态改造 ~15 行
    合计 ≈ +95 行
净：约 −165 行，且「派生自由度」显著下降
```

---

# 六 · 数据面变更

## 6.1 六行机械适配

| # | 元素 | 改动 | 不做的后果 | 级别 |
|---|---|---|---|---|
| 1 | `Desktop.Components.Standard` | `kind = "domain"` → `"composite"` | 三值化后 `domain` 非法 ⇒ **整图停摆** | 硬必需 |
| 2–5 | `Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime` | 各补 `entry = ".../src/lib.rs"` | 4 份 `.i.rs` 落 `orphaned` ⇒ 检查红 | 硬必需 |
| 6 | `Desktop.GeneratedBindings` | 补 `entry = "none"` | 新增 1 条 `apiEntryMissing` warn（该元素进 41 条之内） | 软必需 |

## 6.2 删除的生成物

```
git rm .dev-team/architecture/graph/INDEX.toml          （442 行 / 48 条）
```

⚠️ **必须同批删除**：`orphaned` 的枚举面收窄为「`.i.rs` / `.i.ts` 命名判据 + 全仓源文件遍历」。删掉 `api_dir_artifacts` 后，遗留在 `<graph>/INDEX.toml` 的旧文件既不在应生成集、也不在盘上枚举集 ⇒ **不会再进 `orphaned`**，没有任何判据能把它揪出来。

## 6.3 变更后读数（预期）

```
基线（今天）                    变更后（仅 6 行适配）
apiEntryMissing      0      →   41 条 warn（41 = 48 − 2 显式 − 4 本 change 补 − 1 个 `"none"`）
docMissing          38      →   38（4 个 crate 的派生 md 都在盘，不新增）
orphaned             0      →   0
mismatched/missing   0      →   0
status           clean      →   clean（warn 不抬状态词）
passed            true      →   true
元素 / 关系      54 / 127   →   54 / 127（不变）
modelHash        不变       →   不变（模型零字节改动的部分不受影响；6 行会改，见 §8.2）
```

⚠️ 待实测确认：`docMissing` 的基数（`path` 非空 48）与新 41 条 `apiEntryMissing` 并存时不互相抑制。4 个补了 `entry` 的 crate 会开始跑接口判据，它们的派生 md 在盘 ⇒ 零新增。

---

# 七 · spec delta 清单

## 7.1 硬重写点（规则会「死」的地方，共 8 处）

| # | spec | 原文 | 处置 |
|---|---|---|---|
| 1 | `desktop-archi-model` | 「`entry` 是实现入口指针…单值、缺省 null」 | 改为**三态**定义（未声明 / `"none"` / 有值）+ 源扩展名要求 |
| 2 | `desktop-archi-model` | 「单文件根元素 MUST NOT 声明 `entry`」 | **反转**：MUST 声明 `entry = <根文件自身>` |
| 3 | `desktop-archi-model` | 「索引 MUST NOT 落 `graph/model/` 根 + `[[entry]]` 撞 `deny_unknown_fields`」 | **整条删除**（标的物不存在） |
| 4 | `desktop-archi-api` | 「生成物落点与入口查找」三态解析链（① / ② / ③ / ④） | 塌缩为「只读显式 `entry`」，删除约定候选与生成面兜底 |
| 5 | `desktop-archi-api` | 三类生成物表 / 生成面消费者「恰两处」/「生成三出口」/ 孤儿扫描「只剩一个根」 | 三类 → **两类**；两处 → **一处**；孤儿扫描整段删 |
| 6 | `desktop-archi-api-check` | 场景「none 元素不再报入口缺失」 | 重写为「`entry = "none"` 的元素不再报入口缺失」 |
| 7 | `repo-archi-model` | 「显式 `entry` SHALL 恰为 2 处」 | **反转**：`path` 非空的 `package` / `module` SHALL 各一行 `entry` |
| 8 | `repo-archi-model` | 「三个业务聚合容器 SHALL 为 kind = domain」 | 改为 `composite`；整句重写 |

## 7.2 新增 requirement（本 change 的核心产出）

| spec | 新增 |
|---|---|
| `desktop-archi-model` | 「`path` 与 `entry` 的范围不变式」——I1–I9 全表 + 分级理由 |
| `desktop-archi-model` | 「`path` 范围判定」——文件型 / 目录型、包含、交叉、同根四种关系的定义 |
| `desktop-archi-api` | 「入口三态与实体产出」——三态语义 + 零实体清单（`.i` / 入口级测试 / 架构-代码检查） |
| `desktop-archi-drift` | 「`path` 范围治理开关」——`pathRules` 第三键 + `off` 需理由 |

## 7.3 路径串 / 枚举替换（机械）

| 面 | 量 |
|---|---|
| `INDEX.toml` 提及 | **98 处 / 11 个 spec**（`desktop-archi-api` 43、`archi-agent` 11、`contract-panel` 11、`repo-archi-model` 11、`archi-model` 6、`workspace-layout` 6、其余 10） |
| `graph/model` 提及 | **88 处 / 16 个 spec**（目录不迁移，多数原样保留） |
| `domain` 提及 | 前端 8 处测试 fixture + `element-tree.tsx:117` 图标分支 |
| 根文档 | `AGENT.md:20` / `CLAUDE.md:20` 各 1 行（删 `INDEX.toml` 一词） |

---

# 八 · 验收

## 8.1 机械可判的锚（六条）

| # | 锚 | 判据 | 为什么是锚 |
|---|---|---|---|
| 1 | **4 份 `.i.rs` 逐字节不变** | `artifact_check` 在 `.i.*` 面零差异 | 契约签名未变（§4.2）、落点规则未变（`<entry 目录>/<entry 主干>.i.rs`） |
| 2 | **元素 54 / 关系 127** | `archi_graph` 读数 | 6 行适配不动元素与关系计数 |
| 3 | **零结构诊断** | `diagnostics = []` | 吞并 / 目录整改都不在本次；6 行适配后模型自洽 |
| 4 | **`orphaned` / `mismatched` / `missing` 三列零** | `artifact_check` | 生成物仍合法 |
| 5 | **`status = clean` / `passed = true`** | drift 报告 | 41 条 `apiEntryMissing` 全 warn 且不纳管 |
| 6 | **`entry = "none"` 零 finding** | 对 `Desktop.GeneratedBindings` 单点 | 三态第二态的核心断言 |

## 8.2 允许变化的读数（记账，不算失败）

```
modelHash          变（6 行模型改动；这是唯一应当变化的哈希）
apiEntryMissing    0 → 41（设计阶段 warn，Q1 口径）
4 份 .i.rs 的路径    不变（不因补 entry 而移动）
```

## 8.3 新增测试语料（最小集）

| 面 | 用例 |
|---|---|
| 解析 | `entry = "none"` 合法；`entry = "a"`（无扩展名）`invalidValue`；`entry = [..]` `invalidValue`；`entry = "../x.rs"` `invalidValue` |
| 不变式 | entry 越界 ⇒ 停摆 + 消息点名越界目标；同根声明 ⇒ 停摆 + 消息点名双方 FQN；兄弟交叉 ⇒ `siblingOverlap` warn；父子不包含 ⇒ `ancestorContainment` warn；开关 `off` ⇒ 零 warn |
| 三态 | 未声明 ⇒ 1 条 `apiEntryMissing` warn + 零 `.i`；`"none"` ⇒ 零 finding + 零 `.i`；有值 ⇒ `Resolved` + `.i` 在应生成集 |
| `.i` 归属 | `crates/infra/archi/src/lib.i.rs` ⇒ 归 `Backend.Infra.ArchiRuntime`（entry-keyed，不经 path） |
| 词汇 | `ElementKind::ALL` 长度 3；`DiagnosticKind::ALL` 长度 11；`ArchiDriftKind::ALL` 长度 8；`FileTreeMark::ALL` 长度 4；`EntryAbsence::ALL` 长度 2；`EntryVia` 零命中（已删）；双向对拍 |
| 投影 | `entry = "none"` ⇒ `resolvedEntry.absence = "disabled"` + `problem = null` + `path = null`；未声明 ⇒ `absence = "undeclared"` + `problem` 非空 |
| 接口形状 | `ArchiInterfaceAsset.categories` 六键分布与 `def_shape` 逐项同源（含 `reexport` / `class` / `enum` / `variant` / `scalar` / `object`） |
| 诊断收缩 | `EntryProblem` 恰两值（`Malformed` / `NotOnDisk`）；`OutsidePath` / `Duplicated` 零命中 |

---

# 九 · 执行顺序

```
① 契约相位（proposal / dev-design / code-analyze 且 executor）
   └─ 改 Foundation 两段 description（零 op 增删）

② 词汇层
   ├─ ElementKind 删 Domain（4 → 3）
   ├─ DiagnosticKind +2（entryOutsidePath / duplicatePath）→ 11
   ├─ ArchiDriftKind −1 +2 → 8
   ├─ FileTreeMark −1 → 4
   └─ Owner −1 → 2

③ 解析与模型
   ├─ entry 值面校验（"none" | repo 相对 + 源扩展名）
   └─ EntryState → Absent(EntryAbsence)

④ 机制层
   ├─ 入口解析链塌缩（删候选派生 / 兜底 / Unknown→Rust 猜测）
   ├─ .i 归属改 entry-keyed（删 strip_candidates）
   ├─ I4 / I7 结构化诊断（graph.rs 自实现组）
   ├─ I5 / I6 drift warn + pathRules 开关
   └─ 删 api = none 对入口判据的豁免

⑤ INDEX 删除
   ├─ 代码：§5.6 的 16 个符号
   ├─ 数据：git rm graph/INDEX.toml（必须同批，见 §6.2）
   └─ drift::collect_assets 四类 → 三类

⑥ 数据适配（6 行）
   └─ §6.1 的四行 entry + 一行 entry="none" + 一行 kind

⑦ 生成物与绑定
   ├─ bindings:export（ElementKind union 4 → 3）
   └─ 确认 4 份 .i.rs 逐字节不变

⑧ 验证六锚（§8.1）

⑨ spec 与根文档
   ├─ 8 处硬重写（§7.1）
   ├─ 4 处新增 requirement（§7.2）
   ├─ 98 处 INDEX 提及 + 8 处 domain 提及
   └─ AGENT.md / CLAUDE.md 各 1 行

⑩ 版本
   └─ packages/desktop/package.json +1 patch
```

**⑨ 的量级提醒**：`INDEX.toml` 98 处 / 11 个 spec 是本次最大的文本工作量，其中 90 余处是枚举 / 路径串替换。建议按 spec 文件分批提交，而不是一次全改——这样每批都能 `cargo test` 一次。

---

# 十 · 风险（含裁决后的残余风险）

## 10.1 已识别风险

| # | 风险 | 缓解 |
|---|---|---|
| R1 | **41 条 warn 会让报告变吵**，可能掩盖新出现的真问题 | 报告侧可加「按 kind 折叠」；`status` 不抬（warn 不纳管）。若太吵，可给 `apiEntryMissing` 加一次性的基线豁免清单（但那是另一件事） |
| R2 | **`entry = "none"` 与 `api = none` 语义接近**，未来可能再次被混用 | spec 写明：`api` 答「有无公共 API 契约」，`entry` 答「有无模块入口」；两者正交，四种组合都合法（有 API 无入口 = 库式包根；有入口无 API = 工具 crate） |
| R3 | ~~I5 / I6 的 off 开关会被当永久豁免~~ | **已由 O3 消解**：`reason` 必填非空白 + 形状与 `ignore` 同族（§10.2-O3） |
| R4 | **`path.first()` 的残留消费者**（`module_name`）容易在后续变更中被误删 | 在 spec 明写「`path` 首条 = Rust 透传命名的主根，与入口无关」 |
| R5 | **`domain` 退役后前端 icon 分支要同步** | `element-tree.tsx:117` 的 `NetworkIcon` 分支删除或改判 `composite` |

## 10.2 开放项裁决（O1–O4，已定）

### O1 · `EntryProblem` 与两处出线文案：**收缩到两值，文案单点保留**

原顾虑是「同一判据在装载期与检查期两处出线，文案会分叉」。裁决前先把判据重新归位，顾虑自动消失：

```
I4 OutsidePath  → 装载期停摆  ⇒ 检查期不可达 ⇒ EntryProblem 里不存在
I8 Duplicated   → 装载期停摆  ⇒ 检查期不可达 ⇒ EntryProblem 里不存在
I2 Malformed    → 检查期 warn （保留）      ⇒ EntryProblem::Malformed
③  NotOnDisk    → 检查期 warn （保留）      ⇒ EntryProblem::NotOnDisk
```

⇒ `EntryProblem` **四值 → 两值**（§3.3）。文案面因此只有两处，各自单点、互不重叠：

| 面 | 文案出处 | 内容 |
|---|---|---|
| 装载期 | 新诊断自带 message（`graph.rs` 自实现组） | 点名越界目标 / 双方 FQN——与 `dependsOnAncestor` 同族措辞 |
| 检查期 | `api::entry_problem_reason`（保留，零改动） | 两值文案 |

**MUST NOT** 让装载期诊断复用 `entry_problem_reason`：它的措辞是「声明的 `entry` …」（第二人称指摘），而装载期诊断的口吻是「元素 X 的声明不成立」（第三人称陈述）。强行统一会让其中一处读起来别扭。

---

### O2 · `EntryAbsence` 出线：**出线；`EntryVia` 顺势退役**

调查结果：

```
ArchiResolvedEntry { path, via: Option<EntryVia>, problem }
  └─ 载体：ArchiModuleDetail.resolved_entry
  └─ 前端消费：0（architecture-panel.tsx:40 的 entry.via 是关系边字段，不是本 DTO）
  └─ 真实消费者：agent 工具 archi_module 的序列化响应
EntryVia { Explicit, Convention }
  └─ Convention 的语义是「约定候选命中」——候选派生删掉后**无人能产出它**
```

⇒ 裁决：

```rust
pub struct ArchiResolvedEntry {
    pub path: Option<String>,          // 不变
    pub absence: Option<EntryAbsence>, // 新增：undeclared | disabled
    pub problem: Option<String>,       // 不变
}
// 删 EntryVia（Explicit 也没必要——path 有值即显式；Convention 已死）
```

理由：`via` 的两值里一个死了、另一个退化成 `path.is_some()` 的同义反复。留着就是「一个字段两态，其中一态永假」。`absence` 才是真正需要出线的信息（前端与 agent 都要能区分「设计阶段」与「明说无入口」）。

代价：`bindings:export` 后前端 union 少一个 `EntryVia`、多一个 `EntryAbsence`；3 处测试 fixture 的 `resolvedEntry` 字面量随动。**前端渲染零改动**（当前不读该字段）。

---

### O3 · `pathRules` 的 `off` 是否要理由：**要；且形状与 `ignore` 同族**

```json
{
  "exclude": ["openspec/**"],
  "ignore": [ { "from": "…", "to": "…", "reason": "…" } ],
  "pathRules": {
    "disabled": [
      { "rule": "siblingOverlap", "reason": "存量：views/ 与 components/ 的历史划分待整改" }
    ]
  }
}
```

三条理由：

1. **与 `ignore` 同族**：本仓既有形状已经是「带 `reason` 的条目数组」，`pathRules` 用字符串枚举会造出第二种豁免写法。
2. **缺省即 `warn`**：`disabled` 是**减项**（关掉什么），不是**加项**（开启什么）——空数组 = 全开，零配置即可工作。
3. **`reason` 必填非空白**：`IgnoreRule` 已有先例（「豁免必须可审计」）。否则 `off` 会变成永久静音，与 §10.1-R3 的风险对上了。

`CheckConfig` 从两键 → 三键，仍 `deny_unknown_fields`；`rule` 的值域封闭二值（`siblingOverlap` / `ancestorContainment`），非法值 `Err` 并列全合法值。

---

### O4 · `categories` 列的替代：**搬到 `ArchiInterfaceAsset`**

这是删除 `INDEX.toml` 时**唯一无内存等价物**的列（§5.6 保留清单外的例外）。裁决为**补位**，不让能力净损失：

```
现状：categories 挂在 IndexEntry 上，来自 categories_of(schema) → def_shape 分布
      def_shape 的全仓唯一消费者就是这一列 ⇒ 删 INDEX 即 def_shape 变死代码

补位：ArchiInterfaceAsset 加一个 categories: BTreeMap<String, usize>
      装配点 interface_asset 本就在遍历 $defs 分流 types / reexports
      ⇒ 同一次遍历内多算一次 def_shape，零额外读盘
```

四条理由：

1. **零增量读盘**：`interface_asset` 已经 `serde_json::from_str` + 遍历 `$defs`，加形状分类是同一循环内的 `match`。
2. **载体已对**：`ArchiInterfaceAsset` 现在就回答「这个元素的接口长什么样」（`ops` / `types` / `reexports` / `abstract_note` 六形态判读），形状分布是它的自然延伸。
3. **出线免费**：`ArchiModuleDetail.assets.interface` 已经是 IPC 出线面，前端契约面板已有 interface 段；agent 的 `archi_module` 直接可读。
4. **`def_shape` 保住**：它是「接口形状」判定单点，与 `is_closed_enum` / `union_choices` 同族（`emit` 复用后者）。删它等于把形状判定又散回各处。

**诚实记账**：前端**当前不渲染**该字段（契约面板的形状分布段属迭代项）。这不是死代码——`bindings.ts` 会生成它、`archi_module` 会返回它、agent 可立即用；只是 UI 暂未展示。若将来确认永不需要，删一个 DTO 字段比恢复一整个索引文件便宜得多。

**一个副作用**：`def_shape` 的可见性要从 `fn` 提到 `pub(crate)`（`dto.rs` 调它），`api/mod.rs` 的 `def_shape` 注释里「唯一消费者是 `categories_of`」需改写为「消费者 = `dto::interface_asset`」。

# 十一 · 后续治理（本 change 不做，用户已给方向）

| 项 | 方向 | 可行性已核实 |
|---|---|---|
| `Backend` 缺入口 | **吞并 `Backend.Shell`** | ✅ 无 `dependsOnAncestor` 阻碍。判据是 `from.starts_with("{to}.")`（from 是 to 的子孙才报）；吞并后 14 条边变成 `Backend → Backend.Core.Agent`（父 → 子），方向相反 ⇒ 零诊断 |
| `Desktop` 缺入口 | **吞并 `Desktop.Shell`** | ✅ 同上；且 `Desktop.Shell` 的 5 条文件型 path 全在 `packages/desktop/src/` 之下 ⇒ I4 / I5 全满足 |
| 其余 39 元素 | 补 `entry` | 机械；注意两条规则反转（§7.1 #2 / #7） |
| 容器绑 `path` | P6 允许 | 触发 I5 warn（与其内兄弟文件型 path 交叉）⇒ 需目录整改或开关 |
| 测试文件位置 | test-design 软提示 | 本次不做。仓内实测：Rust 就近同名 190 : entry 伴生 7 : 孤儿 0；前端 127 : 1 |

**吞并的一个语义提醒**：`Backend` 从「纯包根」变成「持代码 + 14 条出边」后，它与 leaf crate（`Backend.Core.Agent`）的形态差异变小——治理时要确认 `kind = package` 仍是最贴切的描述。

---

# 十二 · 关键文件索引

| 面 | 位置 |
|---|---|
| 字段面 / 诊断 | `crates/core/archi/src/parse/toml.rs`（`RawElement` / `ELEMENT_FIELD_NAMES` / `validate_path`） |
| AST | `crates/core/archi/src/model.rs`（`Element.entry` / `.path`） |
| 入口解析链 | `crates/core/archi/src/api/paths.rs`（`entry_candidates` / `resolve` / `entry_state` / `generation_entry` / `generated_path` / `within_path` / `duplicate_root` / `is_repo_relative` / `normalize_root`） |
| 归属 | `crates/core/archi/src/scan/owner.rs`（`OwnerIndex` / `strip_candidates`） |
| 判据 | `crates/core/archi/src/api/check.rs`（`apiEntryMissing` / `api = none` 豁免） |
| 图诊断 | `crates/core/archi/src/graph.rs`（`depends_on_ancestor` / 新的 I4 / I7 落点） |
| drift | `crates/core/archi/src/drift/mod.rs`（`noPath` / `pathNotFound` / `collect_assets`）、`drift/config.rs`（`CheckConfig` 两键） |
| 投影 | `crates/core/archi/src/dto.rs`（`to_element` / `resolve_entry` → `ArchiResolvedEntry`） |
| 写面 | `crates/core/archi/src/edit/mod.rs`（`is_single_model_file_name` / 三态） |
| 路径派生 | `crates/core/foundation/src/layout/mod.rs`（`archi_dir` / `archi_graph_dir` / `*_rel_dir` 族） |
| 契约 | `.dev-team/architecture/models/Backend/Core/{Foundation,Archi}.schema.json` |
| 会话锁面 | `crates/infra/agent/src/compose.rs`（`model_write_lock`） |
| 规则文本 | `openspec/specs/{desktop-archi-model,desktop-archi-api,desktop-archi-api-check,desktop-archi-drift,repo-archi-model}/spec.md` |

---

# 附录 A · 为什么删 `INDEX.toml` 而不是改名

## A.1 `entry` 一词的四个能指

```
entry
├─ ① Element.entry                     = 元素的唯一出入口        ← 本 change 定义的对象
├─ ② INDEX.toml 的 [[entry]]           = 索引的一行记录          ← 唯一的「记录」义，异类
├─ ③ apiFindings[].category = "entry"  = 入口判据分类            (check.rs:70)
└─ ④ FixScope::Entry = "entry"         = 修复对象「入口」        (report.rs:287)
```

①③④ 共享同一内核；只有 ② 是「一条条目」。要让位的是 ②，不是模型字段。

## A.2 五条证据：它是只写不读的文件

```
write ─► schema.rs  document["entry"] = ArrayOfTables   ← 唯一生产点（1 行）
read  ─► ∅
         ├─ IndexEntry 零 serde derive（无 Deserialize）
         ├─ 全仓零 read_to_string(INDEX) + 零 toml::from_str 于索引
         └─ 非测试引用仅 3 处，全是路径级：
            diff.rs（枚举「有没有这文件」）、drift/mod.rs（算 hash）、paths::index_path
```

1. **零读者**：前端只在 UI 字符串里出现 `"INDEX.toml"`。
2. **每列都有内存等价物且已出线**：`status` → `ArchiApiRef.status`；`types`/`ops` → `interface_asset`；`degraded` → `degraded_marks`；`schema`/`generated` → `api_ref` 两路径。唯一例外是 `categories`——已裁决搬到 `ArchiInterfaceAsset`（§10.2-O4），能力不净损失。
3. **信噪比极差**：48 条 = 13 `declared` + 35 `absent`；442 行里约 330 行只承载一个 bit「这个元素没有 schema」，而该 bit 由 `schemaMissing` / `api_ref` 免费回答。
4. **自我否认的 review 价值**：头注释逐字写「本文件与 `*.i.*` 的 diff 视为**机械噪声**」——为守零 diff 而入库，却声明 diff 不可读。
5. **那条零 diff 门不在 CI 上**：`check` 链 = `server:check && bindings:export && client:check`（fmt / clippy / bindings / knip），`artifact_check` 只由 IPC 与 agent 工具按需触发。

## A.3 它为什么存在：三条自指闭环

| 理由 | 自指性 |
|---|---|
| 「冷启动要有东西可报」 | `missing` 恒含 INDEX ⇒ 制造「建过东西」的错觉；真缺口由 `schemaMissing` 覆盖 |
| 「孤儿扫描需要一个根」 | `api_dir_artifacts` 递归找 `<graph>/**/INDEX.toml` —— 扫描面因文件存在而存在 |
| 「`assets_hash` 四类覆盖」 | 第四类就是它自己 |

## A.4 真会失去的两样（记账）

1. **git 可见的跨元素契约面聚合快照**。`.i.rs` 只 4 份、`.i.ts` 0 份，48 元素的契约状态没有单点 diff 面。缓解：可按需重建（一条 IPC / agent 工具调用）。
2. **「契约面从未生成过」的哨兵**（`categories` 的替代见 §10.2-O4）。冷启动时 `missing = ["INDEX.toml"]` 是唯一提示。删除后应生成集为空 ⇒ 三列全空是**正确**读数；「契约面是否启用」由 `schemaMissing` / `docMissing` 判据轴回答。需同步 5 处表述（`api/mod.rs` / `dto.rs` `ArchiApiCheck.missing` doc / `contract-panel.tsx` / `archi_tool_test` 两处）。

---

# 附录 B · 被否决的方案

## B.1 给 `[[entry]]` 改名（→ `[[record]]` / `[[item]]` / `[[row]]`）

技术上很便宜（写盘 1 行 + 6 处测试字面量 + 1 句 spec + 一次生成物 diff），但它只是**把异类搬到新词**：文件本身仍只写不读。故降级为「若将来一定要保留索引文件」的备选。

`[[node]]` 另被否决，四条理由：

| 理由 | 说明 |
|---|---|
| ① **`node` 在域内已三义饱和** | `NodeMark`（画布节点标记）/ `FileTreeMark`（文件树归属标记，明文「与 `NodeMark` 同名不同义、MUST NOT 复用」）/ 前端 6 个组件族（`ArchitectureNode` / `ElementNode` / `ElementTreeNode` / `NodeRelationGraph` …） |
| ② **会制造「节点集合两个来源」且数量不等** | `element` 表 54 vs `index_entries` 48（跳过 6 个空 `path` 容器）。叫 node 后每个读者都要先问「为什么少 6 个」 |
| ③ **`graph/` 不是「顶点集合」，是数据区** | 顶点与边都在 `model/`；INDEX 一条边都没有 |
| ④ 唯一成立点 | 负空间保险（`node` 不是 `RawDocument` 合法键）；但 `record` / `item` 同样满足 |

占用核查：`record` 零占用（首选）；`item` 只作局部迭代变量；`row` 零占用；`registry` / `snapshot` / `asset` / `element` / `module` 均已占。

## B.2 目录塌缩 `graph/model/` → `graph/`

| 项 | 塌缩方案 |
|---|---|
| 收益 | 少一层目录 |
| 代价 1 | 删 `MODEL_DIR_NAME` + `archi_graph_model_dir` + `archi_graph_model_rel_dir`，**108 处引用 / 26 文件**机械替换 |
| 代价 2 | **`graph/` 与 `models/` 变成并排的两个「模型味」名字**（`graph/` 里没有图、`models/` 里没有模型）——改动**新引入**的命名紧张 |
| 代价 3 | `graph/` 从此没有「可放其他东西」的余地：任何 `.toml` 落地即被 `parse_dir` 当模型解析 |
| 净判断 | 收益（少一层）< 代价（108 处 + 新命名紧张）⇒ 不做。若将来把 `models/` 改名 `assets/`，可与塌缩合并成一次 `foundation::layout` 大改 |

## B.3 模型直接落 `architecture/*.toml`

`architecture/` 会混装 `config.json` / `decisions/` / `models/` / 六个 toml，收面判据「一级 `*.toml`」失去专属目录保护，且 `is_archi_rel_path` 的「前两段」口径（orchestration 归档冲突分流在用）会被迫重审。**否决**。

## B.4 把索引改成 IPC 内存投影（`ArchiApiIndex` DTO）

严格优于删除的只有一条：让这批数据**第一次有读者**（契约面板）。代价是新增 DTO + 前端渲染 + bindings 再生成。当前无消费需求 ⇒ **不选**，但若将来 §10.2-O4 要做「接口形状分布」，这是它的天然载体。

## B.5 `entry` 必填的强制点选「解析期」

`RawElement.entry: String`（去 `Option`）会让缺 entry 即 `missingField` ⇒ 整图停摆，外部工作区的旧模型全炸。`path` / `entry` 是外部工作区也能写的开放字段，解析期收紧等于对外不兼容 ⇒ **选判据 + 写面**（`archi_element` 拒建无 `entry` 的 `module`/`package`）。

---

# 附录 C · 实测数据

## C.1 四条「范围」原则的机械校准（现有 6 个模型文件）

```
① 父包含子（P5）                                        0 处违例
② 兄弟 path 交叉（P4）                                  0 处违例
③ 最强形式：任意两元素范围相交 ⇒ 必存在 FQN 祖先关系        0 处违例
④ 父子 path 相等（严格包含反例）                          0 处
⑤ 同一元素自身多条 path 互相重叠                          0 处
```

## C.2 基线读数

| 指标 | 值 |
|---|---|
| 元素 | 54 = `package` 18 / `module` 30 / `composite` 5 / `domain` 1 |
| `path` 非空 | 48；空 6 = 5 `composite` + 1 `domain` |
| 显式 `entry` | 2（`Backend.Shell` / `Backend.Tools.ExportBindings`） |
| 多条目 `path` | 1 处（`Desktop.Shell` 5 条） |
| 生成物 | `.i.rs` 4 份、`.i.ts` 0 份、`INDEX.toml` 1 份（442 行 / 48 条） |
| `INDEX.toml` 提及 | 98 处 / 11 spec；`graph/model` 88 处 / 16 spec |
| 源文件（剔 target） | 809；无主 19 |
| 测试文件 | Rust `*_test.rs` 194（就近同名 190 / entry 伴生 7 / 孤儿 0）；前端 `*.test.ts*` 128（就近 127 / entry 伴生 1） |

## C.3 三个「永远没有 entry」的元素（P1 的直接后果）

| 元素 | kind | api | 直属源文件（剔 target） | 为什么没有入口 |
|---|---|---|---|---|
| `Backend` | package | declared | **10** = `build.rs` + `specta-zod-patched/**` | 树根 + 兜底归属；真正的 crate 根已归 `Backend.Shell` |
| `Desktop` | package | declared | **53** = `hooks/**` + `lib/**` + `file-viewer.tsx` 及测试 | 兜底归属；`src/main.tsx` 同时是 `Shell` 的 path 成员 |
| `Desktop.GeneratedBindings` | module | **none** | 3 个生成叶子文件，无 `index.ts` | 生成物目录没有模块入口 |

这三个正是 `entry` 三态存在的理由：前两个是「无入口的兜底范围」，第三个是「明说无入口」。

## C.4 契约面

```
Foundation.schema.json  op：is_archi_rel_path / archi_rel_dir / archi_models_rel_dir /
                        archi_graph_rel_dir / archi_graph_model_rel_dir /
                        workspace_identity_segment / is_pruned_dir_name /
                        is_reserved_path / is_set   （9 个）
Archi.schema.json       op：is_identifier / is_fqn   （2 个）—— 入口解析链**未进契约**
lib.i.rs 见证行         Foundation 9 / Archi 2 / Notification 0 / ArchiRuntime 2
```

⇒ 本次机制改造零契约签名变更，4 份 `.i.rs` 逐字节不变。

---

# 附录 D · 与本次无关但已发现的事实（供后续参考）

| # | 事实 | 说明 |
|---|---|---|
| D1 | `desktop-archi-api` 场景「本仓入口面实测 46/45/1/0」仍称「三处显式 `entry`」 | `archi-api-gen` 已退役（`7643f5b1`），现状 2 行 `entry` / 48 个 `path` 非空 / 54 元素。`repo-archi-model:32` 已同步为「恰 2 处」——同一事实两套读数 |
| D2 | `Backend` 的 10 个直属文件里 9 个是 `specta-zod-patched` | `repo-archi-model` 已登记为「既有已知缺口，不在本变更补齐」的 vendored 上游 crate。P1 逼着 `Backend` 显式表态后，这条缺口会自动变成可见提醒 |
| D3 | `validate_path` 只守 `package` 上界，`module ≥ 1` 不校验 | 本 change 通过 I3（`path` ≥ 1 条）补上，但级别是 warn（`noPath`） |
| D4 | `EntryForm` / `ts_import_specifier` 是待接线形态 | `form` 三值已派生、specifier 已实现，但本仓 `.i.ts` 为零 ⇒ 输出「MUST NOT 被当作真值」 |
