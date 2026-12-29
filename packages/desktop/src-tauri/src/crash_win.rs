//! Windows 侧崩溃取证：`SetUnhandledExceptionFilter` 捕获原生异常（访问违例 /
//! 除零 / 栈溢出等）与 OOM 分配失败现场。两条路径只往调用方给的栈缓冲写字节，
//! 再由原始 `WriteFile` 落盘——不分配堆内存、不持锁（崩溃现场的分配器与锁都
//! 不可信）。

use std::ffi::c_void;
use std::fmt::{self, Write as FmtWrite};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, WriteFile, FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_ALWAYS,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    ReadProcessMemory, SetUnhandledExceptionFilter, EXCEPTION_EXECUTE_HANDLER, EXCEPTION_POINTERS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, SetThreadStackGuarantee,
};

use super::{Config, RecordMeta, CONFIG};

const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 4;
const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 2;
const STACK_WORD_LIMIT: usize = 64;
pub(super) const EXCEPTION_JSON_CAPACITY: usize = 8192;
pub(super) const OOM_JSON_CAPACITY: usize = 1024;
/// 栈溢出时异常滤镜要有额外栈页才能执行：预留 64 KiB 保证栈。
const STACK_GUARANTEE_BYTES: u32 = 64 * 1024;

/// 安装期预编码的 UTF-16 路径（崩溃现场零分配）。
struct WidePath {
    log_file: Vec<u16>,
    dirs: Vec<Vec<u16>>,
}

static WIDE: OnceLock<WidePath> = OnceLock::new();

fn to_wide(path: &Path) -> Vec<u16> {
    let mut units: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    units.push(0);
    units
}

pub(super) fn install(home: &Path) {
    let log_path = crate::env::crash_log_path(home);
    let mut dirs = Vec::new();
    if let Some(logs) = log_path.parent() {
        if let Some(prod) = logs.parent() {
            dirs.push(to_wide(prod));
        }
        dirs.push(to_wide(logs));
    }
    let _ = WIDE.set(WidePath {
        log_file: to_wide(&log_path),
        dirs,
    });
    let mut guarantee = STACK_GUARANTEE_BYTES;
    // SAFETY: 传本线程自有变量的指针，系统调用同步返回。
    unsafe {
        SetThreadStackGuarantee(&mut guarantee);
        SetUnhandledExceptionFilter(Some(exception_filter));
    }
}

unsafe extern "system" fn exception_filter(info: *const EXCEPTION_POINTERS) -> i32 {
    static IN_FILTER: AtomicBool = AtomicBool::new(false);
    if !info.is_null() && !IN_FILTER.swap(true, Ordering::SeqCst) {
        // SAFETY: 滤镜入参非空（上方已判空）；ExceptionRecord / ContextRecord
        // 由系统在回调期间保持有效。
        if let Some(config) = CONFIG.get() {
            record_exception(config, info);
        }
    }
    EXCEPTION_EXECUTE_HANDLER
}

fn record_exception(config: &'static Config, info: *const EXCEPTION_POINTERS) {
    let Some(wide) = WIDE.get() else {
        return;
    };
    // SAFETY: 滤镜入参非空（入口已判空）；ExceptionRecord / ContextRecord 由
    // 系统在回调期间保持有效；只读标量字段。
    let (code, address, context) = unsafe {
        let exception = (*info).ExceptionRecord;
        if exception.is_null() {
            return;
        }
        (
            (*exception).ExceptionCode as u32,
            (*exception).ExceptionAddress as u64,
            (*info).ContextRecord,
        )
    };
    let mut module_buf = [0u16; 512];
    let (module, module_offset) = module_for(address, &mut module_buf);
    let registers = read_regs(context as *const c_void, address);
    let mut stack_words = [0u64; STACK_WORD_LIMIT];
    let stack_len = read_stack(registers.rsp, &mut stack_words);
    let meta = RecordMeta {
        at: super::now_millis(),
        pid: std::process::id(),
        version: &config.version,
        mode: config.mode,
    };
    let thread_id = unsafe { GetCurrentThreadId() };
    let data = ExceptionData {
        meta: &meta,
        code,
        address,
        thread_id,
        module,
        module_offset,
        registers: &registers,
        stack: &stack_words[..stack_len],
    };
    let mut buf = [0u8; EXCEPTION_JSON_CAPACITY];
    let mut out = StackWriter::new(&mut buf);
    if format_exception_json(&mut out, &data).is_ok() {
        if let Some(len) = out.finish() {
            write_line(wide, &buf[..len]);
        }
    }
}

fn module_for(address: u64, buf: &mut [u16; 512]) -> (&[u16], u64) {
    let mut module: *mut c_void = std::ptr::null_mut();
    // SAFETY: FROM_ADDRESS 第二参数为模块内地址；UNCHANGED_REFCOUNT 不加引用计数。
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            address as *const u16,
            &mut module,
        )
    };
    if found == 0 || module.is_null() {
        return (&[], 0);
    }
    let len = unsafe { GetModuleFileNameW(module as _, buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 || len as usize >= buf.len() {
        return (&[], 0);
    }
    let path = &buf[..len as usize];
    let start = path
        .iter()
        .rposition(|&unit| unit == '\\' as u16 || unit == '/' as u16)
        .map(|index| index + 1)
        .unwrap_or(0);
    let offset = address.wrapping_sub(module as usize as u64);
    (&path[start..], offset)
}

pub(super) struct Registers {
    pub(super) rip: u64,
    pub(super) rsp: u64,
    pub(super) rbp: u64,
    pub(super) rax: u64,
    pub(super) rbx: u64,
    pub(super) rcx: u64,
    pub(super) rdx: u64,
    pub(super) rsi: u64,
    pub(super) rdi: u64,
}

fn read_regs(context: *const c_void, address: u64) -> Registers {
    #[cfg(target_arch = "x86_64")]
    if !context.is_null() {
        // SAFETY: ContextRecord 指向 x64 CONTEXT，回调期间由系统保持有效。
        let ctx = unsafe {
            &*(context as *const windows_sys::Win32::System::Diagnostics::Debug::CONTEXT)
        };
        return Registers {
            rip: ctx.Rip,
            rsp: ctx.Rsp,
            rbp: ctx.Rbp,
            rax: ctx.Rax,
            rbx: ctx.Rbx,
            rcx: ctx.Rcx,
            rdx: ctx.Rdx,
            rsi: ctx.Rsi,
            rdi: ctx.Rdi,
        };
    }
    let _ = context;
    Registers {
        rip: address,
        rsp: 0,
        rbp: 0,
        rax: 0,
        rbx: 0,
        rcx: 0,
        rdx: 0,
        rsi: 0,
        rdi: 0,
    }
}

/// 从栈顶读至多 [`STACK_WORD_LIMIT`] 个机器字；部分可读时保留已读到的前缀。
fn read_stack(rsp: u64, words: &mut [u64; STACK_WORD_LIMIT]) -> usize {
    if rsp == 0 {
        return 0;
    }
    let bytes = STACK_WORD_LIMIT * std::mem::size_of::<u64>();
    let mut read: usize = 0;
    // SAFETY: 读本进程内存，目标缓冲是本函数栈上的定长数组。
    unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            rsp as *const c_void,
            words.as_mut_ptr() as *mut c_void,
            bytes,
            &mut read,
        );
    }
    (read / std::mem::size_of::<u64>()).min(STACK_WORD_LIMIT)
}

pub(super) struct ExceptionData<'a> {
    pub(super) meta: &'a RecordMeta<'a>,
    pub(super) code: u32,
    pub(super) address: u64,
    pub(super) thread_id: u32,
    pub(super) module: &'a [u16],
    pub(super) module_offset: u64,
    pub(super) registers: &'a Registers,
    pub(super) stack: &'a [u64],
}

pub(super) fn format_exception_json(
    out: &mut StackWriter<'_>,
    data: &ExceptionData<'_>,
) -> fmt::Result {
    let regs = data.registers;
    write!(
        out,
        "{{\"kind\":\"windowsException\",\"at\":{},\"pid\":{},\"version\":{},\"mode\":{},\"thread\":{},\"exceptionCode\":\"0x{:08X}\",\"address\":\"0x{:016X}\",\"module\":{},\"moduleOffset\":\"0x{:X}\",\"registers\":{{\"rip\":\"0x{:016X}\",\"rsp\":\"0x{:016X}\",\"rbp\":\"0x{:016X}\",\"rax\":\"0x{:016X}\",\"rbx\":\"0x{:016X}\",\"rcx\":\"0x{:016X}\",\"rdx\":\"0x{:016X}\",\"rsi\":\"0x{:016X}\",\"rdi\":\"0x{:016X}\"}},\"stack\":[",
        data.meta.at,
        data.meta.pid,
        JsonStr(data.meta.version),
        JsonStr(data.meta.mode),
        data.thread_id,
        data.code,
        data.address,
        WideJsonStr(data.module),
        data.module_offset,
        regs.rip,
        regs.rsp,
        regs.rbp,
        regs.rax,
        regs.rbx,
        regs.rcx,
        regs.rdx,
        regs.rsi,
        regs.rdi,
    )?;
    for (index, word) in data.stack.iter().enumerate() {
        if index > 0 {
            out.write_str(",")?;
        }
        write!(out, "\"0x{word:016X}\"")?;
    }
    out.write_str("]}")
}

pub(super) fn format_oom_json(
    out: &mut StackWriter<'_>,
    meta: &RecordMeta<'_>,
    size: usize,
    align: usize,
    thread_id: u32,
) -> fmt::Result {
    write!(
        out,
        "{{\"kind\":\"oom\",\"at\":{},\"pid\":{},\"version\":{},\"mode\":{},\"thread\":{},\"size\":{},\"align\":{},\"message\":\"memory allocation of {} bytes failed\"}}",
        meta.at,
        meta.pid,
        JsonStr(meta.version),
        JsonStr(meta.mode),
        thread_id,
        size,
        align,
        size,
    )
}

/// 给字符串套 JSON 引号并转义，写入栈缓冲（零堆分配）。
struct JsonStr<'a>(&'a str);

impl fmt::Display for JsonStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for ch in self.0.chars() {
            match ch {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                ch if (ch as u32) < 0x20 => write!(f, "\\u{:04X}", ch as u32)?,
                ch => f.write_char(ch)?,
            }
        }
        f.write_char('"')
    }
}

struct WideJsonStr<'a>(&'a [u16]);

impl fmt::Display for WideJsonStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for result in char::decode_utf16(self.0.iter().copied()) {
            let ch = result.unwrap_or(char::REPLACEMENT_CHARACTER);
            match ch {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                ch if (ch as u32) < 0x20 => write!(f, "\\u{:04X}", ch as u32)?,
                ch => f.write_char(ch)?,
            }
        }
        f.write_char('"')
    }
}

/// 定长字节缓冲写口：超界即报错（调用方放弃该行，不写半截 JSON）。
pub(super) struct StackWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> StackWriter<'a> {
    pub(super) fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, len: 0 }
    }

    pub(super) fn finish(self) -> Option<usize> {
        Some(self.len)
    }
}

impl fmt::Write for StackWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        if self.len + bytes.len() > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

pub(super) fn record_oom(config: &'static Config, size: usize, align: usize) {
    let Some(wide) = WIDE.get() else {
        return;
    };
    let meta = RecordMeta {
        at: super::now_millis(),
        pid: std::process::id(),
        version: &config.version,
        mode: config.mode,
    };
    let thread_id = unsafe { GetCurrentThreadId() };
    let mut buf = [0u8; OOM_JSON_CAPACITY];
    let mut out = StackWriter::new(&mut buf);
    if format_oom_json(&mut out, &meta, size, align, thread_id).is_ok() {
        if let Some(len) = out.finish() {
            write_line(wide, &buf[..len]);
        }
    }
}

fn write_line(wide: &WidePath, line: &[u8]) {
    for dir in &wide.dirs {
        // SAFETY: dir 是 NUL 结尾 UTF-16；已存在时返回 FALSE，忽略即可。
        unsafe {
            CreateDirectoryW(dir.as_ptr(), std::ptr::null());
        }
    }
    // SAFETY: log_file 是 NUL 结尾 UTF-16；安全属性指针传 null。
    let handle = unsafe {
        CreateFileW(
            wide.log_file.as_ptr(),
            FILE_APPEND_DATA,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return;
    }
    let mut buffer = [0u8; EXCEPTION_JSON_CAPACITY + 1];
    let bytes: &[u8] = if line.len() < buffer.len() {
        buffer[..line.len()].copy_from_slice(line);
        buffer[line.len()] = b'\n';
        &buffer[..line.len() + 1]
    } else {
        line
    };
    let mut written: u32 = 0;
    // SAFETY: handle 有效且以 FILE_APPEND_DATA 打开；缓冲在调用栈上存活。
    unsafe {
        WriteFile(
            handle,
            bytes.as_ptr(),
            bytes.len() as u32,
            &mut written,
            std::ptr::null_mut(),
        );
        CloseHandle(handle);
    }
}

/// 测试专用：把一行按 Win32 写口写入指定路径（复用与崩溃现场同一条写路径，
/// 含父目录自建）。
#[cfg(test)]
pub(super) fn write_line_for_test(path: &Path, line: &[u8]) {
    let mut dirs = Vec::new();
    if let Some(logs) = path.parent() {
        if let Some(prod) = logs.parent() {
            dirs.push(to_wide(prod));
        }
        dirs.push(to_wide(logs));
    }
    let wide = WidePath {
        log_file: to_wide(path),
        dirs,
    };
    write_line(&wide, line);
}
