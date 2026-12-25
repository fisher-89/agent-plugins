// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Foundation 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/foundation/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 取消标志读端：克隆共享同一底层原子（非值拷贝），只读不可置位。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CancelFlag;

/// 取消标志写端：只能由 [`CancelFlag::handle`] 铸造（构造面收口在读端）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CancelHandle;

/// workspace 磁盘布局：进行中 / 已归档两棵变更目录树与探索笔记目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct Layout {
    /// 进行中 change 目录树
    pub changes_root: String,
    /// 已归档 change 目录树
    pub archive_root: String,
    /// 探索笔记目录树
    pub explores_root: String,
}

/// 报告槽位（封闭三值，纯进程内枚举——零 serde / specta，不进 IPC）：`Test` 为缺省槽位（`reports/test`——run 内门禁与 test-execution 相位语义零改动）， `Baseline` 为 initialize 基线检查槽位（`reports/baseline`——两报告树分树 隔离，零混居），`Archi` 为架构漂移门禁槽位（`reports/archi`——漂移报告 JSON 与 checks 报告 schema 分树隔离，消费者为 `desktop-archi-gate` 的 runner；`Archi` 由 initialize 基线检查与 implement 门禁两挂载点共用， `crates/infra/checks` 两 runner MUST NOT 接受该槽位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ReportSlot {
    /// 缺省槽位：`reports/test`（既有语义）
    Test,
    /// 基线检查槽位：`reports/baseline`（initialize 相位 static-check / test-execution 两步；archi 基线检查走 `Archi` 槽位）
    Baseline,
    /// 架构漂移门禁槽位：`reports/archi`（架构漂移门禁 runner 单点取用）
    Archi,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 相对仓库根的路径是否落在架构域之内：`/` 与 `\` 都先归一，剥掉前导 `./` 与末尾分隔符后，前两层依次是架构域顶层目录名与架构目录名即命中。归档遇到冲突时判断「这批里有没有模型文件」只有这一条依据，调用方 MUST NOT 自己去比较目录名的字面量。
    fn is_archi_rel_path(rel: &str) -> bool;

    /// 架构域根相对仓库根的路径（`<顶层>/architecture`）：`/` 分隔、无前导 `./`，只做字符串前缀比对、不落磁盘路径，故不接根目录入参。它自己没有直接调用方，只是契约资产 / 契约索引 / 模型声明三条路径的共同前缀——架构域那两个目录名因此只写一次。
    fn archi_rel_dir() -> String;

    /// 架构模型 + 契约资产目录相对仓库根的路径（`<archi_rel_dir>/models`）：两份资产同目录伴生（每元素一份 `<FQN 段链去叶段>/<叶段>.toml` 模型声明与 `<叶段>.md` 文档并排）。三处在用：架构会话的知识文本、写保护面判断「这次写是否落在架构域里」、收口自检的 touched 前缀。整个串从 `archi_rel_dir` 接出，架构域的两个目录名不重复。
    fn archi_models_rel_dir() -> String;

    /// workspace 的身份串 `{可读部分}-{hash}`：可读部分取根目录最后一层的名字（非法字符换成 `_`、按字符截到 24 个、去掉末尾的 `.` 与空格），清洗完为空时只剩 hash；hash 取根目录字符串（调用方保证已规范化）的 SHA-256 前 16 字节、32 位小写十六进制。按工作区分库、分目录的命名都用它，不同根不撞名。
    fn workspace_identity_segment(canonical_root: &str) -> String;

    /// 目录名是否属于「依赖与工具产物」：以 `.` 开头，或命中那份名单。探测时跳过与清理时排除用的是同一条判断——名单改一处，两个地方同时生效。
    fn is_pruned_dir_name(name: &str) -> bool;

    /// 路径里是否含有 Windows 保留设备名的某一层：任意一层、ASCII 大小写不敏感，每层里第一个 `.` 或 `:` 之前的部分命中就算（扩展名、`:` 之后的流名都不改变结论），行尾空格先按 Win32 的归一规则剥掉。写入面拒收时只有这一条依据；`COM0` 不算保留（git 允许）、`LPT0` 算。
    fn is_reserved_path(path: &str) -> bool;

    /// 取消标志有没有被置上（宽松内存序读：只保证「置上之后再读能看见」，不承担其它同步作用）。置上可以重复，重复置没有副作用。
    fn is_set(cancel: &CancelFlag) -> bool;

    /// 架构模型 + 契约资产目录的绝对路径派生（`<架构域根>/models`）：模型声明与契约文档同目录伴生（每元素一份 `<FQN 段链去叶段>/<叶段>.toml` 与 `<叶段>.md` 并排；协议文件随入口同级、不进本目录）；纯推导零 IO，存在性判定交读取面。`graph/` 整族已退役，模型声明不再有第二个目录。
    fn archi_models_dir(root: &str) -> String;

    /// 槽位驱动的 change 报告目录绝对路径（`<changes_root>/<change>/reports/<test|baseline|archi>`）：槽位词 → 子目录名的映射只此一处（`report_dir_name`），三命名变体都委托它，调用方 MUST NOT 自拼 `reports` 段。
    fn change_reports(root: &str, change: &str, slot: ReportSlot) -> String;

    /// 工作区配置文件位置（`<root>/.dev-team/config.json`）：与变更语料 `openspec/` 分树，落架构域顶层；文件名只此一处写出，消费方 MUST NOT 行内拼 `config.json`。
    fn config_path(root: &str) -> String;

    /// 架构域顶层目录名（裸名，不带分隔符）：一切路径派生都从它接出，消费方 MUST NOT 手写字面量。
    fn domain_dir_name() -> String;

    /// 把用户选定的 workspace 根解析为布局结构（changes / archive / explores 三棵树的绝对路径）：纯推导零 IO，不校验目录是否存在；一切 change 目录路径都从这里接出。
    fn resolve(root: &str) -> Layout;

    /// 把 change 目录解析为该 change 的测试报告目录（`reports/test`，缺省槽位命名变体）：后缀单点，change 目录三态（worktree / active / archive）同后缀派生。
    fn change_test_reports_in(change_dir: &str) -> String;
}

impl Ops for () {
    fn is_archi_rel_path(rel: &str) -> bool {
        super::layout::is_archi_rel_path(rel)
    }

    fn archi_rel_dir() -> String {
        super::layout::archi_rel_dir()
    }

    fn archi_models_rel_dir() -> String {
        super::layout::archi_models_rel_dir()
    }

    fn workspace_identity_segment(canonical_root: &str) -> String {
        super::identity::workspace_identity_segment(canonical_root)
    }

    fn is_pruned_dir_name(name: &str) -> bool {
        super::prune::is_pruned_dir_name(name)
    }

    fn is_reserved_path(path: &str) -> bool {
        super::windows_name::is_reserved_path(path)
    }

    fn is_set(cancel: &CancelFlag) -> bool {
        super::CancelFlag::is_set(cancel)
    }

    fn archi_models_dir(root: &str) -> String {
        super::layout::archi_models_dir(root)
    }

    fn change_reports(root: &str, change: &str, slot: ReportSlot) -> String {
        super::layout::change_reports(root, change, slot)
    }

    fn config_path(root: &str) -> String {
        super::layout::config_path(root)
    }

    fn domain_dir_name() -> String {
        super::layout::domain_dir_name()
    }

    fn resolve(root: &str) -> Layout {
        super::layout::resolve(root)
    }

    fn change_test_reports_in(change_dir: &str) -> String {
        super::layout::change_test_reports_in(change_dir)
    }
}
