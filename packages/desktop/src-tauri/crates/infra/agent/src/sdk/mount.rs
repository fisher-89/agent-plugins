//! 工具挂载单源：一张挂载清单（定义 / 准入档 / 执行体三元组）是工具面的唯一
//! 事实源。成员校验、tier 准入、`RunStarted.tools`、loop 执行分派四处全查同一
//! `definitions` 产出——MUST NOT 各自维护第二份名单。
//!
//! `finish_step` 与 `ask_user_question` MUST NOT 进静态清单：两者均由 [`definitions`]
//! 按注入面的 `finish` / `ask` 位铸造后追加（前者的 evaluator 形态 ID enum 取自
//! 本轮 prompt，后者按会话档位只换执行体）。
//!
//! provider 侧不变量：原生 ask 工具（provider 自己下发的同名工具）一律不挂——本
//! 清单的 ask 项即全量覆盖，MUST NOT 同时下挂 provider 原生同名工具。

use std::sync::OnceLock;

use archi::dto::{ApiStatus, ElementKind, GateTier};
use archi::edit::WriteAction;
use rig::completion::ToolDefinition;

/// 七通用工具封闭集（**定义作者处**：`[`build_registry`]` 前七项与
/// [`generic_definition`] 的 match 臂由它驱动）。MUST NOT 参与任何判定——准入
/// 档与成员校验全查挂载清单。
pub(crate) const TOOL_NAMES: [&str; 7] = ["read", "grep", "glob", "ls", "write", "edit", "bash"];

/// 七内建工具名（装配臂与 `tools: None` 的底座名字清单单点——出口只做**列举**，
/// 准入档与成员判定仍全查 [`registry`]）。
pub(crate) fn builtin() -> &'static [&'static str] {
    &TOOL_NAMES
}

/// `db_tables` 只读发现工具名（表清单 / 单表字段说明）：执行体在
/// [`crate::sdk::db_tool`]，会话可见性单源在 `compose`（explore / change 两臂）。
pub(crate) const DB_TABLES_TOOL: &str = "db_tables";

/// `db_query` 只读取数工具名（条件 / 排序 / 投影 / 分页）：执行体同上；查询语义
/// 单源在 `store`（本清单只管定义与准入档）。
pub(crate) const DB_QUERY_TOOL: &str = "db_query";

/// `create_explore_note` 专用工具名（explore 会话名字清单注入；执行体在
/// [`crate::sdk::explore_note`]，经 `LoopTurn` 上下文路由——不经 `tools::execute`
/// 纯函数）。
pub(crate) const EXPLORE_NOTE_TOOL: &str = "create_explore_note";

/// `archi_detail` 专用只读工具名（定位：已知在看哪个模块）。执行体在
/// [`crate::sdk::archi_tool`]，下发面单源在注入矩阵。
pub(crate) const ARCHI_DETAIL_TOOL: &str = "archi_detail";

/// `archi_search` 专用只读工具名（发现：还不知道功能归谁管）。执行体同上。
pub(crate) const ARCHI_SEARCH_TOOL: &str = "archi_search";

/// `archi_resolve` 专用只读工具名（坐标：文件 / 目录 / 集合 → 归属 · 区域 · 资产在盘 ·
/// 缺口 · 一跳）。执行体同上；**零解析、零扫代码**，响应是 agent-only 投影。
pub(crate) const ARCHI_RESOLVE_TOOL: &str = "archi_resolve";

/// `archi_trace` 专用只读工具名（拓扑：多跳 / 最短路 / 子树聚合 / 元素对边事实）。执行体
/// 同上；**一次 load + 遍历**，不读 schema / doc 正文。
pub(crate) const ARCHI_TRACE_TOOL: &str = "archi_trace";

/// `archi_check` 专用只读工具名（判定：哪里违反了判据——只给问题 + 位置 + 原因）。执行体
/// 同上；**恒全仓、零写盘**——报告落盘者恒为门禁 runner。
pub(crate) const ARCHI_CHECK_TOOL: &str = "archi_check";

/// `archi_element` 专用**写**工具名（元素 upsert / delete，可内联出边）。执行体在
/// [`crate::sdk::archi_tool`]，下发面单源在注入矩阵。
pub(crate) const ARCHI_ELEMENT_TOOL: &str = "archi_element";

/// `archi_relation` 专用**写**工具名（单条关系 upsert / delete）。执行体同上。
pub(crate) const ARCHI_RELATION_TOOL: &str = "archi_relation";

/// `archi_contract` 专用**写**工具名（契约产物两阶段：`bootstrap` 起草 + `generate`
/// 渲染写盘）。执行体在 [`crate::sdk::archi_tool`]（渲染 → 逐份写入保护 → 写盘端口委托），
/// 下发面单源在注入矩阵。
pub(crate) const ARCHI_CONTRACT_TOOL: &str = "archi_contract";

/// 两写工具的入参上限（**数字单点**：schema 键值与执行体 E1 硬闸取自同一组常量，
/// MUST NOT 在两处各写一份）。
pub(crate) struct WriteLimits {
    /// 元素 / 端点 FQN
    pub(crate) fqn: usize,
    /// `path` 条数
    pub(crate) path_items: usize,
    /// 单条 `path`
    pub(crate) path_item: usize,
    /// `metadata` 条数
    pub(crate) metadata_items: usize,
    /// `metadata` 键
    pub(crate) metadata_key: usize,
    /// `metadata` 值
    pub(crate) metadata_value: usize,
    /// `relations` 条数
    pub(crate) relations: usize,
    /// `relations[].apis` 条数（`archi_relation` 的 `apis` 同值）
    pub(crate) relation_apis: usize,
    /// 单条 `relations[].apis`
    pub(crate) relation_api: usize,
    /// `relations[].types` 条数（`archi_relation` 的 `types` 同值；单项长度复用
    /// [`Self::relation_api`]——两张清单的形态约束同源）
    pub(crate) relation_types: usize,
    /// `summary` / 关系 `desc`
    pub(crate) text: usize,
    /// `entry` / `doc` 指针
    pub(crate) pointer: usize,
    /// `file`（模型声明目录一级 `*.toml`）
    pub(crate) file: usize,
}

/// 两写工具入参上限的唯一定义（256 / 32 / 1024 / 32 / 64 / 512 / 64 / 32 / 128 / 32 /
/// 512 / 1024 / 256）。
pub(crate) const WRITE_LIMITS: WriteLimits = WriteLimits {
    fqn: 256,
    path_items: 32,
    path_item: 1024,
    metadata_items: 32,
    metadata_key: 64,
    metadata_value: 512,
    relations: 64,
    relation_apis: 32,
    relation_api: 128,
    relation_types: 32,
    text: 512,
    pointer: 1024,
    file: 256,
};

/// `propose_config` 专用工具名（config 会话唯一提案出口）：常量本体驻执行体模块
/// [`crate::sdk::config_propose`]，本清单再导出供装配臂 / 沙箱白名单引用。
pub(crate) use crate::sdk::config_propose::PROPOSE_CONFIG_TOOL;

/// 挂载项的准入档：`Protocol` 与 `Read` 三档恒放行，`Write` / `Execute` 需非
/// Default 档（与改造前三张按名常量表逐格等价）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolTier {
    /// 只读面（read / grep / glob / ls / archi_detail / archi_search / archi_resolve /
    /// archi_trace / archi_check / propose_config）
    Read,
    /// 写面（write / edit / create_explore_note / archi_element / archi_relation /
    /// archi_contract）
    Write,
    /// 执行面（bash）
    Execute,
    /// 协议面：任何档位放行（`finish_step`）
    Protocol,
}

/// 挂载项的执行体分类（loop 分派单点，取代按工具名的 `if` 链）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToolExec {
    /// 七通用工具：`tools::execute` 纯函数
    Pure,
    /// `create_explore_note`：`LoopTurn.explore_note` 上下文
    ExploreNote,
    /// 八个 archi 工具（五只读 + 三写：两模型写 + 一契约产物写）：`LoopTurn.archi` 上下文
    Archi,
    /// 两个 DB 只读工具：`LoopTurn.db` 上下文（两工具共用一个执行体，工具名
    /// 由 loop 侧传入——与 `Archi` 同形）
    Db,
    /// `propose_config`：`LoopTurn.config` 上下文
    Config,
    /// 收口工具：编排侧校验 + 本步收口（`orchestration::finish`）
    FinishStep(agent::FinishSpec),
    /// ask 工具：一个变体带档位（schema 单源，仅执行体行为不同）
    Ask(agent::AskMode),
}

/// 挂载项三元组（定义 / 准入档 / 执行体）。不含 `PartialEq`——`ToolDefinition`
/// 内含 `serde_json::Value`，无 `Eq`（本类型驻 infra，不承担 `Eq` 链）。
#[derive(Debug, Clone)]
pub(crate) struct ToolMount {
    pub(crate) definition: ToolDefinition,
    pub(crate) tier: ToolTier,
    pub(crate) exec: ToolExec,
}

/// 静态挂载清单（`OnceLock` 惰性单点：`ToolDefinition` 三字段均非 `const` 可
/// 构造）。
static REGISTRY: OnceLock<Vec<ToolMount>> = OnceLock::new();

/// 十九项静态挂载清单（唯一工具事实源）。**前七项仍是七内建**——`tools: None`
/// 的语义载体（[`definitions`] 直接取前七项）。
pub(crate) fn registry() -> &'static [ToolMount] {
    REGISTRY.get_or_init(build_registry)
}

/// 十九个字面构造项按序：七内建（Read ×4 / Write ×2 / Execute ×1 + `Pure`）→
/// `create_explore_note`（Write / `ExploreNote`）→ 五 archi 只读（Read / `Archi`，定义见
/// [`archi_detail_definition`] / [`archi_search_definition`] / [`archi_resolve_definition`] /
/// [`archi_trace_definition`] / [`archi_check_definition`]）→ 三 archi 写（Write / `Archi`，
/// 定义见 [`archi_element_definition`] / [`archi_relation_definition`] /
/// [`archi_contract_definition`]）→ 两 DB 只读（Read / `Db`，定义见
/// [`db_tables_definition`] / [`db_query_definition`]）→ `propose_config`（Read /
/// `Config`，定义见 [`crate::sdk::config_propose::definition`]）。
fn build_registry() -> Vec<ToolMount> {
    let mut mounts: Vec<ToolMount> = Vec::with_capacity(19);
    for name in TOOL_NAMES {
        mounts.push(ToolMount {
            definition: generic_definition(name),
            tier: match name {
                "write" | "edit" => ToolTier::Write,
                "bash" => ToolTier::Execute,
                _ => ToolTier::Read,
            },
            exec: ToolExec::Pure,
        });
    }
    mounts.push(ToolMount {
        definition: explore_note_definition(),
        tier: ToolTier::Write,
        exec: ToolExec::ExploreNote,
    });
    mounts.push(ToolMount {
        definition: archi_detail_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_search_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_resolve_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_trace_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_check_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_element_definition(),
        tier: ToolTier::Write,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_relation_definition(),
        tier: ToolTier::Write,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: archi_contract_definition(),
        tier: ToolTier::Write,
        exec: ToolExec::Archi,
    });
    mounts.push(ToolMount {
        definition: db_tables_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Db,
    });
    mounts.push(ToolMount {
        definition: db_query_definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Db,
    });
    mounts.push(ToolMount {
        definition: crate::sdk::config_propose::definition(),
        tier: ToolTier::Read,
        exec: ToolExec::Config,
    });
    mounts
}

/// 按名取定义（克隆出口）：compose 装配层成员校验（`None` 即非法名）与
/// [`definitions`] 取表的共同单点。
pub(crate) fn lookup(name: &str) -> Option<ToolDefinition> {
    registry()
        .iter()
        .find(|mount| mount.definition.name == name)
        .map(|mount| mount.definition.clone())
}

/// 本轮下发的挂载清单：`tools = None` → 内建七件；`Some(names)` → 按清单序
/// 过滤（未知名 `Err`，文案携非法名）；`ask` 位置位时追加 `ask_user_question`，
/// `finish` 位置位时追加 `finish_step`（两条独立分支，序为 ask 先、finish 后）。
pub(crate) fn definitions(
    injections: &agent::SessionInjections,
    prompt: &str,
) -> Result<Vec<ToolMount>, String> {
    let mut mounts: Vec<ToolMount> = match &injections.tools {
        None => registry().iter().take(TOOL_NAMES.len()).cloned().collect(),
        Some(names) => {
            for name in names {
                if lookup(name).is_none() {
                    return Err(format!("注入面非法工具名: {name}（挂载清单外）"));
                }
            }
            registry()
                .iter()
                .filter(|mount| names.iter().any(|name| name == &mount.definition.name))
                .cloned()
                .collect()
        }
    };
    // ask 位与 finish 位**互不依赖**（两条独立 `if`，无合取判据）：`finish = None`
    // 的会话仍有 ask，`ask = None` 的会话仍有 `finish_step`
    if let Some(mode) = injections.ask {
        mounts.push(ToolMount {
            definition: ToolDefinition {
                name: orchestration::ask::TOOL_NAME.to_owned(),
                description: orchestration::ask::description().to_owned(),
                parameters: orchestration::ask::parameters(),
            },
            tier: ToolTier::Protocol,
            exec: ToolExec::Ask(mode),
        });
    }
    if let Some(spec) = injections.finish {
        mounts.push(ToolMount {
            definition: ToolDefinition {
                name: orchestration::finish::TOOL_NAME.to_owned(),
                description: orchestration::finish::description(spec).to_owned(),
                parameters: orchestration::finish::parameters(spec, prompt),
            },
            tier: ToolTier::Protocol,
            exec: ToolExec::FinishStep(spec),
        });
    }
    Ok(mounts)
}

/// 词表拼接（`/` 分隔；值域清单由词汇单点派生，工具描述与响应共用同一份词表）。
fn vocabulary(words: impl IntoIterator<Item = &'static str>) -> String {
    words.into_iter().collect::<Vec<&str>>().join(" / ")
}

/// `archi_detail` 定义（定位：邻接 / 直接子元素 / **三份资产一次给全** / 声明位置）。
///
/// 五句描述（总量 ≤1500 B，`mount_test` 逐字守）：① 理解模块先调本工具；② 接口唯一凭据是
/// `.schema.json`；③ 文档正文整读、接口不必整读；④ `resolvedEntry` + `fileHash` 的用法；
/// ⑤ 坐标问题归 `archi_resolve`、发现归 `archi_search`。
fn archi_detail_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_DETAIL_TOOL.to_owned(),
        description: format!(
            "查询架构模型里的模块（定位：已知道在看哪个模块——理解模块先调本工具，三份资产的路径与结构面都在 assets）。\
             指定 element 返回 kind（{}）/ gate（{}）/ path / metadata、声明位置（modelFile + modelLine，可 edit 到该行）、\
             出边与入边、直接子元素、doc 单值、assets（拓扑 file/line 与出入度数、接口的键名摘要 + categories + 判读、文档的段名与体量；三段各自 present）。\
             接口的唯一凭据是 .schema.json：键名即定义，不必整读；文档（.md）无结构，正文 MUST 用 read 整读、MUST NOT 用 grep / offset 拼凑。\
             resolvedEntry 给入口三态（path 有值 / absence = undeclared 或 disabled / problem = 不可用成因）；fileHash 是该元素声明文件的当前内容哈希，可直接作 archi_element / archi_relation 的 expect。\
             坐标问题（文件 / 目录 / 元素集合）用 archi_resolve；不知道 FQN 时用 archi_search 检索。模型写坏时返回结构化诊断（先修模型）",
            vocabulary(ElementKind::ALL.map(ElementKind::as_str)),
            vocabulary(GateTier::ALL.map(GateTier::as_str)),
        ),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "element": { "type": "string", "description": "必填。元素 FQN（如 App.Auth；坐标问题用 archi_resolve）" }
            },
            "required": ["element"],
            "additionalProperties": false
        }),
    }
}

/// `archi_search` 定义（发现：还不知道功能归谁管）。
fn archi_search_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_SEARCH_TOOL.to_owned(),
        description: concat!(
            "在架构模型里按关键词检索元素与资产路径（发现：还不知道这功能归谁管时先搜）。",
            "匹配对象为元素 FQN / summary / metadata 值 / 资产路径与文件名（派生 <叶段>.md 与 <叶段>.schema.json 两条固定规则；",
            "不搜文档正文——正文用 read 整读），大小写不敏感且支持驼峰分词（AuthToken → auth / token）。",
            "返回元素薄条目与命中的资产路径（文档 / 接口）"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "关键词 / 元素名片段 / 文档路径片段（不得为空白）" },
                "scope": { "type": "string", "enum": ["elements", "doc", "all"], "description": "检索范围（缺省 all）" }
            },
            "required": ["query"]
        }),
    }
}

/// `archi_resolve` 定义（坐标：文件 / 目录 / 集合 → 元素；零解析、零扫代码）。
///
/// 四句描述：① 一次给全归属与资产在盘；② 无主文件是 `matches[].element = null`（模型缺口，
/// 不是错误）；③ `region` 回答「这个目录里有哪些模块」（含祖先与跨边界）；④ 只给事实、不给处置。
fn archi_resolve_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_RESOLVE_TOOL.to_owned(),
        description: concat!(
            "把文件 / 目录 / 元素集合翻成一份坐标切片（坐标：手上是文件，要问这块涉及哪些元素）。",
            "一次给全：matches（逐文件归属：element / via / matched / 在盘 / 源码 / 豁免 / containsElements）、",
            "elements（三资产在盘 + 自身缺口 + 一跳邻居）、assetFiles（资产落点）、gaps（unowned / paths / entries / docs / schemas / generated 六个事实数组）、coverage 读数。",
            "无主文件是 matches[].element = null——那是模型缺口，不是错误；空模型同样合法（全部 element = null）。",
            "region 回答「这个目录里有哪些模块」：equal / inside / partial / containing 四类，containing 是包住该目录的祖先（它不拥有目录里的文件，故永不进 matches）。",
            "只给事实、不给处置——哪个相位修由提示词决定。files / dirs / elements 至少给一个；includeFiles 才读元素 path 下的源文件清单"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "files": { "type": "array", "maxItems": 200, "items": { "type": "string" }, "description": "repo 相对源文件路径（≤200 条）" },
                "dirs": { "type": "array", "maxItems": 50, "items": { "type": "string" }, "description": "repo 相对目录（≤50 条；按目录路径本身做前缀比较，不展开成源文件）" },
                "elements": { "type": "array", "maxItems": 100, "items": { "type": "string" }, "description": "元素 FQN（≤100 个；超限即截断，coverage.truncated 留痕，不升格为错误）" },
                "includeFiles": { "type": "boolean", "description": "附带每个元素拥有的源文件（每元素 ≤40 条）" }
            },
            "required": []
        }),
    }
}

/// `archi_trace` 定义（拓扑：多跳 / 最短路 / 子树聚合 / 元素对边事实）。
///
/// 四句描述：① 四个动作各答一个问题；② 节点已带 `kind` / `summary` / `path`；③ `frontier`
/// 是「是否继续展开」的收敛点；④ `edge` 对未声明的元素对同样可查。
fn archi_trace_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_TRACE_TOOL.to_owned(),
        description: concat!(
            "沿架构模型做拓扑遍历（拓扑：追依赖 / 影响面 / 层级）。四个动作各答一个问题：",
            "expand = 上下游 N 跳子图（direction in / out / both，depth 1..3）；path = A 与 B 怎么连（BFS 最短路，找不到即 found = false，不是错误）；",
            "subtree = 这一层整体依赖谁 / 谁依赖它（子树内边 / 入向 / 出向三类聚合——纯容器元素的直接邻域常为 0，聚合读数不为 0）；",
            "edge = 这条边真的存在吗（模型声明可空 + 代码实际使用名 + 两桶 + 命中点 + scannedFiles）。",
            "节点已带 kind / summary / path，不必为每个邻居再调 archi_detail；边带声明的 apis / types。",
            "frontier 列出「达到跳数上限仍有未展开边」的节点与出入度数，是「要不要继续展开」的收敛点。",
            "同输入逐字节相同（零跨调用缓存）；不读 schema / 文档正文"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["expand", "path", "subtree", "edge"], "description": "必填，封闭四值：expand / path / subtree / edge" },
                "element": { "type": "string", "description": "expand / subtree 必填：元素 FQN" },
                "from": { "type": "string", "description": "path / edge 必填：起点 FQN" },
                "to": { "type": "string", "description": "path / edge 必填：终点 FQN" },
                "direction": { "type": "string", "enum": ["in", "out", "both"], "description": "expand 三值（缺省 both）；path 只收 in / out（缺省 out）" },
                "depth": { "type": "integer", "minimum": 1, "maximum": 3, "description": "expand 的跳数（1..3，缺省 1）" }
            },
            "required": ["action"]
        }),
    }
}

/// `archi_check` 定义（判定：哪里违反了判据——只给问题 + 位置 + 原因）。
///
/// 描述面与判定面同向：每条都带 `message` 与 `occurrences`；`error` 档阻断、`warn` 档不阻断；
/// 超大时用 `elements` / `files` 缩小范围。零 `scope` / `summary` / `entries` 三档措辞。
fn archi_check_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_CHECK_TOOL.to_owned(),
        description: concat!(
            "读架构判据（写完模型 / 改完代码后自查）：只给「问题 + 位置 + 原因」，每条都带 message 与 occurrences。",
            "恒全仓判定、零写盘；不传参 = 全仓权威读数，传 elements / files = 判定后过滤（passed / status 仍按全量）。",
            "error 档（errors / apiErrors）能阻断归档，必须逐条修；warn 档不阻断但应逐条修。",
            "modelWarnings 含 noPath / pathNotFound / apiWithoutPath；suppressed 给被压制的问题与理由（豁免不等于不存在）。",
            "artifacts 给三类生成物差异（mismatched / orphaned / missing，与 IPC archi_api_check 同源）——非空且本轮有 archi_contract 时自行重生成。",
            "「谁的代码 / 谁的模块」「有多少元素 / 多少边」这类结构问题归 archi_resolve；超大时用 elements / files 缩小范围。",
            "每次调用都重新全量判定、零跨调用缓存。模型结构错时返回诊断清单（先修模型）"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "elements": { "type": "array", "maxItems": 100, "items": { "type": "string" }, "description": "只查这些元素相关的问题（≤100）" },
                "files": { "type": "array", "maxItems": 200, "items": { "type": "string" }, "description": "只查这些路径相关的问题（≤200）" }
            },
            "required": []
        }),
    }
}

/// `archi_element` 定义（写面平铺 schema：逐字段 `description` 写明缺省与陷阱，`enum`
/// 全由封闭词表派生，上限取 [`WRITE_LIMITS`]）。
///
/// 描述面只答四件事（形态归本工具参数面与 parser 诊断）：写盘原子且坏
/// 文本不可产出、`expect` ↔ `hash` 闭环、`cascade` 只同一模型文件、**写入把目标文件归一
/// 到规范序**（手改拆开的子树会被合回，顺带搬家的块经 `reordered` 报出）。
fn archi_element_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_ELEMENT_TOOL.to_owned(),
        description: concat!(
            "写架构模型的一个元素（元素 upsert / delete，可内联出边）：参数面即字段清单，",
            "工具负责渲染 + 重解析自证 + 回读 ⇒ 坏文本不可产出（任一失败即 Err 且零落盘）。",
            "三态：字段省略 = 不动、给 null = 清空、给值 = 设值。",
            "乐观锁：expect 填目标文件当前内容哈希（上一轮响应的 hash 或 archi_detail 的 fileHash 可直接用），",
            "不匹配即 Err 且不写盘；响应里的 hash 就是写后新值。",
            "cascade 只作用于**同一模型文件内**的子树与出入边（闭包跨文件即 Err 点名文件与阻塞项）。",
            "写入还会把目标文件归一到规范序（子树连续 + 关系组连续）：手改拆开的子树会在下一次工具写时被合回，",
            "顺带搬家的块经响应 reordered 报出（moved 为块数真值、blocks 至多 8 项）；",
            "字段值域与形态看本工具各参数（参数面即字段清单）；写完用 archi_check 自查"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": WriteAction::ALL.map(WriteAction::as_str),
                    "description": "必填：upsert（建或改）/ delete（删；只取 element / cascade / expect）"
                },
                "element": {
                    "type": "string",
                    "maxLength": WRITE_LIMITS.fqn,
                    "description": "必填：元素完整 FQN（如 Backend.Core.Billing）"
                },
                "kind": {
                    "type": "string",
                    "enum": ElementKind::ALL.map(ElementKind::as_str),
                    "description": "元素种类：package = 编译单元 / module = 实现单元 / composite = 纯容器；新建必填，在案元素给了即 Err"
                },
                "gate": {
                    "type": "string",
                    "enum": GateTier::ALL.map(GateTier::as_str),
                    "description": format!("门禁档位，合法值 {}；缺省 off（新元素 ratchet 起点）", vocabulary(GateTier::ALL.map(GateTier::as_str)))
                },
                "api": {
                    "type": "string",
                    "enum": ApiStatus::ALL.map(ApiStatus::as_str),
                    "description": format!("契约状态，合法值 {}；缺省 declared（none = 显式声明本模块无 API，此时入口文档写在 doc）", vocabulary(ApiStatus::ALL.map(ApiStatus::as_str)))
                },
                "entry": {
                    "type": ["string", "null"],
                    "maxLength": WRITE_LIMITS.pointer,
                    "description": "实现入口指针（三态）：省略 = 不动，null = 清键；有入口写 repo 相对 POSIX 源文件路径（MUST 落在 path 覆盖范围内），明说无入口写 \"none\""
                },
                "path": {
                    "type": ["array", "null"],
                    "maxItems": WRITE_LIMITS.path_items,
                    "items": { "type": "string", "maxLength": WRITE_LIMITS.path_item },
                    "description": "覆盖范围（`./` 前缀、目录尾 `/`、文件到扩展名；不承载入口推导）：省略 = 不动，[] = 清键；基数随 kind——package 至多一条包根（纯容器可留空）、module 必填、composite 选填"
                },
                "doc": {
                    "type": ["string", "null"],
                    "maxLength": WRITE_LIMITS.pointer,
                    "description": "入口文档指针（repo 相对 POSIX）：只有 api = none 的元素可写；省略 = 不动，null = 清键"
                },
                "summary": {
                    "type": ["string", "null"],
                    "maxLength": WRITE_LIMITS.text,
                    "description": "一行摘要：省略 = 不动，null = 清键"
                },
                "metadata": {
                    "type": ["object", "null"],
                    "maxProperties": WRITE_LIMITS.metadata_items,
                    "additionalProperties": { "type": "string", "maxLength": WRITE_LIMITS.metadata_value },
                    "description": format!("自由元数据表，值 MUST 是字符串（键 ≤{} 字符）；省略 = 不动，空对象 = 清键", WRITE_LIMITS.metadata_key)
                },
                "relations": {
                    "type": "array",
                    "maxItems": WRITE_LIMITS.relations,
                    "description": "内联出边：省略 / [] = 出边不动，未列出的既有边零改动；同批 to 唯一；action = delete 项不得带 desc / apis / types；只作用于目标文件（已声明在他处即 Err 并指向 archi_relation）",
                    "items": {
                        "type": "object",
                        "properties": {
                            "to": {
                                "type": "string",
                                "maxLength": WRITE_LIMITS.fqn,
                                "description": "目标元素 FQN（必填；须已在案）"
                            },
                            "desc": {
                                "type": ["string", "null"],
                                "maxLength": WRITE_LIMITS.text,
                                "description": "关系说明：省略 = 不动，null = 清键"
                            },
                            "apis": {
                                "type": "array",
                                "maxItems": WRITE_LIMITS.relation_apis,
                                "items": { "type": "string", "maxLength": WRITE_LIMITS.relation_api },
                                "description": "关系的 apis（值依赖名，只写名字；TS 具名 import/export 无 `type` 标记 / Rust 值引用）：省略 = 不动，[] = 清键"
                            },
                            "types": {
                                "type": "array",
                                "maxItems": WRITE_LIMITS.relation_types,
                                "items": { "type": "string", "maxLength": WRITE_LIMITS.relation_api },
                                "description": "关系的 types（类型依赖名，只写名字；TS `import type` / specifier `type` / Rust 无值引用）：省略 = 不动，[] = 清键"
                            },
                            "action": {
                                "type": "string",
                                "enum": WriteAction::ALL.map(WriteAction::as_str),
                                "description": "本条的动（缺省 upsert；delete = 删该边，不存在即 Err）"
                            }
                        },
                        "required": ["to"]
                    }
                },
                "expect": {
                    "type": "string",
                    "description": "目标文件当前内容哈希（sha256:<hex>）：省略 = 不校验；取上一轮响应的 hash 或 archi_detail 的 fileHash"
                },
                "file": {
                    "type": "string",
                    "maxLength": WRITE_LIMITS.file,
                    "description": "新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件；既有元素只允许同值（迁文件属独立语义）"
                },
                "create": {
                    "type": "boolean",
                    "description": "新建文件需显式许可：file 指向的文件不存在且无 create 即 Err；缺省 false"
                },
                "cascade": {
                    "type": "boolean",
                    "description": "仅 action = delete：级联删除同一模型文件内的子树与出入边；缺省 false。配 action = upsert 即 Err"
                }
            },
            "required": ["action", "element"]
        }),
    }
}

/// `archi_relation` 定义（单条关系 upsert / delete；响应是薄形，不付全量重解析）。
///
/// 描述面与 `archi_element` 同四件事（关系面口径的第四件：同 `from` 组连续）。
fn archi_relation_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_RELATION_TOOL.to_owned(),
        description: concat!(
            "写架构模型的一条关系（关系 upsert / delete）：参数面即关系字段清单，",
            "工具负责渲染 + 重解析自证 + 回读 ⇒ 坏文本不可产出（任一失败即 Err 且零落盘）。",
            "落点 = 该关系声明的文件；新增关系落 from 元素所在文件。",
            "乐观锁：expect 填目标文件当前内容哈希（上一轮响应的 hash 或 archi_detail 的 fileHash），",
            "不匹配即 Err 且不写盘；响应里的 hash 就是写后新值。",
            "写入还会把目标文件归一到规范序（同一 from 的关系条目连续）：手改拆开的关系组会在下一次工具写时被并回，",
            "顺带搬家的块经响应 reordered 报出（moved 为块数真值、blocks 至多 8 项）；",
            "一次只动一条边——同一元素的多条边用 archi_element 的内联 relations，判据读数用 archi_check 取"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": WriteAction::ALL.map(WriteAction::as_str),
                    "description": "必填：upsert（建或改）/ delete（删该边，不存在即 Err）"
                },
                "from": {
                    "type": "string",
                    "maxLength": WRITE_LIMITS.fqn,
                    "description": "必填：起点元素 FQN（须已在案）"
                },
                "to": {
                    "type": "string",
                    "maxLength": WRITE_LIMITS.fqn,
                    "description": "必填：终点元素 FQN（须已在案）"
                },
                "desc": {
                    "type": ["string", "null"],
                    "maxLength": WRITE_LIMITS.text,
                    "description": "关系说明：省略 = 不动，null = 清键"
                },
                "apis": {
                    "type": "array",
                    "maxItems": WRITE_LIMITS.relation_apis,
                    "items": { "type": "string", "maxLength": WRITE_LIMITS.relation_api },
                    "description": "关系的 apis（值依赖名，只写名字；TS 具名 import/export 无 `type` 标记 / Rust 值引用）：省略 = 不动，[] = 清键"
                },
                "types": {
                    "type": "array",
                    "maxItems": WRITE_LIMITS.relation_types,
                    "items": { "type": "string", "maxLength": WRITE_LIMITS.relation_api },
                    "description": "关系的 types（类型依赖名，只写名字；TS `import type` / specifier `type` / Rust 无值引用）：省略 = 不动，[] = 清键"
                },
                "expect": {
                    "type": "string",
                    "description": "目标文件当前内容哈希（sha256:<hex>）：省略 = 不校验；取上一轮响应的 hash 或 archi_detail 的 fileHash"
                }
            },
            "required": ["action", "from", "to"]
        }),
    }
}

/// `archi_contract` 定义（契约产物两阶段：`bootstrap` 起草 + `generate` 渲染写盘）。
///
/// 六句描述（`mount_test` 守）：起草指路、用法与三字段、零产出正常、孤儿常态、覆盖风险与
/// `git status`、冲突处置。零本仓命令名、零「`.schema.json` 是生成物」、零 `remedy` 政策位。
fn archi_contract_definition() -> ToolDefinition {
    ToolDefinition {
        name: ARCHI_CONTRACT_TOOL.to_owned(),
        description: concat!(
            "生产契约产物（两阶段）：bootstrap 按元素 FQN 出两份草稿——schema 骨架与 doc 骨架，",
            "是新建 / 补接口的第一步（element 必填、零写盘，落盘仍走 write / edit 的写闸）。",
            "generate 按当前模型的契约渲染并写入两类生成物（入口同级 .i.rs / .i.ts）：幂等",
            "（字节相同即不重写、mtime 不动）、无参数（root 取本会话 cwd），返回 { written, unchanged, conflicts }。",
            "零产出是正常，不是失败：入口未解析 / 接口面留白（$defs 与 properties 皆空）/ 未写 .schema.json 的元素不产生生成物。",
            "生成器从不删除孤儿生成物，orphaned 非空属常态；MUST NOT 为了清空它去手改生成物。",
            "生成会覆盖同名 <入口主干>.i.*（含手写文件）：调用前先 git status 确认工作树干净，以便意外可 git restore 回滚。",
            "conflicts 非空即被写入保护拒绝、整批零写盘；把冲突（路径 + reason）报告给用户处置，",
            "MUST NOT 换工具重试、MUST NOT 手改生成物绕过。只写两类生成物，不写模型、不写契约资产。"
        )
        .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["bootstrap", "generate"], "description": "必填：bootstrap（出双草稿、零写盘）/ generate（渲染 + 写盘）" },
                "element": { "type": "string", "description": "bootstrap 必填：元素 FQN；generate 不接受（root 取 per-turn 会话 cwd）" }
            },
            "required": ["action"],
            "additionalProperties": false
        }),
    }
}

/// `db_tables` 定义（发现：先知道有哪些表、每张表是什么、字段叫什么）。
fn db_tables_definition() -> ToolDefinition {
    ToolDefinition {
        name: DB_TABLES_TOOL.to_owned(),
        description: "查询本机数据的表结构（**先 db_tables 后 db_query**）。省略 table 返回表清单，\
             每行含 dimension（user / workspace）/ table（db_query 的 table 入参取值）/ count（记录数）/ \
             summary（表介绍）；给定 table 返回该表字段清单，每字段含 name（**落库线名**，可直接喂 \
             db_query 的 field）/ type（类型文本）/ doc（字段说明），不吐清单字段；另含 keyFields\
             （记录主键路径，db_query 结果的 records[].key 即其投影——**仅标识记录**，where / order / \
             select 可用任意字段，不限于 keyFields）。可选 scope 收窄维度（\"user\" = 全局库，\"workspace\" = \
             当前工作区库），缺省两库全列；带 table 时按表所属维度解析"
            .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "scope": { "type": "string", "enum": ["user", "workspace"], "description": "收窄维度（缺省两库全列）" },
                "table": { "type": "string", "description": "表名（省略 = 表清单；给出 = 该表字段说明）" }
            },
            "required": []
        }),
    }
}

/// `db_query` 定义（取数：声明式条件 / 排序 / 投影 / 分页，语义单源在 store）。
fn db_query_definition() -> ToolDefinition {
    ToolDefinition {
        name: DB_QUERY_TOOL.to_owned(),
        description: format!(
            "按条件取本机数据（只读）。scope 指定取哪一库：\"user\" = 全局库（跨工作区共享的表）、\
             \"workspace\" = 当前工作区库（**缺省**）；表不属所选维度时按报错提示补 scope。\
             字段名用**落库线名**（camelCase，如 changeId 而非 change_id；\
             写错会报错并列出候选线名，拿不准先 db_tables 下钻；任意字段均可用于 where / order / \
             select，不限于主键）。where 为条件数组、**多项 AND**（无 OR）；\
             op 词表：{}；点号下钻支持（event.kind、configSnapshot.model），**数组下标不支持**\
             （event.blocks.0.name 报错）；LIKE 只用 %（前缀 / 后缀 / 包含，无 % 即等值，\\% \\_ 为字面）。\
             order 缺省主键自然序（给出即全量排序后切页，null 恒排末位）；select 为投影路径\
             （key 恒在、不占名额）；offset 缺省 0；limit 缺省 20 / 上限 1000（越界报错、不钳位）。\
             **行数是名义上限、40 KB 字节预算是实际生效值**：一次可能只回 20 余行，请据返回体的 \
             total（表全量）/ matched（命中）/ returned（本页）与 truncatedBy 判断，不要据 returned \
             推断库里有多少。注意 session / session_event 是**本会话自身转录**，查询会把当前对话\
             再次喂回上下文，慎查",
            vocabulary(store::QUERY_OPS)
        ),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "table": { "type": "string", "description": "表名（db_tables 清单取值）" },
                "scope": { "type": "string", "enum": ["user", "workspace"], "description": "取哪一库（缺省 workspace）" },
                "where": {
                    "type": "array",
                    "description": "条件数组（AND 组合）",
                    "items": {
                        "type": "object",
                        "properties": {
                            "field": { "type": "string", "description": "落库线名（支持点号下钻，不支持数组下标）" },
                            "op": { "type": "string", "enum": store::QUERY_OPS, "description": "比较符（封闭词表）" },
                            "value": { "description": "比较值（IN 须为数组；IS NULL / IS NOT NULL 不接）" }
                        },
                        "required": ["field", "op"]
                    }
                },
                "order": {
                    "type": "object",
                    "description": "排序（缺省主键自然序）",
                    "properties": {
                        "field": { "type": "string", "description": "排序字段路径" },
                        "desc": { "type": "boolean", "description": "降序（缺省升序；null 恒排末位）" }
                    },
                    "required": ["field"]
                },
                "select": {
                    "type": "array",
                    "description": "投影路径集（key 恒在）",
                    "items": { "type": "string" }
                },
                "offset": { "type": "integer", "description": "深翻偏移（缺省 0）" },
                "limit": { "type": "integer", "description": "本页行数上限（缺省 20、上限 1000；预算会先生效）" }
            },
            "required": ["table"]
        }),
    }
}

/// `create_explore_note` 定义（无路径参数——服务端按会话解析目标）。
fn explore_note_definition() -> ToolDefinition {
    ToolDefinition {
        name: EXPLORE_NOTE_TOOL.to_owned(),
        description: "为当前探索会话的笔记落盘并定名。无路径参数——服务端按当前会话解析目标：\
             占位会话（未定名）原子完成文件创建与记录定名（一次调用即最终名，勿先用 bash 造\
             文件）；已定名会话仅接受与记录同名且文件缺失的补建。返回笔记路径（repo 相对、\
             `/` 分隔），供 edit 续用"
            .to_owned(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "本次探索的 kebab-case 最终名（小写字母/数字，可用 `-` 连接；已定名会话必须与记录同名）" },
                "content": { "type": "string", "description": "笔记初稿全文（原样落盘）" }
            },
            "required": ["name", "content"]
        }),
    }
}

/// 七通用工具定义（[`TOOL_NAMES`] 逐名 match；内容与参数化前的字面量逐字
/// 一致）。
fn generic_definition(name: &str) -> ToolDefinition {
    match name {
        "read" => ToolDefinition {
            name: "read".to_owned(),
            description:
                "读取文件内容（行号前缀输出）。可选 offset（1 起始行号）与 limit（行数）；\
                          单次至多 2000 行，超限截断留痕，可用 offset 翻页读取后续窗口。\
                          未指定 offset / limit 且文件较大时只预览前 100 行并提示分页——\
                          需要整读请显式给 offset / limit"
                    .to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "workspace 内文件路径" },
                    "offset": { "type": "integer", "description": "起始行号（1 起始，缺省 1）" },
                    "limit": { "type": "integer", "description": "读取行数（缺省至多 2000 行读到文件尾）" }
                },
                "required": ["path"]
            }),
        },
        "grep" => ToolDefinition {
            name: "grep".to_owned(),
            description:
                "行级正则匹配：返回命中行（文件路径:行号: 内容）；path 传目录时递归扫描其下文件；\
                 可选 context 携带匹配行上下文（命中行 ± N 行）"
                    .to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "workspace 内文件或目录路径（目录时递归扫描）" },
                    "pattern": { "type": "string", "description": "正则表达式（regex 语法，非法正则报错）" },
                    "context": { "type": "integer", "description": "匹配行上下文行数（命中行 ± N，缺省 0；窗口合并去重，不连续组间以 -- 分隔）" }
                },
                "required": ["path", "pattern"]
            }),
        },
        "glob" => ToolDefinition {
            name: "glob".to_owned(),
            description: "按 glob 模式列出 workspace 内匹配文件（root 相对模式，上限 200 条）"
                .to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "root 相对 glob 模式（如 src/**/*.rs）" }
                },
                "required": ["pattern"]
            }),
        },
        "ls" => ToolDefinition {
            name: "ls".to_owned(),
            description: "列目录：一级条目（目录带 / 后缀），字母序".to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "workspace 内目录路径" }
                },
                "required": ["path"]
            }),
        },
        "write" => ToolDefinition {
            name: "write".to_owned(),
            description: "覆写文件（全量覆盖；缺失父目录自动创建）".to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "workspace 内文件路径" },
                    "content": { "type": "string", "description": "写入全文" }
                },
                "required": ["path", "content"]
            }),
        },
        "edit" => ToolDefinition {
            name: "edit".to_owned(),
            description: "精确串替换：old_string 在文件中必须唯一命中（多处需 replace_all）"
                .to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "workspace 内文件路径" },
                    "old_string": { "type": "string", "description": "待替换的精确原文" },
                    "new_string": { "type": "string", "description": "替换后的文本" },
                    "replace_all": { "type": "boolean", "description": "全部替换（缺省仅首处且要求唯一命中）" }
                },
                "required": ["path", "old_string", "new_string"]
            }),
        },
        "bash" => ToolDefinition {
            name: "bash".to_owned(),
            description: "执行 shell 命令并返回合并输出（stdout 段在前、stderr 段带 [stderr] \
                          标记在后）；cwd 为 workspace root，非零退出码报错并携带输出。超时为活性\
                          护栏，超时即终止进程树；每次调用必须给 intent（缺失或空白即拒绝执行）"
                .to_owned(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "待执行的命令行（git-bash / sh unix 语法优先，探测失败退 PowerShell）" },
                    "intent": { "type": "string", "description": "一句话说明这条命令要干什么——折叠状态下用户只读这一行（与 Bash 同排展示，超长自动省略）。建议不超过 30 字，写目的而非复述命令文本" },
                    "timeout_ms": { "type": "integer", "description": "超时毫秒（缺省 120000；须在 1000-1800000 内，越界报错不执行，超时终止进程树）" }
                },
                "required": ["command", "intent"]
            }),
        },
        other => unreachable!("generic_definition 仅承接 TOOL_NAMES 封闭集: {other}"),
    }
}

/// 测试夹具：按名字清单构造注入面（`finish` 缺省 `None`），压平字面构造面。
#[cfg(test)]
pub(crate) fn injected(names: &[&str]) -> agent::SessionInjections {
    injected_finish(names, None)
}

/// 测试夹具同族：名字清单 + 收口档位（`finish` 位置位的正向面）。
#[cfg(test)]
pub(crate) fn injected_finish(
    names: &[&str],
    finish: Option<agent::FinishSpec>,
) -> agent::SessionInjections {
    agent::SessionInjections {
        preamble: None,
        tools: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        finish,
        ask: None,
        protect: None,
        before_done: None,
    }
}
