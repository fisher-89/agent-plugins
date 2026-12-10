//! 模块资产与生成物路径单点：`<root>` 归一、资产落点（`<叶段>.md` 文档 /
//! `<叶段>.schema.json` 接口，文件名只取 FQN 叶段）、生成物落点、入口三态与形态判定、
//! 范围判据原语、TS import specifier、跨域 `$ref` 相对前缀。
//!
//! **几乎全是路径运算，零 IO**：[`entry_state`] 的存在性探测是唯一例外——它必须看盘
//! 才能回答「入口在不在」；[`generation_entry`]（声明即信任）零读盘。资产目录经
//! [`foundation::layout::archi_models_dir`] 派生：本文件 MUST NOT 行内拼 `models` 段，
//! MUST NOT 手算 `../` 层数（值形态由本文件单点产出，消费方零字面量）。
//!
//! **`entry` = 元素的唯一出入口（三态）**：未声明（设计阶段）/ [`ENTRY_NONE`]（明说无入口）
//! / 单个 repo 相对路径（有入口）。入口派生**只读显式 `entry`**——约定候选（目录内
//! `index.ts(x)` / `src/lib.rs`）已不存在，`path` MUST NOT 参与入口推导。
//!
//! **`path` = 元素的覆盖范围**：多值、目录型或文件型；首条只经 [`main_root`] 作「根在哪」
//! 的取值（透传命名与 crate 名诊断），MUST NOT 参与入口或落点派生。
//!
//! **生成物落点 = 实现入口同级**（`<入口目录>/<入口主干>.i.<ext>`）：元素根路径只回答
//! 「根在哪」；`#[path]` 的值因此恒为文件名（零 `../`）。
//!
//! **范围判据单一实现**（[`range_covers`] / [`ranges_overlap`] / [`ranges_strictly_held`] /
//! [`within_path`]）：落位（I4）、同级互不包含（I5）、子范围严格包含（I6）共用同一份归一
//! 与前缀比较，MUST NOT 在 `graph` / `drift` / 写面各写一份 trim 或前缀比较。
//!
//! **路径形态校验是四类派生的共同前置**：[`contract_path`] / [`schema_path`] /
//! [`generated_path`] / [`entry_state`] 一律**可失败**（非法形态 → `None` /
//! `EntryState::Invalid`）。理由是
//! `Path::join` 的语义：base 被绝对路径 / 盘符**替换**、`..` 段会**上溯**——放行即
//! 让「证据在盘」的探测越出仓库（任意文件读），也让工具 crate 的写盘面落成任意文件
//! 写。判据与 `scan::rust::normalize_rel` 同一条纪律（repo
//! 相对：`/` 分隔、无绝对前缀、无盘符、无 `.` / `..` / 空段），MUST NOT 靠调用方自觉。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use foundation::layout::archi_models_dir;

use super::SCHEMA_FILE_SUFFIX;
use crate::dto::{ArchiElement, EntryAbsence};

/// `entry` 的第二态字面量（「明说无入口」）——**唯一持有者**：解析期值面、入口三态
/// 判定与跨元素唯一判据都读它，MUST NOT 在别处手写该字面量。
///
/// 判序纪律：**先比原文再归一**——`"./none"` 归一后也是 `"none"`，若先归一会给「明说
/// 无入口」开出第二种写法。
pub(crate) const ENTRY_NONE: &str = "none";

/// 入口形态（封闭三值）：只由**入口自身**派生（[`form_of`]），供 `EmitTarget.form`
/// （入口形态投影；TS specifier 由入口到入口派生，见 [`ts_import_specifier`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryForm {
    /// `<dir>/src/lib.rs`（crate 形态）
    Crate,
    /// `<dir>/mod.rs` / `<dir>/index.ts(x)`（目录形态）
    SubdirModule,
    /// 其余（单文件模块 / 未接线的形态）
    SingleFile,
}

/// 入口不可用的理由（封闭二值）：与 `apiEntryMissing` 的两条理由一一对应（形态 /
/// 存在）。落位（I4）与跨元素唯一（I8）在装载期停摆，检查期根本看不到那样的图，故
/// 不在本枚举内。
///
/// 每个变体自带载荷（`entry` 是归一后的声明值），判据结论因此自带措辞素材——`check`
/// 不再回读模型字段拼文案。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryProblem {
    /// 声明的 `entry` 不是 repo 相对 POSIX 形态（基准判据）
    Malformed {
        /// 归一后的声明值
        entry: String,
    },
    /// 声明的入口不在盘上（存在判据；契约先行合法）
    NotOnDisk {
        /// 归一后的声明值
        entry: String,
    },
}

/// 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）。
///
/// `Resolved` 的 `form` 只供 `EmitTarget.form`（TS 侧形态位，本期零 `.i.ts` 实例），
/// `entry` 是落点派生与取数的唯一输入；`Absent` 是**合法终态**（该元素不参与契约面），
/// 且两值可分（未声明 = 设计阶段；`none` = 明说无入口）——MUST NOT 用 `api = none` 冒充。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryState {
    /// 可用入口：形态位 + repo 相对入口路径
    Resolved {
        /// 入口形态（只由入口自身派生）
        form: EntryForm,
        /// 入口的 repo 相对 POSIX 路径
        entry: String,
    },
    /// 有入口事实但被判不可用（两理由各带载荷）
    Invalid(EntryProblem),
    /// 无入口事实（未声明 / 明说无入口）
    Absent(EntryAbsence),
}

/// 生成物种类（封闭二值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedKind {
    /// `<入口主干>.i.rs`
    Rust,
    /// `<入口主干>.i.ts`
    TypeScript,
}

impl GeneratedKind {
    /// 生成物文件扩展名。
    fn extension(self) -> &'static str {
        match self {
            GeneratedKind::Rust => "rs",
            GeneratedKind::TypeScript => "ts",
        }
    }
}

/// 源文件语言（封闭三值；按扩展名判定）。
///
/// 两个消费面对 `Unknown` 的处置不同，且都由本文件的单点函数回答：
/// - **取数面**（[`crate::api::extract`]）：`Unknown` → 零符号（不猜测语法）；
/// - **生成物面**（[`generated_kind`]）：`Unknown` → `None`（无生成物种类可派生）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// `.rs`
    Rust,
    /// `.ts` / `.tsx` / `.js` / `.jsx`
    TypeScript,
    /// 其余（取数面按「零符号」处置；生成物面见 [`generated_kind`] 的 `None`）
    Unknown,
}

/// 元素范围条目归一：`\` → `/`、循环剥前导 `./`、去尾 `/`。
///
/// **MUST NOT 去文件扩展名**——扩展名是**型态判据**（[`range_covers`] 与
/// [`within_path`] 据此区分文件型 / 目录型范围），剥掉它就会把单文件范围降级成目录型。
pub fn normalize_root(raw: &str) -> String {
    let unified = raw.replace('\\', "/");
    let mut trimmed = unified.as_str();
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    trimmed.trim_end_matches('/').to_owned()
}

/// `<root>` 末段（`crates/infra/archi` → `archi`、`views/welcome-view.tsx` →
/// `welcome-view.tsx`）——**只服务 Rust / TS 透传命名**（D40），MUST NOT 参与生成物
/// 文件名或 `#[path]` 值（后者是入口主干的函数，见 [`generated_path`]），MUST NOT 取
/// FQN 末段。
///
/// **纯派生、零形态判据**：透传名字对任意末段都成立，故本函数不校验字符集、零改名。**进目标
/// 语言源码时的形态闸按语言分列**：Rust 侧由 [`rust_module_path`] 对派生出的**全部模块段**
/// 过 `is_module_segment`（**形态且非关键字**，语法位置只收标识符）、TS 侧经
/// `emit::ts::ts_string_literal` 转义（字符串字面量任意文本都有安全形态、**零筛选**）。
/// `checked_root` 只判整条 `<root>` 的段结构、**不判**任何段的字符集，故 MUST NOT 拿它当
/// 「可进源码」的形态依据。
pub fn module_name(element_root: &str) -> String {
    let normalized = normalize_root(element_root);
    let tail = normalized.rsplit('/').next().unwrap_or("");
    tail.to_owned()
}

/// Rust 关键字封闭集（**38 严格关键字 + 13 保留字 = 51**）：[`is_module_segment`] 的第二
/// 判据项。
///
/// 定值依据是**行为判据**——逐条以 `rustc --edition 2021` 试 `mod <词>;` 是否报错，因此
/// `async` / `await` / `dyn` / `try` 这类跨 edition 分档的条目也一并纳入（宁可多拒：被拒的
/// 合法形态降级为注释，而放行一个关键字会产出不可编译文本）。**MUST NOT 把本表散进
/// `matches!` 长臂**（那样无法逐值对拍），**MUST NOT 引入第二份关键字表**（`contract::verify`
/// 的闸一判契约文本名字、只管字符集，关键字不在其射程）。
///
/// 前 38 项是**严格关键字**（含 `async` / `await` / `dyn` 这三个 2018 edition 起升为关键字
/// 的条目），后 13 项是**保留字**。两段之间不插行注释——`rustfmt` 会把行尾注释挂到前一项
/// 上，使逐值对拍（`grep` 一段一项）失真。
const RUST_KEYWORDS: [&str; 51] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// `module_name` 的末段是否可作 **Rust 模块段**——「路径派生的模块名进 Rust 源码」的唯一
/// 形态闸（`pub use <模块路径>::<名>` 的模块段是**语法位置**）。
///
/// 判据是**合取二项**：① 形态 `[A-Za-z_][A-Za-z0-9_]*`（**空串不合法**）；② **不在
/// [`RUST_KEYWORDS`] 内**。只判字符集不够——`crate` / `self` / `super` / `fn` / `mod` /
/// `type` / `impl` / `use` / `loop` 一类全部通过正则，而 `pub use crate::loop::X;` **不可
/// 编译**（本仓真实形态：`crates/infra/agent/src/sdk/mod.rs` 的 `pub(crate) mod r#loop;`）。
///
/// **只有合法 / 拒绝两态，零归一化、零第二形态**：清洗字符集（`-` → `_`、剥扩展名）就是第二
/// 套命名（D40 明禁），且会制造「静默错配」；产出 `r#<段>` 同样被否——[`module_name`] 的
/// 消费面是 **Rust 透传模块路径**与 **TS 透传 `<name>`**，两处都只接受原样末段（清洗或加
/// 前缀会与目标元素的真实模块名错配）。故正解是拒绝：不合法时装配点
/// （`api::module_refs` 的 Rust 分支）令该目标不入透传查表，渲染器只留
/// `// 透传自 <FQN>` 注释（与「模型里没有该元素」同一条降级通路）。
///
/// **为什么 TS 侧不用它**：TS 的 specifier 落在**字符串字面量**里（`from '<specifier>'`），
/// 任意文本都有安全形态——经 `emit::ts::ts_string_literal` 转义即可，且带扩展名的末段
/// （`views/architecture.tsx` → `./architecture.tsx.i`）本就是**合法且必需**的 TS 引用形式。
/// 拿本条去筛 TS 会误杀前端 barrel 对单文件元素的合法透传，故两语言的闸**刻意不对称**：
/// Rust 侧拒绝（语法位置）、TS 侧转义（字面量）。
///
/// **与 `contract::verify` 的 `is_identifier`（D45 闸一）事实源不同**：那条判**契约文本里
/// 写的名字**（装载期、`ApiError::Contract`、文案点名 fence 行、只管字符集，**关键字不在其
/// 射程**——契约名不是源码名），本条判**路径派生的模块段**（装配期、降级为注释）。
/// `paths` 是 `api` 的地基层（`contract` / `schema` / `check` / `emit` 全都依赖它），MUST NOT
/// 反向依赖 `contract` 去复用一个判据函数。
pub(crate) fn is_module_segment(token: &str) -> bool {
    let mut characters = token.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    if !characters.all(|character| character.is_ascii_alphanumeric() || character == '_') {
        return false;
    }
    !is_rust_keyword(token)
}

/// `token` 是否命中 [`RUST_KEYWORDS`]——「本地标识符是否需要 `r#`」的**唯一词表入口**。
///
/// 与 [`is_module_segment`] 分工明确：那条判「字符集 ∧ 非关键字」（路径派生的模块段是语法
/// 位置，关键字一律拒），本条只回答「是不是关键字」这一半——`emit` 侧的字段名派生
/// （`camelCase` → `snake_case` 后按需加 `r#`）要的是这一半。两个消费面共用同一张词表，
/// MUST NOT 在 `emit` 里自抄第二份（否则模块段与字段位的判定会分叉）。
///
/// 四不可 raw 的词（`self` / `Self` / `super` / `crate`）不在本函数分档：它们在装载期写闸
/// （`schema::verify_closed_vocabulary`）即被拒收，故本函数无需分档。
pub(crate) fn is_rust_keyword(token: &str) -> bool {
    RUST_KEYWORDS.contains(&token)
}

/// Rust 透传模块路径（`crate::<相对 crate src 的逐段路径>`）——`pub use` 的模块段单点
/// （D40）。
///
/// - `.../archi/src` → `crate`（crate 根）
/// - `.../archi/src/api/drift` → `crate::api::drift`（深层模块按路径段派生）
/// - `.../archi/src/api/drift.rs` → `crate::api::drift`（单文件模块取主干）
/// - `.../archi/src/api/mod.rs` → `crate::api`（`mod.rs` 收尾取父目录链）
/// - `.../archi`（crate 目录，无 `src` 段）→ `crate::archi`（既有形态）
///
/// **MUST NOT 由目标 FQN 派生**：FQN 的点分段不是 Rust 路径。派生结果必须整段可作模块
/// 段（[`is_module_segment`]：标识符且非关键字），否则 `None`——调用方据此降级为注释，
/// MUST NOT 产出不可编译的 `pub use`。无 `src` 段时只取末段（crate 目录形态）。
pub fn rust_module_path(element_root: &str) -> Option<String> {
    let normalized = normalize_root(element_root);
    if normalized.is_empty() {
        return None;
    }
    let mut segments: Vec<&str> = normalized.split('/').collect();
    if let Some(last) = segments.last().copied() {
        match last {
            "lib.rs" | "main.rs" | "mod.rs" => {
                segments.pop();
            }
            _ if last.ends_with(".rs") => {
                let stem = last.strip_suffix(".rs")?;
                if stem.is_empty() {
                    return None;
                }
                *segments.last_mut()? = stem;
            }
            _ => {}
        }
    }
    let module_segments: Vec<&str> = match src_index(&segments) {
        Some(index) => segments[index + 1..].to_vec(),
        None => segments.last().copied().into_iter().collect(),
    };
    if module_segments.is_empty() {
        return Some("crate".to_owned());
    }
    if !module_segments
        .iter()
        .all(|segment| is_module_segment(segment))
    {
        return None;
    }
    Some(format!("crate::{}", module_segments.join("::")))
}

/// 路径中最后一个精确 `src` 段的索引（crate 源的布局锚点）。
fn src_index(segments: &[&str]) -> Option<usize> {
    segments.iter().rposition(|segment| *segment == "src")
}

/// FQN 的**分层目录段**（FQN 段链去掉叶段）：`Backend.Core.Foundation` →
/// `["Backend", "Core"]`、`Desktop.Components.Agent` → `["Desktop", "Components"]`；
/// 单段 FQN（包根，如 `Backend`）→ `[]`（落契约目录根）；空串 → `None`。
///
/// 根段就是包级元素本身（`Backend` / `Desktop`），它参与目录分层（`Backend/Core/`、
/// `Desktop/Components/Agent/`）——不再被剥掉。目录与元素身份**解耦**：父子层级由段链
/// 镜像，元素身份仍是 FQN（文件名只取叶段，祖先链由目录承载），同名段
/// （`Backend.Core.Agent` 与 `Desktop.Components.Agent`）因而落在不同层次、互不混装。
pub fn dir_segments(fqn: &str) -> Option<Vec<String>> {
    let segments: Vec<&str> = fqn.split('.').collect();
    if fqn.is_empty() {
        return None;
    }
    Some(
        segments[..segments.len() - 1]
            .iter()
            .map(|segment| (*segment).to_owned())
            .collect(),
    )
}

/// 契约目录本身（== `<archi_models_dir>`：分层目录段与 `<叶段>.md` / `.schema.json` 的
/// base）——本文件是它的唯一派生点。
pub fn directory(root: &Path) -> PathBuf {
    archi_models_dir(root)
}

/// 语言 → 生成物种类（分派单点；MUST NOT 让调用方各自 match 语言再拼
/// [`GeneratedKind`]）。
///
/// **输入是入口的扩展名**。`Unknown` → `None`（该入口派生不出生成物种类）：显式 `entry`
/// 若指向 `.md` 一类非源文件，取数面本就零符号、渲染侧也无形态可承接——静默按 Rust 渲染
/// 会让「入口写错了」变成「生成物看着正常」，那是比少一份生成物更坏的静默失败。
pub fn generated_kind(language: Language) -> Option<GeneratedKind> {
    match language {
        Language::TypeScript => Some(GeneratedKind::TypeScript),
        Language::Rust => Some(GeneratedKind::Rust),
        Language::Unknown => None,
    }
}

/// 生成物的 repo 相对落点（`<入口目录>/<入口主干>.i.<ext>`）——落点派生的**唯一实现**。
///
/// 入参是**入口**而非元素根：落点是入口的单值函数（无入口即无路径可派生）。`<入口主干>`
/// = 文件名最后一次 `.` 之前的部分（无 `.` 或主干为空 → 整个文件名，MUST NOT 丢文件名）。
/// 形态非法 → `None`（同 [`checked_root`] 的判据，见模块 doc 的安全边界）。
pub(crate) fn generated_rel(entry: &str, kind: GeneratedKind) -> Option<String> {
    let entry = checked_root(entry)?;
    let (directory, file) = match entry.rsplit_once('/') {
        Some((directory, file)) => (Some(directory), file),
        None => (None, entry.as_str()),
    };
    let stem = match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => file,
    };
    let name = format!("{stem}.i.{}", kind.extension());
    Some(match directory {
        Some(directory) => format!("{directory}/{name}"),
        None => name,
    })
}

/// 文件名是否**形如生成物**（末段 `<主干>.i.<ext>`、`ext ∈ {rs, ts, tsx, js, jsx}`、
/// 主干非空）——孤儿扫描的命名判据单点。
///
/// **刻意比 [`generated_rel`] 宽**：落点只产 `.rs` / `.ts`（[`GeneratedKind`] 二值），本
/// 判据要**发现**历史遗留的 `.i.tsx` / `.i.js`——它们是应当清理的旧生成物，漏掉会让孤儿
/// 扫描永远看不见它们。
pub(crate) fn is_generated_file_name(name: &str) -> bool {
    if !crate::scan::is_source_file(name) {
        return false;
    }
    let Some((stem, _)) = name.rsplit_once('.') else {
        return false;
    };
    stem.rsplit_once('.')
        .is_some_and(|(module, marker)| marker == "i" && !module.is_empty())
}

/// FQN 叶段（最后一个点分段）——契约资产文件名的主干。
///
/// 祖先链已由目录镜像（[`dir_segments`]），文件名再带全 FQN 会把同一段前缀在路径里
/// 累计两次（`Desktop/Components/Agent/Desktop.Components.Agent.AgentInput.md`），深层
/// FQN 很快顶到 Windows 的 `MAX_PATH`。目录 + 叶段仍唯一：同目录同叶段 ⟺ 同 FQN。
pub fn leaf_name(fqn: &str) -> &str {
    fqn.rsplit('.').next().unwrap_or(fqn)
}

/// 文档（资产①）路径：`<archi_models_dir>/<分层目录段…>/<叶段>.md`。
///
/// **落点恒由 FQN 派生，与 `api` 状态、模型 `doc` 字段都无关**——`declared` 与 `none`
/// 元素共用这一条派生（`doc` 是零判据读者的呈现事实，不进派生面）。
///
/// FQN 形态非法（空 / 含路径分隔符 / `.` 或 `..` 段 / 绝对前缀）→ `None`：FQN 同时
/// 充当**分层目录段与文件名锚**，放行即让下层的 `is_file()` 探测与工具 crate 的写盘
/// 越出契约目录。
pub fn contract_path(root: &Path, fqn: &str) -> Option<PathBuf> {
    if !is_fqn(fqn) {
        return None;
    }
    Some(dir_of(root, fqn).join(format!("{}.md", leaf_name(fqn))))
}

/// 接口（资产②）路径：与文档同目录的 `<叶段>.schema.json`（形态判据同
/// [`contract_path`]）。**它是手写真相，不是生成物**。
pub fn schema_path(root: &Path, fqn: &str) -> Option<PathBuf> {
    if !is_fqn(fqn) {
        return None;
    }
    Some(dir_of(root, fqn).join(format!("{}{SCHEMA_FILE_SUFFIX}", leaf_name(fqn))))
}

/// 接口定义文件的 repo 相对路径（`<archi_models_rel_dir>/<分层目录段…>/<叶段>.schema.json`）
/// ——错误文案与报告里的「文件」口径（`validate_schema` 无 root 入参，用它代替）。
pub fn schema_rel(fqn: &str) -> Option<String> {
    if !is_fqn(fqn) {
        return None;
    }
    let mut segments = dir_segments(fqn).unwrap_or_default();
    segments.push(format!("{}{SCHEMA_FILE_SUFFIX}", leaf_name(fqn)));
    Some(format!(
        "{}/{}",
        foundation::layout::archi_models_rel_dir(),
        segments.join("/")
    ))
}

/// 接口文件名主干（剥 `.schema.json` 的**唯一**后缀切分点；非该后缀 → `None`）。
fn schema_stem(file_name: &str) -> Option<&str> {
    file_name.strip_suffix(SCHEMA_FILE_SUFFIX)
}

/// 接口文件相对路径（**相对 `<archi_models_dir>`**）→ 元素 FQN 的**唯一**反查：
/// 分层目录段 + 文件主干（叶段）以 `.` 连接。
///
/// 反查必须看**整条相对路径**——文件名只剩叶段，单看文件名分不清 `Backend.Core.Agent`
/// 与 `Desktop.Components.Agent`。主干带点（旧式 `<FQN>.schema.json`）、缺后缀、空段、
/// `..` / 绝对前缀一律 `None`：那不是派生落点，拒绝即让写闸不把非规范位置的文件当接口。
///
/// 消费面两处：写闸（`write` / `edit` 落盘前从路径反查 FQN）与
/// [`super::reexport_target`]（跨元素 `$ref` 的文件部分反查目标元素）。MUST NOT 出现
/// 第二份后缀切分。
pub fn schema_fqn(relative: &Path) -> Option<String> {
    let mut segments: Vec<&str> = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(segment) => segments.push(segment.to_str()?),
            _ => return None,
        }
    }
    let file = segments.pop()?;
    let stem = schema_stem(file)?;
    if stem.contains('.') {
        return None;
    }
    segments.push(stem);
    let fqn = segments.join(".");
    is_fqn(&fqn).then_some(fqn)
}

/// 元素生成物路径（绝对）：[`generated_rel`] 的 `root` 锚定形态。
///
/// 落点派生只在 [`generated_rel`] 一处（`#[path]` 的值即该结果的文件名，零 `../`）；
/// 形态非法 → `None`（同 [`checked_root`] 的判据，见模块 doc 的安全边界）。
pub fn generated_path(root: &Path, entry: &str, kind: GeneratedKind) -> Option<PathBuf> {
    Some(root.join(generated_rel(entry, kind)?))
}

/// 入口解析的**检查面**：判据 / 投影 / `bootstrap` / `element_symbols` 的唯一入口——
/// 要求入口**在盘**。
///
/// 与 [`generation_entry`]（生成面）共用 [`resolve`] 的同一条链（三态判定与形态派生零
/// 副本），唯一差别是存在判据。MUST NOT 在此新增第二份判定。
pub fn entry_state(root: &Path, element: &ArchiElement) -> EntryState {
    resolve(root, element, true)
}

/// 入口解析的**生成面**：生成物渲染的唯一入口——**声明即信任**（声明的入口跳过在盘
/// 判据，契约先行的新模块因此获得生成物）。
///
/// 与检查面的差别只有 `require_present`：MUST NOT 在此新增第二条派生规则。
pub fn generation_entry(root: &Path, element: &ArchiElement) -> EntryState {
    resolve(root, element, false)
}

/// 入口三态判定的**唯一判定点**：**读盘只在此**（`is_file`）。
///
/// 判序固定（MUST NOT 增分支）：原文 `"none"` → 第二态；否则归一（形态非法 ⇒
/// [`EntryProblem::Malformed`]）→ 检查面的在盘判据（缺 ⇒ [`EntryProblem::NotOnDisk`]）
/// → `Resolved`。
///
/// 落位（I4）与跨元素唯一（I8）**不在这里**：两者是装载期停摆判据
/// （[`crate::graph::ModelGraph::diagnostics`]），检查期根本看不到那样的图。
fn resolve(root: &Path, element: &ArchiElement, require_present: bool) -> EntryState {
    let Some(declared) = element.entry.as_deref() else {
        return EntryState::Absent(EntryAbsence::Undeclared);
    };
    if declared == ENTRY_NONE {
        return EntryState::Absent(EntryAbsence::Disabled);
    }
    let normalized = normalize_root(declared);
    let malformed = checked_root(declared).is_none() || !crate::scan::is_source_file(&normalized);
    if malformed {
        return EntryState::Invalid(EntryProblem::Malformed { entry: normalized });
    }
    if require_present && !root.join(&normalized).is_file() {
        return EntryState::Invalid(EntryProblem::NotOnDisk { entry: normalized });
    }
    EntryState::Resolved {
        form: form_of(&normalized),
        entry: normalized,
    }
}

/// 落位判据（I4）：入参是**路径条目列表**（不是元素），供 `graph` 的装载期停摆与检查期
/// 共用同一口径。
///
/// 目录分支只对非源文件形态的 `path` 条目生效（判据 = [`crate::scan::is_source_file`]
/// 的扩展名白名单，与枚举面同源），故「文件型根声明同目录的另一个文件」自然不成立，
/// 也不会出现「`views/welcome-view.tsx/xx.rs` 被前缀匹配放行」的形态。`path` 条目形态
/// 非法时该条不成立。
pub(crate) fn within_path(paths: &[String], entry: &str) -> bool {
    let normalized = normalize_root(entry);
    if normalized.is_empty() {
        return false;
    }
    paths.iter().any(|path| {
        let candidate = normalize_root(path);
        is_repo_relative(&candidate) && range_covers(&candidate, &normalized)
    })
}

/// 范围包含判据（I4 / I6 同源）：目录型 `outer` 覆盖自身与后代，文件型只覆盖自身。
///
/// 「目录型 / 文件型」由扩展名白名单判定（[`crate::scan::is_source_file`]），与归属面
/// 同一条判据，MUST NOT 另写清单。
pub(crate) fn range_covers(outer: &str, inner: &str) -> bool {
    let outer = normalize_root(outer);
    let inner = normalize_root(inner);
    if outer.is_empty() || inner.is_empty() {
        return false;
    }
    if outer == inner {
        return true;
    }
    !crate::scan::is_source_file(&outer) && inner.starts_with(&format!("{outer}/"))
}

/// 范围交叉判据（I5）：任一对任一向包含即交叉（含相等）。
pub(crate) fn ranges_overlap(left: &[String], right: &[String]) -> bool {
    left.iter().any(|outer| {
        right
            .iter()
            .any(|inner| range_covers(outer, inner) || range_covers(inner, outer))
    })
}

/// 范围**严格**被持有判据（I6）：`inner` 的每一条都被 `outer` 的某一条严格包含（相等
/// 不算——父子范围相等是「挖洞」，由本判据抓）。
///
/// `inner` 为空时恒真（无可违例的对象）。
pub(crate) fn ranges_strictly_held(outer: &[String], inner: &[String]) -> bool {
    inner.iter().all(|inner| {
        let inner = normalize_root(inner);
        outer.iter().any(|outer| {
            let outer = normalize_root(outer);
            outer != inner && range_covers(&outer, &inner)
        })
    })
}

/// 元素 `path` 首条（`path.first()` 的**唯一字面点**）：元素「根在哪」的取值入口。
///
/// 只服务**透传命名**（`module_name` / `rust_module_path`）与 **crate 归属判据**
/// （[`crate_root`]）：`path` 已退出入口推导与落点派生，故 MUST NOT 新增第三个消费者。
pub(crate) fn main_root(paths: &[String]) -> Option<String> {
    checked_root(paths.first()?)
}

/// 元素所属 **crate 根**（repo 相对，路径形态）：
/// - 路径含精确 `src` 段且其前有包前缀 ⇒ 该段的父目录（`.../crates/core/archi/src/api`
///   → `.../crates/core/archi`）；
/// - 无 `src` 段但含 `crates/<组>/<名>` ⇒ crate 目录（前缀可有仓库分层）；
/// - 两者皆无（前端目录 / `src` 在首段的相对形态 / 单文件根等无 crate 概念的面）⇒ `None`。
///
/// 与 [`rust_module_path`] 共用同一 `src` 锚点，MUST NOT 各写一份段扫描。
pub(crate) fn crate_root(paths: &[String]) -> Option<String> {
    let normalized = main_root(paths)?;
    let segments: Vec<&str> = normalized.split('/').collect();
    if let Some(index) = src_index(&segments) {
        return (index > 0).then(|| segments[..index].join("/"));
    }
    let crates = segments.iter().rposition(|segment| *segment == "crates")?;
    (crates + 2 < segments.len()).then(|| segments[..=crates + 2].join("/"))
}

/// 形态位派生：只由**入口自身**回答，MUST NOT 反推元素根。
///
/// `<…>/src/lib.rs` → `Crate`；末段 `mod.rs` / `index.ts(x)` / `index.js(x)` →
/// `SubdirModule`；其余 → `SingleFile`。`path` 已退出入口派生，故「入口 == 根」不再是
/// 判据（`main.rs` 一类入口因此从 `SubdirModule` 变 `SingleFile`）。
fn form_of(entry: &str) -> EntryForm {
    if entry == "src/lib.rs" || entry.ends_with("/src/lib.rs") {
        return EntryForm::Crate;
    }
    let file = entry.rsplit('/').next().unwrap_or(entry);
    if matches!(
        file,
        "mod.rs" | "index.ts" | "index.tsx" | "index.js" | "index.jsx"
    ) {
        return EntryForm::SubdirModule;
    }
    EntryForm::SingleFile
}

/// TS 侧 `import type` 路径的单点产出：由**来源入口**与**目标入口**逐段求相对路径，
/// 返回 `<相对目录>/<目标入口主干>.i`（无 `.ts` 扩展；同目录以 `./` 起手）。
///
/// - `src/api/mod.ts` → `src/api/drift/mod.ts` ⇒ `./drift/mod.i`
/// - `src/api/mod.ts` → `src/other/index.ts` ⇒ `../other/index.i`
/// - `src/api/mod.ts` → `src/api/input.ts` ⇒ `./input.i`
///
/// 入参须为 TypeScript 源入口；形态非法（绝对路径 / 盘符 / `..` / 空段 / 空串）⇒
/// `None`——调用方据此只出 `// 透传自 <FQN>` 注释，不产悬空 import。
pub fn ts_import_specifier(from_entry: &str, to_entry: &str) -> Option<String> {
    let from = normalize_root(from_entry);
    let to = normalize_root(to_entry);
    if language_of(&from) != Language::TypeScript || language_of(&to) != Language::TypeScript {
        return None;
    }
    let from_dir = entry_dir(&from)?;
    let target = generated_rel(&to, GeneratedKind::TypeScript)?;
    let target = target.strip_suffix(".ts")?;
    Some(relative_path(&from_dir, target))
}

/// 入口文件的目录（repo 相对，无尾 `/`；根目录 = 空串）。
fn entry_dir(entry: &str) -> Option<String> {
    let normalized = checked_root(entry)?;
    Some(match normalized.rsplit_once('/') {
        Some((directory, _)) => directory.to_owned(),
        None => String::new(),
    })
}

/// 从 `from_dir` 目录到目标文件 `to_file` 的相对路径（`./` / `../` 单点；`to_file` 已含
/// 目标主干与 `.i` 后缀）。两侧段都来自已过 `checked_root` 的 repo 相对入口。
fn relative_path(from_dir: &str, to_file: &str) -> String {
    let from: Vec<&str> = from_dir
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let (to_dir, file) = to_file
        .rsplit_once('/')
        .map_or(("", to_file), |(directory, file)| (directory, file));
    let to: Vec<&str> = to_dir
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let common = from
        .iter()
        .zip(to.iter())
        .take_while(|(left, right)| left == right)
        .count();
    let mut out = String::new();
    if from.len() == common {
        out.push_str("./");
    } else {
        for _ in common..from.len() {
            out.push_str("../");
        }
    }
    for segment in &to[common..] {
        out.push_str(segment);
        out.push('/');
    }
    out.push_str(file);
    out
}

/// 跨文件 `$ref` 的相对前缀：由两侧**分层目录段**逐段求相对路径（同目录 → `./`、
/// 向上一层 → `../`、向下一层 → `./<段>/`），返回串以 `/` 收尾（`$ref` 的值即
/// `<前缀><目标叶段>.schema.json#/$defs/<name>`）。MUST NOT 手算层数。
pub fn ref_relative(from_fqn: &str, to_fqn: &str) -> String {
    let from = dir_segments(from_fqn).unwrap_or_default();
    let to = dir_segments(to_fqn).unwrap_or_default();
    let common = from
        .iter()
        .zip(to.iter())
        .take_while(|(left, right)| left == right)
        .count();
    let up = "../".repeat(from.len() - common);
    let down: String = to[common..]
        .iter()
        .map(|segment| format!("{segment}/"))
        .collect();
    match (up.is_empty(), down.is_empty()) {
        (true, true) => "./".to_owned(),
        (true, false) => format!("./{down}"),
        (false, _) => format!("{up}{down}"),
    }
}

/// 跨文件 `$ref` 的文件部分 → 目标元素 FQN：以本元素的**分层目录**为起点解相对路径
/// （`.` 原地、`..` 上溯一层、其余段下沉），文件主干即目标叶段。
///
/// 反查必须带本元素 FQN——文件名只剩叶段，单看串已不知道它属于哪条祖先链。解析结果
/// 仍过 [`is_fqn`]：越出契约根（`..` 多于层数）、空段、带点的段（旧式 `<FQN>` 文件名或
/// 任意前缀残片）一律 `None`。前缀**是否逐字等于** [`ref_relative`] 的产物由校验侧比对
/// （本函数只解路径，不做规范形判定）。
pub fn ref_target(from_fqn: &str, file: &str) -> Option<String> {
    let stem = schema_stem(file)?;
    let mut segments = dir_segments(from_fqn)?;
    let mut parts = stem.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            if part.is_empty() || part.contains('.') {
                return None;
            }
            segments.push(part.to_owned());
        } else {
            match part {
                "" => return None,
                "." => {}
                ".." => {
                    segments.pop()?;
                }
                _ if part.contains('.') => return None,
                _ => segments.push(part.to_owned()),
            }
        }
    }
    let fqn = segments.join(".");
    is_fqn(&fqn).then_some(fqn)
}

/// 按扩展名判语言（取数器分派的唯一判据；其余 `Unknown`——不猜测）。
pub fn language_of(file: &str) -> Language {
    let extension = file.rsplit_once('.').map(|(_, tail)| tail).unwrap_or("");
    match extension {
        "rs" => Language::Rust,
        "ts" | "tsx" | "js" | "jsx" => Language::TypeScript,
        _ => Language::Unknown,
    }
}

/// 入口三态 → 语言（**判据文案分派的唯一来源**）。
///
/// `Resolved` 与 `Invalid(Malformed/NotOnDisk)` 都看声明值的扩展名——契约先行中间态
/// 仍能给出正确语言的出路文案；`Absent` → `Unknown`（不猜）。
pub(crate) fn entry_language(state: &EntryState) -> Language {
    match state {
        EntryState::Resolved { entry, .. } => language_of(entry),
        EntryState::Invalid(
            EntryProblem::Malformed { entry } | EntryProblem::NotOnDisk { entry },
        ) => language_of(entry),
        EntryState::Absent(_) => Language::Unknown,
    }
}

/// 分层目录绝对路径（[`dir_segments`] 逐段 `push` 到契约目录；单段 FQN 即契约目录本身
/// ——契约目录的唯一引用点）。
fn dir_of(root: &Path, fqn: &str) -> PathBuf {
    let mut dir = directory(root);
    for segment in dir_segments(fqn).unwrap_or_default() {
        dir.push(segment);
    }
    dir
}

/// 路径形态判据 + 归一（[`generated_rel`] / [`main_root`] / [`entry_state`] 的共同前置）：
/// [`normalize_root`] 后为空或形态非法 → `None`。
pub(crate) fn checked_root(raw: &str) -> Option<String> {
    let root = normalize_root(raw);
    if !is_repo_relative(&root) {
        return None;
    }
    Some(root)
}

/// 一处元素根冲突：归一后的根 + 声明它的元素 FQN 集（字典序去重，长度 ≥ 2）。
///
/// 进程内类型（零 serde / 零 specta / 零线面）：它只在两个消费面（装载期停摆判定 / 写面
/// 提示）的栈上活一次，不进 IPC、不进报告、不进绑定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RootConflict {
    /// 归一后的根（[`checked_root`] 的产物）
    pub path: String,
    /// 声明该根的元素 FQN（字典序去重）
    pub fqns: Vec<String>,
}

/// 一处元素入口冲突：归一后的入口 + 声明它的元素 FQN 集（字典序去重，长度 ≥ 2）。
///
/// 与 [`RootConflict`] 同为进程内类型（零线面）：两个元素要写同一个 `.i` 是模型自相矛盾，
/// 归属函数因此无唯一答案。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EntryConflict {
    /// 归一后的入口（[`checked_root`] 的产物）
    pub entry: String,
    /// 声明该入口的元素 FQN（字典序去重）
    pub fqns: Vec<String>,
}

/// 元素根唯一判据（**唯一实现**）：两个元素声明同一条归一 `path` 即一处冲突。
///
/// 入参泛化到「FQN + `path` 列表」的迭代器——生成面持 DTO 元素表、写面持已装载的模型，
/// 两侧各投影一行即得，MUST NOT 任一方为此另建元素表（那是第二套模型）。归一与形态判据
/// 全部经 [`checked_root`]，MUST NOT 出现第二份 trim / 前缀比较。
///
/// 六条口径各有一个反例（都在下面这一段的形状里，零分支森林）：
/// - 非法形态（`checked_root` 为 `None`）跳过——派生不出入口，既不产生成物也不产歧义；
/// - 同元素重复声明同一条 `path` 不报——`BTreeSet` 按 FQN 去重 ⇒ 集合大小仍是 1；
/// - 前缀嵌套（`a` 与 `a/b`）不报——只判全等，零前缀比较（合法父子形态由最长前缀裁决）；
/// - 同根但两侧声明不同 `entry` 仍报——判据**不读** `entry`（归属坏了下游判不出模块）；
/// - 三种写法（`./x/` / `x\` / `x`）归一后同根即报——只此一条归一链；
/// - 目录型根与文件型根主干重合不报——归一去尾 `/` 但**不去扩展名**，两条根不相等。
///
/// 出线按归一根字典序（`BTreeMap` 的键序），`fqns` 字典序去重。
pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict>
where
    I: IntoIterator<Item = (&'a str, &'a [String])>,
{
    let mut roots: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (fqn, paths) in elements {
        for path in paths {
            let Some(root) = checked_root(path) else {
                continue;
            };
            roots.entry(root).or_default().insert(fqn.to_owned());
        }
    }
    roots
        .into_iter()
        .filter(|(_, fqns)| fqns.len() >= 2)
        .map(|(path, fqns)| RootConflict {
            path,
            fqns: fqns.into_iter().collect(),
        })
        .collect()
}

/// 跨元素入口唯一判据（**唯一实现**，I8）：两个元素声明同一个归一入口即一处冲突。
///
/// 入参同样泛化到「FQN + `entry`」的迭代器（装载期持 DTO 元素表、写面持写后视图），归一
/// 与形态判据全部经 [`checked_root`]，MUST NOT 出现第二份 trim。
///
/// 三条跳过口径各对应一个合法形态：
/// - 未声明 `Option::None` 与原文 [`ENTRY_NONE`] 跳过——两者都不是「有入口」；
/// - 非法形态（[`checked_root`] 为 `None`，或归一后不是源文件）跳过——形态面归
///   `apiEntryMissing`，不在唯一面出线；
/// - `"./x.rs"` 与 `"x.rs"` 归一后同值即报——只此一条归一链。
pub(crate) fn duplicate_entry<'a, I>(entries: I) -> Vec<EntryConflict>
where
    I: IntoIterator<Item = (&'a str, Option<&'a str>)>,
{
    let mut grouped: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (fqn, entry) in entries {
        let Some(entry) = entry else {
            continue;
        };
        if entry == ENTRY_NONE {
            continue;
        }
        let Some(normalized) = checked_root(entry) else {
            continue;
        };
        if !crate::scan::is_source_file(&normalized) {
            continue;
        }
        grouped
            .entry(normalized)
            .or_default()
            .insert(fqn.to_owned());
    }
    grouped
        .into_iter()
        .filter(|(_, fqns)| fqns.len() >= 2)
        .map(|(entry, fqns)| EntryConflict {
            entry,
            fqns: fqns.into_iter().collect(),
        })
        .collect()
}

/// repo 相对路径判据的**唯一实现**（文档关联能力已退役）：`/` 分隔、无绝对前缀、
/// 无盘符、无 `~`、无 `.` / `..` / 空段、非空。
///
/// **这是路径派生的安全边界**：`root.join(绝对路径)` 会替换 base、`..` 段会越出
/// 观察根——放行即让 `is_file()` 探测变成任意文件读、让工具 crate 的写盘变成任意
/// 文件写。
pub(crate) fn is_repo_relative(relative: &str) -> bool {
    if relative.is_empty() || relative.starts_with('/') || relative.starts_with('~') {
        return false;
    }
    let bytes = relative.as_bytes();
    // 盘符前缀（`C:` / `c:`）——Windows 绝对路径在 `join` 时同样替换 base
    if bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    !relative
        .split('/')
        .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

/// FQN 形态判据：FQN 同时充当资产文件名与分层目录段的取段源，故 MUST 是「点分段
/// 标识符」——非空、不含路径分隔符（`/` 与反斜杠）、不含盘符前缀、无空段
/// （`Backend..X` / `Backend.` 一类会让目录段退化成空串或 `.`，即目录穿越面）。
pub fn is_fqn(fqn: &str) -> bool {
    if fqn.is_empty() || fqn.contains('/') || fqn.contains('\\') {
        return false;
    }
    let bytes = fqn.as_bytes();
    if bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    !fqn.split('.').any(str::is_empty)
}
