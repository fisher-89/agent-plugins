//! 崩溃原因日志：只记录能当场确认成因的三类退出（Rust panic / Windows 原生
//! 异常 / 堆 OOM），JSON Lines 追加写 `<prod 根>/logs/crash.log`。外部强杀、
//! 断电等无执行机会的退出不记录、不猜测。写盘失败一律静默。
//!
//! 安装本身不触盘：目录与文件只在真正发生崩溃时按需创建——dev 构建正常启动
//! 不得在 prod 根产生任何写入。

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::io::Write as IoWrite;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::env;

/// 进程级崩溃日志配置（`install` 单点写入，重复调用幂等保留首值）。
pub(crate) struct Config {
    pub(crate) path: PathBuf,
    pub(crate) version: String,
    pub(crate) mode: &'static str,
}

/// 每条记录共有的元信息（时间 / 进程 / 版本 / 模式）。
pub(crate) struct RecordMeta<'a> {
    pub(crate) at: u64,
    pub(crate) pid: u32,
    pub(crate) version: &'a str,
    pub(crate) mode: &'a str,
}

pub(crate) static CONFIG: OnceLock<Config> = OnceLock::new();
static HOOK_INSTALLED: OnceLock<()> = OnceLock::new();

#[cfg(windows)]
#[path = "crash_win.rs"]
mod win;

/// 安装崩溃原因采集链路（进程一次，重复调用幂等）：panic hook（链式转发既有
/// hook）、Windows 原生异常滤镜与 OOM 分配失败拦截（见文件尾
/// [`CrashAwareAllocator`]）。不创建目录或文件，IO 副作用只发生在崩溃现场。
pub fn install(home: &Path, version: &str) {
    let config = Config {
        path: env::crash_log_path(home),
        version: version.to_owned(),
        mode: env::mode(),
    };
    if HOOK_INSTALLED.set(()).is_err() {
        return;
    }
    let version = config.version.clone();
    let mode = config.mode;
    let _ = CONFIG.set(config);
    install_panic_hook(version, mode);
    #[cfg(windows)]
    win::install(home);
}

pub(crate) fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// 安装 panic hook：先记录结构化崩溃日志，再链式转发既有 hook（引擎日志 /
/// 控制台输出全不受影响）。`install` 之后才响应，避免未配置时误写。
fn install_panic_hook(version: String, mode: &'static str) {
    let path = match CONFIG.get() {
        Some(config) => config.path.clone(),
        None => return,
    };
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record_panic(&path, &version, mode, info);
        previous(info);
    }));
}

fn record_panic(
    path: &Path,
    version: &str,
    mode: &'static str,
    info: &std::panic::PanicHookInfo<'_>,
) {
    let meta = RecordMeta {
        at: now_millis(),
        pid: std::process::id(),
        version,
        mode,
    };
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("<unnamed>");
    let message = info
        .payload_as_str()
        .unwrap_or("<non-string panic payload>");
    let location = info
        .location()
        .map(|location| {
            format!(
                "{}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            )
        })
        .unwrap_or_default();
    let backtrace = std::backtrace::Backtrace::force_capture().to_string();
    if let Some(line) = format_panic_json(&meta, thread_name, &location, message, &backtrace) {
        append_line(path, &line);
    }
}

fn format_panic_json(
    meta: &RecordMeta<'_>,
    thread: &str,
    location: &str,
    message: &str,
    backtrace: &str,
) -> Option<String> {
    let record = serde_json::json!({
        "kind": "panic",
        "at": meta.at,
        "pid": meta.pid,
        "version": meta.version,
        "mode": meta.mode,
        "thread": thread,
        "location": location,
        "message": message,
        "backtrace": backtrace,
    });
    serde_json::to_string(&record).ok()
}

fn append_line(path: &Path, line: &str) {
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| {
            file.write_all(line.as_bytes())?;
            file.write_all(b"\n")
        });
}

/// 分配失败转 OOM 记录（进程内最多记录一次）；无论记录成败都原样把空指针
/// 交还 std 进入 abort。
#[cfg(windows)]
fn report_oom(size: usize, align: usize) {
    static IN_OOM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if IN_OOM.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let Some(config) = CONFIG.get() else {
        return;
    };
    win::record_oom(config, size, align);
}

#[cfg(not(windows))]
fn report_oom(_size: usize, _align: usize) {}

struct CrashAwareAllocator;

// SAFETY: 全部调用透传 System；仅在返回空指针时追加一次 OOM 记录，随后原样
// 返回空指针交给 std 的分配失败路径。
unsafe impl GlobalAlloc for CrashAwareAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if ptr.is_null() {
            report_oom(layout.size(), layout.align());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if ptr.is_null() {
            report_oom(layout.size(), layout.align());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = unsafe { System.realloc(ptr, layout, new_size) };
        if out.is_null() {
            report_oom(new_size, layout.align());
        }
        out
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static CRASH_AWARE_ALLOCATOR: CrashAwareAllocator = CrashAwareAllocator;

#[cfg(test)]
#[path = "crash_test.rs"]
mod crash_test;
