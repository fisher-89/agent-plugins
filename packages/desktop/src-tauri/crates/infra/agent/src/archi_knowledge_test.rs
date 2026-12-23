//! `archi_knowledge` / `archi-knowledge.md` 的单元测试：知识面收窄后的八段结构（三资产
//! 分工 / 模块文档要点 / 拓扑与登记两层 / 设计顺序（跨相位）/ 三条不可越界 / 工具面
//! （读四件 + 写两件 + 两格例外）/ 留给判断）、零语法教学（零示例
//! 围栏 / 零键形示例 / 零字段值域行 / 零 `metadata` 示例）、零结构诊断可执行词、`kind` 三值
//! bullet 与 `ElementKind::ALL` 同序、`path` 覆盖范围 / `entry` 三态两纪律句、`config.json`
//! 两键同句（`checks` 必填 + 两形态）、双门限
//! 体量冻结（骨架 ≤ 9020 B / 全文 ≤ 9209 B）、两处派生目录仍在行程、指路只指向真实工具、
//! 旧立场零残留，以及拼装 / 降级语义零回归。
//!
//! 零 mock：`include_str!("archi-knowledge.md")` 取编译期内嵌的同一份字节（禁测试内
//! 复制副本）；`knowledge()` 走真实 `build` + 真实 `foundation::layout` 派生；
//! `mount::registry()` 是工具名真值（指路不指向不存在工具）。

use archi::dto::{DiagnosticKind, ElementKind};

const SKELETON: &str = include_str!("archi-knowledge.md");

/// 骨架文本（静态资产本体）。
fn skeleton() -> &'static str {
    SKELETON
}

/// 拼装产物（骨架 + 派生段）——`knowledge()` 的唯一出口。
fn text() -> String {
    crate::archi_knowledge::knowledge().expect("真实骨架应拼装成功")
}

/// 体量按 LF 归一后测量：仓库行尾策略是 `eol=lf`，但工作树可能残留 CRLF 检出——行尾
/// 差异不得改变冻结值。
fn lf_bytes(text: &str) -> usize {
    text.replace("\r\n", "\n").len()
}

/// 骨架内的句子（句界 = `。` 与换行，去空白与空句）：散文按显示宽度折行，句界断言不受
/// 换行位置影响——「工具面」整节无空行（一段多句），按段落切分无法表达「例外工具不与读
/// 四件同句」。
fn sentences() -> Vec<&'static str> {
    skeleton()
        .split(['。', '\n'])
        .map(str::trim)
        .filter(|sentence| !sentence.is_empty())
        .collect()
}

/// 以 `prefix` 起手的那一句（唯一命中；零命中 / 多命中即夹具失真）。
fn sentence_starting_with(prefix: &str) -> &'static str {
    let hits: Vec<&'static str> = sentences()
        .into_iter()
        .filter(|sentence| sentence.starts_with(prefix))
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "骨架应以 `{prefix}` 起手恰一句，实际：{hits:?}"
    );
    hits[0]
}

/// 旧立场的禁止短语（按片段拼接：产品源码面对这些整串零字面命中——AC-12a 含测试
/// 夹具面；判据仍在，禁的是「字面持有」）。
fn stale_stances() -> Vec<String> {
    vec![
        ["无专用", "写工具"].concat(),
        ["不设专用", "写工具"].concat(),
        ["MUST NOT 存在", "专用写"].concat(),
        ["写盘仍用", "既有"].concat(),
    ]
}

// ---------------------------------------------------------------------------
// 五段结构与手改出口
// ---------------------------------------------------------------------------

/// 正向（矩阵 5 组锚 + AC-12 / AC-20 ②）：段标题全部在场（三资产分工 / 拓扑与登记两层 /
/// 设计顺序 / 三条不可越界 / 工具面 / 留给判断）；三资产分工三句在场；手改出口一句含三要
/// 素（「工具表达不了的」/「手改」/ `archi_detail` 自查 / `file:line`）；工具面含读四件
/// 逐名 + 两写工具名 + `archi_contract` 两格例外。
#[test]
fn 段标题逐句在场() {
    let source = skeleton();
    for heading in [
        "# 架构模型须知",
        "## 三资产分工",
        "## 模块文档要点",
        "## 拓扑与登记两层",
        "## 设计顺序",
        "## 三条不可越界",
        "## 工具面",
        "## 留给判断",
    ] {
        assert!(source.contains(heading), "小节标题 `{heading}` 在场");
    }

    // 三资产分工三句：TOML 拓扑 / schema 接触面（唯一凭据）/ md 理由（无结构）
    for piece in ["TOML 答拓扑", "schema（唯一凭据）答接触面", "md 答理由"] {
        assert!(source.contains(piece), "三资产分工 `{piece}` 在场");
    }

    let exit_line = source
        .lines()
        .find(|line| line.contains("工具表达不了的"))
        .expect("手改出口一句在场");
    for piece in ["手改", "archi_detail", "file:line"] {
        assert!(exit_line.contains(piece), "出口句含 `{piece}`：{exit_line}");
    }

    for tool in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_check",
        "archi_trace",
        "archi_contract",
        "archi_element",
        "archi_relation",
    ] {
        assert!(source.contains(tool), "工具面含 `{tool}`");
    }
}

// ---------------------------------------------------------------------------
// 零语法教学 / 零结构诊断词
// ---------------------------------------------------------------------------

/// 正向（本变更）：跨元素 `$ref` 的可达范围写进骨架——同 crate 兄弟 / 更深可引、
/// 跨 crate / 祖先不可、引用串经 `link` 计算。
#[test]
fn 跨元素ref规则在场() {
    let source = skeleton();
    for piece in [
        "跨元素复用类型",
        "同一 crate",
        "兄弟",
        "更深",
        "跨 crate",
        "祖先",
        "`link`",
        "MUST NOT 手拼 `../`",
    ] {
        assert!(source.contains(piece), "跨元素 `$ref` 规则含 `{piece}`");
    }
}

/// 异常（矩阵 4 面）：语法教学段全离场——零可解析 TOML 围栏、零键形示例、零字段值域
/// 行、零 `metadata = { … }` 示例（形态归写工具参数描述）。
#[test]
fn 语法教学段全离场() {
    let source = skeleton();
    assert_eq!(source.matches("```").count(), 0, "零代码围栏");
    for stale in ["[element.\"", "[[relation]]", "metadata = {", "path = ["] {
        assert!(!source.contains(stale), "零键形示例 `{stale}`");
    }
    for line in source.lines() {
        let trimmed = line.trim_start();
        for key in ["kind = ", "api = ", "entry = ", "doc = ", "summary = "] {
            assert!(!trimmed.starts_with(key), "零字段值域行（`{key}`）：{line}");
        }
        assert!(
            !trimmed.starts_with("- `kind`"),
            "零 kind 四值 bullet 教学：{line}"
        );
    }
}

/// 异常（穷举诊断词）：结构诊断词零命中（诊断只由工具 `Err` 与 drift 读数承载）。
#[test]
fn 零结构诊断可执行词() {
    let source = skeleton();
    for kind in DiagnosticKind::ALL {
        assert!(
            !source.contains(kind.as_str()),
            "诊断词 `{}` 不得下沉骨架",
            kind.as_str()
        );
    }
}

// ---------------------------------------------------------------------------
// 体量门限
// ---------------------------------------------------------------------------

/// 边界（矩阵 2 数）：骨架 9013 B ≤ 9020 B、全文 9202 B ≤ 9209 B，两值同批重冻
/// （抬锚须显式豁免并同批更新四数）。
#[test]
fn 骨架与全文双门限冻结() {
    let skeleton_bytes = lf_bytes(skeleton().trim_end());
    assert_eq!(
        skeleton_bytes, 9013,
        "骨架体量实测 9013 B（LF 归一，换面后重冻）已冻结；抬锚须显式豁免并同批\
         更新本值与全文锚"
    );
    assert!(
        skeleton_bytes <= 9020,
        "骨架体量 {skeleton_bytes} B 超过门限 9020 B"
    );

    let full_bytes = lf_bytes(&text());
    assert_eq!(
        full_bytes, 9202,
        "全文体量实测 9202 B（LF 归一，骨架 9013 + 派生段 189）已冻结；抬锚须显式豁免并同批\
         更新本值与骨架锚"
    );
    assert!(
        full_bytes <= 9209,
        "全文体量 {full_bytes} B 超过门限 9209 B"
    );
}

/// 边界（矩阵 2 形态）：`knowledge()` 以 `skeleton().trim_end()` 起手，派生段是追加；
/// 两处派生目录（模型声明目录 / 契约资产目录）逐字在场，段内零索引段。
#[test]
fn 派生段零改动() {
    let full = text();
    let head = skeleton().trim_end();
    assert!(full.starts_with(head), "全文以骨架 trim_end 起手");
    assert!(full.len() > head.len(), "派生段确为追加");

    let suffix = &full[head.len()..];
    assert!(
        suffix.contains(&format!(
            "模型目录：{}",
            foundation::layout::archi_graph_model_rel_dir()
        )),
        "模型声明目录经 layout 派生：{suffix}"
    );
    assert!(
        suffix.contains(&format!(
            "契约资产：{}/<分层目录…>/<叶段>.md",
            foundation::layout::archi_models_rel_dir()
        )),
        "契约资产目录经 layout 派生：{suffix}"
    );
    assert!(
        !suffix.contains("INDEX.toml"),
        "派生段零索引路径（索引经架构页视图，不进知识文本）"
    );
}

// ---------------------------------------------------------------------------
// 指路面
// ---------------------------------------------------------------------------

/// 修改（AC-6 / DD5）：工具面段插冷启动句——五段 needle 逐字在场、句位在
/// 「MUST NOT 手拼 TOML。」行之后；句内零目录字面量（骨架全文不含 layout 派生的模型
/// 目录与 `.dev-team`），目录方位仍只在 `knowledge()` 派生段。
#[test]
fn 知识冷启动句在场且句内零目录字面量() {
    let source = skeleton();
    for needle in [
        "**冷启动**",
        "无模型（模型声明目录为空）",
        "`archi_element(upsert, 单段 FQN, kind, file, create=true)`",
        "声明第一个元素",
        "首元素只能单段 FQN + 显式 `file`",
    ] {
        assert!(source.contains(needle), "冷启动句缺「{needle}」");
    }

    let anchor = source
        .find("MUST NOT 手拼 TOML。")
        .expect("工具面段的 `MUST NOT 手拼 TOML。` 行在案");
    let cold_start = source.find("**冷启动**").expect("冷启动句在案");
    assert!(
        cold_start > anchor,
        "冷启动句接在「MUST NOT 手拼 TOML。」之后（不抢工具面段首句）"
    );

    assert!(
        !source.contains(&foundation::layout::archi_graph_model_rel_dir()),
        "骨架全文零模型目录字面量（目录方位只在 `knowledge()` 派生段）"
    );
    assert!(
        !source.contains(".dev-team"),
        "骨架全文不含 `.dev-team` 字面量"
    );
    assert!(
        text().contains(&format!(
            "模型目录：{}",
            foundation::layout::archi_graph_model_rel_dir()
        )),
        "目录方位仍由 `knowledge()` 派生段承载"
    );
}

/// 边界：骨架出现的每个 `archi_*` 词都在 `mount::registry()` 命中（零指向不存在工具）。
#[test]
fn 指路不指向不存在工具() {
    let source = skeleton();
    let names: Vec<&str> = crate::sdk::mount::registry()
        .iter()
        .map(|mount| mount.definition.name.as_str())
        .collect();
    let mut mentioned: Vec<String> = Vec::new();
    for token in source.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
        if token.starts_with("archi_") && token.len() > "archi_".len() {
            mentioned.push(token.to_owned());
        }
    }
    mentioned.sort();
    mentioned.dedup();
    assert!(!mentioned.is_empty(), "骨架应点名若干 archi 工具");
    for tool in mentioned {
        assert!(
            names.contains(&tool.as_str()),
            "骨架点名的 `{tool}` 必须在挂载清单内（零幽灵指路）"
        );
    }
    assert!(
        names.contains(&"archi_element") && names.contains(&"archi_relation"),
        "两写工具在挂载清单内（骨架的工具面与清单同源）"
    );
}

/// 表驱动（收窄后的行集）：骨架只留不可脚本化的判断，字段形态归工具面——`api` /
/// `kind` / `path` / `composite` / `archi_resolve` / `config.json` / `file:line` /
/// `MUST NOT 手改` / 空 schema 形态 / `x-` 面封闭逐条在场；`doc` / 字段序 /
/// `orphanHierarchy` 一律离场（工具面字段清单持有）；`entry` 只作登记侧归属点名、不列三档
/// 长表。
#[test]
fn 指令表收窄且新行集可判() {
    let source = skeleton();
    for needle in [
        "`api`",
        "`kind`",
        "`path`",
        "`composite`",
        "`archi_resolve`",
        "`config.json`",
        "`file:line`",
        "MUST NOT 手改",
        "`$defs {}`",
        "`x-function`",
        "`x-constructor`",
        "`x-static`",
    ] {
        assert!(source.contains(needle), "收窄后的行集含 `{needle}`");
    }
    for retired in ["orphanHierarchy", "`doc`", "字段序"] {
        assert!(
            !source.contains(retired),
            "旧指令行离场（`{retired}` 归工具面字段清单，骨架不列）"
        );
    }
}

// ---------------------------------------------------------------------------
// 词汇三值化与两条纪律句（C11 / AC-6）
// ---------------------------------------------------------------------------

/// 正向（AC-6）：`kind` 三值 bullet 逐条在场且顺序与 `ElementKind::ALL` 相同
/// （`package` / `module` / `composite`）；`domain` 在骨架零命中。
#[test]
#[allow(non_snake_case)]
fn 知识kind三值bullet与ALL同序() {
    let judge = section("留给判断");
    let expected: Vec<&str> = ElementKind::ALL.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        expected,
        vec!["package", "module", "composite"],
        "三值清单（词表单点在 `ElementKind::ALL`）"
    );

    let bullets: Vec<&str> = judge
        .lines()
        .filter_map(|line| line.strip_prefix("- "))
        .collect();
    assert_eq!(
        bullets.len(),
        ElementKind::ALL.len(),
        "bullet 数 == 词表长度：{bullets:?}"
    );
    for (index, word) in expected.iter().enumerate() {
        let prefix = format!("`{word}`：");
        assert!(
            bullets[index].starts_with(&prefix),
            "第 {} 条 bullet 应为 `{word}`（与 `ElementKind::ALL` 同序），实际：{}",
            index + 1,
            bullets[index]
        );
    }
    assert!(
        !skeleton().contains("domain"),
        "`domain` 在骨架零命中（四值收成三值）"
    );
}

/// 正向（AC-2 / AC-6）：两条纪律句在场——`path` 是覆盖范围（MUST NOT 被当作入口）、
/// `entry` 三态（省略 / `"none"` / 单值 repo 相对路径，且 MUST 落在 `path` 覆盖范围内）；
/// 生成物纪律句仍由工具面的两格例外句承载（旧「三类 / 四类生成物」零命中）。
#[test]
fn 知识覆盖范围与入口三态纪律句在场() {
    let topology = section("拓扑与登记两层");
    for needle in ["`path` 是元素的**覆盖范围**", "MUST NOT 被当作入口"] {
        assert!(
            topology.contains(needle),
            "`path` 覆盖范围句含 `{needle}`：{topology}"
        );
    }
    for needle in [
        "`entry` 是元素的**唯一出入口**（三态）",
        "省略 = 未声明",
        "`\"none\"` = 明说无入口",
        "单值 repo 相对路径 = 有入口",
        "MUST 落在 `path` 覆盖范围内",
    ] {
        assert!(
            topology.contains(needle),
            "`entry` 三态句含 `{needle}`：{topology}"
        );
    }

    let tools = section("工具面");
    for needle in ["`archi_contract`", "生成物重生成", "MUST NOT 手改生成物"] {
        assert!(tools.contains(needle), "生成物句含 `{needle}`：{tools}");
    }
    for retired in ["三类生成物", "四类生成物"] {
        assert!(!skeleton().contains(retired), "旧口径 `{retired}` 零命中");
    }
}

/// 边界（AC-10 / C11）：`config.json` 两键句在场（`ignore` / `exclude` 同句 + `checks`
/// 必填 + 两形态）；`INDEX.toml` 与「入口三态解析链」在知识文本（骨架 + 派生段）零命中。
#[test]
fn 知识config两键且索引与入口三态链零命中() {
    let sentence = sentence_starting_with("工具表达不了的才手改");
    for needle in [
        "`config.json`",
        "`ignore` / `exclude`",
        "缺 `checks` 即非法",
        "成对检查写 `from` + `to`",
        "`reason` 必填",
    ] {
        assert!(
            sentence.contains(needle),
            "`config.json` 两键句含 `{needle}`：{sentence}"
        );
    }
    let tools = section("工具面");
    for key in ["`ignore`", "`exclude`", "`checks`"] {
        assert!(tools.contains(key), "工具面段逐键在场：{key}");
    }

    let full = text();
    for retired in ["INDEX.toml", "入口三态解析链"] {
        assert!(!full.contains(retired), "知识全文零 `{retired}`");
    }
}

// ---------------------------------------------------------------------------
// 旧立场零残留
// ---------------------------------------------------------------------------

#[test]
fn 知识面零旧立场() {
    let source = skeleton();
    for stale in stale_stances() {
        assert!(
            !source.contains(stale.as_str()),
            "知识面零旧立场句 `{stale}`"
        );
    }
    assert!(
        source.contains("写两件：`archi_element` / `archi_relation`"),
        "知识面以两写工具为写面表述"
    );
    assert!(
        source.contains("两格例外：`archi_trace`（多跳 / 子树聚合）与 `archi_contract`"),
        "两件例外工具只在「两格例外」句出现（不与读件并列）"
    );
    assert!(
        source.contains("只在登记与接触面的写权会话与 change 通用会话下发"),
        "两格例外带会话限定（不当成全相位可用）"
    );
}

/// 边界：骨架零 `<>` 占位符 / 零模板插值（占位符即「路径未派生」的形态，由
/// `build` 的 `Err` 兜底）。
#[test]
fn 骨架零尖括号占位() {
    let source = skeleton();
    for stale in ["<>", "<FQN>", "{{"] {
        assert!(!source.contains(stale), "骨架零占位形态 `{stale}`");
    }
    let error =
        crate::archi_knowledge::build("# 标题\n\n路径 <> 未派生\n").expect_err("占位符应 Err");
    assert!(error.contains("占位符"), "文案含占位符：{error}");
}

// ---------------------------------------------------------------------------
// 模块 doc 与拼装语义零回归
// ---------------------------------------------------------------------------

/// 正向（AC-12 / AC-20 ②）：模块头 doc 段落描述随动——三资产分工 / 模块文档要点 /
/// 拓扑与登记两层 / 设计顺序 / 三条不可越界 / 工具面 / 两格例外 / 留给判断 + 派生路径段
/// 逐段在场，「六段」与「第三个写工具」旧表述零命中。
#[test]
fn 头注释段落随动() {
    let source = include_str!("archi_knowledge.rs");
    for piece in [
        "三资产分工",
        "模块文档要点",
        "拓扑与登记两层",
        "设计顺序",
        "三条不可越界",
        "工具面",
        "两格例外",
        "留给判断",
        "派生路径段",
    ] {
        assert!(source.contains(piece), "模块 doc 含 `{piece}`");
    }
    assert!(!source.contains("六段"), "旧「六段」表述零命中");
    assert!(
        !source.contains("第三个写工具"),
        "旧「第三个写工具」表述零命中（改口为两格例外）"
    );
    assert!(
        source.contains("include_str!(\"archi-knowledge.md\")"),
        "骨架经 `include_str!` 内嵌（编译期静态资产）"
    );
    assert!(
        source.contains("尽力增强、不炸 run"),
        "降级纪律一条在案（降级语义不变）"
    );
}

/// 异常（既有维持）：`build` 对空白骨架 `Err`（文案「知识骨架为空」）、`knowledge()`
/// 不降级、真实骨架零 `<` 之外的占位形态。
#[test]
fn 拼装与降级语义不变() {
    for skeleton in ["", "   \n\t\n"] {
        let error = crate::archi_knowledge::build(skeleton).expect_err("空骨架应 Err");
        assert!(error.contains("知识骨架为空"), "文案含成因：{error}");
    }
    assert!(
        crate::archi_knowledge::knowledge().is_some(),
        "真实骨架不降级"
    );
    assert!(
        text().contains("模型目录：") && text().contains("契约资产："),
        "全文恒含派生两段"
    );
}

/// 边界（既有维持）：拼装前缀不变——以骨架 `trim_end` 为前缀、派生段为纯追加
/// （`full.len() > head.len()`），且骨架首尾分别以标题起、以留白结束。
#[test]
fn 拼装前缀不变() {
    let full = text();
    let head = skeleton().trim_end();
    assert_eq!(&full[..head.len()], head, "前缀逐字等于骨架 trim_end");
    assert!(full.len() > head.len(), "派生段为追加");
    assert!(
        skeleton().trim_start().starts_with("# 架构模型须知"),
        "骨架以标题起手"
    );
    assert!(
        !skeleton().trim_end().ends_with(char::is_whitespace),
        "骨架尾部无残留空白"
    );
}

/// 异常（立场换面）：旧立场三句零命中（「契约 md 是唯一真相」/「四类生成物」/
/// 「api-* fence」），新立场「schema 是唯一凭据」在场——真相持有者换面而纪律不变。
#[test]
fn 立场换面() {
    let source = skeleton();
    for stale in [
        ["契约 md 是", "唯一真相"].concat(),
        ["四类", "生成物"].concat(),
        ["api-", "* fence"].concat(),
    ] {
        assert!(
            !source.contains(stale.as_str()),
            "知识面零旧立场句 `{stale}`"
        );
    }
    assert!(
        source.contains("schema（唯一凭据）"),
        "新立场「schema 是唯一凭据」在场"
    );
    assert!(source.contains("md 答理由"), "文档侧表述为「答理由」");
}

// ---------------------------------------------------------------------------
// 「三条不可越界」② 的 `x-` 面五项逐名（AC-10）
// ---------------------------------------------------------------------------

/// 骨架内「`x-` 面封闭为 …」那一行（五项枚举的唯一落点）。
fn x_surface_line() -> &'static str {
    skeleton()
        .lines()
        .find(|line| line.contains("`x-` 面封闭为"))
        .expect("骨架应含 `x-` 面封闭的那一行")
}

/// 正向（AC-10）：五项逐名在场（带反引号原样）、按「 / 」逐个连接；三条不可越界各至少
/// 一处；「空 schema」/「不要编造导出」/「历史 fence 读面不读、MUST NOT 新增」在案。
#[test]
fn 五项逐名在场() {
    let line = x_surface_line();
    let ordered = "`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`";
    assert!(line.contains(ordered), "五项按名逐个连接：{line}");

    let source = skeleton();
    for needle in [
        "文档不列接口",
        "不写契约语法",
        "schema 不写理由",
        "TOML 不造空元素",
        "空 schema",
        "不要编造导出",
        "历史 fence 读面不读、MUST NOT 新增",
    ] {
        assert!(source.contains(needle), "骨架含 `{needle}`");
    }
}

/// 边界（枚举形态）：五项零缩写 / 零「等」/ 零「见 spec」类指路；不带反引号的裸词不计入
/// （needle 带反引号原样）；`x-` 面以外零新协议词。
#[test]
fn 五项枚举形态可判() {
    let line = x_surface_line();
    assert!(line.contains("封闭为"), "枚举以「封闭为」起手：{line}");
    for forbidden in ["见 spec", "等", "…", "etc"] {
        assert!(
            !line.contains(forbidden),
            "枚举零指路 `{forbidden}`：{line}"
        );
    }
    for name in [
        "x-function",
        "x-class",
        "x-common",
        "x-constructor",
        "x-static",
    ] {
        assert!(
            line.contains(&format!("`{name}`")),
            "带反引号原样（裸词不计入）：缺 `{name}`"
        );
    }
    assert_eq!(
        line.matches(" / ").count(),
        4,
        "五项之间恰四个分隔符：{line}"
    );

    let source = skeleton();
    for stray in ["x-interface", "x-nominal", "x-singleSource"] {
        assert!(!source.contains(stray), "`x-` 面以外零新协议词 `{stray}`");
    }
}

/// 边界（增量口径）：全文增量 == 骨架增量——派生段体量固定（189 B），内容变更全在骨架；
/// 全文以骨架 `trim_end()` 起手、派生段为零追加。
#[test]
fn 增量全在骨架() {
    let full = text();
    let head = skeleton().trim_end();
    assert!(full.starts_with(head), "全文以骨架 `trim_end` 起手");

    let suffix = &full[head.len()..];
    let suffix_bytes = lf_bytes(suffix);
    assert_eq!(
        suffix_bytes, 189,
        "派生段体量 189 B 已冻结（两条 layout 目录 + 固定文案）；骨架的任何增量都使全文等量增长"
    );
    assert_eq!(
        lf_bytes(&full) - lf_bytes(head),
        189,
        "全文增量 == 骨架增量（增量全在骨架）"
    );
}

/// 异常（判据面事实不进骨架）：零「构造通路」/「object 等同 JSON 对象」类表述、零
/// `<>` 占位符、零示例围栏 / 零 `[element.` 前缀。
#[test]
fn 判据面事实不进骨架() {
    let source = skeleton();
    for forbidden in ["构造通路", "object 等同 JSON 对象"] {
        assert!(
            !source.contains(forbidden),
            "判据面事实不进骨架 `{forbidden}`"
        );
    }
    assert_eq!(source.matches("```").count(), 0, "零示例围栏");
    assert!(!source.contains("[element."), "零 `[element.` 前缀");
    assert!(!source.contains("<>"), "零占位符形态");
}

/// 回归（体量与文案随动）：测试模块头写「骨架 ≤ 9020 B / 全文 ≤ 9209 B」，测试 doc 写
/// 「抬锚须显式豁免并同批更新四数」；两处 `assert_eq!` 失败文案写死重冻后的实测值（9013 /
/// 9202）；退役阈值与旧实测值零残留（产品模块零旧门限）。
#[test]
fn 体量门限文案随动() {
    let tests = include_str!("archi_knowledge_test.rs");
    assert!(
        tests.contains("≤ 9020 B") && tests.contains("≤ 9209 B"),
        "测试模块头写新门限"
    );
    assert!(
        tests.contains("抬锚须显式豁免并同批更新四数"),
        "测试 doc 写抬锚纪律"
    );
    assert!(
        tests.contains("9013") && tests.contains("9202"),
        "两条 assert_eq! 失败文案写死重冻后的实测值"
    );

    let retired = [
        ["≤ ", "1800 B"].concat(),
        ["1", "777"].concat(),
        ["19", "66"].concat(),
        ["1", "808"].concat(),
        ["1", "997"].concat(),
        ["59", "87"].concat(),
        ["61", "87"].concat(),
        ["59", "80"].concat(),
        ["61", "69"].concat(),
        ["7", "190"].concat(),
        ["7", "379"].concat(),
    ];
    for phrase in retired {
        assert!(
            !tests.contains(&phrase),
            "退役阈值 / 旧实测值零残留：`{phrase}`"
        );
    }
    let product = include_str!("archi_knowledge.rs");
    for phrase in [
        ["1800", " B"].concat(),
        ["2000", " B"].concat(),
        ["28", "81"].concat(),
        ["30", "81"].concat(),
    ] {
        assert!(!product.contains(&phrase), "产品模块零旧门限：`{phrase}`");
    }
}

// ---------------------------------------------------------------------------
// 本变更：生成物指路换句（`archi_contract` 取代死指代）
// ---------------------------------------------------------------------------

/// 正向（AC-20 ②）：骨架含生成物重生成句与「MUST NOT 手改生成物」；该句落在「两格例外」
/// 句内（与 `archi_trace` 同句、带会话限定），零与读件并列。
#[test]
fn 生成物指路换句在场且位次不变() {
    let source = skeleton();
    assert!(
        source.contains("生成物重生成"),
        "换指后的新串在场：{source}"
    );
    assert!(
        source.contains("MUST NOT 手改生成物"),
        "手改禁令同句在场：{source}"
    );

    let sentence = sentences()
        .into_iter()
        .find(|sentence| sentence.contains("生成物重生成"))
        .unwrap_or_else(|| panic!("生成物句未落在任何句子：{source}"));
    assert!(
        sentence.contains("两格例外")
            && sentence.contains("登记与接触面的写权会话与 change 通用会话"),
        "与「两格例外」同句且带会话限定：{sentence}"
    );
    assert!(
        !sentence.contains("全相位读四件"),
        "不与读四件并列（例外工具不混进全相位可用面）：{sentence}"
    );

    let read_at = source.find("全相位读四件：").expect("读件句在案");
    let exception_at = source.find("生成物重生成").expect("生成物句在案");
    assert!(
        read_at < exception_at,
        "位次不变：先给全相位可用的读件面，再给两格例外"
    );
}

/// 边界：旧串零残留——needle「生成物过期用既有命令重生成」与「既有命令」零命中；换指的
/// `archi_contract` 是 `mount::registry()` 在册名（指路不指向不存在工具）。
#[test]
fn 生成物指路旧串零残留且在册() {
    let source = skeleton();
    let stale = ["生成物过期用", "既有命令", "重生成、MUST NOT 手改；"].join("");
    assert!(!source.contains(&stale), "旧整串零命中：`{stale}`");
    assert!(!source.contains("既有命令"), "旧死指代「既有命令」零命中");

    assert!(
        crate::sdk::mount::registry()
            .iter()
            .any(|mount| mount.definition.name == "archi_contract"),
        "换指的目标名在册（指路不指向不存在工具）"
    );
}

/// 异常（反向）：骨架零「本仓的生成命令」死指代、零路径模板；`.schema.json` 仍被写作手写
/// 真相（换句不得把契约说成生成物）。
#[test]
fn 生成物指路零死指代且契约不被说成生成物() {
    let source = skeleton();
    for stale in ["本仓的生成命令", "本仓", "生成命令"] {
        assert!(!source.contains(stale), "骨架零死指代 `{stale}`：{source}");
    }
    for template in [".dev-team", "architecture/models", "<>"] {
        assert!(
            !source.contains(template),
            "骨架零路径模板 `{template}`（路径由派生段追加）"
        );
    }
    for sentence in source
        .split(['。', '\n'])
        .filter(|sentence| sentence.contains(".schema.json"))
    {
        assert!(
            ["唯一凭据", "write", "edit", "手写"]
                .iter()
                .any(|piece| sentence.contains(piece)),
            "`.schema.json` 所在句须写其手写来源：{sentence}"
        );
        assert!(
            !sentence.contains("生成物"),
            "`.schema.json` 不得被说成生成物：{sentence}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本次：知识文本扩写（`mutates` + 内部定义），门限随实测同步（余量 16 B）
// ---------------------------------------------------------------------------

/// 正向：骨架字节数按 LF 归一后 `<= 9020`、全文 `<= 9209`；两处**精确断言**按实测值重冻
/// （门限随实测同步）：实测 9013 / 9202（派生段恒 189 B；门限留 16 B 余量）。
#[test]
fn 体量冻结重冻实测值与门限一致() {
    let skeleton_bytes = lf_bytes(skeleton().trim_end());
    let full_bytes = lf_bytes(&text());
    assert_eq!(skeleton_bytes, 9013, "骨架实测值重冻为 9013 B");
    assert_eq!(full_bytes, 9202, "全文实测值重冻为 9202 B");
    assert_eq!(
        full_bytes - skeleton_bytes,
        189,
        "增量全在骨架之外（派生段体量固定 189 B）"
    );
    assert!(skeleton_bytes <= 9020, "骨架在重冻门限内");
    assert!(full_bytes <= 9209, "全文在重冻门限内");
}

/// 边界：派生段仍为追加（`full[..head.len()] == head.trim_end()` 且 `full.len() > head.len()`）；
/// CRLF 检出不得改变冻结值（`lf_bytes` 归一）。
#[test]
fn 体量冻结派生段追加且行尾归一() {
    let full = text();
    let head = skeleton().trim_end();
    assert!(full.starts_with(head), "全文以骨架 trim_end 起手");
    assert!(full.len() > head.len(), "派生段确为追加");
    assert_eq!(lf_bytes(&full), 9202, "全文按 LF 归一的体量与冻结值一致");

    // CRLF 检出等价：同一文本的 CRLF 形态归一后与 LF 形态同值
    let crlf = skeleton().replace('\n', "\r\n");
    assert_eq!(
        lf_bytes(&crlf),
        lf_bytes(skeleton()),
        "CRLF 检出不得改变冻结值"
    );
}

/// 异常：超限时断言文案如实报「超过门限 9020 B / 9209 B」（重冻失败即红，不静默放宽）；零
/// 其它字节改动的可观测面：小节标题与三资产分工三句逐字仍在。
#[test]
fn 体量冻结超限文案如实且结构未动() {
    let tests = include_str!("archi_knowledge_test.rs");
    assert!(
        tests.contains("超过门限 9020 B") && tests.contains("超过门限 9209 B"),
        "超限断言文案如实报门限值"
    );
    assert!(
        tests.contains("骨架体量实测 9013 B") && tests.contains("全文体量实测 9202 B"),
        "重冻实测值写进失败文案"
    );

    let source = skeleton();
    for heading in [
        "# 架构模型须知",
        "## 三资产分工",
        "## 模块文档要点",
        "## 设计顺序",
        "## 三条不可越界",
        "## 工具面",
        "## 留给判断",
    ] {
        assert!(source.contains(heading), "小节标题仍在：`{heading}`");
    }
    for piece in ["TOML 答拓扑", "schema（唯一凭据）答接触面", "md 答理由"] {
        assert!(source.contains(piece), "三资产分工句仍在：`{piece}`");
    }
}

// ---------------------------------------------------------------------------
// 本变更：`archi_knowledge.rs` 模块头措辞随动（三写工具口径 + 门限只在测试侧）
// ---------------------------------------------------------------------------

/// 模块头正文（`//!` 段）：去 `//!` 前缀与行首尾空白后逐行拼接——中文散文在源码里按
/// 显示宽度折行，「只写三类生成物」一类短语会被行尾切断，故判据落在**去前缀后的连续
/// 正文**上，而不是原始行。
fn module_head(source: &str) -> String {
    source
        .lines()
        .take_while(|line| line.trim_start().starts_with("//!"))
        .map(|line| line.trim_start().trim_start_matches("//!").trim())
        .collect::<Vec<_>>()
        .join("")
}

/// `SKELETON` 常量上方的 `///` doc 块（段清单的落点）：去 `///` 前缀后逐行拼接——中文散
/// 文在源码里按显示宽度折行，段名可能被行尾切断，故判据落在去前缀后的连续正文上。
fn skeleton_doc(source: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        match trimmed.strip_prefix("///") {
            Some(rest) => lines.push(rest.trim()),
            None if lines.is_empty() || trimmed.is_empty() => continue,
            None => break,
        }
    }
    lines.join("")
}

/// 异常（AC-12 / AC-20 ②）：**模块 doc 面改口**——模块头（`//!` 段）含「两格例外」措辞与
/// 「写两件」（模型写面）口径，`archi_contract` 仍被点名为生成物写工具，但旧句「第三个写
/// 工具」零命中；`SKELETON` 的 `///` doc 段清单与骨架实际段名逐项对拍（零漏列）。
#[test]
fn 模块doc面改口且段清单与骨架一致() {
    let source = include_str!("archi_knowledge.rs");
    let head = module_head(source);
    assert!(!head.is_empty(), "模块头（`//!` 段）在案：{source}");
    for piece in [
        "写两件",
        "两格例外",
        "archi_contract",
        "登记与接触面的写权会话",
    ] {
        assert!(head.contains(piece), "模块头含 `{piece}`：{head}");
    }
    for retired in [
        "第三个写工具",
        "工具面共三写",
        "只写三类生成物",
        "不占写面名单",
    ] {
        assert!(
            !head.contains(retired),
            "旧三写口径零命中 `{retired}`：{head}"
        );
    }

    // 段清单在 `SKELETON` 的 `///` doc 块（`//!` 模块头不含段名），与骨架实际段名逐项对拍
    let doc = skeleton_doc(source);
    assert!(!doc.is_empty(), "`SKELETON` 的 `///` doc 块在案：{source}");
    let headings: Vec<String> = skeleton()
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .map(|heading| {
            heading
                .split('（')
                .next()
                .unwrap_or(heading)
                .trim()
                .to_owned()
        })
        .collect();
    assert_eq!(headings.len(), 8, "骨架八段：{headings:?}");
    for heading in &headings {
        assert!(
            doc.contains(heading.as_str()),
            "`SKELETON` 的 doc 段清单漏列 `{heading}`：{doc}"
        );
    }
}

/// 边界（D-16）：该文件内零数字门限（门限只冻结在测试侧）——`9020` / `9209` 与旧门限
/// 字面在本文件零命中。
#[test]
fn 模块头零数字门限() {
    let source = include_str!("archi_knowledge.rs");
    for threshold in [
        ["28", "81"].concat(),
        ["30", "81"].concat(),
        ["18", "00 B"].concat(),
        ["20", "00 B"].concat(),
    ] {
        assert!(
            !source.contains(&threshold),
            "产品模块零数字门限 `{threshold}`（门限只冻结在测试侧）"
        );
    }
}

/// 异常（反向）：知识「指路不指向不存在工具」的机制句仍表述为可核对形态（工具面归工具
/// 定义、路径归代码派生），零新增能力宣称；`knowledge()` 零 `std::fs` / 零环境变量读取。
#[test]
fn 模块头机制句未被改写为承诺() {
    let source = include_str!("archi_knowledge.rs");
    for mechanism in ["从代码派生", "尽力增强、不炸 run", "字段形态"] {
        assert!(source.contains(mechanism), "机制句仍在：`{mechanism}`");
    }
    for claim in ["自动生成", "保证一致", "永不漂移"] {
        assert!(
            !source.contains(claim),
            "零新增能力宣称 `{claim}`：{source}"
        );
    }
    assert!(
        !source.contains("std::fs"),
        "拼装面零文件 IO（`include_str!` 是编译期内嵌）"
    );
    assert!(!source.contains("std::env"), "拼装面零环境变量读取");
}

// ---------------------------------------------------------------------------
// 本变更：拓扑 / 登记两层与「能否读出」判据（AC-12）
// ---------------------------------------------------------------------------

/// 正向（AC-12）：新增「拓扑 / 登记」分层段——小节标题在场；判据句「该字段的值能不能从
/// 代码或磁盘事实里读出来」在场，两类归属各自点名（拓扑 ← 人的决策 / 登记 ← 代码与磁盘
/// 事实），并给出能 / 不能两侧的落点。
#[test]
fn 拓扑与登记两层段与可读出判据() {
    let source = skeleton();
    assert!(
        source.contains("## 拓扑与登记两层"),
        "分层段标题在场（拓扑与登记是两层，不是一层里的两种字段）"
    );
    let paragraph = source
        .lines()
        .find(|line| line.contains("该字段的值能不能从代码或磁盘事实里读出来"))
        .unwrap_or_else(|| panic!("可读出判据句应在位：{source}"));
    for piece in [
        "拓扑（人的决策）",
        "登记簿（代码与磁盘事实）",
        "能 ⇒ 登记",
        "不能 ⇒ 拓扑",
    ] {
        assert!(
            paragraph.contains(piece),
            "判据段缺「{piece}」：{paragraph}"
        );
    }
    // 分层不改「设计顺序」的跨相位表述（先拓扑 → 再接触面 → 最后理由）
    assert!(
        source.contains("跨相位：先拓扑 → 再接触面 → 最后理由"),
        "设计顺序段仍是跨相位表述"
    );
}

// ---------------------------------------------------------------------------
// 本变更：判据知识禁令（档位 / 四原则 / 相位名不进骨架）
// ---------------------------------------------------------------------------

/// 骨架内不得出现的四原则表述（判据面四条的模块文档措辞；档位进 `Backend.Core.Archi.md`
/// 与 `drift/report.rs`，不进知识文本）。
fn principle_phrases() -> Vec<String> {
    vec![
        ["结构 / 自相矛盾", "恒拦"].concat(),
        ["自相", "矛盾"].concat(),
        ["有实现", "无声明"].concat(),
        ["声明有、", "实现无"].concat(),
        ["声明有、", "资产无"].concat(),
        ["元素有代码", "时拦"].concat(),
        ["恒只作", "提示"].concat(),
        ["档位", "由类别与元素事实派生"].concat(),
    ]
}

/// 异常（test-design:784）：骨架只留「怎么想」，档位与相位名各有其家——四原则清单零命中、
/// 零「元素有代码 ⇒ error」一类档位判据、零相位名；三条既有禁令（零值域行 / 零字段形态 /
/// 零诊断词表）同批保留。
#[test]
fn 判据知识禁令() {
    let source = skeleton();

    for phrase in principle_phrases() {
        assert!(
            !source.contains(phrase.as_str()),
            "四原则 / 档位判据不得下沉骨架：`{phrase}` 零命中"
        );
    }

    // 档位词汇与两条既有禁令的对象（`error` / `warn` 是判据读数，不是知识）
    for tier_word in [
        "error",
        "warn",
        "severity",
        "tier",
        "P1",
        "P2",
        "P3",
        "P4",
        "观察项",
    ] {
        assert!(
            !source.contains(tier_word),
            "档位 / 观察项词汇零命中：`{tier_word}`"
        );
    }

    // 相位名：骨架讲跨相位的思考顺序，但不点名任何相位（相位责任归角色 prompt）
    for phase in [
        "initialize",
        "implement",
        "proposal",
        "dev-design",
        "code-analyze",
        "test-design",
        "test-gen",
        "test-execution",
        "code-review",
        "acceptance",
        "archive",
    ] {
        assert!(
            !source.contains(phase),
            "相位名零命中（相位责任归角色 prompt）：`{phase}`"
        );
    }

    // 既有三条禁令同批保留：零字段值域行
    for line in source.lines() {
        let trimmed = line.trim_start();
        for key in [
            "kind = ",
            "api = ",
            "entry = ",
            "path = ",
            "doc = ",
            "summary = ",
            "metadata = ",
        ] {
            assert!(!trimmed.starts_with(key), "零字段值域行（`{key}`）：{line}");
        }
    }
    // 零示例围栏 / 零键形示例
    assert_eq!(source.matches("```").count(), 0, "零示例围栏");
    for shape in ["[element.\"", "[[relation]]", "x-function\":", "\"$defs\":"] {
        assert!(!source.contains(shape), "零字段形态 `{shape}`");
    }
    // 零结构诊断词表（诊断只由工具 `Err` 与漂移读数承载）
    for kind in DiagnosticKind::ALL {
        assert!(
            !source.contains(kind.as_str()),
            "诊断词 `{}` 不得下沉骨架",
            kind.as_str()
        );
    }
}

// ---------------------------------------------------------------------------
// AC-20 ②：工具面按可用面分层与自我定位句
// ---------------------------------------------------------------------------

/// 正向（AC-20 ②）：工具面按可用面分层——读四件逐名（`archi_search` / `archi_detail` /
/// `archi_resolve` / `archi_check`）+ 写两件（`archi_element` / `archi_relation`）+
/// 两格例外（`archi_trace` / `archi_contract`）；**「读五件」零命中**（旧并列形态的反向
/// 断言），且例外工具与读件不同句（`全相位读四件：` 句零例外工具、`两格例外：` 句带会话
/// 限定——骨架无空行，判据落在句界而非段落）。
#[test]
fn 工具面按可用面分层且零读五件() {
    let source = skeleton();
    for tool in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_check",
    ] {
        assert!(source.contains(tool), "读四件含 `{tool}`");
    }
    for tool in ["archi_element", "archi_relation"] {
        assert!(source.contains(tool), "写两件含 `{tool}`");
    }
    assert!(
        source.contains("全相位读四件"),
        "读面以「全相位」限定（四件是唯一全相位可用的读面）：{source}"
    );
    assert!(
        !source.contains("读五件"),
        "旧「读五件」并列形态零命中（例外工具不再是读件）：{source}"
    );

    // 读件句恰四名、零例外工具（例外工具不混进全相位可用面）
    let read_sentence = sentence_starting_with("全相位读四件：");
    for tool in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_check",
    ] {
        assert!(
            read_sentence.contains(tool),
            "读件句含 `{tool}`：{read_sentence}"
        );
    }
    let read_part = read_sentence
        .split("写两件：")
        .next()
        .expect("读件句应含「写两件：」分段");
    assert_eq!(
        read_part.matches("archi_").count(),
        4,
        "读面恰四名（零第五件混入）：{read_part}"
    );
    for exception in ["archi_trace", "archi_contract"] {
        assert!(
            !read_sentence.contains(exception),
            "读件句零例外工具 `{exception}`：{read_sentence}"
        );
    }

    // 两格例外句：两工具 + 会话限定同句
    let exception_sentence = sentence_starting_with("两格例外：");
    for tool in ["archi_trace", "archi_contract"] {
        assert!(
            exception_sentence.contains(tool),
            "例外句含 `{tool}`：{exception_sentence}"
        );
    }
    assert_eq!(
        exception_sentence.matches("archi_").count(),
        2,
        "例外句恰两格：{exception_sentence}"
    );
    assert!(
        exception_sentence.contains("登记与接触面的写权会话与 change 通用会话"),
        "例外句带会话限定：{exception_sentence}"
    );

    // `archi_trace` / `archi_contract` 只落在探索顺序句与两格例外句（`contract` 另有生成物句）
    for exception in ["archi_trace", "archi_contract"] {
        let exception_sentences: Vec<&str> = sentences()
            .into_iter()
            .filter(|sentence| sentence.contains(exception))
            .collect();
        assert!(
            (2..=3).contains(&exception_sentences.len()),
            "`{exception}` 落在探索顺序句 / 两格例外句（`contract` 另有生成物句）：{exception_sentences:?}"
        );
        assert!(
            exception_sentences
                .iter()
                .any(|sentence| sentence.starts_with("两格例外：")),
            "其中一句即两格例外句：{exception_sentences:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 探索顺序：五问逐条在场，且按「坐标 → 定位 → 拓扑 → 判定 → 契约」排列
// ---------------------------------------------------------------------------

/// 五问 ↔ 工具名的映射（左 = 问句关键词，右 = 该问句唯一指路的工具）。
const EXPLORE_ORDER: [(&str, &str); 5] = [
    ("文件 / 目录", "archi_resolve"),
    ("已知模块", "archi_detail"),
    ("追依赖 / 影响面", "archi_trace"),
    ("哪里违反判据", "archi_check"),
    ("契约产物", "archi_contract"),
];

/// 边界：`**探索顺序**` 句内五问逐条在场且有序——文件 / 目录 → `resolve`、已知模块 →
/// `detail`、追依赖 / 影响 → `trace`、哪里违反判据 → `check`、契约产物 → `contract`；
/// 每问恰指一个工具（分段内零第二个 `archi_` 名），顺序即分号分段的顺序。
#[test]
fn 探索顺序五问逐条在场且有序() {
    let explore = sentence_starting_with("**探索顺序**");
    let (_, body) = explore
        .split_once('：')
        .unwrap_or_else(|| panic!("探索顺序句应以冒号领起五问：{explore}"));
    let steps: Vec<&str> = body
        .split('；')
        .map(str::trim)
        .filter(|step| !step.is_empty())
        .collect();
    assert_eq!(
        steps.len(),
        EXPLORE_ORDER.len(),
        "探索顺序恰五问（分号分段）：{steps:?}"
    );
    for (step, (question, tool)) in steps.iter().zip(EXPLORE_ORDER) {
        assert!(step.contains(question), "问句「{question}」在场：{step}");
        let arrow = format!("→ `{tool}`");
        assert!(
            step.contains(&arrow),
            "问句「{question}」应以 `{arrow}` 指路：{step}"
        );
        assert_eq!(
            step.matches("archi_").count(),
            1,
            "每问恰指一个工具（零并列）：{step}"
        );
    }
}

/// 边界（AC-20 ②）：自我定位句在场（「本会话未下发者即不属本相位，MUST NOT 调用」）；
/// 骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`（档位与挂载相位归代码与 spec）。
#[test]
fn 自我定位句在场且禁用词零命中() {
    let source = skeleton();
    assert!(
        source.contains("本会话未下发者即不属本相位，MUST NOT 调用"),
        "自我定位句逐字在场：{source}"
    );
    for forbidden in [
        "initialize",
        "dev-design",
        "code-analyze",
        "implement",
        "test-design",
        "code-review",
        "acceptance",
        "ArchiCheck",
        "enabled",
        "observations",
    ] {
        assert!(
            !source.contains(forbidden),
            "骨架零相位名 / 步名 / 旧档位词 `{forbidden}`"
        );
    }
}

/// 边界：设计顺序段为**跨相位**表述（先拓扑 → 再接触面 → 最后理由），零单相位三步旧句
/// 残留（`Phase` / `步骤` 一类单相位措辞与相位名同批离场）。
#[test]
fn 设计顺序跨相位且零单相位三步() {
    let source = skeleton();
    let section = source
        .split("## 设计顺序")
        .nth(1)
        .and_then(|rest| rest.split("## ").next())
        .expect("设计顺序段应在案");
    assert!(section.contains("跨相位"), "段首点明跨相位：{section}");
    assert!(
        section.contains("先拓扑") && section.contains("再接触面") && section.contains("最后理由"),
        "三步方向逐字在案：{section}"
    );
    for stale in ["Phase", "步骤 1", "第一步：", "本相位三步"] {
        assert!(
            !section.contains(stale),
            "零单相位旧句 `{stale}`：{section}"
        );
    }
}

// ---------------------------------------------------------------------------
// 骨架 ↔ `FixScope` 的可指对应（AC-7：新增 scope 未补映射即红）
// ---------------------------------------------------------------------------

use archi::drift::report::{FixScope, FixTarget};

/// 七字段族的可指认映射：骨架串 ↔ 处置对象（两张清单的连线单点）。
const FIELD_FAMILIES: [(&str, FixScope); 7] = [
    ("元素", FixScope::ElementExists),
    ("`kind`", FixScope::Kind),
    ("层级", FixScope::Hierarchy),
    ("关系方向", FixScope::Relation),
    ("`path`", FixScope::Path),
    ("`entry`", FixScope::Entry),
    ("关系上选用的名字", FixScope::RelationApis),
];

/// 骨架里 `## <标题>` 段的正文切片（到下一个 `## ` 或文末）。
fn section(title: &str) -> &'static str {
    let header = format!("## {title}\n");
    let start = SKELETON
        .find(header.as_str())
        .unwrap_or_else(|| panic!("骨架缺段 `{title}`"));
    let rest = &SKELETON[start + header.len()..];
    let end = rest.find("\n## ").map_or(rest.len(), |index| index);
    &rest[..end]
}

/// 正向（AC-7 七族）：七个字段族的骨架串与 `FixScope` 名字集逐对可指；映射值两两不等（七
/// 个族不共用一个 scope）。
#[test]
fn 七字段族与处置对象逐对可指认() {
    let topology = section("拓扑与登记两层");
    for (phrase, scope) in FIELD_FAMILIES {
        assert!(
            topology.contains(phrase),
            "「拓扑与登记两层」段应点名字段族 {phrase}（{}）：{topology}",
            scope.as_str()
        );
    }
    let mapped: Vec<&str> = FIELD_FAMILIES
        .iter()
        .map(|(_, scope)| scope.as_str())
        .collect();
    let mut sorted = mapped.clone();
    sorted.sort_unstable();
    let mut deduped = sorted.clone();
    deduped.dedup();
    assert_eq!(
        deduped, sorted,
        "七族逐对一一对应（无两族共用 scope）：{mapped:?}"
    );

    // 字面同名的四个字段位（`kind` / `path` / `entry` / `relationApis` 的名字半边）在段内
    // 逐字在场——审阅者无需查表即可指认
    for literal in ["`kind`", "`path`", "`entry`"] {
        assert!(topology.contains(literal), "段内逐字在场：{literal}");
    }
    assert!(
        FIELD_FAMILIES
            .iter()
            .all(|(_, scope)| scope.layer() == FixTarget::Topology
                || scope.layer() == FixTarget::Registry),
        "七族的落点层都派生自 `layer()`（两层而非相位）"
    );
}

/// 正常（AC-7 三资产）：`Schema` ↔「schema（唯一凭据）」、`Doc` ↔「md 答理由」在「三资产
/// 分工」段内可指认；四拓扑值词在该段零出现（资产不进拓扑列）。
#[test]
fn 三资产分工与处置对象可指认() {
    let assets = section("三资产分工");
    assert!(
        assets.contains("schema（唯一凭据）"),
        "`Schema` 的骨架串在案：{assets}"
    );
    assert!(assets.contains("md 答理由"), "`Doc` 的骨架串在案：{assets}");
    assert_eq!(FixScope::Schema.as_str(), "schema", "`Schema` 词面");
    assert_eq!(FixScope::Doc.as_str(), "doc", "`Doc` 词面");
    for topology_scope in [
        FixScope::ElementExists,
        FixScope::Kind,
        FixScope::Hierarchy,
        FixScope::Relation,
    ] {
        assert!(
            !assets.contains(topology_scope.as_str()),
            "资产段零拓扑列词：{}",
            topology_scope.as_str()
        );
    }
}

/// 异常（AC-7 零判据三字段）：`desc` / `summary` / `metadata` 在 `FixScope::ALL` 的 `as_str`
/// 集合零命中（含大小写变体）；三者仍留在「拓扑与登记两层」段（零判据对象但不改写骨架）。
#[test]
fn 零判据三字段不入处置对象() {
    let words: Vec<&str> = FixScope::ALL.iter().map(|scope| scope.as_str()).collect();
    for field in ["desc", "summary", "metadata"] {
        for word in &words {
            assert_ne!(
                word.to_lowercase(),
                field,
                "自由文本字段 {field} MUST NOT 成为处置对象"
            );
        }
        assert!(
            section("拓扑与登记两层").contains(field),
            "三字段仍在骨架的拓扑列：{field}"
        );
    }
}

/// 正常（AC-7 闭包）：`FixScope::ALL` 每值都可在两段内指认——七族映射 ∪ 两份资产 == 全集；
/// 缺一项即红并列出缺失清单（「新增 scope 未补映射即红」）。
#[test]
fn 处置对象闭包九值可指认() {
    let mut mapped = Vec::new();
    for (_, scope) in FIELD_FAMILIES {
        mapped.push(scope);
    }
    mapped.push(FixScope::Schema);
    mapped.push(FixScope::Doc);

    let mut missing: Vec<&str> = FixScope::ALL
        .iter()
        .copied()
        .filter(|scope| !mapped.contains(scope))
        .map(|scope| scope.as_str())
        .collect();
    missing.sort_unstable();
    assert!(
        missing.is_empty(),
        "`FixScope::ALL` 的每值都需在骨架里可指认，缺失：{missing:?}"
    );
    assert_eq!(
        mapped.len(),
        FixScope::ALL.len(),
        "映射表与 `ALL` 同长（9 = 7 + 2）"
    );

    // 层级词（`topology` / `registry`）不是可指认命中：骨架说的是两层，不是枚举值
    let skeleton = skeleton();
    for layer_word in ["topology", "registry"] {
        assert!(
            !skeleton.contains(layer_word),
            "层级词不作为可指认命中：{layer_word}"
        );
    }
}

// ---------------------------------------------------------------------------
// op reexport 形态句与生成形态句（DD12 / AC-7）
// ---------------------------------------------------------------------------

/// 正向（AC-7 / DD12）：骨架补 op reexport 形态句与跨元素复用类型生成形态句——两句的
/// 必需串逐个在场，且位于「三资产分工」段（第 14 行）同段续写、不新增段。
#[test]
fn 骨架含op_reexport与生成形态两句() {
    let skeleton = skeleton();
    for needle in [
        "`properties.<别名>`",
        "`$ref` 指向同 crate 子元素 schema 的 op",
        "`<相对前缀><叶段>.schema.json#/properties/<op>`",
        "子留 `validate`、父出 `ask_validate`",
        "pub type AskValidate = crate::ask::Validate;",
        "pub use ask::validate as ask_validate;",
        "export type { Validate as AskValidate } from '<specifier>';",
    ] {
        assert!(skeleton.contains(needle), "知识骨架含必需串 `{needle}`");
    }

    // 两句同段落续写（不新增段）：在「三资产分工」段第 14 行同段
    let paragraph = skeleton
        .lines()
        .nth(13)
        .expect("骨架至少 14 行（第 14 行是跨元素 `$ref` 段）");
    for needle in [
        "跨元素复用类型写 `$ref`",
        "op reexport 形态：",
        "跨元素复用类型的生成形态：",
    ] {
        assert!(
            paragraph.contains(needle),
            "第 14 行同段含 `{needle}`：{paragraph}"
        );
    }

    // 零回退：零围栏、零 `<>` 占位以外的语法教学、零结构诊断词
    assert_eq!(skeleton.matches("```").count(), 0, "零围栏");
}
