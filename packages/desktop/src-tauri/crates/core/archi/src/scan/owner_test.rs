//! `scan::owner` 的单元测试：归属两态（唯一最长前缀 / 无命中）、`off` 元素仍可归属、
//! `.i.<ext>` 生成物的入口派生路径恒等命中，`path` 归一三写法，文件级粒度，空前缀与
//! 规模边界。
//!
//! 零 mock：`ArchiElement` 直接构造（纯值，不经解析——AC-2 要求「直接造模型」）；
//! 零 IO（纯字符串前缀匹配）。

use std::collections::BTreeMap;

use crate::dto::{ApiStatus, ArchiElement, ElementKind, GateTier, NodeMark};

use super::owner::{Owner, OwnerIndex, OwnerVia};

/// 元素构造器（`path` 原文直传，不经归一——归一是被测行为）。
fn element(fqn: &str, gate: GateTier, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        gate,
        api: ApiStatus::Declared,
        entry: None,
        path: paths.iter().map(|path| (*path).to_owned()).collect(),
        summary: None,
        metadata: BTreeMap::new(),
        model_file: ".dev-team/architecture/graph/model/01-test.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    }
}

/// 单元素命中（`Owner::Element` 的 fqn 断言辅助）。
fn owned_fqn(owner: &Owner) -> &str {
    match owner {
        Owner::Element { fqn, .. } => fqn,
        other => panic!("期望 Element 归属，实际：{other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 正向：最长前缀唯一命中
// ---------------------------------------------------------------------------

/// 正向（AC-2）：`App`(`./src/`) + `App.Auth`(`./src/auth/`) 两级模型——深层文件
/// 归最深元素，浅层文件归上层元素（取最长而非首个命中）。
#[test]
fn 最长前缀唯一命中() {
    let index = OwnerIndex::build(&[
        element("App", GateTier::Warn, &["./src/"]),
        element("App.Auth", GateTier::Warn, &["./src/auth/"]),
    ]);
    assert_eq!(
        owned_fqn(&index.owner_of("src/auth/token.ts")),
        "App.Auth",
        "深层文件归最长前缀元素"
    );
    assert_eq!(
        owned_fqn(&index.owner_of("src/other.ts")),
        "App",
        "仅被浅层前缀覆盖的文件归上层元素"
    );
}

/// 正向：归属与元素 `gate` 档**无关**——三档元素都按最长前缀命中同一个 `Element`
/// （档位是判据面的事，归属只出事实）。
#[test]
fn gate档位不影响归属() {
    let cases = [
        (
            "App.Strict",
            GateTier::Strict,
            "src/strict/x.ts",
            "src/strict/",
        ),
        ("App.Warn", GateTier::Warn, "src/warn/x.ts", "src/warn/"),
        ("App.Off", GateTier::Off, "src/off/x.ts", "src/off/"),
    ];
    for (fqn, gate, probe, path) in cases {
        let index = OwnerIndex::build(&[element(fqn, gate, &[path])]);
        match index.owner_of(probe) {
            Owner::Element { fqn: hit } => assert_eq!(hit, fqn, "{probe} 归属 {fqn}"),
            other => panic!("{probe} 期望 Element 归属，实际：{other:?}"),
        }
    }
}

/// 边界（本变更）：文件只被 `gate = off` 元素覆盖 → 仍返回 `Element`（归属面覆盖全部
/// `path` 非空元素；`off` 不再把文件折出 `matched[]`）。
#[test]
fn off元素仍可归属() {
    let index = OwnerIndex::build(&[element("App.Legacy", GateTier::Off, &["./src/legacy/"])]);
    match index.owner_of("src/legacy/old.ts") {
        Owner::Element { fqn } => assert_eq!(fqn, "App.Legacy"),
        other => panic!("off 元素仍应可归属，实际：{other:?}"),
    }
}

/// 异常：无命中——空索引与「索引只覆盖别的目录」两形态均 `None`。
#[test]
#[allow(non_snake_case)]
fn 无命中返回None() {
    let empty = OwnerIndex::build(&[]);
    assert_eq!(
        empty.owner_of("src/billing/x.ts"),
        Owner::None,
        "空索引恒无主"
    );

    let index = OwnerIndex::build(&[element("App.Auth", GateTier::Warn, &["src/auth/"])]);
    assert_eq!(
        index.owner_of("src/billing/x.ts"),
        Owner::None,
        "前缀不覆盖即无主"
    );
}

// ---------------------------------------------------------------------------
// 边界：path 归一变体
// ---------------------------------------------------------------------------

/// 边界：`path` 三写法（`./src/auth/` / `src\auth` / `src/auth`）归一后等价。
#[test]
fn path归一三写法等价() {
    let forms = ["./src/auth/", "src\\auth", "src/auth"];
    let mut results: Vec<Option<String>> = Vec::new();
    for form in forms {
        let index = OwnerIndex::build(&[element("App.Auth", GateTier::Warn, &[form])]);
        match index.owner_of("src/auth/token.ts") {
            Owner::Element { fqn, .. } => results.push(Some(fqn)),
            Owner::None => results.push(None),
        }
    }
    assert_eq!(
        results,
        vec![
            Some("App.Auth".to_owned()),
            Some("App.Auth".to_owned()),
            Some("App.Auth".to_owned())
        ],
        "三种写法归一后对同一文件结果相等"
    );
}

/// 边界：文件级 `path` 是精确全等——同目录其他文件不归该元素。
#[test]
fn 文件级path精确匹配() {
    let index = OwnerIndex::build(&[element(
        "App.Auth",
        GateTier::Warn,
        &["./src/auth/index.ts"],
    )]);
    assert_eq!(
        owned_fqn(&index.owner_of("src/auth/index.ts")),
        "App.Auth",
        "文件级 path 全等命中"
    );
    assert_eq!(
        index.owner_of("src/auth/other.ts"),
        Owner::None,
        "同目录其他文件不命中文件级 path"
    );
}

/// 边界：空条目（`""` 与归一后为空的 `"./"`）一律不入选（`build` 只收非空前缀，
/// 不成为兜底归属）；前缀抢占对照取「较短非空前缀 vs 较长前缀」，深层文件恒归最长。
#[test]
fn 根前缀与空条目() {
    for empty in ["", "./"] {
        let index = OwnerIndex::build(&[element("App.Empty", GateTier::Warn, &[empty])]);
        assert_eq!(
            index.owner_of("src/auth/token.ts"),
            Owner::None,
            "空条目 {empty:?} 归一为空前缀后丢弃（不成为兜底归属）"
        );
    }

    let prefix_pair = OwnerIndex::build(&[
        element("App", GateTier::Warn, &["src"]),
        element("App.Auth", GateTier::Warn, &["src/auth/"]),
    ]);
    assert_eq!(
        owned_fqn(&prefix_pair.owner_of("src/billing/x.ts")),
        "App",
        "较短前缀覆盖任意深层文件"
    );
    assert_eq!(
        owned_fqn(&prefix_pair.owner_of("src/auth/token.ts")),
        "App.Auth",
        "前缀不被较短者抢占（最长前缀优先）"
    );
}

/// 边界：空元素列表 → 任何查询恒 `None`（零 panic）。
#[test]
fn 空元素列表恒无主() {
    let index = OwnerIndex::build(&[]);
    for probe in ["", "src/a.ts", "a.ts", "./src/a.ts"] {
        assert_eq!(index.owner_of(probe), Owner::None, "{probe:?} 应无主");
    }
}

// ---------------------------------------------------------------------------
// 边界：规模与字符面
// ---------------------------------------------------------------------------

/// 边界：200 元素规模（各持互不重叠的前缀）→ 命中项恒为最长且唯一；构建一次后多次
/// 查询结果稳定。
///
/// 同根重叠的旧样例已删：那是装载期 `duplicatePath` 停摆的形态，扫描面拿不到那样的图。
#[test]
fn 二百元素规模与最长唯一前缀() {
    let mut elements: Vec<ArchiElement> = Vec::new();
    for index in 0..200 {
        elements.push(element(
            &format!("App.Distinct{index:03}"),
            GateTier::Warn,
            &[format!("src/distinct{index:03}/").as_str()],
        ));
    }
    let index = OwnerIndex::build(&elements);

    // 五个互不重叠的探针：恒最长且唯一，两次查询相等。
    for probe_index in [0usize, 1, 42, 137, 199] {
        let probe = format!("src/distinct{probe_index:03}/x.ts");
        let owner = index.owner_of(&probe);
        assert_eq!(owner, index.owner_of(&probe), "规模下结果仍确定性");
        assert_eq!(
            owned_fqn(&owner),
            format!("App.Distinct{probe_index:03}"),
            "{probe} 命中最长唯一前缀"
        );
    }
}

/// 边界：不做大小写归一（`src/Auth/token.ts` 对 `src/auth/` 无主）；带前后空格的
/// 路径不 panic 且结果可判。
#[test]
fn 大小写敏感与空格路径() {
    let index = OwnerIndex::build(&[element("App.Auth", GateTier::Warn, &["src/auth/"])]);
    assert_eq!(
        index.owner_of("src/Auth/token.ts"),
        Owner::None,
        "不做大小写归一（词面精确）"
    );
    let spaced = index.owner_of("  src/auth/token.ts  ");
    assert_eq!(spaced, Owner::None, "前后空格不参与归一，结果可判");
}

/// 边界：非 ASCII 路径可归属；>1000 chars 路径不 panic 且 `None`。
#[test]
#[allow(non_snake_case)]
fn 非ASCII与超长路径() {
    let index = OwnerIndex::build(&[element("App.Auth", GateTier::Warn, &["src/认证/"])]);
    assert_eq!(
        owned_fqn(&index.owner_of("src/认证/token.ts")),
        "App.Auth",
        "非 ASCII 前缀可归属"
    );

    let long_unowned = format!("other/{}.ts", "a".repeat(1200));
    assert_eq!(
        index.owner_of(&long_unowned),
        Owner::None,
        "超长路径不 panic 且无主"
    );
    let long_owned = format!("src/认证/{}.ts", "a".repeat(1200));
    assert_eq!(
        owned_fqn(&index.owner_of(&long_owned)),
        "App.Auth",
        "超长路径仍按前缀归属（不做长度上限）"
    );
}

// ===========================================================================
// `.i.<ext>` 生成物归属：入口派生路径恒等命中（`archi-model-path-entry` / C-4）
//
// 生成物落**实现入口同级**（`<入口目录>/<入口主干>.i.<ext>`），那条相对路径是 `entry`
// 的单值函数（`api::paths::generated_rel`）。归属因此是「归一路径 → FQN」的一次
// `BTreeMap` 命中——不经 `path`、零候选并集、零启发式。表项未命中的路径按普通源文件
// 走最长前缀，`normalize` / `prefix_matches` / `module_roots` / `contains_count`
// 语义逐字不变。
// ===========================================================================

/// 正向：入口派生路径恒等命中与 `path` 前缀各自独立——目录内生成物归入口元素，
/// 同目录普通源文件仍按 `path` 最长前缀；首段相似的点文件不被任何前缀认领。
#[test]
fn 生成物按入口表命中而同目录源文件走前缀() {
    let index = OwnerIndex::build(&[with_entry("App.Core.Dir", &["src/dir/"], "src/dir/lib.rs")]);
    assert_eq!(
        owned_fqn(&index.owner_of("src/dir/lib.i.rs")),
        "App.Core.Dir",
        "`<入口主干>.i.<ext>` 由入口表恒等命中"
    );
    assert_eq!(
        owned_fqn(&index.owner_of("src/dir/other.rs")),
        "App.Core.Dir",
        "同目录普通源文件仍由 `path` 前缀归属"
    );
    assert_eq!(
        index.owner_of("src/dir.evil.i.rs"),
        Owner::None,
        "`src/dir.evil.i.rs` 不在入口表、也不在 `src/dir/` 前缀内 ⇒ 无主"
    );
}

/// 正向：**目录内**生成物无论主干是否与目录同名，都由 `path` 前缀归属——落点派生
/// 只决定 `entry` 元素的生成物，非入口目录内的 `<name>.i.<ext>` 走普通前缀判据。
#[test]
fn 目录内生成物仍由路径前缀归属() {
    let index = OwnerIndex::build(&[
        element(
            "App.Frontend.Views.Architecture",
            GateTier::Off,
            &["views/architecture/"],
        ),
        element(
            "App.Frontend.Views.Welcome",
            GateTier::Off,
            &["views/welcome-view/"],
        ),
        element(
            "App.Backend.Core.Archi",
            GateTier::Off,
            &["crates/core/archi/"],
        ),
        element(
            "App.Backend.Core.Archi.Scan",
            GateTier::Off,
            &["crates/core/archi/src/scan/"],
        ),
    ]);

    let cases = [
        (
            "views/architecture/architecture.i.ts",
            "App.Frontend.Views.Architecture",
        ),
        (
            "views/welcome-view/welcome-view.i.ts",
            "App.Frontend.Views.Welcome",
        ),
        ("crates/core/archi/archi.i.rs", "App.Backend.Core.Archi"),
        (
            "crates/core/archi/src/scan/scan.i.rs",
            "App.Backend.Core.Archi.Scan",
        ),
    ];
    for (probe, expected) in cases {
        assert_eq!(
            owned_fqn(&index.owner_of(probe)),
            expected,
            "{probe} 在元素目录内 ⇒ 由目录前缀归属"
        );
    }

    assert_eq!(
        owned_fqn(&index.owner_of("crates/core/archi/src/dto.rs")),
        "App.Backend.Core.Archi",
        "非 `.i` 路径归属零变化"
    );
}

/// 反向：`entry` 缺省的元素**不认领**任何根同级点文件——旧的「整组剥离 / 替换扩展名 /
/// 主干对齐」三路候选已整批退役，`src/dir.i.ts` / `src/my.mod.i.rs` 无主。
#[test]
fn 无入口声明的根同级点文件无主() {
    let directory = OwnerIndex::build(&[element("App.Core.Dir", GateTier::Warn, &["src/dir/"])]);
    assert_eq!(
        directory.owner_of("src/dir.i.ts"),
        Owner::None,
        "`src/dir.i.ts` 与 `src/dir/` 前缀不合（末段不是 `/` 边界）⇒ 无主"
    );
    assert_eq!(
        owned_fqn(&directory.owner_of("src/dir/dir.i.ts")),
        "App.Core.Dir",
        "对照：目录内同主干生成物由前缀归属"
    );

    let file_root = OwnerIndex::build(&[element("App.MyMod", GateTier::Warn, &["src/my.mod.rs"])]);
    for probe in [
        "src/my.mod.i.rs",
        "src/my.mod.i.py",
        "src/my.mod.d.rs",
        "src/my.mod.i",
        "src/my.mod.I.rs",
    ] {
        assert_eq!(
            file_root.owner_of(probe),
            Owner::None,
            "{probe} 无入口表条目、与文件型根也不全等 ⇒ 无主"
        );
    }
    assert_eq!(
        owned_fqn(&file_root.owner_of("src/my.mod.rs")),
        "App.MyMod",
        "文件型根只认自身（精确全等）"
    );

    // 对照：同一元素声明入口后，落点由入口派生
    let with_declared_entry =
        OwnerIndex::build(&[with_entry("App.MyMod", &["src/my.mod.rs"], "src/my.mod.rs")]);
    assert_eq!(
        owned_fqn(&with_declared_entry.owner_of("src/my.mod.i.rs")),
        "App.MyMod",
        "声明入口后 `<入口主干>.i.<ext>` 由入口表命中"
    );
}

/// 边界：入口索引只收**该入口语言对应**的那一种扩展名——不再有「主干对齐」把
/// `<主干>.i.<其它扩展名>` 也算成同一元素（一个元素只落一份生成物）。
#[test]
fn 入口索引不猜扩展名() {
    let ts = OwnerIndex::build(&[with_entry("App.Core.A", &["src/a.ts"], "src/a.ts")]);
    assert_eq!(
        owned_fqn(&ts.owner_of("src/a.i.ts")),
        "App.Core.A",
        "`src/a.ts` 的落点是 `src/a.i.ts`"
    );
    assert_eq!(
        ts.owner_of("src/a.i.rs"),
        Owner::None,
        "`src/a.i.rs` 不是该入口的落点（未命中入口表、也不在前缀内）"
    );

    let rust = OwnerIndex::build(&[with_entry("App.Core.B", &["src/b.rs"], "src/b.rs")]);
    assert_eq!(
        owned_fqn(&rust.owner_of("src/b.i.rs")),
        "App.Core.B",
        "`src/b.rs` 的落点是 `src/b.i.rs`"
    );
    assert_eq!(
        rust.owner_of("src/b.i.ts"),
        Owner::None,
        "跨语言不命中（零主干对齐启发式）"
    );
}

/// 边界：生成物路径先经 `normalize` 再查入口表——反斜杠分隔与 `./` 前缀同样命中；
/// 空 stem（`.i.rs`）与尾 `/` 形态落在封闭两值内且零 panic。
#[test]
fn 生成物路径归一后仍命中入口表() {
    let index = OwnerIndex::build(&[with_entry("App.MyMod", &["src/my.mod.rs"], "src/my.mod.rs")]);
    assert_eq!(
        owned_fqn(&index.owner_of("src\\my.mod.i.rs")),
        "App.MyMod",
        "反斜杠分隔归一后命中入口表"
    );
    assert_eq!(
        owned_fqn(&index.owner_of("./src/my.mod.i.rs")),
        "App.MyMod",
        "`./` 前缀由 `normalize` 剥离后命中入口表"
    );
    for probe in [".i.rs", "src/my.mod.i.rs/"] {
        let owner = index.owner_of(probe);
        assert!(
            matches!(owner, Owner::Element { .. } | Owner::None),
            "{probe} 的归属落在封闭两值内：{owner:?}"
        );
    }
}

/// 正向：`owner_match` 的结构面（`resolve.matches` 直出的中间结构）——`via` 两值各出
/// 一次、`matched` 只在 `path` 命中时有值（生成物不经 `path`，故恒 `None`）。
#[test]
fn 归属结构面的命中来源与命中条目() {
    let index = OwnerIndex::build(&[
        element("App.Core", GateTier::Warn, &["crates/core/"]),
        with_entry(
            "Backend.Infra.ArchiRuntime",
            &["crates/elsewhere/"],
            "crates/infra/archi/src/lib.rs",
        ),
    ]);
    let by_path = index
        .owner_match("./crates\\core/scan/owner.rs")
        .expect("path 前缀命中");
    assert_eq!(by_path.fqn, "App.Core", "命中元素");
    assert_eq!(by_path.via, OwnerVia::Path, "命中来源是 path 前缀");
    assert_eq!(
        by_path.matched.as_deref(),
        Some("crates/core"),
        "matched 是归一后的那条 path 条目"
    );
    let by_generated = index
        .owner_match("crates/infra/archi/src/lib.i.rs")
        .expect("生成物恒等命中");
    assert_eq!(by_generated.fqn, "Backend.Infra.ArchiRuntime", "命中元素");
    assert_eq!(
        by_generated.via,
        OwnerVia::Generated,
        "命中来源是入口派生路径"
    );
    assert_eq!(
        by_generated.matched, None,
        "生成物不经 path ⇒ matched 为 None"
    );
    assert!(index.owner_match("README.md").is_none(), "无主 ⇒ None");
}

/// 回归（`owner_of` 等价）：`owner_of` 是 `owner_match` 的薄包装——同一探针集上两函数的
/// FQN 投影逐例相等（`Element{fqn}` == `OwnerMatch.fqn`；无主两侧同判 `None`）。
#[test]
fn owner_of与owner_match逐探针对拍() {
    let index = OwnerIndex::build(&[
        element("App.Core", GateTier::Warn, &["crates/core/"]),
        element("App.Auth", GateTier::Warn, &["./src/auth/"]),
        element(
            "App.Backend.Core.Archi",
            GateTier::Off,
            &["crates/core/archi/"],
        ),
        with_entry(
            "Backend.Infra.ArchiRuntime",
            &["crates/elsewhere/"],
            "crates/infra/archi/src/lib.rs",
        ),
    ]);
    let probes = [
        "crates/core/scan/owner.rs",
        "./crates\\core/archi/src/lib.rs",
        "src/auth/token.ts",
        "crates/elsewhere/x.rs",
        "crates/infra/archi/src/lib.i.rs",
        "README.md",
        "crates/core-other/x.rs",
    ];
    for probe in probes {
        let matched_fqn = index.owner_match(probe).map(|found| found.fqn);
        let owner_fqn = match index.owner_of(probe) {
            Owner::Element { fqn } => Some(fqn),
            Owner::None => None,
        };
        assert_eq!(
            owner_fqn, matched_fqn,
            "`owner_of` 的 fqn 投影须与 `owner_match` 同判：{probe}"
        );
    }

    // 三条命中来源各出一例（对拍非空转：投影两侧都必须有值）
    for probe in [
        "crates/core/archi/src/lib.rs",
        "src/auth/token.ts",
        "crates/infra/archi/src/lib.i.rs",
    ] {
        assert!(
            index.owner_match(probe).is_some(),
            "对拍样本须命中（{probe}）"
        );
    }
    assert!(
        index.owner_match("README.md").is_none() && index.owner_of("README.md") == Owner::None,
        "无主探针两侧同判（None / Owner::None）"
    );
}

/// 边界（AC-16）：非生成物路径的归属结果与改造前逐值相等——三条既有点位逐条回归
/// + 文件名含 `.i` 的非生成物（入口索引只认 `<主干>.i.<ext>` 的精确落点）。
#[test]
fn 非生成物路径归属零变化() {
    let index = OwnerIndex::build(&[
        element(
            "App.Frontend.Views.Architecture",
            GateTier::Off,
            &["views/architecture.tsx"],
        ),
        element(
            "App.Frontend.Views.Welcome",
            GateTier::Off,
            &["views/welcome-view/"],
        ),
        element(
            "App.Backend.Core.Archi",
            GateTier::Off,
            &["crates/core/archi/"],
        ),
    ]);
    assert_eq!(
        owned_fqn(&index.owner_of("views/architecture.tsx")),
        "App.Frontend.Views.Architecture",
        "单文件元素的原文件归属不变"
    );
    assert_eq!(
        owned_fqn(&index.owner_of("views/welcome-view/index.ts")),
        "App.Frontend.Views.Welcome",
        "目录元素的普通源文件归属不变"
    );
    assert_eq!(
        owned_fqn(&index.owner_of("crates/core/archi/src/scan/rust.rs")),
        "App.Backend.Core.Archi",
        "目录内的普通源文件归属不变（无第二套命名）"
    );
    for probe in ["views/welcome-view/a.i.txt", "views/welcome-view/a.i"] {
        assert_eq!(
            owned_fqn(&index.owner_of(probe)),
            "App.Frontend.Views.Welcome",
            "{probe} 不是生成物 → 由目录前缀照常归属"
        );
    }
}

/// 异常（判据面单源）：入口索引只经 `api::paths::{generated_kind, generated_rel}` 派生
/// （各恰一处调用）；四条保留原语（`normalize` / `prefix_matches` / `module_roots` /
/// `contains_count`）各恰一处定义；同长多命中的 `debug_assert` 守卫在案。
#[test]
fn 保留原语单源与入口派生委托() {
    let source = include_str!("owner.rs");
    assert_eq!(
        source.matches("generated_rel(").count(),
        1,
        "落点派生只经 `api::paths::generated_rel` 一处（零第二份命名规则）"
    );
    assert_eq!(
        source.matches("generated_kind(").count(),
        1,
        "生成物种类只经 `api::paths::generated_kind` 一处"
    );
    assert_eq!(
        source.matches("language_of(").count(),
        1,
        "语言判定只经 `api::paths::language_of` 一处"
    );
    for helper in [
        "fn normalize",
        "fn prefix_matches",
        "fn module_roots",
        "fn contains_count",
    ] {
        assert_eq!(
            source.matches(helper).count(),
            1,
            "{helper} 语义零改动（各恰一处定义）"
        );
    }
    assert!(
        source.contains("debug_assert_eq!"),
        "同长多命中只留 `debug_assert` 守卫（MUST NOT 增设第三态）"
    );
    assert!(
        !source.contains("rsplit_once('.')") && !source.contains("is_source_file("),
        "主干派生整批退役：本文件零扩展名切分、零源文件白名单引用"
    );
}

// ===========================================================================
// `module_roots`（`pub(crate)` 新增）：归一路径 → FQN 列表（树侧唯一来源）
// ===========================================================================

/// 正向（AC-5 / AC-6 / D2）：两写法归一同路径去重后恰 1 条 ⇒ 该节点判
/// `elementRoot`；键集为**归一形态**（无 `./`、无尾 `/`）。
#[test]
fn 模块根表按归一路径归并去重() {
    let index = OwnerIndex::build(&[
        element("A", GateTier::Warn, &["./src/auth/", "src/auth"]),
        element("B", GateTier::Warn, &["./src/billing/"]),
    ]);
    let roots = index.module_roots();
    let keys: Vec<&str> = roots.keys().copied().collect();
    assert_eq!(
        keys,
        vec!["src/auth", "src/billing"],
        "键集为归一形态（无前导 ./、无尾 /）且有序"
    );
    assert_eq!(
        roots.get("src/auth").cloned(),
        Some(vec!["A"]),
        "同元素重复声明去重后恰 1 ⇒ 判 elementRoot"
    );
    assert_eq!(roots.get("src/billing").cloned(), Some(vec!["B"]));
}

/// 边界（同根为装载期停摆形态）：本表仍按归一路径归并，`len >= 2` 的表项在装载期
/// 已被 `duplicatePath` 拦下（`tree::mark_of` 的守卫面据此断言不可达），故这里只钉
/// 函数自身的归并与字典序事实。
#[test]
fn 模块根表同路径多元素声明给出全量候选() {
    let index = OwnerIndex::build(&[
        element("App.Zeta", GateTier::Warn, &["./src/shared/"]),
        element("App.Alpha", GateTier::Warn, &["src/shared"]),
    ]);
    let roots = index.module_roots();
    assert_eq!(
        roots.get("src/shared").cloned(),
        Some(vec!["App.Alpha", "App.Zeta"]),
        "同归一路径多元素 ⇒ 表项字典序全量（`len >= 2` 属装载期停摆形态）"
    );
}

/// 异常（AC-5 / spec Scenario 容器元素零节点）：`path = []` 的元素不产任何表项。
#[test]
fn 模块根表对容器元素零表项() {
    let index = OwnerIndex::build(&[
        element("App", GateTier::Warn, &[]),
        element("App.Auth", GateTier::Warn, &["./src/auth/"]),
    ]);
    let roots = index.module_roots();
    assert_eq!(roots.len(), 1, "只有声明了 path 的元素进表");
    assert!(
        !roots.values().any(|fqns| fqns.contains(&"App")),
        "容器元素零表项"
    );
}

/// 边界：空路径条目（`""` / `"./"` 归一为空）被丢弃；空模型返回空表不 panic。
#[test]
fn 模块根表过滤空路径与空模型() {
    let index = OwnerIndex::build(&[
        element("App.Empty1", GateTier::Warn, &[""]),
        element("App.Empty2", GateTier::Warn, &["./"]),
    ]);
    assert!(
        index.module_roots().is_empty(),
        "空条目归一为空后丢弃（不产兜底表项）"
    );

    let empty = OwnerIndex::build(&[]);
    assert!(empty.module_roots().is_empty(), "空模型返回空表");
}

// ===========================================================================
// `contains_count`（`pub(crate)` 新增）：严格前缀后代模块数
// ===========================================================================

/// 正向（AC-5 / D6③）：严格前缀 `"{path}/"` 的后代模块数（按 FQN 去重、不含自身）。
#[test]
fn 后代计数按严格前缀统计() {
    let index = OwnerIndex::build(&[
        element("Src", GateTier::Warn, &["src/"]),
        element("A", GateTier::Warn, &["src/a/"]),
        element("B", GateTier::Warn, &["src/b/"]),
        element("A.Deep", GateTier::Warn, &["src/a/deep/"]),
    ]);
    assert_eq!(
        index.contains_count("src"),
        3,
        "src 的后代模块三个（不含自身）"
    );
    assert_eq!(index.contains_count("src/a"), 1, "src/a 的后代模块一个");
    assert_eq!(index.contains_count("src/b"), 0, "src/b 无后代模块");
    assert_eq!(index.contains_count("src/a/deep"), 0, "叶子元素根无后代");
}

/// 正向（AC-5 / spec Scenario 多 path 元素与 contains 去重）：一元素的四条文件形
/// 路径只计 1（按 FQN 去重）。
#[test]
fn 后代计数按元素去重() {
    let index = OwnerIndex::build(&[element(
        "App.Frontend.Shell",
        GateTier::Warn,
        &[
            "src/shell/index.ts",
            "src/shell/app.ts",
            "src/shell/routes.ts",
            "src/shell/store.ts",
        ],
    )]);
    assert_eq!(
        index.contains_count("src/shell"),
        1,
        "四条路径同属一元素 ⇒ 计 1（按 FQN 去重）而非 4"
    );
    assert_eq!(index.contains_count("src"), 1, "祖先层同样按元素去重");
}

/// 异常（AC-5 / spec 判据③）：非严格前缀不计数——`src/ab` 不以 `src/a/` 开头。
#[test]
fn 后代计数不误计非严格前缀() {
    let index = OwnerIndex::build(&[element("Ab", GateTier::Warn, &["src/ab/"])]);
    assert_eq!(
        index.contains_count("src/a"),
        0,
        "`src/ab` 不以 `src/a/` 开头（MUST NOT 用裸 starts_with 前缀）"
    );
    assert_eq!(index.contains_count("src"), 1, "上一级照常计数");
}

/// 边界：非归一入参先归一（`./` / `\` / 尾 `/` 三写法等价）；空串与 `.` 返回 0。
#[test]
fn 后代计数入参先归一且空值零结果() {
    let index = OwnerIndex::build(&[element("A", GateTier::Warn, &["src/a/"])]);
    for probe in ["./src/", "src\\", "src/"] {
        assert_eq!(
            index.contains_count(probe),
            1,
            "{probe:?} 归一后与 src 等价"
        );
    }
    for probe in ["", "."] {
        assert_eq!(index.contains_count(probe), 0, "{probe:?} 返回 0 不 panic");
    }
}

/// 边界：自身不计数、1000 个互不重叠的后代根容量足够、空模型恒 0。
#[test]
fn 后代计数上界与空模型() {
    let single = OwnerIndex::build(&[element("Only", GateTier::Warn, &["src/"])]);
    assert_eq!(single.contains_count("src"), 0, "自身不计入后代数");

    let mut elements: Vec<ArchiElement> = vec![element("Src", GateTier::Warn, &["src/"])];
    for index in 0..1000 {
        elements.push(element(
            &format!("Src.K{index:04}"),
            GateTier::Warn,
            &[format!("src/k{index:04}/").as_str()],
        ));
    }
    let wide = OwnerIndex::build(&elements);
    assert_eq!(
        wide.contains_count("src"),
        1000,
        "1000 个后代根在 u32 容量内不溢出"
    );

    let empty = OwnerIndex::build(&[]);
    assert_eq!(empty.contains_count("src"), 0, "空模型任意 path 皆 0");
}

// ===========================================================================
// 判据面单源（AC-6）：源码自证
// ===========================================================================

/// 异常（判据面单源）：`strip_candidates` / `StrippedCandidate` / `OwnerEntry.stem` /
/// `GENERATED_MARKER` / `GENERATED_EXTENSIONS` / `Owner::Ambiguous` 六符号零命中；`OwnerEntry`
/// 字段恰 `fqn` / `prefix`；四条保留原语各恰一处定义。
#[test]
fn 判定面单源与零改动件签名() {
    let source = include_str!("owner.rs");
    for retired in [
        "fn strip_candidates",
        "StrippedCandidate",
        "stem",
        "GENERATED_MARKER",
        "GENERATED_EXTENSIONS",
        "Ambiguous",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "已退役符号零命中：{retired}"
        );
    }
    for helper in [
        "fn module_roots",
        "fn contains_count",
        "fn normalize",
        "fn prefix_matches",
        "pub fn build",
        "pub fn owner_of",
    ] {
        assert_eq!(source.matches(helper).count(), 1, "{helper} 恰一处定义");
    }
    assert!(
        source.contains("struct OwnerEntry {")
            && source.contains("fqn: String,")
            && source.contains("prefix: String,"),
        "`OwnerEntry` 字段收敛为 `fqn` / `prefix`"
    );
    assert!(
        source.contains("pub(crate) fn module_roots(&self) -> BTreeMap<&str, Vec<&str>>"),
        "模块根表签名（树侧唯一来源）"
    );
    assert!(
        source.contains("pub(crate) fn contains_count(&self, path: &str) -> u32"),
        "后代计数签名"
    );
    assert!(
        source.contains("generated: BTreeMap<String, String>"),
        "入口索引表在案（`.i` 归属的单点）"
    );
}

// ===========================================================================
// entry-keyed 归属（`.i` 生成物按入口派生路径恒等命中）
// ===========================================================================

/// 带 `entry` 的元素（`path` 与 `entry` 原文直传）。
fn with_entry(fqn: &str, paths: &[&str], entry: &str) -> ArchiElement {
    let mut built = element(fqn, GateTier::Warn, paths);
    built.entry = Some(entry.to_owned());
    built
}

/// 正向：`entry` 声明的元素独占其生成物——`crates/infra/archi/src/lib.i.rs` 归
/// `Backend.Infra.ArchiRuntime`，**不经** `path` 前缀（`path` 指向完全不相干的目录）。
#[test]
fn 生成物按入口恒等命中() {
    let index = OwnerIndex::build(&[with_entry(
        "Backend.Infra.ArchiRuntime",
        &["crates/elsewhere/"],
        "crates/infra/archi/src/lib.rs",
    )]);
    assert_eq!(
        owned_fqn(&index.owner_of("crates/infra/archi/src/lib.i.rs")),
        "Backend.Infra.ArchiRuntime",
        "生成物归属取入口派生路径，与 `path` 无关"
    );
    assert!(
        matches!(
            index.owner_of("crates/infra/archi/src/other.rs"),
            Owner::None
        ),
        "同目录的普通源文件仍只按 `path` 前缀（本例无覆盖）"
    );
}

/// 正向：同一入口的 `.i.ts` 归同一元素（`generated_kind(TypeScript)` 同表命中）。
#[test]
fn 生成物两扩展名同归其元素() {
    let rust = OwnerIndex::build(&[with_entry(
        "App.Core.Archi",
        &["crates/core/archi/"],
        "crates/core/archi/src/lib.rs",
    )]);
    assert_eq!(
        owned_fqn(&rust.owner_of("crates/core/archi/src/lib.i.rs")),
        "App.Core.Archi"
    );

    let ts = OwnerIndex::build(&[with_entry(
        "Desktop.Views.Architecture",
        &["src/views/architecture/"],
        "src/views/architecture/index.ts",
    )]);
    assert_eq!(
        owned_fqn(&ts.owner_of("src/views/architecture/index.i.ts")),
        "Desktop.Views.Architecture",
        "`.i.ts` 与落点派生同源"
    );
}

/// 边界：非 `.i` 路径的归属与改造前逐值相同——目录型前缀三例（根 / 根之下 / 前缀相似
/// `ab` 不命中）+ 文件型全等一例。
#[test]
fn 非生成物归属逐值不变() {
    let index = OwnerIndex::build(&[
        element("App", GateTier::Warn, &["src/"]),
        element("App.Auth", GateTier::Warn, &["src/auth/"]),
        element("App.File", GateTier::Warn, &["src/auth/token.ts"]),
    ]);
    assert_eq!(owned_fqn(&index.owner_of("src/x.ts")), "App", "根覆盖");
    assert_eq!(
        owned_fqn(&index.owner_of("src/auth/y.ts")),
        "App.Auth",
        "根之下取最长"
    );
    assert_eq!(
        owned_fqn(&index.owner_of("src/auth/token.ts")),
        "App.File",
        "文件型根全等命中（比目录型更长）"
    );
    assert!(
        matches!(index.owner_of("src/ab/x.ts"), Owner::Element { .. }),
        "前缀相似不误判（仍由 `src/` 覆盖）"
    );
    let narrow = OwnerIndex::build(&[element("App", GateTier::Warn, &["src/"])]);
    assert!(
        matches!(narrow.owner_of("srcx/y.ts"), Owner::None),
        "`srcx` 不被 `src` 前缀误覆盖"
    );
}

/// 边界（静默形态）：`entry = "none"` / `entry` 缺省 / 非法形态 / 无源文件扩展名 ⇒
/// 入口索引零条目（生成物落点无主）且不 panic；`path` 空但有入口 ⇒ 生成物仍归它。
#[test]
fn 入口索引静默形态零条目() {
    for entry in [Some("none"), None, Some("../x.rs"), Some("src/a/lib.md")] {
        let mut built = element("App.Probe", GateTier::Warn, &["src/a/"]);
        built.entry = entry.map(str::to_owned);
        let index = OwnerIndex::build(&[built]);
        assert!(
            matches!(index.owner_of("generated/lib.i.rs"), Owner::None),
            "静默入口不产入口索引条目（{entry:?}）"
        );
        assert!(
            matches!(index.owner_of("src/a/lib.i.rs"), Owner::Element { .. }),
            "普通前缀归属不受影响（{entry:?}）"
        );
    }

    // `path` 空条目：前缀表零条目，但入口索引照建（落点是入口的单值函数）
    let index = OwnerIndex::build(&[with_entry("App.Only", &[], "src/only/lib.rs")]);
    assert_eq!(
        owned_fqn(&index.owner_of("src/only/lib.i.rs")),
        "App.Only",
        "`path` 空但有入口 ⇒ 生成物仍归它"
    );
    assert!(
        matches!(index.owner_of("src/only/x.rs"), Owner::None),
        "前缀表零条目 ⇒ 普通源文件无主"
    );
}

/// 正向（形状）：`Owner` 两变体、词面可辨；`Ambiguous` 在变体 / 匹配臂 / 断言面零命中。
#[test]
fn 归属结果两态且多归属已退役() {
    let index = OwnerIndex::build(&[element("App", GateTier::Warn, &["src/"])]);
    let hit = index.owner_of("src/x.ts");
    let miss = index.owner_of("other/x.ts");
    assert!(matches!(hit, Owner::Element { .. }));
    assert!(matches!(miss, Owner::None));
    assert_ne!(hit, miss, "两态可辨");
    assert_eq!(
        include_str!("owner.rs").matches("Ambiguous").count(),
        0,
        "`Owner::Ambiguous` 三处零命中（同根 / 同入口由装载期停摆拦下）"
    );
}

// ---------------------------------------------------------------------------
// `OwnerVia` / `OwnerMatch`（crate 内面 · 不进契约）
// ---------------------------------------------------------------------------

/// 边界：`OwnerVia` 恰两变体（零 `ALL` 常量——进程内派生态，不做全量词表）、
/// `OwnerMatch` 恰三字段；两类型都是 `pub(crate)`，零 `Serialize` / 零 `specta::Type`
/// 派生（源码自证：不进契约、不进绑定，`OwnerVia` 只经 `ResolveMatch.via` 的词面出线）。
#[test]
fn 归属结构面两类型零线面派生() {
    let source = include_str!("owner.rs");
    for needle in [
        "pub(crate) enum OwnerVia",
        "pub(crate) struct OwnerMatch",
        "    /// 最长前缀命中元素 `path` 条目\n    Path,",
        "    /// 生成物入口派生路径恒等命中\n    Generated,",
        "    pub fqn: String,",
        "    pub matched: Option<String>,",
        "    pub via: OwnerVia,",
    ] {
        assert!(source.contains(needle), "`owner.rs` 应含 `{needle}`");
    }
    assert_eq!(
        source.matches("enum OwnerVia").count(),
        1,
        "`OwnerVia` 只有一处定义（零别名 / 零转发）"
    );
    assert_eq!(
        source.matches("struct OwnerMatch").count(),
        1,
        "`OwnerMatch` 只有一处定义"
    );
    assert_eq!(
        source.matches("const ALL").count(),
        0,
        "两类型无 `ALL` 全量词表（进程内派生态，界面不导出）"
    );
    // 零线面派生：本文件不带任何序列化 / 契约类型派生物（进程内结构）
    for derive in ["Serialize", "Deserialize", "specta", "serde"] {
        assert_eq!(
            source.matches(derive).count(),
            0,
            "`{derive}` 在 `owner.rs` 零命中（两类型不进契约 / 不进绑定）"
        );
    }
}
