// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

/// 静态检查门禁的执行体：零字段、无状态，按工作区配置的静态分析命令起一次子进程，把交错输出原样作为诊断交回，结论只取退出码为零。无配置 / 空命令即直过且不起进程——这是正常路径，调用方 MUST NOT 为它另设分支。超时 / 取消 / 瞬态耗尽记在执行面归因里而非错误，`Err` 只表示进程拉不起这类基础设施失败。`archi` 报告槽位归架构门禁，本执行体拒收。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessStaticCheck;

/// 测试与覆盖率门禁的执行体：零字段、无状态，按工作区配置逐 suite 探测并执行、解析结果工件、落分报告与汇总。带复用门——上次结论为通过且输入未变即零执行复用；失败与错误结果一律不缓存，下一轮必须重跑。任一 suite 出现执行面归因即整体按归因收口、不写半套报告（半套报告会被复用门当权威长期复用），`Error` 结论的成因面因此收窄为结果工件解析失败 / harness 崩 / 框架探测失败。`archi` 槽位同样拒收。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessTestExecution;

/// 突变门禁的执行体：零字段、无状态，按 suite 桶分派突变工具（cargo-mutants / Stryker），段化执行并把段报告与归并块落进报告树。突变面为空或无可执行器即跳过——结论为通过、不起进程、突变位留空，跳过不是失败。工具不可达 / 配置不支持 / 写盘失败以错误停给用户；段中断按执行错误即时反馈；用户取消以执行面归因正常返回，MUST NOT 表达成错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessMutation;

impl ProcessStaticCheck {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

impl ProcessTestExecution {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

impl ProcessMutation {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: fn() -> super::ProcessStaticCheck = super::ProcessStaticCheck::new;
const _: fn() -> super::ProcessTestExecution = super::ProcessTestExecution::new;
const _: fn() -> super::ProcessMutation = super::ProcessMutation::new;
