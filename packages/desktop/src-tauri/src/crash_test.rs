//! `crash` 模块单测：panic 行格式与 JSON 结构（纯函数面）+ `install` 行为。
//! 进程级 `OnceLock` 只装一次，故 install 落盘行为由本文件共享装置承担，其余
//! 用例走纯格式化函数。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{format_panic_json, RecordMeta};

/// 共享临时 home（进程一次）：`install` 只认首个调用，并在 init 瞬间记录
/// 「install 后目录是否保持空白」，供不触盘断言（与用例执行序无关）。
fn test_home() -> &'static PathBuf {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = tempfile::Builder::new()
            .prefix("crash-test-home-")
            .tempdir()
            .expect("创建崩溃测试 home 失败")
            .keep();
        super::install(&dir, "9.9.9-test");
        INSTALL_LEFT_DISK_UNTOUCHED.get_or_init(|| {
            !crate::env::crash_log_path(&dir).exists()
                && !dir
                    .join(crate::env::PROD_DIR)
                    .join(crate::env::LOGS_DIR_NAME)
                    .exists()
        });
        dir
    })
}

static INSTALL_LEFT_DISK_UNTOUCHED: OnceLock<bool> = OnceLock::new();

fn crash_log(home: &Path) -> PathBuf {
    crate::env::crash_log_path(home)
}

#[test]
fn install不触盘_正常启动不产生crash_log也不建目录() {
    let home = test_home();
    assert!(
        *INSTALL_LEFT_DISK_UNTOUCHED.get().expect("init 已观测"),
        "install 不触盘：正常启动不得创建 crash.log 或 logs 目录"
    );
    assert_eq!(
        crash_log(home),
        home.join(crate::env::PROD_DIR)
            .join(crate::env::LOGS_DIR_NAME)
            .join(crate::env::CRASH_LOG_NAME),
        "崩溃日志落 prod 根 logs/（与 boot-error.log 同列）"
    );
}

#[test]
fn panic立即追加一行json含位置消息与backtrace() {
    let home = test_home();
    let _ = std::panic::catch_unwind(|| panic!("crash-test-payload-42"));
    let content = fs::read_to_string(crash_log(home)).expect("crash.log 应已创建");
    let line = content
        .lines()
        .find(|line| line.contains("crash-test-payload-42"));
    let line = line.expect("panic 记录应含载荷文本");
    let value: serde_json::Value = serde_json::from_str(line).expect("必须是合法单行 JSON");
    assert_eq!(value["kind"], "panic");
    assert_eq!(value["version"], "9.9.9-test");
    assert_eq!(value["mode"], crate::env::mode());
    assert!(value["pid"].is_u64(), "pid 为数字");
    assert!(value["at"].is_u64(), "at 为 unix 毫秒");
    assert!(
        value["location"]
            .as_str()
            .is_some_and(|loc| loc.contains("crash_test.rs")),
        "location 指向 panic 发生文件：{:?}",
        value["location"]
    );
    assert!(
        value["message"]
            .as_str()
            .is_some_and(|m| m.contains("crash-test-payload-42")),
        "message 含 panic 载荷：{:?}",
        value["message"]
    );
    assert!(
        value["backtrace"].as_str().is_some(),
        "backtrace 字段恒在（可空串但不可缺）"
    );
}

#[test]
fn panic_json字段完整且可解析回原文() {
    let meta = RecordMeta {
        at: 1_790_000_000_123,
        pid: 4321,
        version: "0.8.24",
        mode: "prod",
    };
    let line = format_panic_json(
        &meta,
        "main",
        "src/main.rs:88:9",
        "boom \"quoted\"\nnewline",
        "   0: foo\n   1: bar",
    )
    .expect("格式化成功");
    assert!(!line.contains('\n'), "单行 JSON（消息内换行被转义）");
    let value: serde_json::Value = serde_json::from_str(&line).expect("合法 JSON");
    assert_eq!(value["kind"], "panic");
    assert_eq!(value["at"], 1_790_000_000_123u64);
    assert_eq!(value["pid"], 4321);
    assert_eq!(value["version"], "0.8.24");
    assert_eq!(value["mode"], "prod");
    assert_eq!(value["thread"], "main");
    assert_eq!(value["location"], "src/main.rs:88:9");
    assert_eq!(value["message"], "boom \"quoted\"\nnewline");
    assert_eq!(value["backtrace"], "   0: foo\n   1: bar");
}

#[cfg(windows)]
mod windows {
    use super::super::win;

    #[test]
    fn oom_json含大小对齐且可解析() {
        let meta = super::RecordMeta {
            at: 1_790_000_000_456,
            pid: 99,
            version: "0.8.24",
            mode: "dev",
        };
        let mut buf = [0u8; win::OOM_JSON_CAPACITY];
        let mut out = win::StackWriter::new(&mut buf);
        win::format_oom_json(&mut out, &meta, 4_294_967_296, 8, 777).expect("格式化成功");
        let len = out.finish().expect("未溢出");
        let line = std::str::from_utf8(&buf[..len]).expect("UTF-8");
        let value: serde_json::Value = serde_json::from_str(line).expect("合法 JSON");
        assert_eq!(value["kind"], "oom");
        assert_eq!(value["size"], 4_294_967_296u64);
        assert_eq!(value["align"], 8);
        assert_eq!(value["thread"], 777);
        assert!(
            value["message"]
                .as_str()
                .is_some_and(|m| m.contains("4294967296")),
            "message 含失败大小：{:?}",
            value["message"]
        );
    }

    #[test]
    fn 异常json含码地址模块偏移寄存器与栈() {
        let meta = super::RecordMeta {
            at: 1_790_000_000_789,
            pid: 123,
            version: "0.8.24",
            mode: "prod",
        };
        let regs = win::Registers {
            rip: 0x0001_4002_A1B4,
            rsp: 0x0000_0010_0000_FF00,
            rbp: 0x10,
            rax: 0,
            rbx: 1,
            rcx: 2,
            rdx: 3,
            rsi: 4,
            rdi: 5,
        };
        let module: Vec<u16> = "dev-team.exe".encode_utf16().collect();
        let stack = [0x0000_0000_1400_1000u64, 0x0];
        let data = win::ExceptionData {
            meta: &meta,
            code: 0xC000_0005,
            address: 0x0001_4002_A1B4,
            thread_id: 55,
            module: &module,
            module_offset: 0x2A1B4,
            registers: &regs,
            stack: &stack,
        };
        let mut buf = [0u8; win::EXCEPTION_JSON_CAPACITY];
        let mut out = win::StackWriter::new(&mut buf);
        win::format_exception_json(&mut out, &data).expect("格式化成功");
        let len = out.finish().expect("未溢出");
        let line = std::str::from_utf8(&buf[..len]).expect("UTF-8");
        let value: serde_json::Value = serde_json::from_str(line).expect("合法 JSON");
        assert_eq!(value["kind"], "windowsException");
        assert_eq!(value["exceptionCode"], "0xC0000005");
        assert_eq!(value["address"], "0x000000014002A1B4");
        assert_eq!(value["module"], "dev-team.exe");
        assert_eq!(value["moduleOffset"], "0x2A1B4");
        assert_eq!(value["thread"], 55);
        assert_eq!(value["registers"]["rip"], "0x000000014002A1B4");
        assert_eq!(value["registers"]["rdi"], "0x0000000000000005");
        assert_eq!(value["stack"][0], "0x0000000014001000");
        assert_eq!(value["stack"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn 超界不写半截记录() {
        let meta = super::RecordMeta {
            at: 1,
            pid: 1,
            version: "0.8.24",
            mode: "prod",
        };
        let mut buf = [0u8; 16];
        let mut out = win::StackWriter::new(&mut buf);
        assert!(
            win::format_oom_json(&mut out, &meta, 1, 8, 1).is_err(),
            "缓冲不足时格式化报错，调用方放弃该行"
        );
    }

    /// 子进程入口（`--exact` 按名筛选用例即测试，须带 `#[test]` 才能被
    /// 测试框架选中；父进程永不直接用例体）。
    #[test]
    #[ignore]
    fn 原生异常子进程触发访问违例() {
        let home = std::path::PathBuf::from(
            std::env::var("CRASH_TEST_HOME").expect("子进程需要 CRASH_TEST_HOME 环境变量"),
        );
        crate::crash::install(&home, "9.9.9-test");
        // SAFETY: 故意读无效地址触发原生访问违例（0xC0000005），由异常滤镜记录。
        unsafe {
            std::ptr::read_volatile(0xDEAD_BEEFusize as *const u8);
        }
    }

    #[test]
    fn 原生访问违例当场写入windowsException记录() {
        let dir = tempfile::Builder::new()
            .prefix("crash-test-av-")
            .tempdir()
            .expect("创建临时目录失败");
        let status = std::process::Command::new(std::env::current_exe().expect("取测试二进制路径"))
            .args([
                "--exact",
                "crash::crash_test::windows::原生异常子进程触发访问违例",
                "--ignored",
                "--test-threads=1",
            ])
            .env("CRASH_TEST_HOME", dir.path())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("spawn 子进程失败");
        assert!(
            !status.success(),
            "子进程应被原生异常终止，实际状态: {status:?}"
        );
        let path = crate::env::crash_log_path(dir.path());
        let content = std::fs::read_to_string(&path).expect("crash.log 应已创建");
        let line = content.lines().next().expect("至少一行记录");
        let value: serde_json::Value = serde_json::from_str(line).expect("合法单行 JSON");
        assert_eq!(value["kind"], "windowsException");
        assert_eq!(value["exceptionCode"], "0xC0000005");
        assert!(
            value["module"]
                .as_str()
                .is_some_and(|module| module.to_ascii_lowercase().ends_with(".exe")),
            "module 应命中可执行模块名：{:?}",
            value["module"]
        );
        assert!(
            value["moduleOffset"]
                .as_str()
                .is_some_and(|offset| offset.starts_with("0x")),
            "moduleOffset 应为十六进制：{:?}",
            value["moduleOffset"]
        );
        assert_eq!(value["version"], "9.9.9-test");
        assert_eq!(value["mode"], crate::env::mode());
        assert!(value["registers"]["rip"].as_str().is_some());
        assert!(
            value["stack"]
                .as_array()
                .is_some_and(|stack| !stack.is_empty()),
            "栈字应可读回至少一个"
        );
    }

    #[test]
    fn win32写口追加一行且零目录时自建() {
        let dir = tempfile::Builder::new()
            .prefix("crash-win-test-")
            .tempdir()
            .expect("创建临时目录失败");
        let path = dir.path().join("sub").join("crash.log");
        win::write_line_for_test(&path, b"{\"kind\":\"oom\"}");
        let content = std::fs::read_to_string(&path).expect("读回失败");
        assert_eq!(content, "{\"kind\":\"oom\"}\n");
    }
}
