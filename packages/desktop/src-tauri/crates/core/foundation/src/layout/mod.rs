use std::path::{Path, PathBuf};

/// 域根目录名。
const DOMAIN_DIR_NAME: &str = "openspec";

/// 进行中 change 子目录名（相对域根锚定）
const CHANGES_DIR_NAME: &str = "changes";

/// 已归档 change 子目录名（相对 changes 子目录锚定，物理嵌套于 changes 之内）
const ARCHIVE_DIR_NAME: &str = "archive";

/// 探索笔记子目录名（相对 `.dev-team` 顶层目录锚定——`<root>/.dev-team/explores`，
/// 与架构域 `architecture/` 同级）
const EXPLORES_DIR_NAME: &str = "explores";

/// 工作区配置文件名（相对架构域顶层目录锚定——`<root>/.dev-team/config.json`）
const CONFIG_FILE_NAME: &str = "config.json";

/// change 报告子目录名（相对 change 目录锚定）
const REPORTS_DIR_NAME: &str = "reports";

/// 测试报告子目录名（相对 reports 子目录锚定）
const TEST_REPORTS_DIR_NAME: &str = "test";

/// 基线报告子目录名（相对 reports 子目录锚定）
const BASELINE_REPORTS_DIR_NAME: &str = "baseline";

/// 架构漂移报告子目录名（相对 reports 子目录锚定；消费者为架构漂移门禁
/// runner——报告体是漂移报告 JSON，与 checks 域两套 schema 分树隔离）
const ARCHI_REPORTS_DIR_NAME: &str = "archi";

/// 架构域顶层目录名（相对 workspace 根锚定；`.dev-team` 隐藏目录——架构资产与
/// 探索笔记同住于此，与 `openspec/` 变更语料分树；与壳层数据根
/// `<home>/.dev-team` 同名不同物）
const ARCHI_ROOT_DIR_NAME: &str = ".dev-team";

/// 架构域子目录名（相对架构域顶层锚定；架构域段名的唯一持有者）
const ARCHITECTURE_DIR_NAME: &str = "architecture";

/// 契约资产子目录名（相对架构域根锚定）——模型声明在 [`MODEL_DIR_NAME`] 侧，
/// 本目录只住 `<分层目录…>/<叶段>.md` 与同目录 `.schema.json`
const MODELS_DIR_NAME: &str = "models";

/// 契约索引子目录名（相对架构域根锚定）——`INDEX.toml` 的路径段唯一持有者
const GRAPH_DIR_NAME: &str = "graph";

/// 模型声明子目录名（相对契约索引目录锚定）——模型声明 `NN-<域>.toml` 的路径段
/// 唯一持有者
const MODEL_DIR_NAME: &str = "model";

/// 报告槽位（封闭三值，纯进程内枚举——零 serde / specta，不进 IPC）：`Test`
/// 为缺省槽位（`reports/test`——run 内门禁与 test-execution 相位语义零改动），
/// `Baseline` 为 initialize 基线检查槽位（`reports/baseline`——两报告树分树
/// 隔离，零混居），`Archi` 为架构漂移门禁槽位（`reports/archi`——漂移报告
/// JSON 与 checks 报告 schema 分树隔离，消费者为 `desktop-archi-gate` 的
/// runner；`Archi` 由 initialize 基线检查与 implement 门禁两挂载点共用，
/// `crates/infra/checks` 两 runner MUST NOT 接受该槽位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportSlot {
    /// 缺省槽位：`reports/test`（既有语义）
    Test,
    /// 基线检查槽位：`reports/baseline`（initialize 相位 static-check /
    /// test-execution 两步；archi 基线检查走 `Archi` 槽位）
    Baseline,
    /// 架构漂移门禁槽位：`reports/archi`（架构漂移门禁 runner 单点取用）
    Archi,
}

/// workspace 磁盘布局：进行中 / 已归档两棵变更目录树与探索笔记目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// 进行中 change 目录树
    pub changes_root: PathBuf,
    /// 已归档 change 目录树
    pub archive_root: PathBuf,
    /// 探索笔记目录树
    pub explores_root: PathBuf,
}

/// 域根目录名（裸名消费方唯一来源）
pub fn domain_dir_name() -> &'static str {
    DOMAIN_DIR_NAME
}

/// 把用户选定的 workspace 根目录解析为布局结构。
pub fn resolve(root: &Path) -> Layout {
    let domain_root = root.join(DOMAIN_DIR_NAME);
    Layout {
        changes_root: domain_root.join(CHANGES_DIR_NAME),
        archive_root: domain_root.join(CHANGES_DIR_NAME).join(ARCHIVE_DIR_NAME),
        explores_root: root.join(ARCHI_ROOT_DIR_NAME).join(EXPLORES_DIR_NAME),
    }
}

/// 把 workspace 根目录解析为配置文件路径（`<root>/.dev-team/config.json`——
/// 与变更语料 `openspec/` 分树，落架构域顶层）
pub fn config_path(root: &Path) -> PathBuf {
    root.join(ARCHI_ROOT_DIR_NAME).join(CONFIG_FILE_NAME)
}

/// 槽位 → reports 子目录名映射（三树后缀单点——消费方零路径字面量扩散）。
fn report_dir_name(slot: ReportSlot) -> &'static str {
    match slot {
        ReportSlot::Test => TEST_REPORTS_DIR_NAME,
        ReportSlot::Baseline => BASELINE_REPORTS_DIR_NAME,
        ReportSlot::Archi => ARCHI_REPORTS_DIR_NAME,
    }
}

/// change 目录单点（`<changes_root>/<change>`——报告树与工作流产物同锚；
/// 消费方零自行拼接 `openspec/changes` 段）。
pub fn change_dir(root: &Path, change: &str) -> PathBuf {
    resolve(root).changes_root.join(change)
}

/// 槽位驱动的 change 报告目录单点（`reports/<test|baseline|archi>` 后缀同源
/// 派生；三命名变体委托本函数）。
pub fn change_reports(root: &Path, change: &str, slot: ReportSlot) -> PathBuf {
    change_reports_in(&change_dir(root, change), slot)
}

/// [`change_reports`] 的 change 目录变体（exec-outputs 锚定消费）。
pub fn change_reports_in(change_dir: &Path, slot: ReportSlot) -> PathBuf {
    change_dir
        .join(REPORTS_DIR_NAME)
        .join(report_dir_name(slot))
}

/// 把 workspace 根目录与 change 名解析为 change 测试报告目录（缺省槽位命名
/// 变体——既有调用点零感知）。
pub fn change_test_reports(root: &Path, change: &str) -> PathBuf {
    change_reports(root, change, ReportSlot::Test)
}

/// 把 change 目录解析为该 change 的测试报告目录（缺省槽位命名变体；`reports/test`
/// 后缀单点——change 目录由 `locate_change` 类三态定位面供给，worktree / active /
/// archive 各态目录同后缀派生）。
pub fn change_test_reports_in(change_dir: &Path) -> PathBuf {
    change_reports_in(change_dir, ReportSlot::Test)
}

/// 把 workspace 根目录与 change 名解析为 change 基线报告目录（baseline 槽位
/// 命名变体）。
pub fn change_baseline_reports(root: &Path, change: &str) -> PathBuf {
    change_reports(root, change, ReportSlot::Baseline)
}

/// [`change_baseline_reports`] 的 change 目录形态（baseline 槽位命名变体）。
pub fn change_baseline_reports_in(change_dir: &Path) -> PathBuf {
    change_reports_in(change_dir, ReportSlot::Baseline)
}

/// 架构域根目录派生单点（`<root>/.dev-team/architecture`，架构域顶层段与架构
/// 段名的唯一持有者）。纯推导零 IO——不存在的 root 亦正常返回（存在性检查交上层）。
pub fn archi_dir(root: &Path) -> PathBuf {
    root.join(ARCHI_ROOT_DIR_NAME).join(ARCHITECTURE_DIR_NAME)
}

/// 架构契约资产目录派生（`<架构域根>/models`；全从 [`archi_dir`] 派生，架构域段名
/// 不二次出现）。模型声明在 [`archi_graph_model_dir`]；本目录只住契约资产
/// （`<分层目录…>/<叶段>.md` 与同目录 `.schema.json`）。
pub fn archi_models_dir(root: &Path) -> PathBuf {
    archi_dir(root).join(MODELS_DIR_NAME)
}

/// 架构域看护配置路径派生（`<架构域根>/config.json`；全从 [`archi_dir`] 派生，
/// 文件名复用既有 [`CONFIG_FILE_NAME`]——MUST NOT 新增第二个文件名字面量）。
/// 架构域看护配置（豁免元素对 / 扫描排除 glob）的唯一合法定位函数：消费者
/// MUST NOT 行内拼 `config.json`；纯推导零 IO（存在性判定交读取面）。工作区配置
/// 仍只经 [`config_path`]。
pub fn archi_config_path(root: &Path) -> PathBuf {
    archi_dir(root).join(CONFIG_FILE_NAME)
}

/// 架构契约索引目录派生（`<架构域根>/graph`；全从 [`archi_dir`] 派生，段名取
/// [`GRAPH_DIR_NAME`]）。契约索引 `INDEX.toml` 的唯一合法定位函数——消费者
/// MUST NOT 行内拼 `graph` 段；纯推导零 IO，存在性判定交读取面。本目录住索引与
/// 模型声明子目录（[`archi_graph_model_dir`]）两份。
pub fn archi_graph_dir(root: &Path) -> PathBuf {
    archi_dir(root).join(GRAPH_DIR_NAME)
}

/// 架构模型声明目录派生（`<架构域根>/graph/model`；全从 [`archi_graph_dir`]
/// 派生，段名取 [`MODEL_DIR_NAME`]）。模型声明 `NN-<域>.toml` 的唯一合法定位
/// 函数——消费者 MUST NOT 行内拼 `model` 段；纯推导零 IO，存在性判定交读取面。
pub fn archi_graph_model_dir(root: &Path) -> PathBuf {
    archi_graph_dir(root).join(MODEL_DIR_NAME)
}

/// repo 相对路径是否落在架构域之内（`/` 与 `\` 分隔均归一后判定）：判据 = 归一
/// 剥前导 `./` 与尾分隔符后，前两段依序为架构域顶层段与架构域段。`<顶层>/architecture`
/// 与 `<顶层>/architecture/models/x.toml` 均命中，`openspec/architecture/...` 与
/// `<顶层>/archived/...` 不命中。归档冲突分流的唯一判据——core 侧 MUST NOT 比较
/// 架构域段名字面量。
pub fn is_archi_rel_path(rel: &str) -> bool {
    let normalized = rel.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./").trim_end_matches('/');
    let segments: Vec<&str> = trimmed.split('/').collect();
    segments.len() >= 2
        && segments[0] == ARCHI_ROOT_DIR_NAME
        && segments[1] == ARCHITECTURE_DIR_NAME
}

/// 架构域根的 repo 相对路径（`<顶层>/architecture`）——架构域相对路径族的单点，
/// 唯一消费者为架构会话知识文本（模型可见文本直接用，故 `/` 分隔、零前导 `./`）。
/// 纯推导零 IO，不接 root 入参。
pub fn archi_rel_dir() -> String {
    format!("{ARCHI_ROOT_DIR_NAME}/{ARCHITECTURE_DIR_NAME}")
}

/// 架构契约资产目录的 repo 相对路径（`<archi_rel_dir>/models`；全从 [`archi_rel_dir`]
/// 派生，架构域段名不二次出现）。模型声明的相对路径见
/// [`archi_graph_model_rel_dir`]。
pub fn archi_models_rel_dir() -> String {
    format!("{}/{}", archi_rel_dir(), MODELS_DIR_NAME)
}

/// 架构契约索引目录的 repo 相对路径（`<archi_rel_dir>/graph`；全从
/// [`archi_rel_dir`] 派生）。`/` 分隔、零前导 `./`——消费者限于架构会话知识文本
/// 与段名纪律登记。
pub fn archi_graph_rel_dir() -> String {
    format!("{}/{}", archi_rel_dir(), GRAPH_DIR_NAME)
}

/// 架构模型声明目录的 repo 相对路径（`<archi_graph_rel_dir>/model`；全从
/// [`archi_graph_rel_dir`] 派生）。`/` 分隔、零前导 `./`——消费者限于架构会话
/// 知识文本。
pub fn archi_graph_model_rel_dir() -> String {
    format!("{}/{}", archi_graph_rel_dir(), MODEL_DIR_NAME)
}

#[cfg(test)]
mod mod_test;
