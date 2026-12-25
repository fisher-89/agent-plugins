//! 候选兜底：未知 FQN 的近似候选（段序列归一 → 五档可命名判据 → 确定性序 → 上限）。
//!
//! 它是 `archi_detail` 失败面的**判据单点**——算法与候选行渲染都在本文件，投影层
//! （[`crate::dto::module_detail`] 的未命中分支）只拼首行与末句。四条边界：
//! 1. **纯计算**：入参是已装载的内存模型（`&Model` + 查询串），零读盘、零日志；
//! 2. **零索引**：每次现算（模型规模按元素数百计，与检索面「每次现算」同纪律）；
//! 3. **零跨调用缓存**：无 `static`、无 `HashMap` 迭代序渗入 ⇒ 同输入同输出；
//! 4. **无相似度连续量**：判据是可命名的档位，不做加权打分、不做相关度排序。
//!
//! 候选只是重调线索，不是解析：档 0（只差写法）同样 `Err`，本模块 MUST NOT 代选。
//!
//! 面窄：本文件零 `pub fn` / 零 `pub struct` / 零 `pub const`（全 `pub(crate)`），
//! 消费者只有同 crate 的 `dto` ⇒ 不进 external 导出集。

#[path = "suggest.i.rs"]
pub mod api_gen;

use crate::model::{Element, Model};

/// 候选条数上限（单点；调用方 MUST NOT 写字面量）。
pub(crate) const MAX_CANDIDATES: usize = 3;

/// 单条摘要的字符预算（含 `…`；按字符计、不按字节；单点，调用方 MUST NOT 写字面量）。
pub(crate) const SUMMARY_BUDGET: usize = 60;

/// 候选项（进程内类型：零 serde、零 `specta::Type`、不进 DTO）。
///
/// 档号不进呈现面——它是排序键，留在 [`near`] 内部；候选行因此没有「档 3 · 拼写」
/// 一类注解的机会（候选不标注已纠正）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Candidate {
    /// 模型元素 FQN 原文（可复制重调，不截断）
    pub(crate) fqn: String,
    /// 模型一行摘要原文（渲染时 `trim()`；缺席 / 空白 ⇒ 候选行只出 FQN）
    pub(crate) summary: Option<String>,
}

/// 候选入口：按「档号 → 档 1 内多余段数 → FQN 字典序」排序，取前 [`MAX_CANDIDATES`] 条。
///
/// 查询归一后零段（`""` / `"."` / `"/"`）⇒ 空表：空序列在数学上是任何序列的子序列，
/// 不设这道门会让空输入命中全表并占满预算。
pub(crate) fn near(model: &Model, query: &str) -> Vec<Candidate> {
    let wanted = segments(query);
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u8, usize, &Element)> = model
        .elements
        .iter()
        .filter_map(|element| {
            let actual = segments(&element.fqn);
            let tier = tier(&wanted, &actual)?;
            // 次键只对档 1 有意义（漏层深浅）；给其余档编一个次键就是发明判据
            let extra = if tier == 1 {
                actual.len() - wanted.len()
            } else {
                0
            };
            Some((tier, extra, element))
        })
        .collect();
    scored.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.fqn.cmp(&right.2.fqn))
    });
    scored
        .into_iter()
        .take(MAX_CANDIDATES)
        .map(|(_, _, element)| Candidate {
            fqn: element.fqn.clone(),
            summary: element.summary.clone(),
        })
        .collect()
}

/// 候选行块：逐条 `  <FQN> —— <summary>`，`\n` 连接；输入为空 ⇒ 空串（调用方零
/// 追加句，不产出空标题）。
pub(crate) fn block(candidates: &[Candidate]) -> String {
    candidates
        .iter()
        .map(candidate_line)
        .collect::<Vec<String>>()
        .join("\n")
}

/// 单条候选行（行形 / 缩进 / 预算的唯一落点）。
fn candidate_line(candidate: &Candidate) -> String {
    let summary = candidate.summary.as_deref().map(str::trim).unwrap_or("");
    if summary.is_empty() {
        return format!("  {}", candidate.fqn);
    }
    format!("  {} —— {}", candidate.fqn, clamp_summary(summary))
}

/// 摘要按字符截断到 [`SUMMARY_BUDGET`] 以内（末字符为 `…`）。
///
/// 按 `chars()` 计、不按字节切——`…` 本身就是 3 字节，按字节切会切出乱码。
fn clamp_summary(summary: &str) -> String {
    if summary.chars().count() <= SUMMARY_BUDGET {
        return summary.to_owned();
    }
    let mut clamped: String = summary.chars().take(SUMMARY_BUDGET - 1).collect();
    clamped.push('…');
    clamped
}

/// 归一成段序列：按非字母数字切块 → ASCII 小写 → 丢空块。
///
/// **不拆驼峰**（`ArchiRuntime` 是一段）——与 [`crate::search`] 的分词口径刻意分家：
/// 那里拆驼峰是为「发现」，这里不拆是为「定位」（末段是拼写比较的单位）。
fn segments(raw: &str) -> Vec<String> {
    raw.split(|character: char| !character.is_alphanumeric())
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| chunk.to_ascii_lowercase())
        .collect()
}

/// 五档可命名判据：逐档独立判定，返回**最低**档号（同元素只出一次）。
///
/// 三条硬边界挡掉两种翻车度量（末段相似压过前缀延伸 / 父容器因段少霸榜）：
/// 「前缀段」= 除末段外的所有段；档 2 / 3 要求段数相等 + 前缀段全等；档 4 只接单段输入。
fn tier(query: &[String], candidate: &[String]) -> Option<u8> {
    if query == candidate {
        return Some(0);
    }
    if is_subsequence(query, candidate) {
        return Some(1);
    }
    let (Some(last_query), Some(last_candidate)) = (query.last(), candidate.last()) else {
        return None;
    };
    if query.len() == candidate.len() {
        let prefix = query.len() - 1;
        if query[..prefix] == candidate[..prefix] {
            let is_prefix = last_candidate.len() > last_query.len()
                && last_candidate.starts_with(last_query.as_str());
            if is_prefix {
                return Some(2);
            }
            if within_one_edit(last_query, last_candidate) {
                return Some(3);
            }
        }
    }
    // 单段的末段**全等**由档 1 覆盖（最低档），故档 4 实际只接单段拼写
    if query.len() == 1
        && (query[0] == *last_candidate || within_one_edit(&query[0], last_candidate))
    {
        return Some(4);
    }
    None
}

/// `query` 是否为 `candidate` 的段级子序列（逐段严格相等，不要求连续）。
fn is_subsequence(query: &[String], candidate: &[String]) -> bool {
    let mut wanted = query.iter();
    let mut current = wanted.next();
    for segment in candidate {
        let Some(expected) = current else {
            return true;
        };
        if expected == segment {
            current = wanted.next();
        }
    }
    current.is_none()
}

/// Damerau 距离 ≤ 1 的有界判定（相邻换位、单字符增 / 删 / 改各计 1）。
///
/// MUST NOT 退化成普通 Levenshtein：`Dialog → Dailog` 在 Levenshtein 下计 2，会漏掉
/// 档 3 的典型形态。需要的语义只有「≤ 1」，故不用全量 DP、不引入距离 crate。
fn within_one_edit(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    match left.len().abs_diff(right.len()) {
        0 => {
            let mismatches: Vec<usize> = (0..left.len())
                .filter(|&index| left[index] != right[index])
                .collect();
            match mismatches.len() {
                1 => true,
                2 => {
                    let (first, second) = (mismatches[0], mismatches[1]);
                    second == first + 1
                        && left[first] == right[second]
                        && left[second] == right[first]
                }
                _ => false,
            }
        }
        1 => {
            let (shorter, longer) = if left.len() < right.len() {
                (left.as_slice(), right.as_slice())
            } else {
                (right.as_slice(), left.as_slice())
            };
            let mut skipped = false;
            let (mut short_index, mut long_index) = (0, 0);
            while short_index < shorter.len() {
                if longer[long_index] == shorter[short_index] {
                    short_index += 1;
                    long_index += 1;
                } else if skipped {
                    return false;
                } else {
                    skipped = true;
                    long_index += 1;
                }
            }
            // 尾部的富余段只能是一次没被用掉的插入
            let tail = longer.len() - long_index;
            tail <= if skipped { 0 } else { 1 }
        }
        _ => false,
    }
}
