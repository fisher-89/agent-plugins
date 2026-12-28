use workflow::write::{backtrack_window_section, BacktrackOption};

use crate::protocol::decision::{DecisionInput, MAX_REASON_CHARS};
use crate::protocol::verdict::MAX_REPORT_CHARS;

/// 白名单项可操作产物段：`` `<相对路径>`（<产物标题>） ``，多项以「、」分隔；
/// 相位零声明产物时显式标注「无声明产物」（沉默会让决策 agent 误判产物未
/// 列出）。评估 checklist 不在本段：它由相位落账面承载、非相位声明产物，
/// `artifact_manifest` 本就零评估清单项。
fn backtrack_option_artifacts(option: &BacktrackOption) -> String {
    if option.artifacts.is_empty() {
        return "无声明产物".to_owned();
    }
    option
        .artifacts
        .iter()
        .map(|spec| format!("`{}`（{}）", spec.path, spec.title))
        .collect::<Vec<_>>()
        .join("、")
}

/// 白名单项头部：`<相位 id>（<特性描述>）`；描述空串退化为 id-only（不渲染空
/// 括号）。软拒纠正文案只用头部（一行重申目标），完整决策 prompt 在头部后缀
/// 可操作产物段。
fn backtrack_option_head(option: &BacktrackOption) -> String {
    if option.description.trim().is_empty() {
        option.phase.clone()
    } else {
        format!("{}（{}）", option.phase, option.description)
    }
}

/// 白名单项单行标签：`<头部><自注记>：<可操作产物>`。决策 prompt 与纠正文案
/// 共用头部单点，描述 / 产物格式零副本。
fn backtrack_option_label(option: &BacktrackOption, redo_note: &str) -> String {
    format!(
        "{}{redo_note}：{}",
        backtrack_option_head(option),
        backtrack_option_artifacts(option)
    )
}

/// evaluator 输出协议附录：落账归属红线（评估落账由桌面 walker 代写、agent 只产
/// 结论）+ 收口方式（调 `finish_step` 工具；参数形状由工具 schema 给出——协议文本
/// 不再复述 checklist JSON 形状）。
fn evaluator_protocol() -> String {
    format!(
        "\n\n---\n\n## 输出协议（必须遵守）\n\n\
1. 评估落账由桌面编排代写——你只产出评估结论，不写任何落账数据（含 `workflow.json`）。\n\
2. 评估完成后**调用 `finish_step` 工具收口**——checklist 与 report 是工具参数（形状由工具 schema 给出），无需在最终消息里输出任何 JSON。\n\
3. `report` 不超过 {MAX_REPORT_CHARS} 字符；checklist 逐项需 `id`（取自本 prompt `## Check List` 表首列）+ `title`（同表第二列「检查项」）+ `pass`（布尔）+ `evidence`（事实依据，含 file:line）。\n\
4. 无需 `verdict` / `phase` / `attempt` / `skipped` 字段：verdict 由 checklist 推导，其余由桌面编排按 provenance 盖戳。"
    )
}

/// evaluator prompt：静态角色知识主体 + 输出协议附录（唯一动态 append）。
pub fn evaluator_prompt(phase_prompt: &str) -> String {
    format!("{phase_prompt}{}", evaluator_protocol())
}

/// 相位专属的归因段（粗门控：按 `phase` 分流、互斥；未列出的相位为空）。
///
/// 段只给判断依据、不改变可选动作集——回溯目标仍只由 `allowed_backtrack_phases` 决定。
/// 知识层引导，不改判定机制：
/// - `test-execution`：覆盖率不足的三个根因（① 用例设计遗漏 → `test-design`；② 文档落后于
///   代码 → 契约写权相位（requirement 的 `dev-design` / test-only 的 `code-analyze`；
///   `proposal` 亦可承接）；③ 模块间依赖 / 接口设计不合理 → 同一写权相位，③ 的止损：
///   动手前对比 `proposal.md` 变更范围，范围外 ⇒ `stop` 或先 `ask_user_question`）；
/// - `code-analyze`：本相位即 test-only 契约写权相位，重做可补落盘（CA9）；
/// - `test-design`：T11 / T14 责任相位是白名单内的契约写权相位，重做本相位不能补；
/// - `code-review`：C8 / C6 指向的清单外文件是变更清单漏登，回设计相位补清单，
///   不在 implement / code-review 相位直接改，也不放宽 C8。
fn phase_attribution_section(phase: &str) -> &'static str {
    match phase {
        "test-execution" => {
            "\n\n## 覆盖率不足的归因框架\n\n\
**判定单位**：覆盖率与突变结论按 `test-design.md` 的模块级章节聚合，不按单文件归因——同一模块的多个文件失败 / 覆盖不足按一个模块单元决定回退；内部文件不在直接测试单元内，其覆盖缺口不单独触发回退（test-only 补测按 proposal 范围）。\n\n\
覆盖率不达标不是「补几个测试」的债，先归因到三个根因之一：\n\n\
① **用例设计遗漏** —— 契约 / 文档已描述的场景、场景异常、边界没有对应用例\n\
   ⇒ 回溯 `test-design`，重做测试设计\n\
② **文档落后于代码** —— 契约没跟上实现\n\
   ⇒ 回溯契约写权相位（requirement 的 `dev-design` / test-only 的 `code-analyze`；\
`proposal` 亦可承接），修订接口定义并重走生成\n\
③ **模块间依赖 / 接口设计不合理** —— 模块里出现了与它职责不符的判定（典型：本该由\
调用方经**注入**传入的决策，被写成模块内部的分支判断）。该分支在模块文档里没有场景\
说明（本不该有），测试设计因此无从派生，覆盖率才出现空洞——这不是契约缺陷（MUST NOT \
为它新增契约标注位）\n\
   ⇒ 回溯 **契约写权相位**（requirement 的 `dev-design` / test-only 的 `code-analyze`；\
`proposal` 亦可承接）修订依赖与接口设计（责任相位不是 implement：实现只是照着\
错误的设计实现了一遍）\n\
   ⚠ 此类问题往往是存量债务，修复可能牵动本次变更范围之外的模块。动手前先对比 \
`proposal.md` 的「变更范围」：改动落在范围内 ⇒ 回溯契约写权相位；需要范围外重构 ⇒ \
`stop`，`reason` 写清根因 / 影响面 / 建议——或先经 `ask_user_question` 征询用户。\n\
**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ \
再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）。\n\
F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。\n\
MUST NOT 擅自动范围外的代码。"
        }
        "code-analyze" => {
            "\n\n## 架构契约资产缺失的归因\n\n\
失败清单若含「接口协议已落盘」（CA9）类条目，责任可落在本相位：\n\n\
- 本相位是 test-only 的契约写权相位——回溯本相位（重做）即可补写接口定义、把 `api` 改为 \
`declared` 并重走生成；\n\
- 白名单含 `proposal` 时也可回溯 `proposal`；其它非写权相位不能补落盘。\n\n\
回溯目标 MUST 从白名单内选择；白名单不含写权相位时 `stop` 并说明缺口。"
        }
        "test-design" => {
            "\n\n## 架构契约资产缺失的归因\n\n\
失败清单若含「架构契约资产已落盘」（T11）或「`design.md` 与接口协议一致」（T14）类条目，\
责任相位是具备契约写权的设计相位，不是 `test-design`：\n\n\
- T11：补写接口定义、把 `api` 改为 `declared` 并重走生成 ⇒ 回溯白名单内的契约写权相位：\
`proposal` / `dev-design` / `code-analyze`（测试向工作流没有 `dev-design`，由 \
`code-analyze` 承接；`proposal` 两工作流均在场）；\n\
- T14：接口协议与 `design.md` 不一致 ⇒ 同一契约写权相位对齐两侧（同名 / 同签名 / 同类型），\
或按设计决定在 `design.md` 明写「接口面留白 / 无可用契约」及原因；\n\
- 重做 `test-design` 不能补落盘 / 不能对齐契约：该相位没有模型写权，重试同一相位只会重复同一个缺口。\n\n\
回溯目标 MUST 从白名单内选择；白名单不含写权相位时 `stop` 并说明缺口。"
        }
        "code-review" => {
            "\n\n## 变更清单遗漏的归因\n\n\
C8 / C6 指向的文件不在 `design.md` 变更清单内（或清单外随动文件被 C6 点名）时，\
这是**变更清单漏登**，不是实现或评审相位的缺陷：\n\n\
- ⇒ 回设计相位（`dev-design`）补登变更清单：术语 / 文案影响面普查，把所有需要随动的\
文件（含只改注释或文案级的）逐条列入清单；\n\
- 不在 implement / code-review 相位直接改，也不放宽 C8 的 diff ⊆ 清单判据；\n\
- 回溯目标 MUST 从白名单内选择；白名单不含写权相位时 `stop` 并说明缺口。"
        }
        _ => "",
    }
}

/// 写权分工对照段（**与 `phase` 无关、恒注入**）：缺陷类型 → 回哪个相位。
///
/// 两行静态措辞，不解析任何产物、不读候选 eval report 或 fail checklist、不扩白名单——
/// 回溯目标仍只由 `allowed_backtrack_phases` 决定，本段只说明「修这类东西谁有写权」。
fn write_scope_attribution_section() -> &'static str {
    "\n\n## 写权分工（缺陷类型 → 回哪个相位）\n\n\
     拓扑类（缺元素 / 缺边 / kind 错）⇒ 回 proposal 补拓扑声明；\n\
     登记类（entry / path / apis / types / schema / doc）⇒ 回 dev-design / code-analyze（测试向\
     工作流没有 dev-design，由 code-analyze 承接）。"
}

/// 决策 prompt 的归因段整合：按 `phase` 注入的专属归因段 + 恒注入的写权分工段。
fn attribution_section(phase: &str) -> String {
    format!(
        "{}{}",
        phase_attribution_section(phase),
        write_scope_attribution_section()
    )
}

/// 决策 prompt：有界输入组装（变更目录一行 + 回溯重做窗口 + 失败报告 + fail
/// checklist + 覆盖率归因框架（仅 test-execution）+ 契约资产缺失归因（仅
/// code-analyze / test-design）+ 变更清单遗漏归因（仅 code-review）+ 写权分工对照
/// （恒在）+ 白名单 + 候选 eval report）+ 两动作封闭集说明（形状由工具 schema
/// 给出）+ 一句 ask 工具指路。输出协议同 evaluator——调 `finish_step` 收口。
pub fn decision_prompt(input: &DecisionInput) -> String {
    let fail_items = input
        .fail_checklist
        .iter()
        .map(|item| format!("- {}：{}", item.item, item.evidence))
        .collect::<Vec<_>>()
        .join("\n");
    let fail_report = if input.fail_report.trim().is_empty() {
        "（无报告文本）".to_owned()
    } else {
        input.fail_report.clone()
    };
    // 白名单逐条渲染「相位 id（表内特性描述）：可操作产物」：描述与产物清单
    // 供决策 agent 判断回溯目标（回溯即重做该相位产物）；自注记：`allowed`
    // 含失败相位自身 ⟺ 该相位可重做（零 agent 步相位自排除），重做本相位由
    // 白名单自含承载——零新字段
    let allowed = input
        .allowed
        .iter()
        .map(|option| {
            let redo_note = if option.phase == input.phase {
                "（= 重做本相位）"
            } else {
                ""
            };
            format!("- {}", backtrack_option_label(option, redo_note))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let candidates = input
        .candidates
        .iter()
        .map(|candidate| {
            format!(
                "- {}（verdict: {}）：{}",
                candidate.phase,
                candidate
                    .verdict
                    .map(|verdict| verdict.as_str().to_owned())
                    .unwrap_or_else(|| "无记录".to_owned()),
                candidate.report.as_deref().unwrap_or("（无 eval report）")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    // 回溯重做窗口段：文案与渲染只调写面单点（零第二份文案 / 零第二份判据 /
    // 零二次裁剪），空集产出空串 ⇒ 段序与其余段逐字不变
    let window_section = backtrack_window_section(&input.backtrack_window);
    // 变更目录是**一行**（不是段）：紧随开头句，使「窗口段仍是段序最前」的既有断言
    // 零改动。只补路径、不预抽内容——读不读、读哪一段归决策 agent
    let change_dir = format!("openspec/changes/{}/", input.change);
    let attribution = attribution_section(&input.phase);
    format!(
        "相位「{phase}」第 {attempt} 次 attempt 评估失败，需要你做出路由决策。\n\
变更目录：`{change_dir}`（提案与变更范围见其 `proposal.md`）。{window_section}\n\n\
## 失败相位报告\n\n{fail_report}\n\n\
## 失败清单\n\n{fail_items}{attribution}\n\n\
## 可回溯白名单（仅可从中选择 backtrack 目标；每项括注该相位可操作的声明产物）\n\n{allowed}\n\n\
## 候选相位最近一次评估报告\n\n{candidates}\n\n\
## 报告文件\n\n\
你可使用 `read` 工具读取报告树取全量明细：test-execution 的 `reports/test/summary.json`、突变的段级 / 归并报告（路径见失败明细）。\
决策输入有界——不得要求内联全量 findings / 存活突变体清单。\n\n\
## 决策协议（调用 finish_step 提交两选一动作，形状由工具 schema 给出）\n\n\
- `backtrack`（`to` 取白名单内相位 id + `reason` ≤{MAX_REASON_CHARS} 字符）：白名单内自主回溯，直接执行；目标为失败相位自身即重做本相位（仅当其在白名单内）。\n\
- `stop`（`reason` ≤{MAX_REASON_CHARS} 字符）：终止本次运行。\n\
无法裁决时调用 `ask_user_question` 工具提问（问题 + 非空选项，形状由工具 schema 给出）；应答后你可在同一轮内继续决策。\n\n\
红线：backtrack 目标不在白名单内的决议会被拒绝（一次即终止）；reason 超长会被拒绝。",
        phase = input.phase,
        attempt = input.attempt,
    )
}

// ---------------------------------------------------------------------------
// 归档 agent prompt 单点（自 archive_flow.rs 搬移，文本零语义改动——增量合并语义
// 与解算纪律单源 = desktop-change-archive spec requirement 自述，零 CLI skill
// 溯源；零 workflow.json 读写依赖；git 面收缩由模板明令——归档编排代执行收口）
// ---------------------------------------------------------------------------

/// spec 同步 prompt（入参为记录供给的 change **name**——prompt 内文面向用户 /
/// 磁盘目录，恒 name 化）：增量合并语义自持（ADDED / MODIFIED / REMOVED /
/// RENAMED、保留未提及内容、幂等、capability 缺席创建）。
pub(crate) fn spec_sync_prompt(change: &str) -> String {
    format!(
        "你执行 change「{change}」归档链的 delta specs 同步段（完成度核对与归档确认已由桌面完成，无需重复）。

对每个 `openspec/changes/{change}/specs/` 下的 `<capability>/spec.md`：
1. 读 delta 与主基线 `openspec/specs/<capability>/spec.md`（主基线可能不存在）。
2. 按增量语义合并——delta 表达意图而非整体替换，保留 delta 未提及的主 spec 内容：
   - `## ADDED Requirements`：requirement 缺席则追加；已存在则更新为与 delta 一致。
   - `## MODIFIED Requirements`：只应用增量——新增 scenario、修改列中的 scenario、修订描述；不复制既有 scenario。
   - `## REMOVED Requirements`：整块移除该 requirement。
   - `## RENAMED Requirements`：把 FROM: requirement 改名为 TO:。
3. capability 主 spec 缺席时创建：简短 `## Purpose`（TBD 可）+ ADDED requirements。
4. 合并幂等：对已同步的主基线重跑本段应零变化。

约束（必须遵守）：
- 只编辑 `openspec/specs/**`；不修改 `openspec/changes/{change}/`（delta 原件由归档收口整体迁移）。
- 不读写 workflow.json：change 清单与状态由桌面编排掌握，你只按上面的 delta 做合并。
- 不执行任何 git 命令——提交与合入由桌面编排代执行。
- 完成后最终消息简述各 capability 的合并动作（added / modified / removed / renamed）。"
    )
}

/// 解冲突 prompt（入参为记录供给的 change **name**——prompt 内文面向用户 /
/// 磁盘目录，恒 name 化）。
pub(crate) fn merge_conflict_prompt(change: &str, conflicts: &[String]) -> String {
    let list = conflicts.join(
        "
",
    );
    format!(
        "你执行 change「{change}」归档链的合入冲突解算段。worktree 内重放分支 change/{change} 至主仓当前分支时以下文件冲突（冲突态已保留，rebase 进行中）：

{list}

对每个冲突文件：
1. 读文件内的冲突标记区块（<<<<<<< / ======= / >>>>>>>），结合两侧语义裁决出正确的合并结果。
2. 以裁决结果编辑该文件，移除全部冲突标记。
3. 完成后对该文件执行 `git add <该文件路径>`（逐文件精确 add）。

约束（必须遵守）：
- 只编辑上面清单内的文件；清单外任何文件一律不动（含未提交 / staged 的无关内容——它们属于用户）。
- 禁止 `git add -A` / `git add .`；禁止 `git commit` / `git merge` / `git rebase`（含 `git rebase --continue` / `git rebase --abort`）/ `git reset` / `git stash` 等收口或改写历史的命令——rebase 续走由桌面编排执行。
- 全部冲突文件解算并 add 后，最终消息简述各文件的裁决要点。"
    )
}
