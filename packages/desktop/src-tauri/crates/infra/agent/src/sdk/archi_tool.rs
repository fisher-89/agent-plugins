//! 架构工具执行体：五只读 + 三写（两模型写 + 一契约产物写）。
//!
//! 只读面：`archi_detail`（定位：纯 FQN，三份资产一次给全）、`archi_search`（发现：三 scope）、
//! `archi_resolve`（坐标：文件 / 目录 / 集合 → 归属 · 区域 · 资产在盘 · 缺口 · 一跳）、
//! `archi_trace`（拓扑：多跳 / 最短路 / 子树聚合 / 元素对边事实）与 `archi_check`（判定：问题 +
//! 位置 + 原因，含三类生成物差异）。
//!
//! 写面：`archi_element`（元素 upsert / delete，可内联出边）、`archi_relation`（单条关系
//! upsert / delete）与 `archi_contract`（契约产物两阶段：`bootstrap` 起草 / `generate` 渲染
//! 写盘）。两模型写的落盘链固定为「E1 入参解析与硬闸 → E2 结构诊断前置 → `plan_*`（零写盘）
//! → 目标文件过 `ProtectRules` → `write_atomic` 落盘 → 三通道响应装配」，任一前置失败即零落盘。
//! 写面 MUST NOT 自拼 TOML、MUST NOT 重实现任一判据（`path` 形态 / `kind × path` 基数 /
//! `apis` / `types` 值面全归 parser 与 `archi::edit` 的自证链）。
//!
//! 契约产物写面：`archi_contract(action = "generate")` 串接三个既有单点——
//! `archi::workspace_render`（渲染，纯读）→ 逐份 `ProtectRules::evaluate_target`（同一规则集，
//! 任一份命中即整批零写盘）→ `archi::ArtifactWriter` 端口（壳层注入的唯一实现委托
//! `write_artifacts` 写盘单点）。执行体 MUST NOT 重实现渲染、比对或写盘，MUST NOT 出现第二份
//! 生成物 `fs::write`。
//!
//! 八支共用同一 per-turn 上下文（组合根铸造，轮 root = 会话 cwd；change 会话即 worktree），
//! 经 `LoopTurn` 携带。响应经 `archi::dto` / `archi::resolve` / `archi::trace_*` /
//! `archi::edit` 单点投影（MUST NOT 在此另拼一份 JSON；`archi_contract` 的三字段响应是工具
//! 响应层的拼装，不进 DTO / bindings）；坏模型 / 参数缺失一律 `Err`（loop 侧 is_error 回灌，
//! 不 panic）。出口收口：六支走既有 L1 单结果上限（禁第二份上限实现），`archi_resolve` /
//! `archi_trace` 两支免截断——它们自带上限（`truncated` + 计数位），按字节截断只会产出
//! 不可解析的半截 JSON。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use archi::dto::{ApiStatus, ElementKind, GateTier, SearchScope};
use archi::edit::{ElementSpec, RelationSpec, WriteAction, WriteOutcome};
use serde_json::Value;

use crate::sdk::archi_drift_view::{check_problems, CheckScope};
use crate::sdk::mount::WRITE_LIMITS;
use crate::sdk::protect::ProtectRules;
use crate::sdk::{atomic, tools};

/// `archi_trace` 的动作词表（工具面的封闭四值；领域面是四个独立 op）。
const TRACE_ACTIONS: [&str; 4] = ["expand", "path", "subtree", "edge"];

/// 架构工具执行上下文（per-turn 铸造：轮 root + 写入保护规则 + 生成物写盘端口）。
pub(crate) struct ArchiContext {
    root: PathBuf,
    /// 写入保护规则（写臂在落点解析后判定、契约产物臂在写盘前逐份判定；读臂零消费）
    protect: Option<ProtectRules>,
    /// 生成物写盘端口（`archi_contract(generate)` 的唯一写盘通路；读臂零消费）
    writer: Option<Arc<dyn archi::ArtifactWriter>>,
}

impl ArchiContext {
    /// 上下文构造（泵起播按名字清单含 archi 工具名铸造；`root` = 会话 cwd）。
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            protect: None,
            writer: None,
        }
    }

    /// 轮 root 的字符串形态（契约的值位没有「路径」标量，坐标 / 拓扑两臂收 `&str`）。
    fn root_str(&self) -> Result<&str, String> {
        self.root
            .to_str()
            .ok_or_else(|| "工作区根路径不是合法 UTF-8".to_owned())
    }

    /// 接线写入保护规则（装配侧单点：`session_pump` 在 `ProtectRules` 装配之后调用）。
    pub(crate) fn with_protect(self, rules: ProtectRules) -> Self {
        Self {
            protect: Some(rules),
            ..self
        }
    }

    /// 接线生成物写盘端口（与 `with_protect` 同型：同一处装配、同一次铸造）。
    pub(crate) fn with_writer(self, writer: Option<Arc<dyn archi::ArtifactWriter>>) -> Self {
        Self { writer, ..self }
    }

    /// 执行体：八支按名字分派；未知名 `Err`。输出紧凑 JSON 后过 L1 收口。
    ///
    /// **坐标 / 拓扑两面免收口**：`archi_resolve` / `archi_trace` 的上限归领域层
    /// （`truncated` + 计数位；`nodes ≤ 120` / `edges ≤ 240` / `elements ≤ 100`），它们的
    /// 合法读数本就会超 `tools::MAX_RESULT_BYTES`——按字节截断只会产出不可解析的半截
    /// JSON（spec：「上限用 `truncated` 表达而非截断 JSON」）。其余六支仍走同一 L1 单点。
    pub(crate) async fn execute(&self, name: &str, input: &Value) -> Result<String, String> {
        let payload = match name {
            tools::ARCHI_DETAIL_TOOL => self.detail_payload(input)?,
            tools::ARCHI_SEARCH_TOOL => self.search_payload(input)?,
            tools::ARCHI_RESOLVE_TOOL => self.resolve_payload(input)?,
            tools::ARCHI_TRACE_TOOL => self.trace_payload(input)?,
            tools::ARCHI_CHECK_TOOL => self.check_payload(input)?,
            tools::ARCHI_ELEMENT_TOOL => self.element_payload(input)?,
            tools::ARCHI_RELATION_TOOL => self.relation_payload(input)?,
            tools::ARCHI_CONTRACT_TOOL => self.contract_payload(input)?,
            other => return Err(format!("未知架构工具: {other}")),
        };
        let text = serde_json::to_string(&payload)
            .map_err(|error| format!("架构工具结果序列化失败: {error}"))?;
        if matches!(name, tools::ARCHI_RESOLVE_TOOL | tools::ARCHI_TRACE_TOOL) {
            return Ok(text);
        }
        Ok(tools::cap_result(text))
    }

    /// `archi_detail`：`element` 必填（纯 FQN 工具）。空白 / 缺席即 `Err` 并指路
    /// `archi_resolve`（坐标）/ `archi_search`（发现）；`file` / `files` / `dirs` 一类未知键
    /// **显式点名拒绝**——只加 `required` 拦不住「同时传 element 与 file」时的静默忽略。
    fn detail_payload(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned())?;
        for key in ["file", "files", "dirs", "path", "dir"] {
            if object.contains_key(key) {
                return Err(format!(
                    "未知入参 `{key}`：archi_detail 只接受 element（纯 FQN）——文件 / 目录 / 集合的坐标问题用 archi_resolve"
                ));
            }
        }
        let unknown: Vec<&str> = object
            .keys()
            .map(String::as_str)
            .filter(|key| *key != "element")
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "未知入参 {}：archi_detail 只接受 element（纯 FQN）——文件 / 目录 / 集合的坐标问题用 archi_resolve，不知道 FQN 用 archi_search",
                unknown.join(" / ")
            ));
        }
        let element = object
            .get("element")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|element| !element.is_empty())
            .ok_or_else(|| {
                "入参缺失或为空: element（必填：元素 FQN）——坐标问题（文件 / 目录）用 archi_resolve，不知道 FQN 用 archi_search".to_owned()
            })?;
        archi::dto::module_detail(&self.root, element).and_then(to_value)
    }

    /// `archi_search`：`query` 必填（空白即 `Err`）、`scope` 缺省 `all`。
    fn search_payload(&self, input: &Value) -> Result<Value, String> {
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .ok_or_else(|| "入参缺失或非字符串字段: query".to_owned())?;
        let scope = match input.get("scope").and_then(Value::as_str) {
            Some(raw) => SearchScope::parse(raw)?,
            None => SearchScope::All,
        };
        archi::dto::search(&self.root, query, scope).and_then(to_value)
    }

    /// `archi_resolve`：键集校验（至少一键、词汇外键拒）→ `archi::resolve` → `to_value`。
    fn resolve_payload(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned())?;
        let unknown: Vec<&str> = object
            .keys()
            .map(String::as_str)
            .filter(|key| !matches!(*key, "files" | "dirs" | "elements" | "includeFiles"))
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "未知入参 {}（合法键：files / dirs / elements / includeFiles）",
                unknown.join(" / ")
            ));
        }
        let files = string_list(object.get("files"), "files")?;
        let dirs = string_list(object.get("dirs"), "dirs")?;
        let elements = string_list(object.get("elements"), "elements")?;
        if files.is_empty() && dirs.is_empty() && elements.is_empty() {
            return Err(
                "入参缺失：files / dirs / elements 至少给一个（repo 相对文件路径 / 目录 / 元素 FQN）"
                    .to_owned(),
            );
        }
        let include_files = match object.get("includeFiles") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(value)) => *value,
            Some(_) => return Err("includeFiles 必须是布尔值".to_owned()),
        };
        archi::resolve(
            self.root_str()?,
            archi::ResolveInput {
                files,
                dirs,
                elements,
                include_files,
            },
        )
        .and_then(to_value)
    }

    /// `archi_trace`：`action` 四值 + 各动作必填校验 → 对应的 `archi::trace_*` →
    /// `to_value` → **补 `action` 键**（四个 `*Report` 是契约类型，动作词表在本层）。
    ///
    /// `direction` 的取值面**按动作分**（在本层判、领域层不收窄）：`expand` 收 `in` / `out` /
    /// `both`（缺省 `both`），`path` 只收 `in` / `out`（缺省 `out`）——`both` 落到 `path` 即
    /// `Err` 点名两个合法值，MUST NOT 静默归一成出向。
    fn trace_payload(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned())?;
        let unknown: Vec<&str> = object
            .keys()
            .map(String::as_str)
            .filter(|key| {
                !matches!(
                    *key,
                    "action" | "element" | "from" | "to" | "direction" | "depth"
                )
            })
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "未知入参 {}（合法键：action / element / from / to / direction / depth）",
                unknown.join(" / ")
            ));
        }
        let action = object
            .get("action")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|action| TRACE_ACTIONS.contains(action))
            .ok_or_else(|| {
                format!(
                    "入参缺失或非法: action（合法值：{}）",
                    TRACE_ACTIONS.join(" / ")
                )
            })?
            .to_owned();
        let direction = match object.get("direction").and_then(Value::as_str) {
            None | Some("") => None,
            Some("in") => Some(archi::TraceDirection::In),
            Some("out") => Some(archi::TraceDirection::Out),
            Some("both") => Some(archi::TraceDirection::Both),
            Some(other) => {
                return Err(format!(
                    "非法 direction: {other}（合法值：in / out / both）"
                ))
            }
        };
        let depth = match object.get("depth") {
            None | Some(Value::Null) => 1,
            Some(value) => match value.as_u64() {
                Some(depth) if (1..=3).contains(&depth) => depth as i64,
                _ => return Err("depth 必须是 1..3 的整数".to_owned()),
            },
        };
        let text = |key: &str| -> Option<String> {
            object
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let root = self.root_str()?;
        let payload = match action.as_str() {
            "expand" => {
                let element = text("element")
                    .ok_or_else(|| "入参缺失: element（expand 必填：元素 FQN）".to_owned())?;
                to_value(archi::trace_expand(
                    root,
                    archi::ExpandRequest {
                        element,
                        direction: direction.unwrap_or(archi::TraceDirection::Both),
                        depth,
                    },
                )?)
            }
            "path" => {
                // `path` 只收 `in` / `out`（`both` 归 `expand`）：静默归一成出向会把
                // 「入向链」读成「无链」，所以这里显式拒并点名两个合法值。
                if matches!(direction, Some(archi::TraceDirection::Both)) {
                    return Err(
                        "非法 direction: both（path 动作只收 in / out；both 是 expand 的取值）"
                            .to_owned(),
                    );
                }
                let from = text("from")
                    .ok_or_else(|| "入参缺失: from（path 必填：起点 FQN）".to_owned())?;
                let to =
                    text("to").ok_or_else(|| "入参缺失: to（path 必填：终点 FQN）".to_owned())?;
                to_value(archi::trace_path(
                    root,
                    archi::PathRequest {
                        from,
                        to,
                        direction: direction.unwrap_or(archi::TraceDirection::Out),
                    },
                )?)
            }
            "subtree" => {
                let element = text("element")
                    .ok_or_else(|| "入参缺失: element（subtree 必填：元素 FQN）".to_owned())?;
                to_value(archi::trace_subtree(
                    root,
                    archi::SubtreeRequest { element },
                )?)
            }
            "edge" => {
                let from = text("from")
                    .ok_or_else(|| "入参缺失: from（edge 必填：起点 FQN）".to_owned())?;
                let to =
                    text("to").ok_or_else(|| "入参缺失: to（edge 必填：终点 FQN）".to_owned())?;
                to_value(archi::trace_edge(root, archi::EdgeRequest { from, to })?)
            }
            other => {
                return Err(format!(
                    "非法 action: {other}（合法值：{}）",
                    TRACE_ACTIONS.join(" / ")
                ))
            }
        };
        let mut payload = payload?;
        if let Value::Object(object) = &mut payload {
            object.insert("action".to_owned(), Value::String(action));
        }
        Ok(payload)
    }

    /// `archi_check`：零参恒全仓；`elements` / `files` 判定后过滤（`passed` / `status` 恒按
    /// 全量）；退役的 `scope` 键显式拒并点名合法键。响应由
    /// [`crate::sdk::archi_drift_view::check_problems`] 单点投影（执行体零拼装）。
    fn check_payload(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned())?;
        if object.contains_key("scope") {
            return Err(
                "scope 已退役：archi_check 恒全仓判定（合法键：elements / files；要缩小读数请给元素或路径）"
                    .to_owned(),
            );
        }
        let unknown: Vec<&str> = object
            .keys()
            .map(String::as_str)
            .filter(|key| !matches!(*key, "elements" | "files"))
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "未知入参 {}（合法键：elements / files）",
                unknown.join(" / ")
            ));
        }
        let elements = string_list(object.get("elements"), "elements")?;
        let files = string_list(object.get("files"), "files")?;
        let report = archi::drift::check(archi::drift::CheckInput {
            root: &self.root,
            change: None,
            cancel: foundation::cancel::CancelFlag::never(),
        })
        .map_err(|error| error.message())?;
        // 生成物比对与 IPC `archi_api_check` 同源；它失败即本工具 `Err`
        // （MUST NOT `.ok()` 吞成空三列——那会把「比对坏了」说成「三列都干净」）
        let artifacts = archi::api::artifact_check(&self.root).map_err(|error| error.message())?;
        let scope =
            (!elements.is_empty() || !files.is_empty()).then_some(CheckScope { elements, files });
        Ok(check_problems(&report, &artifacts, scope.as_ref()))
    }

    /// `archi_contract`：两阶段（`bootstrap` 起草 / `generate` 渲染写盘）。
    ///
    /// - `bootstrap`：`element` 必填，出**双草稿** `{ schema, doc }`（零写盘；形态归
    ///   `desktop-archi-api`）。
    /// - `generate`：渲染（纯读）→ 逐份过同一 `ProtectRules` → 端口委托写盘。三步任一步失败
    ///   即零写盘；端口 / `protect` 缺席即 `Err`（装配缺失，生产不可达）。任一份命中保护即
    ///   整批零写盘、冲突进 `conflicts`（工具仍 `Ok`：冲突要 agent 转告用户处置）；零产出是
    ///   正常（`render_all` 对无 schema / 接口面留白 / 入口未解析的元素一律跳过）。
    fn contract_payload(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned())?;
        let unknown: Vec<&str> = object
            .keys()
            .map(String::as_str)
            .filter(|key| !matches!(*key, "action" | "element"))
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "未知入参 {}（合法键：action / element）",
                unknown.join(" / ")
            ));
        }
        let action = object
            .get("action")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|action| !action.is_empty())
            .ok_or_else(|| "入参缺失: action（合法值：bootstrap / generate）".to_owned())?;
        let element = object
            .get("element")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|element| !element.is_empty());
        match action {

            "bootstrap" => {
                let element = element.ok_or_else(|| {
                    "入参缺失: element（bootstrap 必填：元素 FQN）".to_owned()
                })?;
                let drafts = archi::api::bootstrap(&self.root, element)
                    .map_err(|error| error.message())?;
                Ok(serde_json::json!({
                    "schema": drafts.schema,
                    "doc": drafts.doc,
                }))
            }
            "generate" => {
                if element.is_some() {
                    return Err(
                        "generate 不接受 element（root 取本会话 cwd）——两动作互斥：bootstrap 要 element、generate 不要"
                            .to_owned(),
                    );
                }
                self.generate_artifacts()
            }
            other => Err(format!(
                "未知 action: {other}（合法值：bootstrap / generate；要读判据与生成物差异用 archi_check）"
            )),
        }
    }

    /// `generate` 支：渲染 → 逐份保护 → 端口写盘（三步任一失败即零写盘）。
    fn generate_artifacts(&self) -> Result<Value, String> {
        let writer = self.writer.as_deref().ok_or_else(|| {
            format!(
                "生成物写盘端口未装配（{} 仅在装配侧接线后可用；生产不可达）",
                tools::ARCHI_CONTRACT_TOOL
            )
        })?;
        let files = archi::workspace_render(&self.root).map_err(|error| error.message())?;
        let rules = self.protect.as_ref().ok_or_else(|| {
            format!(
                "写入保护规则未装配（{} 仅在装配侧接线后可用；生产不可达）",
                tools::ARCHI_CONTRACT_TOOL
            )
        })?;
        let conflicts: Vec<Value> = files
            .iter()
            .filter_map(|file| {
                rules
                    .evaluate_target(tools::ARCHI_CONTRACT_TOOL, &file.path)
                    .map(|reason| {
                        serde_json::json!({
                            "path": archi::display(&self.root, &file.path),
                            "reason": reason,
                        })
                    })
            })
            .collect();
        if !conflicts.is_empty() {
            return Ok(serde_json::json!({
                "written": [],
                "unchanged": [],
                "conflicts": conflicts,
            }));
        }
        let outcome = writer.write(&self.root, &files)?;
        Ok(serde_json::json!({
            "written": outcome.written,
            "unchanged": outcome.unchanged,
            "conflicts": [],
        }))
    }

    /// `archi_element`：E1 入参解析与硬闸 → E2 诊断前置 → `plan_*`（零写盘）→ 保护闸 →
    /// 原子落盘 → 三通道响应装配。
    fn element_payload(&self, input: &Value) -> Result<Value, String> {
        let parsed = ElementWriteInput::parse(input)?;
        self.ensure_model_clean()?;
        let outcome = match parsed.action {
            WriteAction::Delete => archi::edit::plan_element_delete(
                &self.root,
                &parsed.element,
                parsed.cascade,
                parsed.expect.as_deref(),
            ),
            WriteAction::Upsert => archi::edit::plan_element_upsert(&self.root, &parsed.spec()),
        }
        .map_err(|error| error.message())?;
        self.commit(tools::ARCHI_ELEMENT_TOOL, &outcome)?;
        Ok(self.element_response(&parsed, &outcome))
    }

    /// `archi_relation`：同一落盘链；响应是薄形（一次写只动一条边，不付全量重解析）。
    fn relation_payload(&self, input: &Value) -> Result<Value, String> {
        let parsed = RelationWriteInput::parse(input)?;
        self.ensure_model_clean()?;
        let outcome = match parsed.action {
            WriteAction::Delete => archi::edit::plan_relation_delete(
                &self.root,
                &parsed.from,
                &parsed.to,
                parsed.expect.as_deref(),
            ),
            WriteAction::Upsert => archi::edit::plan_relation_upsert(
                &self.root,
                &parsed.from,
                &parsed.to,
                parsed.desc.as_ref().map(|change| change.as_deref()),
                parsed.apis.as_deref(),
                parsed.types.as_deref(),
                parsed.expect.as_deref(),
            ),
        }
        .map_err(|error| error.message())?;
        self.commit(tools::ARCHI_RELATION_TOOL, &outcome)?;
        Ok(serde_json::json!({
            "warnings": &outcome.warnings,
            "action": parsed.action.as_str(),
            "from": &parsed.from,
            "to": &parsed.to,
            "file": archi::display(&self.root, &outcome.write.file),
            "hash": &outcome.write.hash,
            "created": outcome.created,
            "changed": &outcome.changed,
            "reordered": &outcome.reordered,
        }))
    }

    /// E2 前置读数：模型已有结构诊断即 `Err`（`dto::graph_diagnostics_error` 的全量形
    /// ——诊断渲染是四个消费面共用的单点，MUST NOT 为写工具另写第二份）。
    fn ensure_model_clean(&self) -> Result<(), String> {
        let graph =
            archi::dto::graph_view(&self.root).map_err(|error| format!("模型读取失败：{error}"))?;
        if graph.diagnostics.is_empty() {
            return Ok(());
        }
        Err(archi::dto::graph_diagnostics_error(&graph.diagnostics))
    }

    /// 保护闸 + 落盘：目标文件只有 `plan_*` 之后才知道，故在执行体内判定（同一
    /// `ProtectRules`、同一拒串族）；`protect` 缺席即 `Err`（生产不可达——装配侧恒接线）。
    fn commit(&self, tool: &str, outcome: &WriteOutcome) -> Result<(), String> {
        let rules = self.protect.as_ref().ok_or_else(|| {
            format!("写入保护规则未装配（{tool} 仅在装配侧接线后可用；生产不可达）")
        })?;
        if let Some(denial) = rules.evaluate_target(tool, &outcome.write.file) {
            return Err(denial);
        }
        atomic::write_atomic(&outcome.write.file, &outcome.write.content)
    }

    /// 元素写面的响应（三通道：`warnings` / `changed` / 计数；`file` 为 repo 相对 POSIX）。
    ///
    /// `reordered` 照带（规范化已在 `apply_*` 内完成，零额外解析、零计数重算）。
    fn element_response(&self, parsed: &ElementWriteInput, outcome: &WriteOutcome) -> Value {
        serde_json::json!({
            "warnings": &outcome.warnings,
            "action": parsed.action.as_str(),
            "element": &parsed.element,
            "file": archi::display(&self.root, &outcome.write.file),
            "hash": &outcome.write.hash,
            "created": outcome.created,
            "changed": &outcome.changed,
            "relations": outcome.relations,
            "counts": outcome.counts,
            "model": outcome.model,
            "reordered": &outcome.reordered,
        })
    }
}

/// `archi_element` 的 E1 解析产物（私有）：动作 + 字段面三态 + 内联出边 + 落点 + 乐观锁。
struct ElementWriteInput {
    action: WriteAction,
    element: String,
    kind: Option<ElementKind>,
    gate: Option<GateTier>,
    api: Option<ApiStatus>,
    entry: Option<Option<String>>,
    path: Option<Vec<String>>,
    doc: Option<Option<String>>,
    summary: Option<Option<String>>,
    metadata: Option<BTreeMap<String, String>>,
    relations: Vec<RelationSpec>,
    expect: Option<String>,
    file: Option<String>,
    create: bool,
    cascade: bool,
}

impl ElementWriteInput {
    /// E1：值域 / 上限 / 必填逐项检查，**一次报全**（`；` 分隔；值域违例点名合法值、上限
    /// 违例点名字段与上限）。不做语义判断——批量四条、祖先、端点、落点全在 `plan_*`。
    fn parse(input: &Value) -> Result<Self, String> {
        let Some(object) = input.as_object() else {
            return Err("入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned());
        };
        let mut problems: Vec<String> = Vec::new();
        let action = action_of(object.get("action"), "action", &mut problems);
        let element = required_text(object.get("element"), "element", &mut problems)
            .map(|text| bounded("element", text, WRITE_LIMITS.fqn, &mut problems));
        let kind = optional_domain(
            object.get("kind"),
            "kind",
            &ElementKind::ALL,
            ElementKind::as_str,
            &mut problems,
        );
        let gate = optional_domain(
            object.get("gate"),
            "gate",
            &GateTier::ALL,
            GateTier::as_str,
            &mut problems,
        );
        let api = optional_domain(
            object.get("api"),
            "api",
            &ApiStatus::ALL,
            ApiStatus::as_str,
            &mut problems,
        );
        let entry = optional_nullable_text(
            object.get("entry"),
            "entry",
            WRITE_LIMITS.pointer,
            &mut problems,
        );
        let path = optional_text_list(
            object.get("path"),
            "path",
            WRITE_LIMITS.path_item,
            Some(WRITE_LIMITS.path_items),
            &mut problems,
        );
        let doc = optional_nullable_text(
            object.get("doc"),
            "doc",
            WRITE_LIMITS.pointer,
            &mut problems,
        );
        let summary = optional_nullable_text(
            object.get("summary"),
            "summary",
            WRITE_LIMITS.text,
            &mut problems,
        );
        let metadata = optional_metadata(object.get("metadata"), &mut problems);
        let relations = parse_relations(object.get("relations"), &mut problems);
        let expect = expect_of(object.get("expect"), &mut problems);
        let file = optional_text(object.get("file"), "file", WRITE_LIMITS.file, &mut problems);
        let create = flag(object.get("create"), "create", &mut problems);
        let cascade = flag(object.get("cascade"), "cascade", &mut problems);
        if cascade && action != Some(WriteAction::Delete) {
            problems.push(
                "cascade 仅 action = delete（action = upsert 时不得给 cascade = true）".to_owned(),
            );
        }
        if !problems.is_empty() {
            return Err(problems.join("；"));
        }
        Ok(ElementWriteInput {
            action: action.unwrap_or_default(),
            element: element.unwrap_or_default(),
            kind,
            gate,
            api,
            entry,
            path,
            doc,
            summary,
            metadata,
            relations,
            expect,
            file,
            create,
            cascade,
        })
    }

    /// 解析产物 → 引擎规格（零改写：字段面逐位搬运）。
    fn spec(&self) -> ElementSpec {
        ElementSpec {
            fqn: self.element.clone(),
            kind: self.kind,
            gate: self.gate,
            api: self.api,
            entry: self.entry.clone(),
            path: self.path.clone(),
            doc: self.doc.clone(),
            summary: self.summary.clone(),
            metadata: self.metadata.clone(),
            relations: self.relations.clone(),
            file: self.file.clone(),
            create: self.create,
            expect: self.expect.clone(),
        }
    }
}

/// `archi_relation` 的 E1 解析产物（私有）：动作 + 两端点 + 三态字段 + 乐观锁。
struct RelationWriteInput {
    action: WriteAction,
    from: String,
    to: String,
    desc: Option<Option<String>>,
    apis: Option<Vec<String>>,
    types: Option<Vec<String>>,
    expect: Option<String>,
}

impl RelationWriteInput {
    /// E1：同一「一次报全」纪律（见 [`ElementWriteInput::parse`]）。
    fn parse(input: &Value) -> Result<Self, String> {
        let Some(object) = input.as_object() else {
            return Err("入参必须是 JSON 对象（字段面见本工具 parameters）".to_owned());
        };
        let mut problems: Vec<String> = Vec::new();
        let action = action_of(object.get("action"), "action", &mut problems);
        let from = required_text(object.get("from"), "from", &mut problems)
            .map(|text| bounded("from", text, WRITE_LIMITS.fqn, &mut problems));
        let to = required_text(object.get("to"), "to", &mut problems)
            .map(|text| bounded("to", text, WRITE_LIMITS.fqn, &mut problems));
        let desc =
            optional_nullable_text(object.get("desc"), "desc", WRITE_LIMITS.text, &mut problems);
        let apis = optional_text_list(
            object.get("apis"),
            "apis",
            WRITE_LIMITS.relation_api,
            None,
            &mut problems,
        );
        let types = optional_text_list(
            object.get("types"),
            "types",
            WRITE_LIMITS.relation_api,
            None,
            &mut problems,
        );
        let expect = expect_of(object.get("expect"), &mut problems);
        if !problems.is_empty() {
            return Err(problems.join("；"));
        }
        Ok(RelationWriteInput {
            action: action.unwrap_or_default(),
            from: from.unwrap_or_default(),
            to: to.unwrap_or_default(),
            desc,
            apis,
            types,
            expect,
        })
    }
}

/// 词表拼接（`/` 分隔；值域文案与 schema `enum` 同源，零手抄字面量）。
fn vocabulary(words: impl IntoIterator<Item = &'static str>) -> String {
    words.into_iter().collect::<Vec<&str>>().join(" / ")
}

/// 长度上限检查（超限记一条违例，返回值原样供后续装配）。
fn bounded(name: &str, text: String, limit: usize, problems: &mut Vec<String>) -> String {
    let length = text.chars().count();
    if length > limit {
        problems.push(format!("{name} 超上限（{length} > {limit} 字符）"));
    }
    text
}

/// 必填字符串（缺失 / 空白 / 非字符串各一条违例）。
fn required_text(value: Option<&Value>, name: &str, problems: &mut Vec<String>) -> Option<String> {
    match value {
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
        Some(Value::String(_)) => {
            problems.push(format!("{name} 不得为空白"));
            None
        }
        Some(_) => {
            problems.push(format!("{name} 必须是字符串"));
            None
        }
        None => {
            problems.push(format!("{name} 必填"));
            None
        }
    }
}

/// 可选字符串（缺失 / `null` ⇒ `None`）。
fn optional_text(
    value: Option<&Value>,
    name: &str,
    limit: usize,
    problems: &mut Vec<String>,
) -> Option<String> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(bounded(name, text.clone(), limit, problems)),
        Some(_) => {
            problems.push(format!("{name} 必须是字符串"));
            None
        }
    }
}

/// 可清空字符串的三态（缺失 = 不动、`null` = 清键、字符串 = 设值）。
fn optional_nullable_text(
    value: Option<&Value>,
    name: &str,
    limit: usize,
    problems: &mut Vec<String>,
) -> Option<Option<String>> {
    match value {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(text)) => Some(Some(bounded(name, text.clone(), limit, problems))),
        Some(_) => {
            problems.push(format!("{name} 必须是字符串或 null"));
            None
        }
    }
}

/// 可清空字符串清单（缺失 = 不动、`null` / `[]` = 清键；`items_limit = None` = 条数不设上限）。
fn optional_text_list(
    value: Option<&Value>,
    name: &str,
    item_limit: usize,
    items_limit: Option<usize>,
    problems: &mut Vec<String>,
) -> Option<Vec<String>> {
    match value {
        None => None,
        Some(Value::Null) => Some(Vec::new()),
        Some(Value::Array(items)) => {
            if let Some(items_limit) = items_limit {
                if items.len() > items_limit {
                    problems.push(format!(
                        "{name} 超上限（{} 项 > {items_limit}）",
                        items.len()
                    ));
                }
            }
            let mut values: Vec<String> = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                match item.as_str() {
                    Some(text) => values.push(bounded(
                        &format!("{name}[{index}]"),
                        text.to_owned(),
                        item_limit,
                        problems,
                    )),
                    None => problems.push(format!("{name}[{index}] 必须是字符串")),
                }
            }
            Some(values)
        }
        Some(_) => {
            problems.push(format!("{name} 必须是字符串数组或 null"));
            None
        }
    }
}

/// 可清空元数据表（缺失 = 不动、`null` / `{}` = 清键；值 MUST 是字符串）。
fn optional_metadata(
    value: Option<&Value>,
    problems: &mut Vec<String>,
) -> Option<BTreeMap<String, String>> {
    match value {
        None => None,
        Some(Value::Null) => Some(BTreeMap::new()),
        Some(Value::Object(entries)) => {
            if entries.len() > WRITE_LIMITS.metadata_items {
                problems.push(format!(
                    "metadata 超上限（{} 项 > {}）",
                    entries.len(),
                    WRITE_LIMITS.metadata_items
                ));
            }
            let mut values: BTreeMap<String, String> = BTreeMap::new();
            for (key, entry) in entries.iter() {
                if key.chars().count() > WRITE_LIMITS.metadata_key {
                    problems.push(format!(
                        "metadata 键 {key:?} 超上限（{} > {} 字符）",
                        key.chars().count(),
                        WRITE_LIMITS.metadata_key
                    ));
                }
                match entry.as_str() {
                    Some(text) => {
                        let length = text.chars().count();
                        if length > WRITE_LIMITS.metadata_value {
                            problems.push(format!(
                                "metadata[{key:?}] 超上限（{length} > {} 字符）",
                                WRITE_LIMITS.metadata_value
                            ));
                        }
                        values.insert(key.clone(), text.to_owned());
                    }
                    None => problems.push(format!("metadata[{key:?}] 的值必须是字符串")),
                }
            }
            Some(values)
        }
        Some(_) => {
            problems.push("metadata 必须是对象或 null".to_owned());
            None
        }
    }
}

/// 内联出边清单（缺失 / `null` = 出边不动；同批重复 `to` 与 delete 带字段的违例在
/// 引擎侧 `plan_*` 判——此处只管类型与上限）。
fn parse_relations(value: Option<&Value>, problems: &mut Vec<String>) -> Vec<RelationSpec> {
    let items = match value {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Array(items)) => items,
        Some(_) => {
            problems.push("relations 必须是数组".to_owned());
            return Vec::new();
        }
    };
    if items.len() > WRITE_LIMITS.relations {
        problems.push(format!(
            "relations 超上限（{} 项 > {}）",
            items.len(),
            WRITE_LIMITS.relations
        ));
    }
    let mut relations: Vec<RelationSpec> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let name = format!("relations[{}]", index + 1);
        let Some(entry) = item.as_object() else {
            problems.push(format!("{name} 必须是对象"));
            continue;
        };
        let Some(to) = required_text(entry.get("to"), &format!("{name}.to"), problems) else {
            continue;
        };
        let to = bounded(&format!("{name}.to"), to, WRITE_LIMITS.fqn, problems);
        let desc = optional_nullable_text(
            entry.get("desc"),
            &format!("{name}.desc"),
            WRITE_LIMITS.text,
            problems,
        );
        let apis = optional_text_list(
            entry.get("apis"),
            &format!("{name}.apis"),
            WRITE_LIMITS.relation_api,
            None,
            problems,
        );
        let types = optional_text_list(
            entry.get("types"),
            &format!("{name}.types"),
            WRITE_LIMITS.relation_api,
            None,
            problems,
        );
        let action = match entry.get("action") {
            None | Some(Value::Null) => WriteAction::Upsert,
            Some(Value::String(raw)) => WriteAction::parse(raw).unwrap_or_else(|| {
                problems.push(format!(
                    "{name}.action 非法值 {raw:?}（合法值：{}）",
                    vocabulary(WriteAction::ALL.map(WriteAction::as_str))
                ));
                WriteAction::Upsert
            }),
            Some(_) => {
                problems.push(format!(
                    "{name}.action 必须是字符串（合法值：{}）",
                    vocabulary(WriteAction::ALL.map(WriteAction::as_str))
                ));
                WriteAction::Upsert
            }
        };
        relations.push(RelationSpec {
            to,
            desc,
            apis,
            types,
            action,
        });
    }
    relations
}

/// 顶层动作（`upsert` / `delete`，值集由 [`WriteAction::ALL`] 派生）。
fn action_of(value: Option<&Value>, name: &str, problems: &mut Vec<String>) -> Option<WriteAction> {
    let legal = vocabulary(WriteAction::ALL.map(WriteAction::as_str));
    let raw = match value {
        None | Some(Value::Null) => {
            problems.push(format!("{name} 必填（合法值：{legal}）"));
            return None;
        }
        Some(Value::String(raw)) => raw.as_str(),
        Some(_) => {
            problems.push(format!("{name} 必须是字符串（合法值：{legal}）"));
            return None;
        }
    };
    match WriteAction::parse(raw) {
        Some(action) => Some(action),
        None => {
            problems.push(format!(
                "{name} 非法值 {raw:?}（合法值：{legal}；重试：改用合法值）"
            ));
            None
        }
    }
}

/// 值域查表唯一核（E1 的三处封闭字段同调）：命中即值，
/// 词表外即 `Err` 一条判据句 `{name} 非法值 "{raw}"（合法值：…）`（合法值由 `all` 现算）。
fn domain_value<T: Copy>(
    raw: &str,
    name: &str,
    all: &[T],
    as_str: impl Fn(T) -> &'static str,
) -> Result<T, String> {
    all.iter()
        .copied()
        .find(|candidate| as_str(*candidate) == raw)
        .ok_or_else(|| {
            format!(
                "{name} 非法值 {raw:?}（合法值：{}）",
                vocabulary(all.iter().copied().map(&as_str))
            )
        })
}

/// 封闭值域字段（缺失 / `null` = 不动；非法值经 [`domain_value`] 收进一次报全清单）。
fn optional_domain<T: Copy>(
    value: Option<&Value>,
    name: &str,
    all: &[T],
    as_str: impl Fn(T) -> &'static str,
    problems: &mut Vec<String>,
) -> Option<T> {
    let raw = match value {
        None | Some(Value::Null) => return None,
        Some(Value::String(raw)) => raw.as_str(),
        Some(_) => {
            problems.push(format!(
                "{name} 必须是字符串（合法值：{}）",
                vocabulary(all.iter().copied().map(&as_str))
            ));
            return None;
        }
    };
    match domain_value(raw, name, all, as_str) {
        Ok(candidate) => Some(candidate),
        Err(message) => {
            problems.push(message);
            None
        }
    }
}

/// 布尔开关（缺失 / `null` = `false`）。
fn flag(value: Option<&Value>, name: &str, problems: &mut Vec<String>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            problems.push(format!("{name} 必须是布尔值"));
            false
        }
    }
}

/// 乐观锁基线（`sha256:<hex>`；缺失 / `null` = 不校验）。
fn expect_of(value: Option<&Value>, problems: &mut Vec<String>) -> Option<String> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
        Some(Value::String(_)) => {
            problems.push("expect 不得为空白".to_owned());
            None
        }
        Some(_) => {
            problems.push("expect 必须是字符串（sha256:<hex>）".to_owned());
            None
        }
    }
}

/// 投影结果 → JSON 值（序列化失败即 `Err`）。
fn to_value<T: serde::Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| format!("架构工具结果序列化失败: {error}"))
}

/// 可选字符串清单（缺失 / `null` ⇒ 空；非数组 / 含非字符串项即 `Err` 点名字段）。
fn string_list(value: Option<&Value>, name: &str) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut values: Vec<String> = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                let Some(text) = item.as_str() else {
                    return Err(format!("{name}[{index}] 必须是字符串"));
                };
                values.push(text.to_owned());
            }
            Ok(values)
        }
        Some(_) => Err(format!("{name} 必须是字符串数组")),
    }
}
