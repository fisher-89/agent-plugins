//! 判定单点：`check(CheckInput) -> Result<Report, CheckError>`。
//!
//! 唯一入口（命令面 `archi_drift`、门禁 runner `LocalArchiCheck` 与 agent 工具都调本
//! 函数）：模型读取（[`crate::dto::graph_view`]，图单点构建）→ 看护配置 → 扫描
//! （[`crate::scan`]）→ **元素事实**（[`fact::ElementFacts`]）→ ① / ② / ④ 对账 → 豁免
//! 裁决（声明 > 配置）→ 名字级两桶（`apis` / `types` 至少一张非空的关系，
//! 对账清单为两者并集）→ `occurrences` 聚合 → 契约判据装配 → 抑制过滤 → `status` 推导
//! → 报告装配。
//!
//! **按检查项屏蔽（八处生效点）**：一条检查只有「锚点命中 ∧ `kind` ∈ 条目的 `checks`」
//! 时才被抑制——元素级（`noPath` / `apiWithoutPath` / `pathNotFound`）、两条范围判据、
//! `undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration`、
//! `undeclaredApi` / `globImport`，以及 `api::check` 产出后逐条过滤的十一值契约判据。
//! 被抑条目逐条进 `suppressed[]`（锚点恰一种形态 + `kind` + `reason`），MUST NOT 出现在
//! `errors` / `warnings` / `model.warnings` / `apiFindings`；过滤发生在 `derive_status`
//! 之前，故被抑的 error 档不进 `passed` / `status`。`api::check` **保持零配置**。
//!
//! **档位是「判据类别 × 元素事实」的派生量**（唯一来源 `report::drift_severity`，与契约
//! 判据面的 `report::severity` 共用同一张档位规则）：
//!
//! - P1（结构 / 自相矛盾）恒 `error`——结构诊断走 `model.structuralErrors`，不占 `errors[]`
//!   （同根 / 同入口 / 入口越界都是结构化诊断，漂移侧零条目）；
//! - P2（有实现无声明）恒 `warn`：② `undeclaredDependency`、②ᵃ `undeclaredApi`，
//!   以及两条范围判据 `siblingOverlap` / `ancestorContainment`（范围能算出唯一归属，只是
//!   声明不够严，故 `warn` 而非停摆）；
//! - P3（声明有、实现无）两档：① `unfulfilledDeclaration` / ①ᵃ `unusedDeclaration` ——
//!   元素**有代码** ⇒ `errors[]`；无代码 ⇒ `warnings[]`「未激活」；
//! - P4（声明有、资产无）恒 `warn`：④ `pathNotFound`；`noPath` 恒 `warn`（声明不完整）。
//!
//! **P3 的两条降级**（只降不升，`message` 逐条点名成因）：引用方命中 `scan.unresolved[]`
//! ⇒「不可判」（取数面是 under-approx）；**引入方零跨元素 import 事实** ⇒「依赖事实取不
//! 到」（由清单派生边的元素在这条判据上天然零事实——缺证据 MUST NOT 被读成缺实现）。
//!
//! ④ 段的 `noPath` 按 `kind` 分档：`package` / `module` 空 `path` 记一条警告（判据单点是
//! `ElementKind::requires_path`），`composite` 空 `path` 是其标准形态、零告警——但所有空
//! `path` 元素都不进 path 存在性循环。同处的 `apiWithoutPath` 与分档**并列**：`api =
//! declared` + 空 `path` 对任何 `kind` 都产出（纯事实、恒 `warn`，不进 `passed`）。
//!
//! 边界：纯读盘、**零写盘**、**零 spawn**、**零 vcs**（报告落盘在 `crates/infra/archi`，
//! 本 crate 只出结构）。`status` 推导序见 [`derive_status`]——报告恒全仓口径，
//! `api_findings` **全量**参与 `status` 与 `passed`（任一 `error` 档条目把 `status` 抬到
//! `errors`）。

pub mod config;
pub mod fact;
pub mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use foundation::cancel::CancelFlag;
use sha2::{Digest, Sha256};

use crate::dto;
use crate::scan::{self, DependencyEdge, ScanInput};
use config::{CheckConfig, IgnoreRule};
use report::{
    ApiFindingSeverity, ArchiDriftModel, ArchiDriftOccurrence, ArchiDriftSuppressedEntry,
    ArchiExcludedFile, ArchiScanReport, ArchiUnresolvedFile, REPORT_VERSION,
};

/// 报告结构短名（spec Module Contract 的 `Report`；线面名带 `Archi` 前缀是
/// specta 注册表按裸名唯一的约束）。
pub use report::ArchiDriftReport as Report;
pub use report::{ArchiCheckStatus, ArchiDriftEntry, ArchiDriftKind, ArchiDriftReport};

/// 判定域错误面（封闭四值）：取消与失败面必须**可辨**——runner 靠 `Stopped` 映射
/// `fault = Some(RunFault::Stopped)`；语法错（`Syntax`）在门禁面转成失败结论（可反馈
/// 修复），配置语义非法 / 契约语义非法 / 扫描硬失败透传文案（检查不执行、不产出报告）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckError {
    /// 取消（扫描长尾命中）
    Stopped,
    /// 判定输入资产非法（看护配置未知键 / 锚点形态违例 / `checks` 缺失或为空 / 未知检查项 /
    /// 形态 × 检查项不匹配 / `reason` 缺失 / 非元素 FQN / 非法 exclude，或契约资产结构非法）
    Config(String),
    /// 扫描硬失败（排除规则编译失败 / 清单缺项）
    Scan(String),
    /// 输入架构资产语法错误（看护配置 JSON / 契约 schema JSON / `Cargo.toml` TOML）
    Syntax(String),
}

impl CheckError {
    /// 错误面人读文案（`Stopped` → 「检查已取消」；其余透传内层）。
    pub fn message(&self) -> String {
        match self {
            CheckError::Stopped => "检查已取消".to_owned(),
            CheckError::Config(message)
            | CheckError::Scan(message)
            | CheckError::Syntax(message) => message.clone(),
        }
    }
}

/// 判定入参（观察根 + change 上下文 + 取消标志）。
///
/// `root` 单参贯穿：模型与源码同根读盘（MUST NOT 出现「模型读主仓、源码读 worktree」的
/// 混根）。**没有模式与变更集**：判据面恒全仓一次幂等检查，位置无关。
pub struct CheckInput<'a> {
    /// 观察根（workspace 级 = 主仓根 / change 级 = worktree）
    pub root: &'a Path,
    /// change 磁盘名（命令面无 change 上下文时为 `None`）
    pub change: Option<&'a str>,
    /// 取消标志（扫描循环内轮询）
    pub cancel: CancelFlag,
}

/// 判定唯一入口（全部消费面同源）。
pub fn check(input: CheckInput<'_>) -> Result<Report, CheckError> {
    let timestamp = now_timestamp();
    let model_hash = model_hash(input.root);

    // ① 模型存在性：目录缺席或零个 `*.toml` → `skipped`（空模型 = 冷启动合法
    //    「clean」，与无模型「没检查」在门禁语义上完全相反，故判据放在读模型之前）
    if model_file_count(input.root) == 0 {
        return Ok(skipped_report(&input, timestamp, model_hash));
    }

    // ② 模型读取（图单点构建：本 crate 内 `ModelGraph::build` 的既有唯一调用点）
    let graph = dto::graph_view(input.root).map_err(CheckError::Scan)?;

    // ③ 模型内元素 FQN 集合 + 看护配置（配置非法即 Err——检查不执行、不落报告）
    let known: BTreeSet<String> = graph
        .elements
        .iter()
        .map(|element| element.fqn.clone())
        .collect();
    let known_list: Vec<String> = known.iter().cloned().collect();
    let config = config::load_config_classified(
        input
            .root
            .to_str()
            .ok_or_else(|| CheckError::Config("工作区根路径不是合法 UTF-8".to_owned()))?,
        &known_list,
    )
    .map_err(|error| match error {
        config::ConfigError::Syntax(message) => CheckError::Syntax(message),
        config::ConfigError::Invalid(message) => CheckError::Config(message),
    })?;
    let mut suppressed: Vec<ArchiDriftSuppressedEntry> = Vec::new();

    // ④ 模型警告（`noPath` / `pathNotFound` / `apiWithoutPath`）与 path 失效条目（P4，
    //    恒 warn）；`noPath` 按 `kind` 分档（`composite` 豁免——容器空 `path` 是标准形态），
    //    `apiWithoutPath` 与 `noPath` **并列产出**（判据只有「declared + 空 path」两条，
    //    对所有 `kind` 一致生效，不被 `noPath` 的分档继承）。三值均吃**单元素锚点**的
    //    按检查项屏蔽：命中即留痕、不进 `model.warnings` / `path_entries`
    let mut model_warnings: Vec<ArchiDriftEntry> = Vec::new();
    let mut path_entries: Vec<ArchiDriftEntry> = Vec::new();
    for element in &graph.elements {
        if element.path.is_empty() {
            if element.kind.requires_path() {
                if let Some(rule) =
                    element_ignored(&config, ArchiDriftKind::NoPath.as_str(), &element.fqn)
                {
                    push_suppressed(
                        &mut suppressed,
                        element_suppressed(ArchiDriftKind::NoPath.as_str(), &element.fqn, rule),
                    );
                } else {
                    model_warnings.push(ArchiDriftEntry {
                        kind: ArchiDriftKind::NoPath,
                        from: Some(element.fqn.clone()),
                        to: None,
                        message: format!(
                            "元素 {} 未声明 path（不参与归属；依赖提取会把它视作无主）",
                            element.fqn
                        ),
                        occurrences: Vec::new(),
                    });
                }
            }
            if element.api == dto::ApiStatus::Declared {
                if let Some(rule) = element_ignored(
                    &config,
                    ArchiDriftKind::ApiWithoutPath.as_str(),
                    &element.fqn,
                ) {
                    push_suppressed(
                        &mut suppressed,
                        element_suppressed(
                            ArchiDriftKind::ApiWithoutPath.as_str(),
                            &element.fqn,
                            rule,
                        ),
                    );
                } else {
                    let schema = crate::api::paths::schema_rel(&element.fqn)
                        .map(|path| format!("`{path}`"))
                        .unwrap_or_else(|| "`.schema.json`".to_owned());
                    model_warnings.push(ArchiDriftEntry {
                        kind: ArchiDriftKind::ApiWithoutPath,
                        from: Some(element.fqn.clone()),
                        to: None,
                        message: format!(
                            "元素 {}（kind = {}）的 api = declared 而 path 为空：接口面不在判据射程（不校验、不渲染、不进判据）——派生落点 {} 即便在盘也从未被读取；补一条 path 让接口面进射程，或把 api 改为 none",
                            element.fqn,
                            element.kind.as_str(),
                            schema
                        ),
                        occurrences: vec![ArchiDriftOccurrence {
                            file: crate::api::paths::schema_rel(&element.fqn).unwrap_or_default(),
                            line: 0,
                            specifier: None,
                            type_only: false,
                        }],
                    });
                }
            }
            continue;
        }
        let missing: Vec<&String> = element
            .path
            .iter()
            .filter(|path| !input.root.join(path).exists())
            .collect();
        if missing.is_empty() {
            continue;
        }
        if let Some(rule) =
            element_ignored(&config, ArchiDriftKind::PathNotFound.as_str(), &element.fqn)
        {
            push_suppressed(
                &mut suppressed,
                element_suppressed(ArchiDriftKind::PathNotFound.as_str(), &element.fqn, rule),
            );
            continue;
        }
        for path in missing {
            let entry = ArchiDriftEntry {
                kind: ArchiDriftKind::PathNotFound,
                from: Some(element.fqn.clone()),
                to: None,
                message: format!(
                    "元素 {} 的 path 指向不存在的目录 / 文件：{path}",
                    element.fqn
                ),
                occurrences: vec![ArchiDriftOccurrence {
                    file: path.clone(),
                    line: 0,
                    specifier: None,
                    type_only: false,
                }],
            };
            model_warnings.push(entry.clone());
            path_entries.push(entry);
        }
    }

    // ⑤ 扫描（事实面：枚举 / 排除 / 归属 / 抽取 / 聚合；恒全仓，白名单不进判定面）
    let outcome = scan::scan(ScanInput {
        root: input.root,
        files: None,
        exclude: &config.exclude,
        elements: &graph.elements,
        cancel: input.cancel,
    })?;

    // ⑤ᵃ 元素事实（**唯一构建点**）：`with_code` / `unresolved` 供 P3 两档与降级判定，
    //     与契约判据面（`api::check`）共用同一份
    let facts = fact::ElementFacts::build(input.root, &graph.elements, &outcome.report.unresolved);
    // ⑤ᵇ 接口契约装载（**唯一装载点**）：关系名字的伴生名映射（`<C>Protocol` → `<C>`）
    //     与契约判据共用同一份投影——MUST NOT 为映射再读一次接口文件
    let api_snapshot =
        crate::api::load_contracts(input.root, &graph.elements).map_err(|error| match error {
            crate::api::ApiError::Syntax(message) => CheckError::Syntax(message),
            other => CheckError::Config(other.message()),
        })?;

    // ⑥ ② 对账：声明 vs 依赖事实（按 `(from, to)` 分桶 → 按元素对聚合，不按行铺开）。
    //    P2「有实现无声明」恒 `warn`——不读元素档位、零短路
    let mut errors: Vec<ArchiDriftEntry> = Vec::new();
    let mut warnings: Vec<ArchiDriftEntry> = Vec::new();
    let declared: BTreeSet<(String, String)> = graph
        .relations
        .iter()
        .map(|relation| (relation.from.clone(), relation.to.clone()))
        .collect();
    let mut buckets: BTreeMap<(String, String), Vec<&DependencyEdge>> = BTreeMap::new();
    for edge in &outcome.edges {
        buckets
            .entry((edge.from.clone(), edge.to.clone()))
            .or_default()
            .push(edge);
    }
    for ((from, to), edges) in &buckets {
        // 第 1 层豁免：声明即豁免（模型写了 `A -> B`，该边即合法）
        if declared.contains(&(from.clone(), to.clone())) {
            continue;
        }
        // 第 2 层：配置元素对豁免（锚点命中 ∧ `kind` ∈ `checks`，留痕）
        if let Some(rule) = pair_ignored(
            &config,
            ArchiDriftKind::UndeclaredDependency.as_str(),
            from,
            to,
        ) {
            push_suppressed(
                &mut suppressed,
                pair_suppressed(
                    ArchiDriftKind::UndeclaredDependency.as_str(),
                    from,
                    to,
                    rule,
                ),
            );
            continue;
        }
        let occurrences = occurrences_of(edges);
        // 目标未建模：归因不明 → warning（MUST NOT 记 error）
        if !known.contains(to) {
            warnings.push(ArchiDriftEntry {
                kind: ArchiDriftKind::UndeclaredDependency,
                from: Some(from.clone()),
                to: Some(to.clone()),
                message: format!("未声明依赖（目标未建模，归因不明）：{from} → {to}"),
                occurrences,
            });
            continue;
        }
        warnings.push(ArchiDriftEntry {
            kind: ArchiDriftKind::UndeclaredDependency,
            from: Some(from.clone()),
            to: Some(to.clone()),
            message: format!("未声明依赖：{from} → {to}（{} 处命中）", edges.len()),
            occurrences,
        });
    }

    // ④ P4「声明有、资产无」恒 warn
    warnings.extend(path_entries);

    // ④ᵃ 范围判据（I5 同级互不包含 / I6 子范围严格落在最近持 `path` 祖先内）：纯字符串、
    //     零读盘、恒算两判据；成对锚点条目命中即留痕不产出（归属与 `matched[]` 零变化）
    for entry in path_range_entries(&graph.elements) {
        let rule = entry
            .from
            .as_deref()
            .zip(entry.to.as_deref())
            .and_then(|(from, to)| pair_ignored(&config, entry.kind.as_str(), from, to));
        match rule {
            Some(rule) => push_suppressed(
                &mut suppressed,
                pair_suppressed(
                    entry.kind.as_str(),
                    entry.from.as_deref().unwrap_or_default(),
                    entry.to.as_deref().unwrap_or_default(),
                    rule,
                ),
            ),
            None => warnings.push(entry),
        }
    }

    // ⑦ ① 声明未兑现（P3 家族的**唯一实现点**）：元素有代码 ⇒ `errors[]`；三条降级
    //    （无代码 / 不可判 / 依赖事实取不到）⇒ `warnings[]`，`message` 逐条点名成因
    for (from, to) in &declared {
        if buckets.contains_key(&(from.clone(), to.clone())) {
            continue;
        }
        // 第 2 层豁免对声明侧同样成立：`ignore` 的语义是「该元素对的这条检查不可判 /
        // 不该判」——否则「事实取不到的声明」只能靠改拓扑消掉（留痕与 ② 同形）
        if let Some(rule) = pair_ignored(
            &config,
            ArchiDriftKind::UnfulfilledDeclaration.as_str(),
            from,
            to,
        ) {
            push_suppressed(
                &mut suppressed,
                pair_suppressed(
                    ArchiDriftKind::UnfulfilledDeclaration.as_str(),
                    from,
                    to,
                    rule,
                ),
            );
            continue;
        }
        let (tier, cause) = declaration_tier(
            ArchiDriftKind::UnfulfilledDeclaration,
            from,
            &facts,
            &outcome.edges,
        );
        let message = match &cause {
            Some(cause) => format!(
                "声明未兑现（提示档）：{from} → {to}——{cause}；本判据只看得见扫描事实，\
                 缺证据 MUST NOT 被读成缺实现"
            ),
            None => format!(
                "声明未兑现：{from} → {to}——模型声明了该依赖，全仓扫描未见对应 import\
                 （该元素有代码，声明了必须兑现）"
            ),
        };
        push_by_tier(
            &mut errors,
            &mut warnings,
            tier,
            ArchiDriftEntry {
                kind: ArchiDriftKind::UnfulfilledDeclaration,
                from: Some(from.clone()),
                to: Some(to.clone()),
                message,
                occurrences: Vec::new(),
            },
        );
    }

    // ⑦ᵃ 名字级两桶（前置：关系在模型内且写了 `apis` 或 `types`）：对账清单是
    //     `apis ∪ types`——事实面是 kind-blind 的名字集合（Rust `use` 无值 / 类型区分），
    //     按单张清单求差会把另一张清单的名字全报成「用了没声明」。`used ∖ declared`
    //     有证据（import 是硬事实）⇒ P2 恒 `warn`；`declared ∖ used` 无证据（≠ 反证）⇒
    //     P3 同族（元素有代码 ⇒ `errors`，三条降级 ⇒ `warnings`），文案按来源清单分组。
    //     两张清单皆空即跳过（缺省语义是「不声明粒度」，不是「零依赖」）。
    for relation in &graph.relations {
        if relation.apis.is_empty() && relation.types.is_empty() {
            continue;
        }
        let key = (relation.from.clone(), relation.to.clone());
        let edges: &[&DependencyEdge] = buckets.get(&key).map_or(&[], Vec::as_slice);
        let contract = api_snapshot
            .contracts
            .iter()
            .find(|contract| contract.fqn == relation.to);
        let used = edge_used_for(edges, contract);
        let buckets = api_buckets_by_kind(&relation.apis, &relation.types, &used.apis, &used.types);
        // `undeclaredApi` 也吃成对锚点的按检查项屏蔽：两清单的条目一并跳过（同锚点同
        // `kind` 只留一条痕）
        let undeclared_rule =
            if buckets.undeclared_apis.is_empty() && buckets.undeclared_types.is_empty() {
                None
            } else {
                pair_ignored(
                    &config,
                    ArchiDriftKind::UndeclaredApi.as_str(),
                    &relation.from,
                    &relation.to,
                )
            };
        if let Some(rule) = undeclared_rule {
            push_suppressed(
                &mut suppressed,
                pair_suppressed(
                    ArchiDriftKind::UndeclaredApi.as_str(),
                    &relation.from,
                    &relation.to,
                    rule,
                ),
            );
        } else {
            for (names, list) in [
                (&buckets.undeclared_apis, "apis"),
                (&buckets.undeclared_types, "types"),
            ] {
                if names.is_empty() {
                    continue;
                }
                warnings.push(ArchiDriftEntry {
                    kind: ArchiDriftKind::UndeclaredApi,
                    from: Some(relation.from.clone()),
                    to: Some(relation.to.clone()),
                    message: format!(
                        "用了没声明（{}依赖）：{} → {} 的 import 用了 {list} 之外的名字（{}）；{} 处命中",
                        if list == "apis" { "值" } else { "类型" },
                        relation.from,
                        relation.to,
                        names.join(" / "),
                        edges.len()
                    ),
                    occurrences: occurrences_of(edges),
                });
            }
        }
        if used.name_blind {
            let blind: Vec<&DependencyEdge> = edges
                .iter()
                .copied()
                .filter(|edge| edge.name_blind)
                .collect();
            if let Some(rule) = pair_ignored(
                &config,
                ArchiDriftKind::GlobImport.as_str(),
                &relation.from,
                &relation.to,
            ) {
                push_suppressed(
                    &mut suppressed,
                    pair_suppressed(
                        ArchiDriftKind::GlobImport.as_str(),
                        &relation.from,
                        &relation.to,
                        rule,
                    ),
                );
            } else {
                warnings.push(ArchiDriftEntry {
                    kind: ArchiDriftKind::GlobImport,
                    from: Some(relation.from.clone()),
                    to: Some(relation.to.clone()),
                    message: format!(
                        "名字不可判：{} → {} 的 import 含 glob / namespace / `export *`（{} 处）——\
                         依赖粒度无法界定（glob 可能用到任意目标导出名）；请改具名 import，\
                         本元素对因此不判 declared ∖ used",
                        relation.from,
                        relation.to,
                        blind.len()
                    ),
                    occurrences: occurrences_of(&blind),
                });
            }
        }
        // glob 可能满足关系里的任一名字：该元素对不判 `declared ∖ used`。
        if used.name_blind {
            continue;
        }
        if buckets.unused_apis.is_empty() && buckets.unused_types.is_empty() {
            continue;
        }
        if let Some(rule) = pair_ignored(
            &config,
            ArchiDriftKind::UnusedDeclaration.as_str(),
            &relation.from,
            &relation.to,
        ) {
            push_suppressed(
                &mut suppressed,
                pair_suppressed(
                    ArchiDriftKind::UnusedDeclaration.as_str(),
                    &relation.from,
                    &relation.to,
                    rule,
                ),
            );
            continue;
        }
        let (tier, cause) = declaration_tier(
            ArchiDriftKind::UnusedDeclaration,
            &relation.from,
            &facts,
            &outcome.edges,
        );
        for (names, list) in [
            (&buckets.unused_apis, "apis"),
            (&buckets.unused_types, "types"),
        ] {
            if names.is_empty() {
                continue;
            }
            let named = format!("{list} 中 {}", names.join(" / "));
            let message = match &cause {
                Some(cause) => format!(
                    "声明没用（提示档）：{} → {} 的 {named} 未出现在扫描事实里——{cause}",
                    relation.from, relation.to
                ),
                None => format!(
                    "声明没用：{} → {} 的 {named} 未出现在扫描事实里——可能已不再依赖，\
                     也可能名字写错或该依赖以宏展开 / 内联限定路径等扫描看不见的形态存在\
                     （本对无 import 时另有 unfulfilledDeclaration 一条）",
                    relation.from, relation.to
                ),
            };
            push_by_tier(
                &mut errors,
                &mut warnings,
                tier,
                ArchiDriftEntry {
                    kind: ArchiDriftKind::UnusedDeclaration,
                    from: Some(relation.from.clone()),
                    to: Some(relation.to.clone()),
                    message,
                    occurrences: Vec::new(),
                },
            );
        }
    }

    // ⑧ 契约判据（与模型面并列；装配单点在 `crate::api::check`，drift 侧零第二份
    //    装配；`api::check` 保持零配置）。产出后、`derive_status` 之前逐条过滤：
    //    先试单元素锚点（`finding.element`），再试成对锚点（`element` + `target`）——
    //    配置校验已拒形态 × `checks` 不匹配，两次查表至多命中其一
    let mut api_findings = Vec::new();
    for finding in crate::api::check(crate::api::ApiCheckInput {
        root: input.root,
        elements: &graph.elements,
        relations: &graph.relations,
        contracts: &api_snapshot.contracts,
        schemas: &api_snapshot.schemas,
        symbols: &api_snapshot.symbols,
        doc_present: &api_snapshot.doc_present,
        facts: &facts,
    }) {
        let kind = finding.kind.as_str();
        let element = finding.element.as_deref();
        let target = finding.target.as_deref();
        if let Some(rule) = element.and_then(|element| element_ignored(&config, kind, element)) {
            push_suppressed(
                &mut suppressed,
                element_suppressed(kind, element.unwrap_or_default(), rule),
            );
            continue;
        }
        if let Some(rule) = element
            .zip(target)
            .and_then(|(from, to)| pair_ignored(&config, kind, from, to))
        {
            push_suppressed(
                &mut suppressed,
                pair_suppressed(
                    kind,
                    element.unwrap_or_default(),
                    target.unwrap_or_default(),
                    rule,
                ),
            );
            continue;
        }
        api_findings.push(finding);
    }

    let structural_errors = graph.diagnostics.clone();
    let status = derive_status(
        &structural_errors,
        outcome.report.scanned_files,
        &errors,
        &warnings,
        &api_findings,
    );
    Ok(Report {
        version: REPORT_VERSION,
        timestamp,
        root: input.root.to_string_lossy().into_owned(),
        change: input.change.map(str::to_owned),
        model_hash,
        model: model_section(&graph, model_warnings, structural_errors),
        scan: outcome.report,
        errors,
        warnings,
        suppressed,
        api_findings,
        status,
    })
}

/// 两条范围判据（I5 / I6）的**唯一实现**：纯字符串、零读盘、恒算两判据（按检查项
/// 屏蔽在调用点按成对锚点做，只关报告、不改归属）。
///
/// - **I5 同级交叉**：同父段（FQN 前缀相同）的每对元素两两判 [`paths::ranges_overlap`]，
///   任一方向包含即一条（含相等——「挖洞」从相等开始）。
/// - **I6 祖先包含**：沿 FQN 段链上溯第一个 `path` 非空的祖先，`[`paths::ranges_strictly_held`]`
///   不成立即一条（子范围须被某条祖先范围**严格**包含，相等不算）。
///
/// 结果按 `(from, to)` 字典序（同序是「CLI / IPC 两驱动面逐条相等」的可验形态）。归属不进
/// 本判据：范围违规仍能算出唯一归属，故这里是 warn 而非停摆——两者的处置出口不同。
fn path_range_entries(elements: &[dto::ArchiElement]) -> Vec<ArchiDriftEntry> {
    let mut entries: Vec<ArchiDriftEntry> = Vec::new();
    let ranged: Vec<&dto::ArchiElement> = elements
        .iter()
        .filter(|element| !element.path.is_empty())
        .collect();
    let mut siblings: BTreeMap<&str, Vec<&dto::ArchiElement>> = BTreeMap::new();
    for element in &ranged {
        let parent = element.fqn.rsplit_once('.').map_or("", |(head, _)| head);
        siblings.entry(parent).or_default().push(element);
    }
    for group in siblings.values() {
        for (index, left) in group.iter().enumerate() {
            for right in &group[index + 1..] {
                if !crate::api::paths::ranges_overlap(&left.path, &right.path) {
                    continue;
                }
                entries.push(ArchiDriftEntry {
                    kind: ArchiDriftKind::SiblingOverlap,
                    from: Some(left.fqn.clone()),
                    to: Some(right.fqn.clone()),
                    message: format!(
                        "同级范围交叉：{} 与 {} 的 path 互相包含（{} vs {}）——同级 path 范围 MUST 互不包含（含相等），否则「哪一块归谁」只能靠最长前缀裁决",
                        left.fqn,
                        right.fqn,
                        left.path.join(" / "),
                        right.path.join(" / ")
                    ),
                    occurrences: range_occurrences(&[left, right]),
                });
            }
        }
    }
    let by_fqn: BTreeMap<&str, &dto::ArchiElement> = elements
        .iter()
        .map(|element| (element.fqn.as_str(), element))
        .collect();
    for element in &ranged {
        let Some(ancestor) = path_ancestor(element, &by_fqn) else {
            continue;
        };
        if crate::api::paths::ranges_strictly_held(&ancestor.path, &element.path) {
            continue;
        }
        entries.push(ArchiDriftEntry {
            kind: ArchiDriftKind::AncestorContainment,
            from: Some(element.fqn.clone()),
            to: Some(ancestor.fqn.clone()),
            message: format!(
                "子范围越界：{} 的 path 未严格落在最近持 path 祖先 {} 之内（{} ⊄ {}）——子范围 MUST 被祖先范围严格包含（相等不算）",
                element.fqn,
                ancestor.fqn,
                element.path.join(" / "),
                ancestor.path.join(" / ")
            ),
            occurrences: range_occurrences(&[element, ancestor]),
        });
    }
    entries.sort_by(|left, right| {
        left.from
            .cmp(&right.from)
            .then_with(|| left.to.cmp(&right.to))
    });
    entries
}

/// 范围判据的命中痕迹：两侧各自声明的范围串（`line = 0`——范围不是某一行的事实）。
fn range_occurrences(elements: &[&dto::ArchiElement]) -> Vec<ArchiDriftOccurrence> {
    elements
        .iter()
        .flat_map(|element| element.path.iter())
        .map(|path| ArchiDriftOccurrence {
            file: path.clone(),
            line: 0,
            specifier: None,
            type_only: false,
        })
        .collect()
}

/// 最近持 `path` 的祖先（沿 FQN 段链上溯，首个 `path` 非空者）。
fn path_ancestor<'a>(
    element: &dto::ArchiElement,
    by_fqn: &BTreeMap<&str, &'a dto::ArchiElement>,
) -> Option<&'a dto::ArchiElement> {
    let mut segments: Vec<&str> = element.fqn.split('.').collect();
    while segments.len() > 1 {
        segments.pop();
        let Some(ancestor) = by_fqn.get(segments.join(".").as_str()).copied() else {
            continue;
        };
        if !ancestor.path.is_empty() {
            return Some(ancestor);
        }
    }
    None
}

/// ①/①ᵃ 的档位与三条降级（**P3 家族的唯一定级点**，`api/check.rs` MUST NOT 复制）：
/// 返回 `(档位, 降级成因)`——成因 `Some` 时档位恒 `warn`，且文案据此点名。
fn declaration_tier(
    kind: ArchiDriftKind,
    from: &str,
    facts: &fact::ElementFacts,
    edges: &[DependencyEdge],
) -> (ApiFindingSeverity, Option<String>) {
    let has_code = facts.has_code(from);
    let tier = report::drift_severity(kind, has_code);
    if !has_code {
        return (
            ApiFindingSeverity::Warn,
            Some("未激活（该元素 path 下无源文件，契约先行 / 预留模块不背这个债）".to_owned()),
        );
    }
    if facts.unresolved(from) {
        return (
            ApiFindingSeverity::Warn,
            Some(format!(
                "不可判（引用方文件命中 unresolved：{}）",
                facts.unresolved_notes(from).join("；")
            )),
        );
    }
    if !fact::has_import_facts(edges, from) {
        return (
            ApiFindingSeverity::Warn,
            Some(format!(
                "依赖事实取不到（元素 {from} 在本次扫描里零跨元素 import 事实）"
            )),
        );
    }
    (tier, None)
}

/// 豁免查表单点（成对锚点）：`from` / `to` 精确成对命中 ∧ `kind` ∈ 条目的 `checks`。
fn pair_ignored<'a>(
    config: &'a CheckConfig,
    kind: &str,
    from: &str,
    to: &str,
) -> Option<&'a IgnoreRule> {
    config.ignore.iter().find(|rule| {
        rule.from.as_deref() == Some(from)
            && rule.to.as_deref() == Some(to)
            && rule.checks.iter().any(|check| check == kind)
    })
}

/// 豁免查表单点（单元素锚点）：只认 `element`（不做任一侧模糊匹配）∧ `kind` ∈ `checks`。
fn element_ignored<'a>(
    config: &'a CheckConfig,
    kind: &str,
    element: &str,
) -> Option<&'a IgnoreRule> {
    config.ignore.iter().find(|rule| {
        rule.element.as_deref() == Some(element) && rule.checks.iter().any(|check| check == kind)
    })
}

/// 成对锚点的留痕条目（单元素字段为 `None`）。
fn pair_suppressed(
    kind: &str,
    from: &str,
    to: &str,
    rule: &IgnoreRule,
) -> ArchiDriftSuppressedEntry {
    ArchiDriftSuppressedEntry {
        kind: kind.to_owned(),
        element: None,
        from: Some(from.to_owned()),
        to: Some(to.to_owned()),
        reason: rule.reason.clone(),
    }
}

/// 单元素锚点的留痕条目（成对两字段为 `None`）。
fn element_suppressed(kind: &str, element: &str, rule: &IgnoreRule) -> ArchiDriftSuppressedEntry {
    ArchiDriftSuppressedEntry {
        kind: kind.to_owned(),
        element: Some(element.to_owned()),
        from: None,
        to: None,
        reason: rule.reason.clone(),
    }
}

/// 留痕去重单点：按 `(kind, element, from, to)` 去重（同锚点同检查项只留一条，理由取
/// 首个命中规则）。
fn push_suppressed(
    suppressed: &mut Vec<ArchiDriftSuppressedEntry>,
    entry: ArchiDriftSuppressedEntry,
) {
    let duplicate = suppressed.iter().any(|existing| {
        existing.kind == entry.kind
            && existing.element == entry.element
            && existing.from == entry.from
            && existing.to == entry.to
    });
    if !duplicate {
        suppressed.push(entry);
    }
}

/// 按档位落桶（固定桶的两族由调用点直落，P3 家族经本函数）。
fn push_by_tier(
    errors: &mut Vec<ArchiDriftEntry>,
    warnings: &mut Vec<ArchiDriftEntry>,
    tier: ApiFindingSeverity,
    entry: ArchiDriftEntry,
) {
    match tier {
        ApiFindingSeverity::Error => errors.push(entry),
        ApiFindingSeverity::Warn => warnings.push(entry),
    }
}

/// `status` 推导（封闭五值，序固定）：
///
/// `skipped`（无模型，调用方早退）→ `errors`（模型结构错 / `errors[]` 非空 / 全量判据
/// 含任一 `error` 档）→ `noChanges`（可判文件为 0）→ `warnings`（`warnings[]` 非空
/// **或** 判据非空且无 `error` 档）→ `clean`。
///
/// **错误面先于 `noChanges`**：结构错、`errors[]` 与 `error` 档判据都必须在「无文件
/// 可判」之前判定——否则会得到「步 failed 且 detail 写没检查」的自相矛盾。按本序
/// `status == errors ⟺ passed == false` 恒成立。
///
/// **不再有纳管子集**：P4 的资产缺口（`docMissing` / `schemaMissing` 等 `warn` 档）只把
/// `clean` 抬到 `warnings`，MUST NOT 把 `passed` 打假。
fn derive_status(
    structural_errors: &[dto::ArchiDiagnostic],
    scanned_files: u32,
    errors: &[ArchiDriftEntry],
    warnings: &[ArchiDriftEntry],
    api_findings: &[report::ArchiApiFinding],
) -> ArchiCheckStatus {
    if !structural_errors.is_empty() || !errors.is_empty() || report::has_error_tier(api_findings) {
        return ArchiCheckStatus::Errors;
    }
    if scanned_files == 0 {
        return ArchiCheckStatus::NoChanges;
    }
    if !warnings.is_empty() || !api_findings.is_empty() {
        return ArchiCheckStatus::Warnings;
    }
    ArchiCheckStatus::Clean
}

/// 模型面事实装配（元素 / 关系计数 + 结构诊断 + 模型警告）。
fn model_section(
    graph: &dto::ArchiGraph,
    warnings: Vec<ArchiDriftEntry>,
    structural_errors: Vec<dto::ArchiDiagnostic>,
) -> ArchiDriftModel {
    ArchiDriftModel {
        elements: graph.elements.len() as u32,
        relations: graph.relations.len() as u32,
        structural_errors,
        warnings,
    }
}

/// 无模型早退报告（`skipped`）：扫描计数全零、零条目、零豁免。
fn skipped_report(input: &CheckInput<'_>, timestamp: String, model_hash: String) -> Report {
    Report {
        version: REPORT_VERSION,
        timestamp,
        root: input.root.to_string_lossy().into_owned(),
        change: input.change.map(str::to_owned),
        model_hash,
        model: ArchiDriftModel {
            elements: 0,
            relations: 0,
            structural_errors: Vec::new(),
            warnings: Vec::new(),
        },
        scan: ArchiScanReport {
            scanned_files: 0,
            excluded: Vec::<ArchiExcludedFile>::new(),
            unmatched_files: Vec::new(),
            matched: Vec::new(),
            unresolved: Vec::<ArchiUnresolvedFile>::new(),
        },
        errors: Vec::new(),
        warnings: Vec::new(),
        suppressed: Vec::new(),
        api_findings: Vec::new(),
        status: ArchiCheckStatus::Skipped,
    }
}

/// 关系对账的声明清单并集单点 = `apis ∪ types`（`apis` 在前、`types` 在后，各自原文序）；
/// 跨清单同名在解析期已拒收。
///
/// 零生产调用点：漂移对账与 `archi_trace(edge)` 的 `edge_facts` 两消费面都走严格种类装配
/// （`edge_used_for` + [`api_buckets_by_kind`]），`archi_relation` / `relation_detail` 退役后
/// 无并集求差面；`#[allow(dead_code)]` 保留本函数作为 `apis ∪ types` 的单一定义点，避免下一位
/// 读者另写一份并集。
#[allow(dead_code)]
pub(crate) fn declared_names(apis: &[String], types: &[String]) -> Vec<String> {
    apis.iter().chain(types).cloned().collect()
}

/// 依赖 API 两桶求差（**唯一实现**：漂移对账与 `archi_trace(edge)` 的 `edge_facts` 都只调
/// 本函数，MUST NOT 第二份集合差 / 第二处 `contains`）。
///
/// 返回 `(used ∖ declared, declared ∖ used)`；两侧各自去重 + 字典序（同一名字在多
/// 文件命中只算一项，两消费面对同一元素对输出逐字相同）。比对**逐字符**：MUST NOT
/// 大小写折叠、MUST NOT 驼峰归一——否则判定侧常驻第二处映射规则。
///
/// 两侧不对称的原因在取数精度：`used` 是 under-approx（方法调用、内联限定路径、
/// 观察根无 workspace 清单时的 Rust 事实都看不见），故 `declared ∖ used` 无证据（≠ 反证），
/// 按 P3 同族分档：元素有代码 ⇒ `errors`，三条降级 ⇒ `warnings`。
pub fn api_buckets(declared: &[String], used: &[String]) -> (Vec<String>, Vec<String>) {
    let declared: BTreeSet<&str> = declared.iter().map(String::as_str).collect();
    let used: BTreeSet<&str> = used.iter().map(String::as_str).collect();
    let used_not_declared = used
        .difference(&declared)
        .map(|name| (*name).to_owned())
        .collect();
    let declared_not_used = declared
        .difference(&used)
        .map(|name| (*name).to_owned())
        .collect();
    (used_not_declared, declared_not_used)
}

/// 逐名种类求差结果（`apis` / `types` 两张清单各求一次 [`api_buckets`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KindBuckets {
    /// 值使用但未在 `apis` 声明
    pub undeclared_apis: Vec<String>,
    /// 类型使用但未在 `types` 声明
    pub undeclared_types: Vec<String>,
    /// `apis` 声明但无值使用
    pub unused_apis: Vec<String>,
    /// `types` 声明但无类型使用
    pub unused_types: Vec<String>,
}

/// 种类对账（**唯一装配点**）：两侧各自调 [`api_buckets`]，MUST NOT 另写集合差。
///
/// 值 / 类型是**消费侧**种类（TS 逐名 `type` 标记；Rust 值引用判据），关系清单
/// 必须按同一张清单严格匹配：类型名写在 `apis` 会同时产 `undeclared_types` 与
/// `unused_apis` 两条——这是严格匹配的预期代价，不是重复。
pub(crate) fn api_buckets_by_kind(
    declared_apis: &[String],
    declared_types: &[String],
    used_apis: &[String],
    used_types: &[String],
) -> KindBuckets {
    let (undeclared_apis, unused_apis) = api_buckets(declared_apis, used_apis);
    let (undeclared_types, unused_types) = api_buckets(declared_types, used_types);
    KindBuckets {
        undeclared_apis,
        undeclared_types,
        unused_apis,
        unused_types,
    }
}

/// 元素对的事实名并集（去重 + 字典序）：drift 两桶装配与 `relation` 的按需取样共用
/// 同一聚合口径。
#[cfg(test)]
pub(crate) fn edge_names(edges: &[&DependencyEdge]) -> Vec<String> {
    scan::normalize_names(
        edges
            .iter()
            .flat_map(|edge| edge.names.iter().cloned())
            .collect::<Vec<String>>(),
    )
}

/// 事实名并集 + 伴生名映射（`<C>Protocol` / `<C>Constructor` → `<C>`、`<F>` → `<f>`；
/// **单点**，drift 对账与关系详情共用）。
///
/// 生成物 `.i.*` 不产 import 事实；消费者 import 的 `<C>Protocol`（Rust）与
/// `<C>Constructor`（TS 类型）是 class 的语言内伴生声明，归到公共 class 名；`<F>` 是
/// `.i.ts` 的函数类型别名，归到函数键。映射**由声明名显式派生**（[`companion_map`]）：
/// 内部 class 的伴生名不是公共关系名（跨元素使用由 `apiRelationMismatch` /
/// `apiRefMissing` 判）；不做大小写反推。契约缺席（目标无接口 / 装载跳过）时原样返回。
#[cfg(test)]
pub(crate) fn edge_names_for(
    edges: &[&DependencyEdge],
    contract: Option<&crate::api::contract::Contract>,
) -> Vec<String> {
    let names = edge_names(edges);
    let Some(contract) = contract else {
        return names;
    };
    let companions = crate::api::naming::companion_map(contract);
    let mapped: Vec<String> = names
        .into_iter()
        .map(|name| companions.get(&name).cloned().unwrap_or(name))
        .collect();
    scan::normalize_names(mapped)
}

/// 元素对的逐名种类事实（伴生名归一后）。`name_blind` 为真表示该元素对里有名字
/// 不可枚举的 import（glob / namespace / `export *`），`declared ∖ used` 不判。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UsedKinds {
    /// 值依赖名字（去重 + 字典序；伴生名已归一）
    pub apis: Vec<String>,
    /// 类型依赖名字（去重 + 字典序；伴生名已归一）
    pub types: Vec<String>,
    /// 是否有名字不可枚举的事实
    pub name_blind: bool,
}

/// 逐名种类聚合（**唯一实现**：drift 对账与 `relation` 详情共用）。
///
/// 种类来源：`edge.type_names`（TS 逐名 `type` / Rust 无值引用）；Rust / TS 的
/// 可见性重导出默认按值，但**伴生类型名**（`<F>` / `<C>Protocol` /
/// `<C>Constructor`）即使经 `pub use` 转出仍是类型。伴生名映射在种类判定之后做：
/// 归一先做会把 `<F>` 的类型信号抹成 `<f>`。
///
/// **值优先**：同一名字在任一事实里被值使用 ⇒ 归 `apis`（运行时面存在），从 `types`
/// 移除——关系清单是二选一，跨清单同名在解析期已被拒收。
pub(crate) fn edge_used_for(
    edges: &[&DependencyEdge],
    contract: Option<&crate::api::contract::Contract>,
) -> UsedKinds {
    let companions = contract.map(crate::api::naming::companion_map);
    let mut values: BTreeSet<String> = BTreeSet::new();
    let mut types: BTreeSet<String> = BTreeSet::new();
    let mut name_blind = false;
    for edge in edges {
        name_blind |= edge.name_blind;
        for name in &edge.names {
            let is_companion = companions
                .as_ref()
                .is_some_and(|map| map.contains_key(name));
            let is_type =
                (edge.reexport && is_companion) || edge.type_names.iter().any(|item| item == name);
            let mapped = companions
                .as_ref()
                .and_then(|map| map.get(name))
                .cloned()
                .unwrap_or_else(|| name.clone());
            if is_type {
                types.insert(mapped);
            } else {
                values.insert(mapped);
            }
        }
    }
    types.retain(|name| !values.contains(name));
    UsedKinds {
        apis: values.into_iter().collect(),
        types: types.into_iter().collect(),
        name_blind,
    }
}

/// 命中点聚合（按文件 / 行排序，同元素对不再铺开）。`pub(crate)`：`relation` 的按需
/// 取样复用同一聚合形状与排序（MUST NOT 另拼第二份）。
pub(crate) fn occurrences_of(edges: &[&DependencyEdge]) -> Vec<ArchiDriftOccurrence> {
    let mut occurrences: Vec<ArchiDriftOccurrence> = edges
        .iter()
        .map(|edge| ArchiDriftOccurrence {
            file: edge.file.clone(),
            line: edge.line,
            specifier: Some(edge.specifier.clone()),
            type_only: edge.type_only,
        })
        .collect();
    occurrences.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then_with(|| left.line.cmp(&right.line))
    });
    occurrences
}

/// RFC3339 UTC 时间戳（`2026-10-20T08:31:12Z` 形态）。
fn now_timestamp() -> String {
    use time::format_description::well_known::Rfc3339;
    time::OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}

/// 模型声明文件清单（`graph/model/*.toml`，按文件名序；缺席 → 空）。
fn model_files(root: &Path) -> Vec<PathBuf> {
    let dir = foundation::layout::archi_graph_model_dir(root);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension == "toml")
        })
        .collect();
    files.sort();
    files
}

/// 模型文件数（`skipped` 判据）。
fn model_file_count(root: &Path) -> usize {
    model_files(root).len()
}

/// `graph/model/*.toml` 聚合哈希（按文件名序逐份累加字节 → `sha256:<hex>`；读失败
/// 按空内容参与累加，哈希仍确定）。累加输入仅文件名 + 字节、不含父目录——模型声明
/// 目录迁移不改变哈希。
fn model_hash(root: &Path) -> String {
    let dir = foundation::layout::archi_graph_model_dir(root);
    hash_files(&model_files(root), &dir, &read_bytes)
}

/// 累加核心（全 crate 唯一一处 `Sha256` 拼装）：按给定序逐文件累加「相对 `base` 的
/// 路径 + 字节」，空字节分隔，输出 `sha256:<hex>`。
///
/// 「字节从哪来」由 `read` 单点决定——读盘面（[`read_bytes`]）与「字节由调用方给」面
/// （[`file_hash_of`]）都落在这一个循环上，MUST NOT 另写一份拼装。
fn hash_files(files: &[PathBuf], base: &Path, read: &dyn Fn(&Path) -> Vec<u8>) -> String {
    let mut hasher = Sha256::new();
    for file in files {
        let name = file
            .strip_prefix(base)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        hasher.update(name.as_bytes());
        hasher.update([0u8]);
        let bytes = read(file);
        hasher.update(&bytes);
        hasher.update([0u8]);
    }
    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}

/// 读盘面的字节来源（读失败按空字节参与累加，哈希仍确定）。
fn read_bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}

/// 单文件哈希的累加基（`base` 取父目录 ⇒ 累加的名字分量即文件名本身）。
fn parent_of(path: &Path) -> &Path {
    path.parent().unwrap_or_else(|| Path::new(""))
}

/// 单文件内容哈希（`sha256:` + 64 位小写 hex）：读盘后累加，读失败按空字节参与。
///
/// 用途单一是写面乐观锁——`plan_*` 以本值校验 `expect`。**文件名参与累加** ⇒ 与
/// 报告的 `modelHash` / [`assets_hash`] 的数值**不可比**（异名同内容两文件得不同值），
/// 唯一可比对象是同一路径的前后取值。
pub fn file_hash(path: &Path) -> String {
    hash_files(&[path.to_path_buf()], parent_of(path), &read_bytes)
}

/// 单文件内容哈希（字节由调用方给出）——[`file_hash`] 的「尚未落盘」同构形态。
///
/// 写后等价锚：本值逐字等于「把 `content` 落盘到 `path` 后的 [`file_hash`]」。写面
/// 据此把该值作为 `ModelWrite.hash` 交付，调用方可直接拿去作下一次 `expect`。
pub fn file_hash_of(path: &Path, content: &str) -> String {
    hash_files(&[path.to_path_buf()], parent_of(path), &|_: &Path| {
        content.as_bytes().to_vec()
    })
}

/// 架构资产聚合哈希（三类覆盖面：`graph/model/*.toml`、`models/**/*.md`、
/// `models/**/*.schema.json`）。
///
/// 用途单一是收口自检的「本轮是否动过架构资产」判据：MUST NOT 写进报告、MUST NOT
/// 取代报告的 `modelHash`、MUST NOT 当作任何缓存的失效依据。同一份盘面必得同一值
/// ——故遍历**不走 `ignore`**（`.gitignore` 状态不得污染哈希）。缺失目录不参与、
/// 单文件读失败按空字节；纯读盘、零写盘、零 spawn。
pub fn assets_hash(root: &Path) -> String {
    hash_files(&collect_assets(root), root, &read_bytes)
}

/// 三类资产的盘面清单（相对 `root` 的路径字典序——稳定序是哈希确定性的前提）。
///
/// 覆盖面只有模型、文档、接口三类：模型声明目录与契约资产目录按目录分家，`graph/` 一级
/// 不再住任何生成物（索引已退役），故本清单零「`graph/` 一级文件」分支。
fn collect_assets(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    collect_by_extension(
        &foundation::layout::archi_graph_model_dir(root),
        &|name| name.ends_with(".toml"),
        &mut files,
    );
    collect_by_extension(
        &foundation::layout::archi_models_dir(root),
        &|name| name.ends_with(".md") || name.ends_with(".schema.json"),
        &mut files,
    );
    files.sort_by_key(|file| {
        file.strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/")
    });
    files
}

/// 递归收集 `dir` 下文件名满足 `keep` 的文件（不跟随符号链接；目录缺席即零条目）。
fn collect_by_extension(dir: &Path, keep: &dyn Fn(&str) -> bool, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            collect_by_extension(&path, keep, files);
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(keep)
        {
            files.push(path);
        }
    }
}

#[cfg(test)]
mod config_test;
#[cfg(test)]
mod fact_test;
#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod report_test;
