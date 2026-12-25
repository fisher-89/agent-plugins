use std::path::Path;

/// preamble 体量上限：超限截前 32KB（char 边界），尽力增强语义不炸 run。
const MAX_PREAMBLE_BYTES: usize = 32 * 1024;

/// 读 `<root>/AGENT.md`：存在逐字返回（超 32KB 截 char 边界前缀），缺席或
/// 任何读取失败（非 UTF-8、非 NotFound 的 IO 错误同列）返回 `None`——读取
/// 侧永不报错，`None` 即「本轮无系统提示词」的合法形态。
///
/// 调用方是组合根的会话首轮与存量补拍（每会话至多一次读取）；引擎执行体不读
/// 文件。
pub(crate) fn load(root: &Path) -> Option<String> {
    let agent_file_path_buf = root.join("AGENT.md");
    let text = std::fs::read_to_string(&agent_file_path_buf).ok()?;
    let agent_file_path = agent_file_path_buf.to_str().unwrap_or("AGENT.md");
    let truncate_text = truncate(&text);
    Some(format!(
        "<agent_md path=\"{agent_file_path}\">\n{truncate_text}\n</agent_md>"
    ))
}

/// 当前运行桌面端版本段：告知模型「当前运行的是哪个版本」，避免它读源码或
/// 提交记录时把尚未随该版本发布的改动当成已启用。版本号两侧空白裁剪后为空即
/// 缺席（不产出空段、不写占位符）。
pub(crate) fn version_segment(app_version: &str) -> Option<String> {
    let version = app_version.trim();
    if version.is_empty() {
        return None;
    }
    Some(format!(
        "<desktop_version version=\"{version}\">当前运行的桌面端版本为 {version}。\
         仓库源码与提交记录可能包含尚未随该版本发布的改动；\
         判断某项功能在当前运行版本是否已启用时，以本版本号为准。</desktop_version>"
    ))
}

/// 快照正文合成单点：非空段按「知识 → `AGENT.md` 段 → 运行版本段」以单空行
/// 连接（空串视同缺席，不 trim——`AGENT.md` 段逐字语义不许改动空白）；三段皆空
/// → 空串（无正文可冻结）。运行版本段允许单独成文：即便无知识、无 `AGENT.md`，
/// 有运行版本号时快照正文即该段。
///
/// 32KB 截断已在 [`load`] 内完成，本函数 MUST NOT 再截一次（两处截断必然在
/// 32KB 边界上漂移）。
pub(crate) fn freeze(knowledge: Option<&str>, agent_md: Option<&str>, app_version: &str) -> String {
    let version = version_segment(app_version);
    let mut segments: Vec<&str> = Vec::with_capacity(3);
    segments.extend(knowledge.filter(|text| !text.is_empty()));
    segments.extend(agent_md.filter(|text| !text.is_empty()));
    segments.extend(version.as_deref().filter(|text| !text.is_empty()));
    if segments.is_empty() {
        return String::new();
    }
    segments.join("\n\n")
}

/// 32KB 截断：超限时回退至不越界的 char 边界（逐字语义 = 前缀原文，不包装
/// 不改写）。
fn truncate(text: &str) -> String {
    if text.len() <= MAX_PREAMBLE_BYTES {
        return text.to_owned();
    }
    let mut end = MAX_PREAMBLE_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}
