//! 归档双写操作（design D6）：按 change **id** 读记录（未建档显式拒绝）→
//! **先目录改名**（active → archive 树 `YYYY-MM-DD-<name>`，目标已存在先查
//! 拒绝）**后 db 翻转**（status=archived + archived_at）。改名成功而翻转失败
//! → Err 呈现半完成态，重试经「archive 树定位命中 + db 仍 active」续半边分支
//! 仅补 db 翻转（不重复改名）。磁盘面目录名恒由 `record.name` 供给（id →
//! 记录 → name 分辨率单点）——`ChangeRecord.id` 与 `name` 均不随目录改名变。
//! sync 零 Tauri；磁盘路径全部经 [`Layout`](foundation::layout::Layout) 取得。
//! 另含归档忽略面搬运（[`stage_change_dir`]）：`openspec/changes/*` 被
//! gitignore 排除时 change 目录不随合入进入主仓，自执行根复制进 active 树，
//! 复制面无需提交。

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use specta::Type;

use foundation::layout::{resolve, Layout};

use crate::queries::{is_single_component_name, locate_change};
use crate::state::{ChangeStateStore, ChangeStatus};
use crate::write::now_millis;

/// 归档产出（IPC DTO）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveOutcome {
    pub name: String,
    /// 归档日期 UTC `YYYY-MM-DD`（本日；续半边命中带前缀目录时取前缀日期）
    pub archived_date: String,
}

/// 归档双写：id 读记录（未建档显式拒绝）→ active 树定位 → 目标冲突预检 →
/// 目录改名 → status 翻转；续半边分支（archive 树命中 + db 仍 active）仅补
/// 翻转。磁盘面目录名 / 后缀扫描恒由记录的 `name` 供给（id → 记录 → name
/// 分辨率单点，D7）；`id` 与 `name` 均不随改名变。
pub fn archive(
    layout: &Layout,
    store: &dyn ChangeStateStore,
    id: &str,
) -> Result<ArchiveOutcome, String> {
    let record = store
        .get_change(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("change \"{id}\" 未建档（无 ChangeRecord），不可归档"))?;
    let today = super::create::utc_date(now_millis());
    // 磁盘面名字自记录直供；目录名语义校验施于解析出的 name（id 为不透明串
    // 不做目录名语义校验）
    let name = record.name.as_str();
    if !is_single_component_name(name) {
        return Err(format!("非法 change 名: {name:?}（须为单分量名）"));
    }

    // active 树定位命中 → 常规双写路径
    let active_dir = layout.changes_root.join(name);
    if active_dir.is_dir() {
        let target_name = format!("{today}-{name}");
        let target_dir = layout.archive_root.join(&target_name);
        if target_dir.exists() {
            return Err(format!(
                "归档目标已存在: {}（请手工处置后重试）",
                target_dir.display()
            ));
        }
        fs::rename(&active_dir, &target_dir)
            .map_err(|error| format!("归档目录改名失败: {error}"))?;
        // 改名成功而翻转失败 → Err 呈现半完成态（重试走续半边分支仅补翻转）
        if let Err(error) = store.set_archived(id, now_millis()) {
            return Err(format!(
                "change \"{name}\" 归档目录改名已完成（{} → {}），但 db status 翻转失败: {error}；\
                 请重试归档以补齐 db 半边",
                active_dir.display(),
                target_dir.display()
            ));
        }
        return Ok(ArchiveOutcome {
            name: name.to_owned(),
            archived_date: today,
        });
    }

    // active 树缺失 → archive 树定位（精确名优先——无前缀同名目录命中
    // 续半边，archived_date 回落当日；其次 `YYYY-MM-DD-<name>` 前缀后缀匹配）
    match locate_archived_dir(layout, name) {
        Some((_archived_dir, prefix_date)) => {
            // 续半边分支：仅补 db 翻转（不重复改名）；已翻转则幂等成功
            if record.status != ChangeStatus::Archived {
                store
                    .set_archived(id, now_millis())
                    .map_err(|error| error.to_string())?;
            }
            Ok(ArchiveOutcome {
                name: name.to_owned(),
                archived_date: prefix_date.unwrap_or(today),
            })
        }
        // 未命中 Err 前的 worktree merge-first 前置（design D13）：带 worktree
        // 记录的 change 在 merge 前主仓两树必然未命中——显式引导 merge 优于
        // 泛化「目录未找到」；双写本体不触碰 worktree / branch（清理走 archive
        // 相位 Cleanup 步；归档翻转同时清零执行锚列）
        None if record.worktree.is_some() => Err(format!(
            "change \"{name}\" 的目录未在主仓出现（active / archive 两树未命中）：\
             请先将 worktree 分支 change/{name} merge 回主仓，再发起归档"
        )),
        None => Err(format!(
            "change \"{name}\" 目录未找到（active 与 archive 两棵树均未命中），不可归档"
        )),
    }
}

/// 归档忽略面搬运产出（进程内，不出线）：`copied` = 是否发生复制，`detail` =
/// 步 detail 摘要（跳过因 / 复制结果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveStageOutcome {
    pub copied: bool,
    pub detail: String,
}

/// 归档忽略面 change 目录搬运：`openspec/changes/*` 被 `.gitignore` 排除时，
/// change 目录（产物与 delta specs）不随 Commit / Merge 进入主仓——git 对忽略
/// 文件零感知，而 SpecSync 与 Seal 的主仓读面都要求 active 目录在 main root
/// 在场。主仓 active / archive 两树均未命中、且执行根（worktree 的 workspace
/// 根）目录在场时，原样复制进主仓 active 树（归档树父级一并建出）；复制面仍
/// 由排除面覆盖，无需也 MUST NOT 追加提交。legacy（无 worktree）、主仓已命中、
/// 执行根目录缺席三态幂等跳过（`detail` 记跳过因）。
pub fn stage_change_dir(
    layout: &Layout,
    store: &dyn ChangeStateStore,
    id: &str,
) -> Result<ArchiveStageOutcome, String> {
    let record = store
        .get_change(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("change \"{id}\" 未建档（无 ChangeRecord），无从搬运归档产物"))?;
    let name = record.name.as_str();
    if !is_single_component_name(name) {
        return Err(format!("非法 change 名: {name:?}（须为单分量名）"));
    }
    let Some(exec_root) = record.exec_root() else {
        return Ok(ArchiveStageOutcome {
            copied: false,
            detail: "legacy 记录无执行根，产物本在主仓".to_owned(),
        });
    };
    if locate_change(layout, None, name).is_some() {
        return Ok(ArchiveStageOutcome {
            copied: false,
            detail: "change 目录已在主仓（active / archive 树命中）".to_owned(),
        });
    }
    let source = resolve(Path::new(exec_root)).changes_root.join(name);
    if !source.is_dir() {
        return Ok(ArchiveStageOutcome {
            copied: false,
            detail: "执行根无 change 目录（无产物可搬运）".to_owned(),
        });
    }
    let target = layout.changes_root.join(name);
    // 归档树是 Seal 改名的目标父级（`fs::rename` 不建父链）；忽略面工作区
    // 可能从未落过 archive 目录，随搬运一并建出。
    fs::create_dir_all(&layout.archive_root).map_err(|error| {
        format!(
            "归档树目录创建失败（{}）: {error}",
            layout.archive_root.display()
        )
    })?;
    copy_dir_all(&source, &target).map_err(|error| {
        let _ = fs::remove_dir_all(&target);
        format!(
            "change 目录自执行根复制失败（{} → {}）: {error}",
            source.display(),
            target.display()
        )
    })?;
    Ok(ArchiveStageOutcome {
        copied: true,
        detail: format!("已自执行根复制 change 目录（{}）", source.display()),
    })
}

/// 整棵目录复制（目标父链按需创建；失败由调用方清理半成品）。
fn copy_dir_all(source: &Path, target: &Path) -> std::io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&path, &destination)?;
        } else {
            fs::copy(&path, &destination)?;
        }
    }
    Ok(())
}

/// archive 树定位：精确名优先，其次 `YYYY-MM-DD-<name>` 前缀后缀匹配；返回
/// （目录路径，前缀日期）。
fn locate_archived_dir(
    layout: &Layout,
    change: &str,
) -> Option<(std::path::PathBuf, Option<String>)> {
    let exact = layout.archive_root.join(change);
    if exact.is_dir() {
        return Some((exact, None));
    }
    let entries = fs::read_dir(&layout.archive_root).ok()?;
    for entry in entries.flatten() {
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if !is_dir {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let date = crate::queries::list::archive_prefix_date(&name);
        let suffix = date
            .as_ref()
            .and_then(|date| name.strip_prefix(date))
            .and_then(|rest| rest.strip_prefix('-'));
        if suffix == Some(change) {
            return Some((layout.archive_root.join(&name), date));
        }
    }
    None
}
