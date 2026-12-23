use std::path::{Path, PathBuf};

/// 剥除 Windows 扩展长度前缀 `\\?\`（其余平台原样）；两侧一致化，避免
/// 「canonical root 带 `\\?\`、入参解析结果不带」的伪前缀失配。
fn strip_verbatim(path: &Path) -> PathBuf {
    let text = path.as_os_str().to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

/// 宽容 canonicalize：路径已存在按 std 解析（`..` 与符号链接一并收敛）；
/// 尾段不存在（write 新建文件场景）时自最深存在祖先 canonicalize 后拼回
/// 缺失尾段——缺失段不可能携带链接或 `..` 语义逃逸（拼回前父链已解析），
/// 逃逸只可能经已存在段发生，而已存在段已被解析。
fn canonicalize_lenient(path: &Path) -> Result<PathBuf, String> {
    if let Ok(canonical) = path.canonicalize() {
        return Ok(canonical);
    }
    let mut existing = path.to_path_buf();
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    loop {
        let Some(name) = existing.file_name().map(|name| name.to_os_string()) else {
            return Err("路径无可用祖先段".to_owned());
        };
        let Some(parent) = existing.parent() else {
            return Err("路径无可用祖先目录".to_owned());
        };
        missing.push(name);
        existing = parent.to_path_buf();
        if existing.symlink_metadata().is_ok() {
            break;
        }
    }
    let mut canonical = existing
        .canonicalize()
        .map_err(|e| format!("路径解析失败: {e}"))?;
    for segment in missing.into_iter().rev() {
        canonical.push(segment);
    }
    Ok(canonical)
}

/// 沙箱校验：`raw` 为模型给出的原始路径字符串（相对或绝对）。返回规范化
/// 后的 workspace 内路径，或拒绝原因。root 自身合法（canonical == root）。
/// 仅写面工具（write / edit）消费；只读四工具走 [`resolve`] 不做前缀校验。
///
/// 校验次序：root 先行 canonicalize（root 本身经符号链接落盘是合法形态，
/// 校验基准取解析后形态）→ 入参绝对则原样、相对则拼 root → 宽容
/// canonicalize → 前缀校验。
pub fn check(root: &Path, raw: &str) -> Result<PathBuf, String> {
    let root_canonical = root
        .canonicalize()
        .map_err(|e| format!("workspace root 解析失败: {e}"))?;
    let root_canonical = strip_verbatim(&root_canonical);
    let candidate = {
        let raw_path = Path::new(raw);
        if raw_path.is_absolute() {
            raw_path.to_path_buf()
        } else {
            root.join(raw_path)
        }
    };
    let canonical = strip_verbatim(&canonicalize_lenient(&candidate)?);
    if canonical == root_canonical || canonical.starts_with(&root_canonical) {
        Ok(canonical)
    } else {
        Err(format!("路径越出 workspace root: {raw}"))
    }
}

/// 只读工具路径解析：相对路径拼 root、绝对路径原样，经宽容 canonicalize 收敛
/// `..` 与符号链接；不做 workspace root 前缀校验——只读四工具（read / grep /
/// glob / ls）不限制工作区。解析失败回落未规范化路径，由执行体自行报读取错误。
pub fn resolve(root: &Path, raw: &str) -> PathBuf {
    let raw_path = Path::new(raw);
    let candidate = if raw_path.is_absolute() {
        raw_path.to_path_buf()
    } else {
        root.join(raw_path)
    };
    let resolved = canonicalize_lenient(&candidate).unwrap_or(candidate);
    strip_verbatim(&resolved)
}
