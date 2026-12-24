//! `queue.rs`（PromptQueue）的单元测试：激活 / 入队 / 取队首 / 空队列除名 /
//! 关闭幂等与并发入队取队首原子性。

use std::sync::{Arc, Barrier};
use std::thread;

use crate::queue::PromptQueue;

#[test]
fn 未激活会话入队err且不写入() {
    let queue = PromptQueue::new();
    let err = queue
        .enqueue("ses-404", "排队消息".to_owned())
        .expect_err("未激活会话入队应 Err");
    assert!(err.contains("未在运行"), "Err 文案可辨，实际: {err}");
    assert_eq!(queue.next_or_close("ses-404"), None, "未激活会话无队首");
}

#[test]
fn 激活后入队按序取出() {
    let queue = PromptQueue::new();
    queue.activate("ses-1");
    queue.enqueue("ses-1", "第一条".to_owned()).expect("入队一");
    queue.enqueue("ses-1", "第二条".to_owned()).expect("入队二");

    assert_eq!(queue.next_or_close("ses-1"), Some("第一条".to_owned()));
    assert_eq!(queue.next_or_close("ses-1"), Some("第二条".to_owned()));
    assert_eq!(queue.next_or_close("ses-1"), None, "空即返回 None");
}

#[test]
fn 队列取空即除名_后续入队err() {
    let queue = PromptQueue::new();
    queue.activate("ses-1");
    queue.enqueue("ses-1", "唯一一条".to_owned()).expect("入队");
    assert_eq!(queue.next_or_close("ses-1"), Some("唯一一条".to_owned()));
    // 取走最后一条后会话仍在跑（新一轮进行中），仍可继续入队
    assert!(
        queue
            .enqueue("ses-1", "新一轮进行中追加".to_owned())
            .is_ok(),
        "取走队首后队列仍活跃"
    );
    assert_eq!(
        queue.next_or_close("ses-1"),
        Some("新一轮进行中追加".to_owned())
    );
    // 空队列上再取一次即除名：此后入队一律 Err（不滞留）
    assert_eq!(queue.next_or_close("ses-1"), None);
    assert!(
        queue.enqueue("ses-1", "迟到".to_owned()).is_err(),
        "空队列除名后迟到入队 Err（不滞留）"
    );
}

#[test]
fn 关闭丢弃剩余项且幂等() {
    let queue = PromptQueue::new();
    queue.activate("ses-1");
    queue.enqueue("ses-1", "一".to_owned()).expect("入队一");
    queue.enqueue("ses-1", "二".to_owned()).expect("入队二");

    queue.close("ses-1");
    assert_eq!(queue.next_or_close("ses-1"), None, "关闭后无队首");
    assert!(
        queue.enqueue("ses-1", "三".to_owned()).is_err(),
        "关闭后入队 Err"
    );
    queue.close("ses-1");
    queue.close("ses-404");
}

#[test]
fn 重复激活不覆盖既有队列() {
    let queue = PromptQueue::new();
    queue.activate("ses-1");
    queue.enqueue("ses-1", "保留".to_owned()).expect("入队");
    queue.activate("ses-1");
    assert_eq!(queue.next_or_close("ses-1"), Some("保留".to_owned()));
}

#[test]
fn 多会话队列互不串扰() {
    let queue = PromptQueue::new();
    queue.activate("ses-a");
    queue.activate("ses-b");
    queue.enqueue("ses-a", "a1".to_owned()).expect("a 入队");
    queue.enqueue("ses-b", "b1".to_owned()).expect("b 入队");
    assert_eq!(queue.next_or_close("ses-b"), Some("b1".to_owned()));
    assert_eq!(queue.next_or_close("ses-a"), Some("a1".to_owned()));
}

#[test]
fn 并发入队与取队首不丢不重() {
    let queue = Arc::new(PromptQueue::new());
    queue.activate("ses-1");
    let threads = 4;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::new();
    for index in 0..threads {
        let queue = Arc::clone(&queue);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            for offset in 0..25 {
                queue
                    .enqueue("ses-1", format!("{index}-{offset}"))
                    .expect("并发入队");
            }
        }));
    }
    for handle in handles {
        handle.join().expect("入队线程正常结束");
    }
    let mut drained = Vec::new();
    while let Some(prompt) = queue.next_or_close("ses-1") {
        drained.push(prompt);
    }
    assert_eq!(drained.len(), threads * 25, "全部入队项逐条取出");
    let mut dedup = drained.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(dedup.len(), drained.len(), "无重复项");
}
