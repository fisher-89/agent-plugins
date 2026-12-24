//! `drift::config` 的单元测试：`<archi_dir>/config.json` 缺失即空配置、未知键
//! 拒绝、`reason` 必填非空白、豁免粒度封闭为元素锚点（禁 glob / 禁不存在的 FQN）、
//! `checks` 必填非空 + 封闭 21 值 + 形态 × arity 匹配、`exclude` 条目形态，以及
//! 「经 `archi_config_path` 唯一合法定位」的证伪面。
//!
//! 零 mock：真实临时目录 + 真实 `foundation::layout::archi_config_path` + 真实
//! `serde_json`（定位与解析即被测对象）。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_config_path;

use super::config::{load_config, load_config_classified, CheckConfig, ConfigError};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-config-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    /// 落一个 repo 相对文件（自动建父目录）。
    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }

    /// 落架构域看护配置（唯一合法位置）。
    fn write_config(&self, content: &str) {
        let path = archi_config_path(&self.0);
        fs::create_dir_all(path.parent().expect("父目录")).expect("创建架构域目录失败");
        fs::write(&path, content).expect("写配置失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 模型内元素 FQN 全集（`check` 侧由 `dto::graph_view` 提供，本测试直构）。
fn known() -> Vec<String> {
    ["App", "App.Auth", "App.Billing"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// 读配置（`known` 固定；错误面取人读文案）。
fn load(root: &Path) -> Result<CheckConfig, String> {
    load_config(root.to_str().expect("UTF-8"), &known())
}

// ---------------------------------------------------------------------------
// 边界：缺失 / 空对象
// ---------------------------------------------------------------------------

/// 边界（AC-9）：无 `<archi_dir>/config.json` → 空配置（两字段皆空，零报错）。
#[test]
fn 文件缺失即空配置() {
    let temp = TempDir::new("missing");
    let config = load(temp.root()).expect("缺失即空配置，MUST NOT 报错");
    assert!(config.ignore.is_empty(), "ignore 空");
    assert!(config.exclude.is_empty(), "exclude 空");
    assert_eq!(config, CheckConfig::default(), "等于 Default 形态");
}

/// 边界：空对象 `{}` → `Ok` 两字段皆空；空文件 `""` 不是合法 JSON → 显式 `Err`
/// （MUST NOT 静默当空配置）。
#[test]
fn 空对象与空文件() {
    let empty_object = TempDir::new("empty-object");
    empty_object.write_config("{}");
    let config = load(empty_object.root()).expect("空对象合法");
    assert_eq!(config, CheckConfig::default(), "空对象即空配置");

    let empty_file = TempDir::new("empty-file");
    empty_file.write_config("");
    let error = load(empty_file.root()).expect_err("空文件不是合法 JSON");
    assert!(!error.is_empty(), "错误文案非空：{error}");
}

// ---------------------------------------------------------------------------
// 正向：两键齐备 / 单键缺席
// ---------------------------------------------------------------------------

/// 正向：`ignore` + `exclude` 两键齐备 → 逐值解析（`reason` 逐字、`exclude` 保序）。
#[test]
fn 两键齐备逐值解析() {
    let temp = TempDir::new("both-keys");
    temp.write_config(
        "{\n  \"ignore\": [{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" }],\n  \"exclude\": [\"src/legacy/**\", \"src/gen/**\"]\n}\n",
    );
    let config = load(temp.root()).expect("两键齐备合法");
    assert_eq!(config.ignore.len(), 1, "一条豁免");
    assert_eq!(config.ignore[0].from.as_deref(), Some("App"), "from 逐字");
    assert_eq!(config.ignore[0].to.as_deref(), Some("App.Auth"), "to 逐字");
    assert_eq!(config.ignore[0].reason, "迁移期", "reason 逐字");
    assert_eq!(
        config.exclude,
        vec!["src/legacy/**".to_owned(), "src/gen/**".to_owned()],
        "exclude 顺序保留"
    );
}

/// 边界：只有 `ignore` / 只有 `exclude` → 另一字段为空，`Ok`。
#[test]
fn 单键缺席() {
    let only_ignore = TempDir::new("only-ignore");
    only_ignore.write_config(
        "{\n  \"ignore\": [{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" }]\n}\n",
    );
    let config = load(only_ignore.root()).expect("单键合法");
    assert_eq!(config.ignore.len(), 1, "ignore 解析");
    assert!(config.exclude.is_empty(), "exclude 缺省为空");

    let only_exclude = TempDir::new("only-exclude");
    only_exclude.write_config("{\n  \"exclude\": [\"src/legacy/**\"]\n}\n");
    let config = load(only_exclude.root()).expect("单键合法");
    assert!(config.ignore.is_empty(), "ignore 缺省为空");
    assert_eq!(config.exclude.len(), 1, "exclude 解析");
}

// ---------------------------------------------------------------------------
// 异常：未知键 / 必填面 / 粒度封闭
// ---------------------------------------------------------------------------

/// 异常（AC-9）：顶层多余键 → `Err`，文案含 serde 的 `unknown field` 字样。
#[test]
fn 未知键拒绝() {
    for content in ["{ \"rules\": [] }", "{ \"archi\": {} }"] {
        let temp = TempDir::new("unknown-key");
        temp.write_config(content);
        let error = load(temp.root()).unwrap_err();
        assert!(
            error.contains("unknown field"),
            "deny_unknown_fields 原文应在文案内：{error}"
        );
    }
}

/// 异常（AC-6）：`to` 缺失 → `Err`（元素对不完整，禁单边形态）。
#[test]
fn to缺失显式报错() {
    let temp = TempDir::new("missing-to");
    temp.write_config("{ \"ignore\": [{ \"from\": \"App\", \"reason\": \"迁移期\" }] }");
    let error = load(temp.root()).unwrap_err();
    assert!(error.contains('`'), "文案指明缺 `to` 条目：{error}");
    assert!(error.contains("to"), "文案含字段名：{error}");
}

/// 异常（AC-6）：`reason` 缺失或 `trim` 后为空 → `Err`（豁免必须带理由）。
#[test]
fn reason缺失或空白显式报错() {
    let missing = TempDir::new("missing-reason");
    missing.write_config(
        "{ \"ignore\": [{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"] }] }",
    );
    let error = load(missing.root()).unwrap_err();
    assert!(error.contains("reason"), "文案指明 reason：{error}");

    for reason in ["\"\"", "\"   \"", "\"\\n\\t\""] {
        let temp = TempDir::new("blank-reason");
        temp.write_config(&format!(
            "{{ \"ignore\": [{{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": {reason} }}] }}"
        ));
        assert!(load(temp.root()).is_err(), "空白 reason {reason} 必须 Err");
    }
}

/// 异常（AC-6）：`from` / `to` 不在模型内（含 glob 形态）→ `Err`，文案指明该 FQN。
#[test]
#[allow(non_snake_case)]
fn 非模型FQN显式报错() {
    let deleted = TempDir::new("deleted-fqn");
    deleted.write_config(
        "{ \"ignore\": [{ \"from\": \"App.Deleted\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"x\" }] }",
    );
    let error = load(deleted.root()).unwrap_err();
    assert!(error.contains("App.Deleted"), "文案指明该 FQN：{error}");

    for (from, to) in [("App", "src/**"), ("App.*", "App.Auth"), ("App", "**")] {
        let temp = TempDir::new("glob-fqn");
        temp.write_config(&format!(
            "{{ \"ignore\": [{{ \"from\": \"{from}\", \"to\": \"{to}\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"x\" }}] }}"
        ));
        let error = load(temp.root()).unwrap_err();
        assert!(
            error.contains("元素对") || error.contains(from) || error.contains(to),
            "glob 形态 {from} → {to} 必须被拒：{error}"
        );
    }
}

/// 异常（AC-6）：`exclude` 条目无通配符 → `Err`（目录须写 `src/legacy/**`）。
#[test]
fn exclude无通配符显式报错() {
    for entry in ["src/legacy", "", "src/"] {
        let temp = TempDir::new("exclude-no-glob");
        temp.write_config(&format!("{{ \"exclude\": [\"{entry}\"] }}"));
        assert!(
            load(temp.root()).is_err(),
            "无通配符条目 {entry:?} 必须 Err"
        );
    }
}

/// 边界：`exclude` 语法非法条目**本层放行**（形态关只看空白 / 通配符），非法
/// glob 即 `Err` 的直证挂 `scan::exclude::ExcludeSet::build`；对照形态 `src/{a`
/// 不含 `*` / `?` / `[` → 按「无通配符」`Err`（同一节内两方向都钉住，防漏判）。
#[test]
fn exclude语法非法条目本层放行且形态拒对照() {
    // 三形态：2 放行（含 `[` 且非空白 → 过形态关）+ 1 形态拒（`{` 不算通配符）
    for entry in ["src/[legacy", "src/a[bc"] {
        let temp = TempDir::new("exclude-glob-form");
        temp.write_config(&format!("{{ \"exclude\": [\"{entry}\"] }}"));
        let config = load(temp.root())
            .unwrap_or_else(|error| panic!("{entry} 属 glob 形态（含 `[`），本层应放行：{error}"));
        assert_eq!(
            config.exclude,
            vec![entry.to_owned()],
            "条目原文逐字保序（本层不引 globset 编译，避免第二份合法性判定）"
        );
    }

    let brace = TempDir::new("exclude-brace-form");
    brace.write_config("{ \"exclude\": [\"src/{a\"] }");
    let error = load(brace.root()).expect_err("不含 * / ? / [ 的条目按无通配符拒");
    assert!(
        error.contains("不是文件级 glob") && error.contains("src/{a"),
        "文案指明条目原文：{error}"
    );

    // 合法条目零回归：真 glob 形态照常放行（保序、不去重）
    let legal = TempDir::new("exclude-legal-form");
    legal.write_config("{ \"exclude\": [\"src/legacy/**\", \"src/a?b\"] }");
    let config = load(legal.root()).expect("合法 glob 应放行");
    assert_eq!(
        config.exclude,
        vec!["src/legacy/**".to_owned(), "src/a?b".to_owned()],
        "顺序保留、零去重"
    );
}

// ---------------------------------------------------------------------------
// 异常：JSON 形态与条目形状
// ---------------------------------------------------------------------------

/// 异常：非法 JSON / 顶层数组 / 顶层字符串 / `null` → 全 `Err` 且不 panic。
#[test]
fn json语法与顶层形态报错() {
    for content in ["{ \"ignore\": []", "\"x\"", "null"] {
        let temp = TempDir::new("bad-json");
        temp.write_config(content);
        let error = load(temp.root())
            .err()
            .unwrap_or_else(|| panic!("非法形态 {content} 必须 Err"));
        assert!(!error.is_empty(), "错误文案非空：{content}");
    }

    // 空序列形态：serde 按字段序 + 两字段 `#[serde(default)]` 落为空配置（零报错），
    // 与 `{}` 同解——「顶层数组」不是可判错误面，故单列断言。
    let sequence = TempDir::new("sequence-top");
    sequence.write_config("[]");
    assert_eq!(
        load(sequence.root()).expect("空序列落默认两字段"),
        CheckConfig::default(),
        "空序列形态与空对象同解"
    );
}

/// 异常：条目形状违例（`ignore` 为对象 / `exclude` 为字符串 / `ignore[]` 元素为
/// 字符串）→ 全 `Err`（类型面封闭）。
#[test]
fn 条目形状违例报错() {
    for content in [
        "{ \"ignore\": {} }",
        "{ \"exclude\": \"src/legacy/**\" }",
        "{ \"ignore\": [\"App\"] }",
    ] {
        let temp = TempDir::new("bad-shape");
        temp.write_config(content);
        assert!(load(temp.root()).is_err(), "形状违例必须 Err：{content}");
    }
}

// ---------------------------------------------------------------------------
// 边界：空数组 / 超大列表 / 特殊字符
// ---------------------------------------------------------------------------

/// 边界：空数组两键 → `Ok`；`exclude: [""]` → `Err`。
#[test]
fn 空数组与空串条目() {
    let empty = TempDir::new("empty-arrays");
    empty.write_config("{ \"ignore\": [], \"exclude\": [] }");
    let config = load(empty.root()).expect("空数组合法");
    assert!(
        config.ignore.is_empty() && config.exclude.is_empty(),
        "两字段空"
    );

    let blank = TempDir::new("blank-entry");
    blank.write_config("{ \"exclude\": [\"\"] }");
    assert!(load(blank.root()).is_err(), "空串条目无通配符 ⇒ Err");
}

/// 边界：100 条合法 `ignore` + 100 条合法 `exclude` → `Ok` 且逐条保序（不截断、
/// 不去重）。
#[test]
fn 超大列表保序() {
    let temp = TempDir::new("large");
    let mut ignore_entries: Vec<String> = Vec::new();
    for index in 0..100 {
        ignore_entries.push(format!(
            "{{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"豁免 {index}\" }}"
        ));
    }
    let mut exclude_entries: Vec<String> = Vec::new();
    for index in 0..100 {
        exclude_entries.push(format!("\"src/gen{index}/**\""));
    }
    temp.write_config(&format!(
        "{{ \"ignore\": [{}], \"exclude\": [{}] }}",
        ignore_entries.join(", "),
        exclude_entries.join(", ")
    ));
    let config = load(temp.root()).expect("100 + 100 条合法");
    assert_eq!(config.ignore.len(), 100, "ignore 不截断");
    assert_eq!(config.exclude.len(), 100, "exclude 不截断");
    assert_eq!(config.ignore[0].reason, "豁免 0", "首条保序");
    assert_eq!(config.ignore[99].reason, "豁免 99", "末条保序");
    assert_eq!(
        config.exclude[99], "src/gen99/**",
        "exclude 末条保序（无去重 / 重排）"
    );
}

/// 边界：`reason` 含 emoji / NUL / >1000 chars → `Ok` 且原文保留（不做长度上限）；
/// 含 emoji 的通配符条目 → `Ok`。
#[test]
fn 特殊字符原文保留() {
    let long_reason = format!("{}🎯", "长".repeat(1100));
    let temp = TempDir::new("special");
    temp.write_config(&format!(
        "{{ \"ignore\": [{{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"{long_reason}\" }}], \"exclude\": [\"src/🎯/**\"] }}"
    ));
    let config = load(temp.root()).expect("特殊字符合法");
    assert_eq!(config.ignore[0].reason, long_reason, "超长 reason 原文保留");
    assert_eq!(config.exclude[0], "src/🎯/**", "含 emoji 的通配符条目");

    let nul = TempDir::new("nul-reason");
    nul.write_config(
        "{ \"ignore\": [{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"a\\u0000b\" }] }",
    );
    let config = load(nul.root()).expect("NUL 转义合法");
    assert_eq!(config.ignore[0].reason, "a\u{0}b", "NUL 原样保留");
}

// ---------------------------------------------------------------------------
// 边界：定位单点（AC-9）
// ---------------------------------------------------------------------------

/// 边界（AC-9）：只有落在 `<archi_dir>/config.json` 的配置被读到——工作区配置
/// 位置 `<root>/.dev-team/config.json` 与模型目录下的同名文件均不被读取。
#[test]
fn 定位单点() {
    let temp = TempDir::new("location");
    temp.write_config("{ \"exclude\": [\"src/legacy/**\"] }");
    let config = load(temp.root()).expect("合法位置应被读到");
    assert_eq!(
        config.exclude,
        vec!["src/legacy/**".to_owned()],
        "架构域配置位置唯一合法"
    );

    let elsewhere = TempDir::new("location-elsewhere");
    elsewhere.write(
        ".dev-team/config.json",
        "{ \"exclude\": [\"src/workspace/**\"] }",
    );
    elsewhere.write(
        ".dev-team/architecture/graph/model/config.json",
        "{ \"exclude\": [\"src/models/**\"] }",
    );
    let config = load(elsewhere.root()).expect("别处文件不影响");
    assert!(
        config.exclude.is_empty(),
        "工作区配置位置 / 模型声明目录下的同名文件 MUST NOT 被读取"
    );
}

/// 边界（AC-9）：`config.rs` 源码不含 `config.json` 连续字面量（文件名只在
/// `foundation::layout` 持有）。
#[test]
fn 产品源码零文件名字面量() {
    let source = include_str!("config.rs");
    assert!(
        !source.contains("config.json"),
        "架构域配置文件名字面量只允许出现在 foundation::layout"
    );
}

// ---------------------------------------------------------------------------
// 边界：确定性与根形态
// ---------------------------------------------------------------------------

/// 边界：同一文件连续两次读取结果逐字段相等（`exclude` / `ignore` 均保序）。
#[test]
fn 确定性() {
    let temp = TempDir::new("determinism");
    temp.write_config(
        "{\n  \"ignore\": [{ \"from\": \"App\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" }],\n  \"exclude\": [\"src/legacy/**\", \"src/gen/**\"]\n}\n",
    );
    let first = load(temp.root()).expect("合法");
    let second = load(temp.root()).expect("合法");
    assert_eq!(first, second, "两次读取逐字段相等");
}

/// 边界：`root` 含空格 / 非 ASCII / 不存在 → 分别「能读到」与「视作缺失」，
/// 零 panic。
#[test]
fn 根路径边界() {
    let spaced = TempDir::new("根 含空格");
    spaced.write_config("{ \"exclude\": [\"src/legacy/**\"] }");
    let config = load(spaced.root()).expect("含空格与非 ASCII 的 root 仍可定位");
    assert_eq!(config.exclude.len(), 1, "定位成功");

    let deep = TempDir::new("deep");
    let nested = deep.root().join("a/b/c/d/e");
    fs::create_dir_all(&nested).expect("建深层目录失败");
    assert_eq!(
        load(&nested).expect("深层 root 合法"),
        CheckConfig::default(),
        "深层 root 无配置 ⇒ 空配置"
    );

    let missing = deep.root().join("no-such-root");
    assert_eq!(
        load(&missing).expect("不存在的 root 视为文件缺失"),
        CheckConfig::default(),
        "不存在的 root ⇒ 空配置（零报错）"
    );
}

// ---------------------------------------------------------------------------
// 形状锚：两键封闭 + 两条契约生成类型的形状
// ---------------------------------------------------------------------------

/// 边界（形状锚）：`RawConfig` 两键（`ignore` / `exclude`）且 `deny_unknown_fields`
/// 在案；`CheckConfig` 两键（`ignore: Vec<IgnoreRule>` / `exclude: Vec<String>`）且
/// 旧第三键字面量零命中；`IgnoreRule` 扁平五字段。
#[test]
fn 看护配置类型形状锚() {
    let config = CheckConfig::default();
    assert!(
        config.ignore.is_empty() && config.exclude.is_empty(),
        "`CheckConfig::default()` 即空配置"
    );
    let rule = crate::IgnoreRule {
        element: Some("App".to_owned()),
        from: None,
        to: None,
        checks: vec!["noPath".to_owned()],
        reason: "存量".to_owned(),
    };
    assert_eq!(rule.clone(), rule, "`Clone` + `PartialEq` 可用");
    assert!(!format!("{rule:?}").is_empty(), "`Debug` 可用");

    let source = include_str!("config.rs");
    for field in ["ignore: Vec<RawIgnoreRule>", "exclude: Vec<String>"] {
        assert!(source.contains(field), "`RawConfig` 两键之一：{field}");
    }
    assert!(
        source.contains("#[serde(deny_unknown_fields)]"),
        "严格字段面保留"
    );
    assert!(
        !source.contains("pathRules") && !source.contains("PathRule"),
        "旧第三键随下线零残留"
    );
    for field in ["element", "from", "to", "checks", "reason"] {
        assert!(
            source.contains(&format!(
                "
    {field}: Option<"
            )),
            "`RawIgnoreRule` 扁平五字段之一：{field}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更（AC-1）：两键封闭 · 双形态 · checks 必填非空 · 21 值词表 · arity 匹配
// ---------------------------------------------------------------------------

/// 用给定 `known` 集读配置（空 known / 单值 known 等边界需要）。
fn load_with(root: &Path, known: &[String]) -> Result<CheckConfig, String> {
    load_config(root.to_str().expect("UTF-8"), known)
}

/// 异常（AC-1）：旧第三键 `pathRules` 与拼错键 `ignores` 均按未知字段 `Err`（外层包
/// 「架构域配置解析失败（{path}）」）。
#[test]
fn 旧第三键与拼错键按未知字段拒绝() {
    for content in [
        "{\n  \"pathRules\": { \"disabled\": [] }\n}\n",
        "{\n  \"ignores\": []\n}\n",
        "{\n  \"ignore\": [],\n  \"exclude\": [],\n  \"extra\": 1\n}\n",
    ] {
        let temp = TempDir::new("unknown-key-two-keys");
        temp.write_config(content);
        let error = load(temp.root()).expect_err("未知键必须 Err");
        assert!(
            error.contains("架构域配置解析失败"),
            "外层文案点明解析失败：{error}"
        );
        assert!(
            error.contains("unknown field"),
            "deny_unknown_fields 原文在文案内：{error}"
        );
    }
}

/// 正向（AC-1）：双形态正路径——单元素条目（`element`）与成对条目（`from` + `to`）
/// 各自解析成扁平五字段，另一形态字段为 `None`，`checks` 原序保留。
#[test]
fn 双形态正路径() {
    let temp = TempDir::new("two-forms");
    temp.write_config(
        "{\n  \"ignore\": [\n    { \"element\": \"App.Auth\", \"checks\": [\"noPath\", \"apiWithoutPath\"], \"reason\": \"存量\" },\n    { \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\", \"unfulfilledDeclaration\"], \"reason\": \"迁移期\" }\n  ]\n}\n",
    );
    let config = load(temp.root()).expect("双形态合法");
    assert_eq!(config.ignore.len(), 2, "两条豁免");

    let single = &config.ignore[0];
    assert_eq!(single.element.as_deref(), Some("App.Auth"), "单元素锚点");
    assert_eq!(single.from, None, "单元素条目的 from 为 null");
    assert_eq!(single.to, None, "单元素条目的 to 为 null");
    assert_eq!(
        single.checks,
        vec!["noPath".to_owned(), "apiWithoutPath".to_owned()],
        "checks 原序保留"
    );
    assert_eq!(single.reason, "存量", "reason 逐字");

    let pair = &config.ignore[1];
    assert_eq!(pair.element, None, "成对条目的 element 为 null");
    assert_eq!(pair.from.as_deref(), Some("App.Billing"), "from 逐字");
    assert_eq!(pair.to.as_deref(), Some("App.Auth"), "to 逐字");
    assert_eq!(
        pair.checks,
        vec![
            "undeclaredDependency".to_owned(),
            "unfulfilledDeclaration".to_owned()
        ],
        "checks 原序保留"
    );
    assert_eq!(pair.reason, "迁移期", "reason 逐字");
}

/// 边界（AC-1）：`root: &str` + `known: &[String]` 入参形态——空 `known` 切片 + 空
/// `ignore` 合法，含锚点即 FQN `Err`；调用点一律经 `root.to_str()` 转 `&str` 并传
/// `known` 切片（源码自证）。
#[test]
fn root与known入参与调用点随动() {
    let temp = TempDir::new("known-empty");
    temp.write_config("{ \"ignore\": [], \"exclude\": [] }");
    let empty = load_with(temp.root(), &[]).expect("空 known + 空 ignore 合法");
    assert_eq!(empty, CheckConfig::default(), "空配置形态");

    let anchored = TempDir::new("known-empty-anchor");
    anchored.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"存量\" }] }",
    );
    let error = load_with(anchored.root(), &[]).expect_err("空 known 切片的锚点必按非模型 FQN 拒");
    assert!(
        error.contains("App.Auth") && error.contains("不是模型内元素 FQN"),
        "文案点名该 FQN：{error}"
    );

    let drift_mod = include_str!("mod.rs");
    assert!(
        drift_mod.contains("to_str()") && drift_mod.contains("工作区根路径不是合法 UTF-8"),
        "drift::check 的调用点经 root.to_str() 转 &str，非 UTF-8 回 CheckError::Config"
    );
    assert!(
        drift_mod.contains("&known_list"),
        "drift::check 以切片成员比对传 known 全集"
    );
    let resolve_source = include_str!("../resolve.rs");
    assert!(
        resolve_source.contains("crate::drift::config::load_config(config_root, &known)"),
        "`resolve` 入口即 `&str` 根，直接与 `known` 切片一并传给 `load_config`"
    );
    for source in [include_str!("../relation.rs"), include_str!("../tree.rs")] {
        assert!(
            source.contains("load_config("),
            "调用点经 config 单点读配置（MUST NOT 第二份解析）"
        );
        assert!(
            source.contains("工作区根路径不是合法 UTF-8"),
            "非 UTF-8 根路径回既有文案"
        );
    }
    assert!(
        include_str!("../lib.rs")
            .contains("pub use drift::config::{load_config, CheckConfig, IgnoreRule};"),
        "crate 根出口含 load_config 与两型"
    );
}

/// 异常分类（语法 vs 语义）：非法 JSON / 截断 ⇒ `ConfigError::Syntax`（文案含
/// repo 相对路径与解析器行列）；未知键 / 缺 `reason` / 顶层非对象 ⇒ `ConfigError::Invalid`。
#[test]
fn 语法错与语义错分类可辨() {
    for (tag, content) in [
        ("syntax-missing-brace", "{ \"ignore\": []"),
        ("syntax-garbage", "not json"),
        ("syntax-empty", ""),
    ] {
        let temp = TempDir::new(tag);
        temp.write_config(content);
        let error = load_config_classified(temp.root().to_str().expect("UTF-8"), &known())
            .expect_err("语法错应 Err");
        match error {
            ConfigError::Syntax(message) => {
                assert!(
                    message.contains("语法错误"),
                    "{tag} 文案点名语法错误：{message}"
                );
                assert!(
                    message.contains("config.json"),
                    "{tag} 文案含文件路径：{message}"
                );
            }
            other => panic!("{tag} 期望 ConfigError::Syntax，实际：{other:?}"),
        }
    }

    // 顶层数组 `[]` 经 serde 结构体序列形态落默认配置（既有契约），不在 Invalid 集
    for (tag, content) in [
        ("semantic-unknown-key", "{ \"rules\": [] }"),
        ("semantic-top-string", "\"x\""),
        ("semantic-null", "null"),
    ] {
        let temp = TempDir::new(tag);
        temp.write_config(content);
        let error = load_config_classified(temp.root().to_str().expect("UTF-8"), &known())
            .expect_err("语义错应 Err");
        match error {
            ConfigError::Invalid(message) => {
                assert!(!message.is_empty(), "{tag} 文案非空：{message}");
            }
            other => panic!("{tag} 期望 ConfigError::Invalid，实际：{other:?}"),
        }
    }
}

/// 异常（AC-1）：锚点形态互斥 / 补全——混写、缺 `to`、缺 `from`、三者皆无四例全 `Err`。
#[test]
fn 锚点形态互斥与补全报错() {
    let cases: [(&str, &str); 4] = [
        (
            "{ \"ignore\": [{ \"element\": \"App.Auth\", \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"x\" }] }",
            "混写",
        ),
        (
            "{ \"ignore\": [{ \"element\": \"App.Auth\", \"from\": \"App.Billing\", \"checks\": [\"noPath\"], \"reason\": \"x\" }] }",
            "混写",
        ),
        (
            "{ \"ignore\": [{ \"from\": \"App.Billing\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"x\" }] }",
            "缺 `to`",
        ),
        (
            "{ \"ignore\": [{ \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"x\" }] }",
            "缺 `from`",
        ),
    ];
    for (content, needle) in cases {
        let temp = TempDir::new("anchor-form");
        temp.write_config(content);
        let error = load(temp.root()).expect_err("锚点形态违例必须 Err");
        assert!(
            error.contains(needle) && error.contains("第 1 条"),
            "文案点名第 1 条与成因（{needle}）：{error}"
        );
    }

    let none = TempDir::new("anchor-none");
    none.write_config("{ \"ignore\": [{ \"checks\": [\"noPath\"], \"reason\": \"x\" }] }");
    let error = load(none.root()).expect_err("无锚点必须 Err");
    assert!(
        error.contains("缺锚点") && error.contains("`element`") && error.contains("`from`"),
        "文案提示两种锚点写法：{error}"
    );
}

/// 异常（AC-1）：`checks` 必填非空——缺 `checks` / `checks: []` / `checks: null` 三例全
/// `Err`，文案说明缺省不是「全免」。
#[test]
fn checks必填非空报错() {
    for (content, needle) in [
        (
            "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"reason\": \"迁移期\" }] }",
            "缺 `checks`",
        ),
        (
            "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [], \"reason\": \"迁移期\" }] }",
            "不得为空",
        ),
        (
            "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": null, \"reason\": \"迁移期\" }] }",
            "缺 `checks`",
        ),
    ] {
        let temp = TempDir::new("checks-required");
        temp.write_config(content);
        let error = load(temp.root()).expect_err("checks 缺 / 空 / null 必须 Err");
        assert!(
            error.contains(needle) && error.contains("第 1 条"),
            "文案点名第 1 条与成因（{needle}）：{error}"
        );
        assert!(
            error.contains("全免") || error.contains("至少列出一项"),
            "文案说明缺省不是「全免」：{error}"
        );
    }
}

/// 边界（AC-1）：`reason` 含换行 / emoji 且非空白 ⇒ `Ok` 且原文保留；两端空白被 trim。
#[test]
fn reason含换行与emoji原文保留() {
    let temp = TempDir::new("reason-emoji");
    temp.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"原因\\n第二行 🎯\" }] }",
    );
    let config = load(temp.root()).expect("非空白 reason 合法");
    assert_eq!(
        config.ignore[0].reason, "原因\n第二行 🎯",
        "含换行与 emoji 的 reason 原文保留"
    );

    let padded = TempDir::new("reason-padded");
    padded.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"  迁移期  \" }] }",
    );
    let config = load(padded.root()).expect("两端空白合法");
    assert_eq!(config.ignore[0].reason, "迁移期", "两端空白被 trim");
}

/// 异常（AC-1）：单元素锚点的 FQN 封闭——非模型内 FQN、glob 形态、空串、含换行 /
/// emoji 的非 FQN 一律 `Err`；成对锚点的 glob 形态同拒。
#[test]
fn 单元素锚点FQN与glob拒绝() {
    for element in [
        "App.Ghost",
        "src/legacy/**",
        "App.*",
        "",
        "App\\nAuth",
        "App.🎯",
    ] {
        let temp = TempDir::new("element-fqn");
        temp.write_config(&format!(
            "{{ \"ignore\": [{{ \"element\": \"{element}\", \"checks\": [\"noPath\"], \"reason\": \"存量\" }}] }}"
        ));
        let error = load(temp.root()).expect_err("非模型内 FQN 必须 Err");
        assert!(
            error.contains("`element` 不是模型内元素 FQN"),
            "文案点名 element 侧（{element:?}）：{error}"
        );
        assert!(
            error.contains("glob 形态被拒"),
            "文案说明 glob 被拒（{element:?}）：{error}"
        );
    }

    let pair_glob = TempDir::new("pair-glob");
    pair_glob.write_config(
        "{ \"ignore\": [{ \"from\": \"src/legacy/**\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" }] }",
    );
    let error = load(pair_glob.root()).expect_err("glob 形态的 from 必须 Err");
    assert!(
        error.contains("`from` 不是模型内元素 FQN") && error.contains("src/legacy/**"),
        "文案点名 from 侧：{error}"
    );

    let to_glob = TempDir::new("to-glob");
    to_glob.write_config(
        "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"src/legacy/**\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" }] }",
    );
    let error = load(to_glob.root()).expect_err("glob 形态的 to 必须 Err");
    assert!(
        error.contains("`to` 不是模型内元素 FQN"),
        "文案点名 to 侧：{error}"
    );
}

/// 22 值词表（`ArchiDriftKind::ALL` 十值 + `ArchiApiFindingKind::ALL` 十二值，顺序固定
/// 不去重）——未知项文案并列全部合法值的取数面。
fn check_words() -> Vec<String> {
    let mut words: Vec<String> = crate::drift::report::ArchiDriftKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect();
    words.extend(
        crate::drift::report::ArchiApiFindingKind::ALL
            .iter()
            .map(|kind| kind.as_str().to_owned()),
    );
    words
}

/// 异常（AC-1）：未知检查项（拼错 / 空串 / 下划线形态）⇒ `Err` 且文案并列**全部 22 个
/// 合法值**。
#[test]
fn 未知检查项并列全部合法值() {
    let words = check_words();
    assert_eq!(words.len(), 22, "词表 = 10 + 12 = 22 值");
    let joined = words.join(" / ");

    for value in [
        "siblingOverlapp",
        "",
        "undeclared_dependency",
        "apiConstructorDeclared",
        "apiRefMissing",
    ] {
        let temp = TempDir::new("unknown-check");
        temp.write_config(&format!(
            "{{ \"ignore\": [{{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\"{value}\"], \"reason\": \"迁移期\" }}] }}"
        ));
        let error = load(temp.root()).expect_err("未知检查项必须 Err");
        assert!(
            error.contains("未知检查项") && error.contains(&format!("\"{value}\"")),
            "文案点名未知项 {value:?}：{error}"
        );
        assert!(
            error.contains(&joined),
            "文案并列全部 22 个合法值（{value:?}）：{error}"
        );
    }
}

/// 异常（AC-1）：形态 × `checks` arity 不匹配——单元素条目列成对项 / 成对条目列单元素
/// 项 ⇒ `Err` 并并列「本形态可用检查项」；混合列表同样整条 `Err`（不静默保留合法项）。
#[test]
fn arity不匹配报错并并列可用检查项() {
    let element_usable = "pathNotFound / noPath / apiWithoutPath / apiEntryMissing / apiUnfulfilled / apiUndeclared / apiUnexpected / docMissing / apiMissing / protocolUnlinked";
    let pair_usable = "undeclaredDependency / undeclaredApi / unfulfilledDeclaration / unusedDeclaration / siblingOverlap / ancestorContainment / globImport / apiShadowing / apiNestedCrossCrate / apiRelationMismatch / protocolForeignDep / protocolUndeclaredDep";

    let single = TempDir::new("arity-element-mismatch");
    single.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"存量\" }] }",
    );
    let error = load(single.root()).expect_err("单元素条目列成对项必须 Err");
    assert!(
        error.contains("须配单元素锚点")
            && error.contains(&format!("本形态可用检查项：{element_usable}")),
        "单元素 10 值清单：{error}"
    );

    let pair = TempDir::new("arity-pair-mismatch");
    pair.write_config(
        "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"迁移期\" }] }",
    );
    let error = load(pair.root()).expect_err("成对条目列单元素项必须 Err");
    assert!(
        error.contains("须配元素对锚点")
            && error.contains(&format!("本形态可用检查项：{pair_usable}")),
        "成对 12 值清单：{error}"
    );

    let mixed = TempDir::new("arity-mixed");
    mixed.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Auth\", \"checks\": [\"noPath\", \"undeclaredDependency\"], \"reason\": \"存量\" }] }",
    );
    let error = load(mixed.root()).expect_err("混合列表必须整条 Err");
    assert!(
        error.contains("undeclaredDependency") && error.contains("须配单元素锚点"),
        "不静默保留合法项：{error}"
    );
}

/// 边界（AC-1）：词表单点与 arity 分表——22 值无重名且顺序固定（漂移十值 + 契约十二
/// 值）、`DiagnosticKind` 值不进 `checks`（按未知项 `Err`）、两 arity 函数为穷尽 `match`。
#[test]
fn 词表单点与arity分表() {
    let words = check_words();
    let unique: std::collections::BTreeSet<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(unique.len(), 22, "22 值无重名");
    assert_eq!(
        words[..10].to_vec(),
        crate::drift::report::ArchiDriftKind::ALL
            .iter()
            .map(|kind| kind.as_str().to_owned())
            .collect::<Vec<_>>(),
        "前 10 值即漂移 ALL 序"
    );
    assert_eq!(
        words[10..].to_vec(),
        crate::drift::report::ArchiApiFindingKind::ALL
            .iter()
            .map(|kind| kind.as_str().to_owned())
            .collect::<Vec<_>>(),
        "后 12 值即契约 ALL 序"
    );

    for value in ["duplicatePath", "orphanHierarchy", "dependsOnAncestor"] {
        let temp = TempDir::new("diagnostic-kind-check");
        temp.write_config(&format!(
            "{{ \"ignore\": [{{ \"element\": \"App.Auth\", \"checks\": [\"{value}\"], \"reason\": \"存量\" }}] }}"
        ));
        let error = load(temp.root()).expect_err("DiagnosticKind 值不在 checks 词表内");
        assert!(
            error.contains("未知检查项") && error.contains(value),
            "按未知项拒（{value}）：{error}"
        );
    }

    let source = include_str!("config.rs");
    assert!(
        source.contains("fn drift_arity(kind: ArchiDriftKind)")
            && source.contains("fn api_arity(kind: ArchiApiFindingKind)"),
        "两 arity 函数为穷尽 match（新增枚举变体即编译期红）"
    );
    assert!(
        source.contains("fn allowed_checks(arity: CheckArity)"),
        "allowed_checks 按 arity 分表（唯一来源）"
    );
}

/// 边界（AC-1）：`checks` 规范化与重复项——前后空白被 trim 并存词表规范词；重复项不
/// 报错、保留原序（成员判定按存在性、语义幂等）。
#[test]
fn checks规范化与重复项() {
    let trimmed = TempDir::new("checks-trim");
    trimmed.write_config(
        "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\" undeclaredDependency \"], \"reason\": \"迁移期\" }] }",
    );
    let config = load(trimmed.root()).expect("带空白检查项合法");
    assert_eq!(
        config.ignore[0].checks,
        vec!["undeclaredDependency".to_owned()],
        "存词表规范词"
    );

    let duplicated = TempDir::new("checks-duplicate");
    duplicated.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Auth\", \"checks\": [\"noPath\", \"noPath\"], \"reason\": \"存量\" }] }",
    );
    let config = load(duplicated.root()).expect("重复项不报错");
    assert_eq!(
        config.ignore[0].checks,
        vec!["noPath".to_owned(), "noPath".to_owned()],
        "重复项保留原序"
    );

    let repeated: Vec<String> = (0..64).map(|_| "\"noPath\"".to_owned()).collect();
    let long = TempDir::new("checks-long-duplicate");
    long.write_config(&format!(
        "{{ \"ignore\": [{{ \"element\": \"App.Auth\", \"checks\": [{}], \"reason\": \"存量\" }}] }}",
        repeated.join(", ")
    ));
    let config = load(long.root()).expect("超长重复列表合法");
    assert_eq!(config.ignore[0].checks.len(), 64, "超长重复列表原样保留");
}

/// 边界（AC-1）：校验顺序与第 N 条定位——固定序「锚点形态 → checks 缺 / 空 → reason →
/// FQN 存在性 → checks 逐项未知值 / arity」；第 2 条同时缺 `checks` 与 `reason` 先报
/// `checks` 且点名第 2 条；第 3 条 FQN 不存在点名第 3 条。
#[test]
fn 校验顺序与第N条定位() {
    let both = TempDir::new("order-checks-first");
    both.write_config(
        "{ \"ignore\": [\n  { \"element\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"存量\" },\n  { \"element\": \"App.Auth\" }\n] }",
    );
    let error = load(both.root()).expect_err("第 2 条缺 checks 与 reason");
    assert!(
        error.contains("第 2 条") && error.contains("缺 `checks`"),
        "先报 checks 且点名第 2 条：{error}"
    );
    assert!(
        !error.contains("reason"),
        "固定序下 reason 检查排在 checks 之后：{error}"
    );

    let fqn = TempDir::new("order-third");
    fqn.write_config(
        "{ \"ignore\": [\n  { \"element\": \"App.Auth\", \"checks\": [\"noPath\"], \"reason\": \"存量\" },\n  { \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" },\n  { \"element\": \"App.Ghost\", \"checks\": [\"noPath\"], \"reason\": \"存量\" }\n] }",
    );
    let error = load(fqn.root()).expect_err("第 3 条 FQN 不存在");
    assert!(
        error.contains("第 3 条") && error.contains("App.Ghost"),
        "点名第 3 条：{error}"
    );
}

/// 形状（AC-1）：`CheckConfig` 恰两键、手写 `Default` 即空配置、`IgnoreRule` 扁平五
/// 字段；两型由契约 `$defs` 生成（`lib.i.rs` 的 `Serialize` / `Deserialize` /
/// `specta::Type` 派生）、`IgnoreAnchor` 零命中、旧三件套在产品源码零命中。
#[test]
fn 两型形状与契约生成锚() {
    let config = CheckConfig::default();
    assert_eq!(
        config,
        CheckConfig {
            ignore: Vec::new(),
            exclude: Vec::new()
        },
        "Default 即空配置两字段"
    );

    let generated = include_str!("../lib.i.rs");
    for name in ["CheckConfig", "IgnoreRule"] {
        let needle = format!("pub struct {name}");
        let at = generated
            .find(&needle)
            .unwrap_or_else(|| panic!("{needle} 在契约生成物内"));
        let head: Vec<&str> = generated[..at].lines().rev().take(4).collect();
        let head = head.join("\n");
        assert!(
            head.contains("Serialize")
                && head.contains("Deserialize")
                && head.contains("specta::Type"),
            "{name} 带 wire 派生（Serialize / Deserialize / specta::Type）：{head}"
        );
    }
    assert!(
        generated
            .contains("pub type LoadConfig = fn(&str, &[String]) -> Result<CheckConfig, String>;")
            && generated.contains("const _: LoadConfig = super::load_config;"),
        "协议 function 别名与签名见证在位（签名与公开面一致）"
    );

    let config_source = include_str!("config.rs");
    for banned in [
        "RawPathRules",
        "RawPathRule",
        "PathRules",
        "PathRule",
        "parse_path_rules",
        "path_rules",
        "IgnoreAnchor",
    ] {
        assert!(!config_source.contains(banned), "删除面零命中：{banned}");
    }
    assert!(
        config_source.contains("pub use crate::{CheckConfig, IgnoreRule};"),
        "两型由契约生成物再导出（手写零同名定义）"
    );
}

/// 异常（AC-3）：`pathRules` 三件套在产品源码零命中；配置文本含 `pathRules` ⇒ `Err`。
#[test]
fn pathRules三件套删除零命中() {
    let removed = [
        "RawPathRules",
        "RawPathRule",
        "PathRules",
        "PathRule",
        "parse_path_rules",
        "path_rules",
    ];
    for (label, source) in [
        ("drift/config.rs", include_str!("config.rs")),
        ("drift/mod.rs", include_str!("mod.rs")),
        ("drift/report.rs", include_str!("report.rs")),
        ("drift/fact.rs", include_str!("fact.rs")),
        ("scan/mod.rs", include_str!("../scan/mod.rs")),
        ("core/archi/src/lib.rs", include_str!("../lib.rs")),
        ("core/archi/src/lib.i.rs", include_str!("../lib.i.rs")),
    ] {
        for banned in removed {
            assert!(!source.contains(banned), "{label} 零命中：{banned}");
        }
    }

    let temp = TempDir::new("path-rules-removed");
    temp.write_config("{\n  \"pathRules\": { \"disabled\": [] }\n}\n");
    assert!(
        load(temp.root()).is_err(),
        "配置文本含 pathRules ⇒ 未知键 Err"
    );
}

/// 边界：本仓 `.dev-team/architecture/config.json` 保持 `exclude: ["openspec/**"]` +
/// `ignore` 每条恰一种锚点形态（成对 `from` + `to`，或单元素 `element`——后者只允许
/// 一条过渡期债务豁免：`Backend.Core.Archi` 的旧 `apiMissing`，理由见该条 `reason`）、
/// `checks` 非空、`reason` 非空白，原条目在列，零 `pathRules`。只读真实文件面，不写盘。
#[test]
fn 本仓看护配置成对条目均带检查项与理由() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(6)
        .expect("仓库根应可上溯六层");
    let path = archi_config_path(repo);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读本仓看护配置失败（{}）：{error}", path.display()));
    let value: serde_json::Value = serde_json::from_str(&text).expect("本仓配置应为合法 JSON");

    assert_eq!(
        value["exclude"],
        serde_json::json!(["openspec/**"]),
        "exclude 逐字保持 `openspec/**`"
    );
    let ignore = value["ignore"].as_array().expect("ignore 为数组");
    assert!(!ignore.is_empty(), "ignore 非空（原条目 + 债务豁免）");
    for (index, entry) in ignore.iter().enumerate() {
        let entry = entry.as_object().expect("条目为对象");
        // 锚点恰一种形态：单元素（`element`）与成对（`from` + `to`）互斥
        if entry.get("element").is_some() {
            assert!(
                entry.get("from").is_none() && entry.get("to").is_none(),
                "第 {} 条：单元素锚点与成对锚点互斥",
                index + 1
            );
            assert!(
                entry["element"]
                    .as_str()
                    .is_some_and(|value| !value.is_empty()),
                "第 {} 条：element 锚点非空",
                index + 1
            );
        } else {
            assert!(
                entry["from"]
                    .as_str()
                    .is_some_and(|value| !value.is_empty()),
                "第 {} 条：from 锚点非空",
                index + 1
            );
            assert!(
                entry["to"].as_str().is_some_and(|value| !value.is_empty()),
                "第 {} 条：to 锚点非空",
                index + 1
            );
        }
        let checks = entry["checks"].as_array().expect("checks 为数组");
        assert!(
            !checks.is_empty()
                && checks
                    .iter()
                    .all(|item| item.as_str().is_some_and(|word| !word.is_empty())),
            "第 {} 条：checks 必填非空（每项非空串）",
            index + 1
        );
        assert!(
            entry["reason"]
                .as_str()
                .is_some_and(|reason| !reason.trim().is_empty()),
            "第 {} 条：reason 非空白",
            index + 1
        );
    }
    let original = ignore
        .iter()
        .find(|entry| {
            entry["from"] == serde_json::json!("Desktop.Views.Changes.Agent")
                && entry["to"] == serde_json::json!("Desktop.Components.Ui")
        })
        .expect("原条目（测试文件跨元素引用豁免）在列");
    assert_eq!(
        original["checks"],
        serde_json::json!(["unfulfilledDeclaration"]),
        "原条目按检查项屏蔽"
    );
    assert!(!text.contains("pathRules"), "旧第三键 `pathRules` 零残留");

    // 单元素锚点的**唯一**例外：过渡期债务（旧 `apiMissing` 由旧 schema 死文件产生），
    // 新判据不读 `.schema.json` 且该元素协议在盘 ⇒ 新 `apiMissing` 本就不对它产生。
    let element_entries: Vec<&serde_json::Value> = ignore
        .iter()
        .filter(|entry| entry.get("element").is_some())
        .collect();
    assert_eq!(
        element_entries.len(),
        1,
        "单元素锚点条目恰一条（过渡期债务），其余均为成对条目"
    );
    assert_eq!(
        element_entries[0]["element"],
        serde_json::json!("Backend.Core.Archi"),
        "过渡期债务挂在 `Backend.Core.Archi`"
    );
    assert_eq!(
        element_entries[0]["checks"],
        serde_json::json!(["apiMissing"]),
        "只免旧 `apiMissing` 一条（不扩大到别的检查项）"
    );
}
