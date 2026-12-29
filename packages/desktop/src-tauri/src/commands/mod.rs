pub mod agents;
pub mod archi;
pub(crate) mod atomic;
pub mod change_flow;
pub mod changes;
pub mod config;
pub mod db;
pub mod env;
pub mod exec;
pub mod explores;
pub mod fs;
pub mod notifications;
pub mod stats;
pub(crate) mod store_task;
pub mod updater;
pub mod watch;
pub mod workspaces;

/// 变更创建进度事件（新建变更与 explore 启动变更共用）：每个子任务开始前
/// 发一拍，前端进度层按序呈现。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateProgressEvent {
    pub step: String,
}

/// 命令 future 首 poll 必须为 `Pending`（= 命令体已投递阻塞池，未在 IPC 线程
/// 内联执行）。判据只取单次 poll，零计时零阈值（沿 `desktop-app-shell` 的
/// 命令执行线程纪律）。
#[cfg(test)]
pub(crate) fn assert_offloaded<F: std::future::Future>(future: F) {
    use std::task::{Context, Poll, Waker};
    let mut context = Context::from_waker(Waker::noop());
    let mut future = std::pin::pin!(future);
    match future.as_mut().poll(&mut context) {
        Poll::Pending => {}
        Poll::Ready(_) => {
            panic!("首次 poll 必须为 Pending（命令体在 IPC 线程内联 ⇒ 窗口随取数冻结）")
        }
    }
}

/// PATH 进程全局窗口的命令测试共享串行化锁（测试装置）：命令层以 PATH 隔离
/// 驱动引擎不可达收敛（change_flow / exec 的合成收敛链路），窗口期间全进程
/// PATH 被替换——各命令测试文件的 PATH 替换窗口经本锁互斥、测毕恢复（std
/// 锁；持锁跨 await 的臂仅出现在 current_thread 测试运行时，不依赖 Send）。
#[cfg(test)]
pub(crate) static TEST_PATH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// ask 两条端到端链（`agent_answer` / `change_flow_answer`）的命令测试共享装置：
/// 脚本化 SSE provider 桩 + 应答轮询 + 转录配对查询（单份实现，两命令测试复用）。
#[cfg(test)]
pub(crate) mod ask_test_support;

/// 全量命令清单（单一登记面，纯路径注入零依赖）
#[macro_export]
macro_rules! all_commands {
    ($mac:ident) => {
        $mac![
            $crate::commands::changes::list_changes,
            $crate::commands::changes::get_change_detail,
            $crate::commands::changes::read_artifact,
            $crate::commands::changes::exec_output_path,
            $crate::commands::changes::read_exec_command,
            $crate::commands::changes::read_exec_output_delta,
            $crate::commands::changes::archive_change,
            $crate::commands::changes::delete_change,
            $crate::commands::workspaces::list_workspaces,
            $crate::commands::workspaces::add_workspace,
            $crate::commands::workspaces::remove_workspace,
            $crate::commands::agents::list_agent_providers,
            $crate::commands::agents::save_agent_provider,
            $crate::commands::agents::delete_agent_provider,
            $crate::commands::agents::list_agent_instances,
            $crate::commands::agents::save_agent_instance,
            $crate::commands::agents::delete_agent_instance,
            $crate::commands::agents::set_default_agent_instance,
            $crate::commands::agents::list_model_catalog,
            $crate::commands::exec::agent_start,
            $crate::commands::exec::agent_stop,
            $crate::commands::exec::agent_answer,
            $crate::commands::exec::agent_steer,
            $crate::commands::exec::agent_session_watch,
            $crate::commands::exec::agent_sessions,
            $crate::commands::exec::agent_session_transcript,
            $crate::commands::exec::session_detail,
            $crate::commands::exec::list_change_chat_sessions,
            $crate::commands::exec::list_archi_chat_sessions,
            $crate::commands::exec::list_config_chat_sessions,
            $crate::commands::change_flow::change_flow_start,
            $crate::commands::change_flow::change_flow_stop,
            $crate::commands::change_flow::change_flow_answer,
            $crate::commands::change_flow::change_flow_confirm,
            $crate::commands::change_flow::change_flow_watch,
            $crate::commands::changes::create_change,
            $crate::commands::explores::scan_explores,
            $crate::commands::explores::explore_doc_path,
            $crate::commands::explores::list_explore_records,
            $crate::commands::explores::create_explore_record,
            $crate::commands::explores::rename_explore_record,
            $crate::commands::explores::delete_explore_record,
            $crate::commands::explores::update_explore_title,
            $crate::commands::explores::update_explore_workflow_type,
            $crate::commands::explores::ensure_explore_session,
            $crate::commands::explores::promote_explore,
            $crate::commands::watch::watch_subscribe,
            $crate::commands::watch::watch_unsubscribe,
            $crate::commands::db::db_models,
            $crate::commands::db::db_records,
            $crate::commands::stats::code_stats,
            $crate::commands::config::workspace_config,
            $crate::commands::config::workspace_config_apply,
            $crate::commands::env::app_environment,
            $crate::commands::archi::archi_graph,
            $crate::commands::archi::archi_module,
            $crate::commands::archi::archi_change_summary,
            $crate::commands::archi::archi_drift,
            $crate::commands::archi::archi_file_tree,
            $crate::commands::archi::archi_api_check,
            $crate::commands::archi::archi_api_format,
            $crate::commands::fs::read_file,
            $crate::commands::notifications::notification_subscribe,
            $crate::commands::notifications::notification_list,
            $crate::commands::notifications::notification_mark_read,
            $crate::commands::notifications::notification_mark_all_read,
            $crate::commands::notifications::notification_record,
            $crate::commands::agents::get_default_agent_instance,
            $crate::commands::updater::update_check,
            $crate::commands::updater::update_download,
            $crate::commands::updater::update_install,
            $crate::commands::changes::get_change_test_report,
            $crate::commands::exec::session_tool_surface,
            $crate::commands::exec::agent_interrupt,
            $crate::commands::exec::agent_queue_prompt,
            $crate::commands::notifications::notification_channel_get,
            $crate::commands::notifications::notification_channel_save,
            $crate::commands::notifications::notification_channel_test,
            $crate::commands::notifications::notification_channel_authorize,
        ]
    };
}
pub use crate::all_commands;
