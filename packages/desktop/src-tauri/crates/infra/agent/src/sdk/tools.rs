use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// `Match` 定义在 crate 根（`ignore::gitignore` 只导出 `Gitignore*`）
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::Match;
use regex::Regex;
use serde_json::Value;

use crate::sdk::bash;
// 名字常量本体驻挂载清单（单点）；本模块与 `archi_tool` 经此再导出引用，
// 使「定义 / 常量只有一份」与「读面模块零改动」两约束同时成立。
pub(crate) use crate::sdk::mount::{
    ARCHI_CHECK_TOOL, ARCHI_CONTRACT_TOOL, ARCHI_DETAIL_TOOL, ARCHI_ELEMENT_TOOL,
    ARCHI_RELATION_TOOL, ARCHI_RESOLVE_TOOL, ARCHI_SEARCH_TOOL, ARCHI_TRACE_TOOL, DB_QUERY_TOOL,
    DB_TABLES_TOOL, PROPOSE_CONFIG_TOOL,
};

/// glob 单次结果上限（防大目录扫描灌爆上下文）。
const MAX_GLOB_RESULTS: usize = 200;

/// grep 目录递归单次命中上限（同 glob 截断口径，防大目录扫描灌爆上下文）。
const MAX_GREP_RESULTS: usize = 200;

/// grep 目录分支扫描闸：单次枚举的文件数上限（只数文件，目录不计数）。
///
/// 与 [`MAX_GREP_SCAN_BYTES`] 任一先到即停（同一文件双跨时文件闸胜出），
/// 越闸返回 `Err` 且拒绝面零内容读取；被 `.gitignore` 屏蔽的条目先跳过、
/// 不计数。
pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;

/// grep 目录分支扫描闸：单次枚举的累计字节上限（`DirEntry::metadata().len()`
/// 累加，50MB）。
pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;

/// grep 结果首部屏蔽清单的条数上限（超出以 `...` 省略，不写总数）。
const MAX_GREP_MASKED_LIST: usize = 20;

/// read 单次读取行数上限（缺省与显式 limit 同上限）：截断尾部留痕，offset
/// 翻页取回后续窗口。
const MAX_READ_LINES: usize = 2000;

/// L1 单结果字节上限（上下文防线第一层）：全工具统一收口（Ok / Err 双路），
/// 超限截断留痕；bash 输出同归此层。
///
/// MUST 高于 L2 单结果 prune 门槛（8k tokens ≈ 32KB）——两层是「新结果封顶 /
/// 老结果淘汰」的关系，上限低于门槛会让 L2 第一层永不命中。
pub(crate) const MAX_RESULT_BYTES: usize = 50_000;

/// 大文件预览阈值（字节）：未给 `offset` / `limit` 且文件超此体量时，read 只
/// 返回前 [`PREVIEW_LINES`] 行 + 分页提示（避免一次把整份大文件灌进上下文）。
const LARGE_FILE_BYTES: u64 = 100 * 1024;

/// 大文件预览行数上限（`LARGE_FILE_BYTES` 触发时的缺省窗口）。
const PREVIEW_LINES: usize = 100;

/// 模型入参字符串字段提取（缺失或非字符串 → Err）。
fn string_field(input: &Value, field: &str) -> Result<String, String> {
    input
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("入参缺失或非字符串字段: {field}"))
}

/// 路径校验对象提取：工具名 → 入参中的路径类字段值（glob 为 pattern，
/// 其余为 path；未知工具 None——policy 已先行拒绝，此处兜底）。八个 archi 工具
/// （五只读 + 三写：两模型写 + 一契约产物写）与两只只读 DB 工具均无路径参数，显式返回
/// None（不进路径校验改写面——未来入参改名也不引入改写；两模型写工具的落点由 `file` /
/// 父元素推得、`archi_contract` 的 root 取会话 cwd）；`propose_config` 同属显式 None 面
/// ——其候选里可能出现名为 `path` 的**数据键**，改写它等于篡改用户配置。
pub fn input_path<'a>(name: &str, input: &'a Value) -> Option<&'a str> {
    if name == ARCHI_DETAIL_TOOL
        || name == ARCHI_SEARCH_TOOL
        || name == ARCHI_RESOLVE_TOOL
        || name == ARCHI_TRACE_TOOL
        || name == ARCHI_CHECK_TOOL
        || name == ARCHI_ELEMENT_TOOL
        || name == ARCHI_RELATION_TOOL
        || name == ARCHI_CONTRACT_TOOL
        || name == DB_TABLES_TOOL
        || name == DB_QUERY_TOOL
        || name == PROPOSE_CONFIG_TOOL
    {
        return None;
    }
    let field = if name == "glob" { "pattern" } else { "path" };
    input.get(field).and_then(Value::as_str)
}

/// 工具执行分发：按工具名调用执行体。root 仅 glob / bash 消费（模式拼接
/// 基座 / 进程 cwd）。出口统一 L1 收口：单结果超 [`MAX_RESULT_BYTES`] 截断
/// 留痕（Ok / Err 双路，全工具覆盖）。
pub async fn execute(root: &Path, name: &str, input: &Value) -> Result<String, String> {
    let outcome = match name {
        "read" => read(input).await,
        "grep" => grep(input).await,
        "glob" => glob(root, input).await,
        "ls" => list_dir(input).await,
        "write" => write(root, input).await,
        "edit" => edit(root, input).await,
        "bash" => bash::execute(root, input).await,
        other => Err(format!("未知工具: {other}")),
    };
    match outcome {
        Ok(text) => Ok(cap_result(text)),
        Err(error) => Err(cap_result(error)),
    }
}

/// L1 收口：超 30KB 截至字节上限（char 边界回退）并尾部留痕（is_error
/// ToolResult 的错误串同形态截断，事件面不炸）。架构工具执行体复用同一上限
/// （[`crate::sdk::archi_tool`]）——MUST NOT 出现第二份上限实现。
pub(crate) fn cap_result(text: String) -> String {
    if text.len() <= MAX_RESULT_BYTES {
        return text;
    }
    let mut end = MAX_RESULT_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!(
        "{}\n（已截断：单结果超 {MAX_RESULT_BYTES} 字节上限，仅保留前 {end} 字节）",
        &text[..end]
    )
}

/// read：行号前缀输出（`行号\t内容`，cat -n 形态），offset（1 起始）与
/// limit 截取；单次至多 [`MAX_READ_LINES`] 行（缺省与显式 limit 同上限），
/// 截断时尾部留痕「已截断，可用 offset 翻页」。
///
/// **大文件预览**：未给 `offset` / `limit` 且文件体量超 [`LARGE_FILE_BYTES`]
/// 时，缺省窗口收窄为前 [`PREVIEW_LINES`] 行，并在尾部明示总行数与翻页式
/// ——大文件（如上千行 spec / 生成产物）一次整读会在后续每个请求里整段重发，
/// 是上下文体积最大的单点来源。显式 offset / limit 恒按调用方窗口执行。
async fn read(input: &Value) -> Result<String, String> {
    let path = string_field(input, "path")?;
    let explicit_offset = input.get("offset").and_then(Value::as_u64);
    let explicit_limit = input.get("limit").and_then(Value::as_u64);
    let offset = explicit_offset.map(|n| n.max(1) as usize).unwrap_or(1);
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("读取失败: {e}"))?;
    let lines: Vec<&str> = text.lines().collect();
    // 大文件预览：仅「两参皆缺」的整读形态收窄（显式窗口恒按调用方意图）
    let preview = explicit_offset.is_none()
        && explicit_limit.is_none()
        && text.len() as u64 > LARGE_FILE_BYTES;
    let default_limit = if preview {
        PREVIEW_LINES
    } else {
        MAX_READ_LINES
    };
    let limit = explicit_limit
        .map(|n| (n as usize).min(MAX_READ_LINES))
        .unwrap_or(default_limit);
    let start = (offset - 1).min(lines.len());
    let end = (start + limit).min(lines.len());
    let output_chunk: Vec<String> = lines[start..end]
        .iter()
        .map(|line| line.to_string())
        .collect();
    if output_chunk.is_empty() {
        return Ok("(空区间)".to_owned());
    }
    let mut body = output_chunk.join("\n");
    if end < lines.len() {
        if preview {
            body.push_str(&format!(
                "\n（大文件预览：本段仅第 {}-{} 行，文件共 {} 行（{} 字节，超 {} 字节预览阈值）；\
                 请按需用 offset / limit 分页读取，或改用 grep 定位目标行）",
                start + 1,
                end,
                lines.len(),
                text.len(),
                LARGE_FILE_BYTES
            ));
        } else {
            body.push_str(&format!(
                "\n（已截断：本段为第 {}-{} 行，文件共 {} 行，可用 offset={} 翻页读取后续窗口）",
                start + 1,
                end,
                lines.len(),
                end + 1
            ));
        }
    }
    Ok(body)
}

/// grep：行级正则匹配（regex 语法，非法正则 `Err`），命中行以
/// `路径:行号: 内容` 输出。path 不限工作区（绝对路径或相对 cwd 均按给定义读）；
/// 为文件时单文件匹配（无屏蔽层、无扫描闸、无
/// 屏蔽清单首部）；为目录时递归扫描其下文件（`.gitignore` 链屏蔽、双阈值扫描
/// 闸、不可读文件跳过、命中上限截断留痕）——目录入参曾以「读取失败:
/// 拒绝访问 (os error 5)」形态误导为权限拒绝，递归分支即该形态的正解。
/// metadata 失败（缺失路径）回落单文件分支，保留显式读取错误语义。
async fn grep(input: &Value) -> Result<String, String> {
    let path = string_field(input, "path")?;
    let pattern = string_field(input, "pattern")?;
    if pattern.is_empty() {
        return Err("pattern 不得为空".to_owned());
    }
    let matcher = Regex::new(&pattern).map_err(|e| format!("非法正则: {e}"))?;
    let context = input
        .get("context")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .unwrap_or(0);
    let is_dir = tokio::fs::metadata(&path)
        .await
        .map(|meta| meta.is_dir())
        .unwrap_or(false);
    if is_dir {
        return grep_dir(&path, &matcher, context).await;
    }
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("读取失败: {e}"))?;
    let lines: Vec<&str> = text.lines().collect();
    let hits = match_line_indices(&lines, &matcher);
    Ok(hits_body(
        render_file_hits(&path, &lines, &hits, context),
        &pattern,
    ))
}

/// 枚举阶段产物：通过的候选文件（行序 = 枚举序）、屏蔽清单、`*` 屏蔽标记与
/// 闸门计数（含越闸那一个文件；`gate` 为 `Some` 即拒绝面）。
#[derive(Default)]
struct GrepWalk {
    files: Vec<GrepCandidate>,
    masked: BTreeSet<String>,
    star_masked: bool,
    file_count: usize,
    byte_count: u64,
    gate: Option<GrepGate>,
}

/// 待扫描文件：`abs` 供读取（与匹配链同源 canonical 路径），`display` 供输出
/// 行（`{display_base}/{锚点相对路径}`）。
struct GrepCandidate {
    abs: PathBuf,
    display: String,
}

/// 先到的闸：同一文件同时跨两闸时文件闸胜出（判定序固定）。
#[derive(Clone, Copy)]
enum GrepGate {
    Files,
    Bytes,
}

/// 有界目录枚举 + `.gitignore` 屏蔽 + 双阈值扫描闸（同步：候选有界，内容读取
/// 留给异步阶段）。
fn walk_grep_dir(anchor_abs: &Path, display_base: &str) -> GrepWalk {
    let mut state = GrepWalk::default();
    let mut chain = ancestor_layers(anchor_abs);
    walk_dir(anchor_abs, "", display_base, true, &mut chain, &mut state);
    state
}

/// 同步递归枚举：入栈本目录 `.gitignore` 层（若有）、逐条目过匹配链（屏蔽即
/// 记清单并跳过，不计数、不下降），文件过双闸后入候选；闸停置 `gate` 逐层回退。
fn walk_dir(
    dir_abs: &Path,
    rel: &str,
    display_base: &str,
    is_anchor: bool,
    chain: &mut Vec<Gitignore>,
    state: &mut GrepWalk,
) {
    let pushed = match build_gitignore_layer(dir_abs, is_anchor) {
        Some(layer) => {
            chain.push(layer);
            true
        }
        None => false,
    };
    let entries = match std::fs::read_dir(dir_abs) {
        Ok(entries) => entries,
        Err(_) => {
            // 目录扫描不因个别子树不可读而中断
            if pushed {
                chain.pop();
            }
            return;
        }
    };
    for entry in entries {
        if state.gate.is_some() {
            break;
        }
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel_child = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let abs_child = dir_abs.join(&name);
        // `DirEntry::metadata` 不跟随符号链接：符号链接既非文件也非目录 → 跳过
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        if !is_dir && !meta.is_file() {
            continue;
        }
        if let Some(is_star) = match_mask(chain, &abs_child, is_dir) {
            let masked_rel = if is_dir {
                format!("{rel_child}/")
            } else {
                rel_child.clone()
            };
            state.masked.insert(masked_rel);
            state.star_masked |= is_star;
            continue;
        }
        if is_dir {
            walk_dir(&abs_child, &rel_child, display_base, false, chain, state);
            continue;
        }
        state.file_count += 1;
        if state.file_count > MAX_GREP_SCAN_FILES {
            state.gate = Some(GrepGate::Files);
            break;
        }
        state.byte_count += meta.len();
        if state.byte_count > MAX_GREP_SCAN_BYTES {
            state.gate = Some(GrepGate::Bytes);
            break;
        }
        state.files.push(GrepCandidate {
            abs: abs_child,
            display: format!("{display_base}/{rel_child}"),
        });
    }
    if pushed {
        chain.pop();
    }
}

/// 祖先 `.gitignore` 层（锚点父目录 → 文件系统根，浅在前）：祖先层的 `*` 不作
/// 豁免（L1 下锚点内子路径仍被祖先规则拦），且只作用于锚点**内**子路径。
fn ancestor_layers(anchor_abs: &Path) -> Vec<Gitignore> {
    let mut dirs: Vec<&Path> = Vec::new();
    let mut cursor = anchor_abs.parent();
    while let Some(dir) = cursor {
        dirs.push(dir);
        cursor = dir.parent();
    }
    dirs.into_iter()
        .rev()
        .filter_map(|dir| build_gitignore_layer(dir, false))
        .collect()
}

/// 构建一层 `.gitignore` 匹配：目录无 `.gitignore` 文件 → `None`；锚点根含 `*`
/// 规则 → 整份跳过（`None`，不记标记、不提示）；`add` / `build` 的 IO 与解析
/// 错误静默忽略（部分规则仍生效）。
fn build_gitignore_layer(dir: &Path, is_anchor: bool) -> Option<Gitignore> {
    let gitignore = dir.join(".gitignore");
    if !gitignore.is_file() {
        return None;
    }
    if is_anchor && has_star_rule(&gitignore) {
        return None;
    }
    let mut builder = GitignoreBuilder::new(dir);
    builder.add(&gitignore);
    builder.build().ok()
}

/// `.gitignore` 是否有一条 trim 后为 `*` 的规则（锚点根豁免的判据）。
fn has_star_rule(gitignore: &Path) -> bool {
    std::fs::read_to_string(gitignore)
        .map(|text| text.lines().any(|line| line.trim() == "*"))
        .unwrap_or(false)
}

/// 匹配链判定（最深优先）：`Ignore` → 屏蔽并回报是否 `*` 规则；`Whitelist` →
/// 可见且停（更深层否定胜出）；层尽 → 可见。
fn match_mask(chain: &[Gitignore], abs: &Path, is_dir: bool) -> Option<bool> {
    for layer in chain.iter().rev() {
        match layer.matched(abs, is_dir) {
            Match::Ignore(glob) => return Some(glob.original().trim() == "*"),
            Match::Whitelist(_) => return None,
            Match::None => {}
        }
    }
    None
}

/// 屏蔽清单渲染：≤[`MAX_GREP_MASKED_LIST`] 条带计数，超出只列前 20 条 + `...`
/// （不写总数）；零屏蔽 `None`。
fn masked_segment(masked: &BTreeSet<String>) -> Option<String> {
    let count = masked.len();
    if count == 0 {
        return None;
    }
    if count <= MAX_GREP_MASKED_LIST {
        let list: Vec<&str> = masked.iter().map(String::as_str).collect();
        return Some(format!(
            "已按 .gitignore 屏蔽 {count} 个路径：{}",
            list.join("、")
        ));
    }
    let list: Vec<&str> = masked
        .iter()
        .take(MAX_GREP_MASKED_LIST)
        .map(String::as_str)
        .collect();
    Some(format!("已按 .gitignore 屏蔽：{}、...", list.join("、")))
}

/// 结果首部屏蔽行：根 `*` 全屏蔽（0 文件可扫）收敛一句，否则按屏蔽清单渲染；
/// 无屏蔽零首部。
fn masked_header(state: &GrepWalk) -> Option<String> {
    if state.files.is_empty() && state.star_masked {
        return Some(
            "（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）"
                .to_owned(),
        );
    }
    masked_segment(&state.masked).map(|segment| format!("（{segment}）"))
}

/// 闸门 `Err` 文案：计数句 + 阈值 + 路径 + 屏蔽段（若有）+ 指路句。
fn gate_error(cause: GrepGate, path: &str, state: &GrepWalk) -> String {
    let masked = masked_segment(&state.masked)
        .map(|segment| format!("{segment}；"))
        .unwrap_or_default();
    match cause {
        GrepGate::Files => format!(
            "扫描范围过大：已枚举 {} 个文件（上限 {MAX_GREP_SCAN_FILES}）——路径 {path}；\
             {masked}请缩小 path 到更具体子目录，或先用 glob 定位文件",
            state.file_count
        ),
        GrepGate::Bytes => format!(
            "扫描范围过大：累计已读 {:.1} MB（上限 {} MB）——路径 {path}；\
             {masked}请缩小 path 或改用 glob 定位文件",
            state.byte_count as f64 / 1_048_576.0,
            MAX_GREP_SCAN_BYTES / 1_048_576
        ),
    }
}

/// 目录分支：自建 `read_dir` 递归 + `DirEntry::metadata` 有界枚举，逐条目过
/// `.gitignore` 匹配链（祖先层 + 逐目录嵌套层，最深优先；`require_git=false` /
/// `hidden=false` 落为「不探测 `.git`、不判 hidden」——点文件 / 点目录照扫，
/// `.git` 只能靠 `.gitignore` 规则挡）。锚点自身不参与匹配（显式 ignored 目录
/// 可进可扫），祖先 `.gitignore` 对其内子路径仍生效（L1）；锚点根 `.gitignore`
/// 含 `*` 行时整份跳过（不建层、不提示）。
///
/// **扫描闸**：只数文件（目录不计数），`files > MAX_GREP_SCAN_FILES` 或
/// `bytes > MAX_GREP_SCAN_BYTES` 任一先到即停并 `Err`（同一文件双跨 → 文件闸
/// 胜出；拒绝面零内容读取）；被屏蔽条目不计数。**屏蔽回报**：有屏蔽就有结果
/// 首部一行（≤[`MAX_GREP_MASKED_LIST`] 条、超出以 `...` 省略；根 `*` 全屏蔽
/// 0 文件可扫时收敛一句），无屏蔽零首部。命中上限 [`MAX_GREP_RESULTS`] 与截断
/// 留痕不变；不可读文件（二进制 / 非 UTF-8）静默跳过——目录扫描不因个别文件
/// 中断（单文件显式指定的读取失败语义不弱化）。输出序为 `read_dir` 枚举序
/// （OS 相关）。
async fn grep_dir(dir: &str, matcher: &Regex, context: usize) -> Result<String, String> {
    let display_base = dir.replace('\\', "/");
    let display_base = display_base.trim_end_matches('/');
    let anchor_abs = match std::fs::canonicalize(dir) {
        Ok(path) => path,
        Err(_) => return Ok(hits_body(Vec::new(), matcher.as_str())),
    };
    let walk = walk_grep_dir(&anchor_abs, display_base);
    if let Some(cause) = walk.gate {
        return Err(gate_error(cause, display_base, &walk));
    }
    let mut output: Vec<String> = Vec::new();
    let mut hit_count = 0usize;
    let mut truncated = false;
    for candidate in &walk.files {
        if let Ok(text) = tokio::fs::read_to_string(&candidate.abs).await {
            let lines: Vec<&str> = text.lines().collect();
            let hits = match_line_indices(&lines, matcher);
            if hits.is_empty() {
                continue;
            }
            let kept = hit_count + hits.len();
            if kept > MAX_GREP_RESULTS {
                truncated = true;
                let fit = MAX_GREP_RESULTS - hit_count;
                output.extend(render_file_hits(
                    &candidate.display,
                    &lines,
                    &hits[..fit],
                    context,
                ));
                break;
            }
            hit_count = kept;
            output.extend(render_file_hits(&candidate.display, &lines, &hits, context));
        }
    }
    let mut body = String::new();
    if let Some(header) = masked_header(&walk) {
        body.push_str(&header);
        body.push('\n');
    }
    body.push_str(&hits_body(output, matcher.as_str()));
    if truncated {
        body.push_str(&format!("\n（结果超过 {MAX_GREP_RESULTS} 条已截断）"));
    }
    Ok(body)
}

/// 命中行清单 → 输出体（空清单的非错误占位与单文件分支同口径）。
fn hits_body(hits: Vec<String>, pattern: &str) -> String {
    if hits.is_empty() {
        format!("无匹配行: {pattern}")
    } else {
        hits.join("\n")
    }
}

/// 单文件命中行号收集（正则语义匹配，行号升序）。
fn match_line_indices(lines: &[&str], matcher: &Regex) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| matcher.is_match(line))
        .map(|(index, _)| index)
        .collect()
}

/// 命中行号 ± context 的半开区间列表（相邻 / 重叠窗口合并——窗口合并去重，
/// 输出每行恰一次）。
fn merged_windows(hits: &[usize], context: usize, total: usize) -> Vec<(usize, usize)> {
    let mut windows: Vec<(usize, usize)> = Vec::new();
    for &hit in hits {
        let start = hit.saturating_sub(context);
        let end = (hit + context + 1).min(total);
        match windows.last_mut() {
            Some(window) if start <= window.1 => window.1 = end,
            _ => windows.push((start, end)),
        }
    }
    windows
}

/// 单文件命中渲染：context = 0 即裸命中行；context > 0 时窗口展开，不连续
/// 组间以 `--` 分隔（`路径:行号: 内容` 形态不变）。
fn render_file_hits(path: &str, lines: &[&str], hits: &[usize], context: usize) -> Vec<String> {
    if hits.is_empty() {
        return Vec::new();
    }
    if context == 0 {
        return hits
            .iter()
            .map(|&index| format!("{}:{}: {}", path, index + 1, lines[index]))
            .collect();
    }
    let mut output: Vec<String> = Vec::new();
    for (group, (start, end)) in merged_windows(hits, context, lines.len())
        .into_iter()
        .enumerate()
    {
        if group > 0 {
            output.push("--".to_owned());
        }
        output
            .extend((start..end).map(|index| format!("{}:{}: {}", path, index + 1, lines[index])));
    }
    output
}

fn normalize_trailing_recursive(pattern: &str) -> String {
    if pattern == "**" || pattern.ends_with("/**") {
        format!("{pattern}/*")
    } else {
        pattern.to_owned()
    }
}

async fn glob(root: &Path, input: &Value) -> Result<String, String> {
    let pattern = string_field(input, "pattern")?;
    let normalized = pattern.replace('\\', "/");
    let full = if Path::new(&normalized).is_absolute() {
        normalize_trailing_recursive(&normalized)
    } else {
        let base = root.to_string_lossy().replace('\\', "/");
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            normalize_trailing_recursive(&normalized)
        )
    };
    let entries = glob::glob(&full).map_err(|e| format!("非法 glob 模式: {e}"))?;
    let mut paths: Vec<String> = Vec::new();
    for entry in entries.take(MAX_GLOB_RESULTS + 1).flatten() {
        paths.push(entry.to_string_lossy().replace('\\', "/"));
    }
    let truncated = paths.len() > MAX_GLOB_RESULTS;
    paths.truncate(MAX_GLOB_RESULTS);
    paths.sort();
    let mut body = if paths.is_empty() {
        format!("无匹配: {pattern}")
    } else {
        paths.join("\n")
    };
    if truncated {
        body.push_str(&format!("\n（结果超过 {MAX_GLOB_RESULTS} 条已截断）"));
    }
    Ok(body)
}

/// ls：一级条目，目录带 `/` 后缀，字母序。
async fn list_dir(input: &Value) -> Result<String, String> {
    let path = string_field(input, "path")?;
    let mut reader = tokio::fs::read_dir(&path)
        .await
        .map_err(|e| format!("读目录失败: {e}"))?;
    let mut entries: Vec<String> = Vec::new();
    while let Some(entry) = reader
        .next_entry()
        .await
        .map_err(|e| format!("遍历目录失败: {e}"))?
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry
            .file_type()
            .await
            .map(|file_type| file_type.is_dir())
            .unwrap_or(false);
        entries.push(if is_dir { format!("{name}/") } else { name });
    }
    entries.sort();
    Ok(if entries.is_empty() {
        "(空目录)".to_owned()
    } else {
        entries.join("\n")
    })
}

/// write：全量覆写；父目录缺失自动创建（sandbox 的宽容 canonicalize 已
/// 允许缺失尾段，两侧口径一致）。
///
/// **接口定义写闸**：落盘前先校验候选正文（接口文件必过，其余路径零校验），失败即 `Err`
/// 且零落盘——`create_dir_all` 排在闸之后，故「校验失败却留下新目录」也不会发生。
async fn write(root: &Path, input: &Value) -> Result<String, String> {
    let path = string_field(input, "path")?;
    let content = string_field(input, "content")?;
    let interface = validate_interface(root, &path, &content)?;
    if let Some(parent) = Path::new(&path).parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("创建父目录失败: {e}"))?;
    }
    tokio::fs::write(&path, &content)
        .await
        .map_err(|e| format!("写入失败: {e}"))?;
    let mut message = format!("已写入 {path}（{} 字节）", content.len());
    if interface {
        message.push_str(INTERFACE_VERIFIED_NOTE);
    }
    Ok(message)
}

/// edit：精确串替换——old_string 必须命中；多处命中需 replace_all 或唯一化
/// 串；替换后回写。
///
/// 接口定义写闸的校验对象是**替换后的候选正文**（不是旧文）：命中与唯一性两条既有闸
/// 先行（它们的失败与接口无关），随后过校验、最后写盘。
async fn edit(root: &Path, input: &Value) -> Result<String, String> {
    let path = string_field(input, "path")?;
    let old = string_field(input, "old_string")?;
    let new = string_field(input, "new_string")?;
    if old.is_empty() {
        return Err("old_string 不得为空".to_owned());
    }
    let replace_all = input
        .get("replace_all")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("读取失败: {e}"))?;
    let hits = text.matches(&old).count();
    if hits == 0 {
        return Err("old_string 未命中（先 read 确认原文）".to_owned());
    }
    if hits > 1 && !replace_all {
        return Err(format!(
            "old_string 命中 {hits} 处：改用唯一更长的串，或传 replace_all"
        ));
    }
    let (updated, replaced) = if replace_all {
        (text.replace(&old, &new), hits)
    } else {
        (text.replacen(&old, &new, 1), 1)
    };
    let interface = validate_interface(root, &path, &updated)?;
    tokio::fs::write(&path, &updated)
        .await
        .map_err(|e| format!("写回失败: {e}"))?;
    let mut message = format!("已替换 {replaced} 处");
    if interface {
        message.push_str(INTERFACE_VERIFIED_NOTE);
    }
    Ok(message)
}

/// 写闸通过后的回执尾行（只在目标是接口定义文件时追加；其余路径响应逐字不变）。
const INTERFACE_VERIFIED_NOTE: &str = "\n接口已校验";

/// 接口定义写闸：目标路径落在 `<root>/<archi_models_rel_dir>/**/<叶段>.schema.json` 时，
/// 用 [`archi::validate_schema`] 校验候选正文。
///
/// 返回「是否校验过」（回执据此加一行）。**射程封闭**：只有接口文件进校验面，其余一切
/// 路径（源码 / 文档 / 模型 TOML / `.i.rs` / `.i.ts`）写前零校验的既有
/// 承诺逐字不变。**校验单点**：与装载期（`load_contracts`）调用的是同一个函数，本层
/// MUST NOT 另写一份 JSON / JSON Schema 校验。
fn validate_interface(root: &Path, path: &str, content: &str) -> Result<bool, String> {
    let Some(fqn) = schema_target_fqn(root, path) else {
        return Ok(false);
    };
    archi::validate_schema(&fqn, content)
        .map_err(|error| format!("接口定义文件 `{path}` 校验失败：{}", error.message()))?;
    Ok(true)
}

/// 路径 → 接口文件元素 FQN：命中 `<root>/<archi_models_rel_dir>/**/<叶段>.schema.json`
/// 时返回 FQN，否则 `None`。
///
/// 前缀经 [`foundation::layout`] 派生（MUST NOT 行内拼 `models` 段），FQN 由相对路径
/// （分层目录段 + 文件主干）经 [`archi::schema_fqn`] 反查（MUST NOT 在此再切一次后缀）。
/// 相对路径按 `root` 拼绝对；`sandbox` 已把入参改写成 root 内绝对路径，此处两种形态都接住。
fn schema_target_fqn(root: &Path, path: &str) -> Option<String> {
    let candidate = Path::new(path);
    let absolute = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    let models = foundation::layout::archi_models_dir(root);
    let relative = match absolute.strip_prefix(&models) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => {
            // root 侧经符号链接 / `..` 落盘时，字面前缀会与实际路径失配；两侧各解析一次再比
            let resolved = absolute.canonicalize().ok()?;
            let prefix = models.canonicalize().ok()?;
            resolved.strip_prefix(&prefix).ok()?.to_path_buf()
        }
    };
    archi::schema_fqn(&relative)
}
