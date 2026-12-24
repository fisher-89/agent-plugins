use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// 运行中会话的排队 prompt 表（内存态，进程生命周期，应用重启即清空）：键 =
/// core 铸会话 id。`activate` 登记活跃会话（worker 开跑时），`enqueue` 只接受
/// 已登记会话的入队，`next_or_close` 在轮收口时原子取队首或在队列空时除名——
/// 队列空与除名在同一锁内完成，避免「worker 判空退出」与「命令入队」之间的
/// 丢消息窗口。
#[derive(Default)]
pub struct PromptQueue {
    sessions: Mutex<HashMap<String, VecDeque<String>>>,
}

impl PromptQueue {
    /// 空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记活跃会话（重复登记幂等，不覆盖已有队列）。
    pub fn activate(&self, session_id: &str) {
        self.sessions
            .lock()
            .expect("排队表锁不可中毒")
            .entry(session_id.to_owned())
            .or_default();
    }

    /// 入队一条排队 prompt；会话未登记（不在运行）即 `Err`。
    pub fn enqueue(&self, session_id: &str, text: String) -> Result<(), String> {
        let mut sessions = self.sessions.lock().expect("排队表锁不可中毒");
        let Some(queue) = sessions.get_mut(session_id) else {
            return Err("会话未在运行，无法排队".to_owned());
        };
        queue.push_back(text);
        Ok(())
    }

    /// 取队首；队列已空则同锁内除名并返回 `None`（此后入队一律 `Err`）。
    pub fn next_or_close(&self, session_id: &str) -> Option<String> {
        let mut sessions = self.sessions.lock().expect("排队表锁不可中毒");
        let queue = sessions.get_mut(session_id)?;
        let prompt = queue.pop_front();
        if prompt.is_none() {
            sessions.remove(session_id);
        }
        prompt
    }

    /// 除名并丢弃剩余排队项（id 幂等）。
    pub fn close(&self, session_id: &str) {
        self.sessions
            .lock()
            .expect("排队表锁不可中毒")
            .remove(session_id);
    }
}
