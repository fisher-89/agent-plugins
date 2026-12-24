//! `api::extract::ts`（TS / JS 取数器）的单元测试：`export function` 与 `export const`
//! 的箭头 / 函数表达式都是操作、class 声明与 class 表达式抽公共成员、
//! `export type` / `interface` 是类型面、`export enum` 兼有值/类型面、
//! `export const = memo(...)` 是值面（不冒充类型）、未点名声明与 `export default` 不抽、
//! 无 `from` 的具名导出按名字取回本文件声明、import 绑定转透传、
//! 透传零符号（`export type {…}` 标 type-only）、参数与返回类型映射、`source_type`
//! 分派、行号与规模、`apply_knip_report` 的降级与「只降不升」。
//!
//! **取数面 = 导出面**（D19-a）：无 `export` 且未被 `export { … }` 点名的顶层声明零符号。
//! **`visibility` 值域留白**（D19-b）：本文件只产 `External`，`Unused` 只由
//! `apply_knip_report` 降级；`CrateOnly` / `TestOnly` 本期不产出，且 `.test.` / `.spec.` /
//! `__tests__` / `fixtures` 文件名族**不得**充当 `testOnly` proxy（用例逐形态断言 `External`）。
//!
//! 零 mock：真实 `oxc` AST 解析（三分类判定即被测语义）；knip 报告以 `json!` 直传入参
//! （**不 spawn `knip`**——进程边界由 CLI 侧承担，`api/**` 零 spawn）。

use serde_json::json;

use super::ts::{apply_knip_report, extract_file, extract_protocol, extract_surface};
use super::{ApiSymbol, ApiSymbolKind, ApiType, SymbolFace, Visibility};

/// 单文件抽取（`.ts` 源型）。
fn extract(source: &str) -> Vec<ApiSymbol> {
    extract_file("src/views/x.ts", source)
}

/// 按名字找符号（缺失即断言失败）。
fn find<'a>(symbols: &'a [ApiSymbol], name: &str) -> &'a ApiSymbol {
    symbols
        .iter()
        .find(|symbol| symbol.name == name)
        .unwrap_or_else(|| {
            panic!(
                "符号 `{name}` 未抽出（实际：{:?}）",
                symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
            )
        })
}

// ---------------------------------------------------------------------------
// export function：唯一操作判定
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`export function` → 一条 `Function`；`export async function` →
/// `is_async == true`；生成器函数不 panic。
#[test]
fn extract_file的export_function为操作() {
    let symbols = extract(
        r#"export function load(a: string): string { return a; }
"#,
    );
    assert_eq!(symbols.len(), 1, "一条 export function：{symbols:?}");
    assert_eq!(symbols[0].name, "load");
    assert_eq!(symbols[0].kind, ApiSymbolKind::Function);
    assert!(!symbols[0].is_async, "同步函数");

    let asynchronous = extract(
        r#"export async function f(): Promise<void> {}
"#,
    );
    assert!(
        find(&asynchronous, "f").is_async,
        "export async function → is_async"
    );

    let generator = extract(
        r#"export function* g() {}
"#,
    );
    assert!(
        generator.iter().all(|symbol| symbol.name != "*"),
        "生成器：`*` 不进名字（零 panic）：{generator:?}"
    );
}

// ---------------------------------------------------------------------------
// export type / interface / class：类型面
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`export type` / `export interface` / `export class` → 三条全 `Type`。
#[test]
fn extract_file的type_interface_class为类型() {
    let source = r#"export type A = string;
export interface B { x: number }
export class C {}
"#;
    let symbols = extract(source);
    assert_eq!(symbols.len(), 3, "三条类型符号：{symbols:?}");
    for name in ["A", "B", "C"] {
        let symbol = find(&symbols, name);
        assert_eq!(symbol.kind, ApiSymbolKind::Type, "{name} 的形态");
        assert_eq!(symbol.name, name, "{name} 逐字");
    }
}

/// 正向：class 声明抽公共成员（方法 / 静态 / 构造器），`owner` = class 名；`private` /
/// `protected` / getter / setter 不进公共面；成员名按 AST 原文（即 schema 符号键的写法）。
#[test]
fn extract_file的class声明成员() {
    let source = r#"export class Widget {
  constructor(input: string) {}
  setKind(kind: string): boolean { return true; }
  static open(): Widget { return new Widget(''); }
  private secret(): void {}
  protected guarded(): void {}
  get value(): string { return ''; }
  set value(next: string) {}
}
"#;
    let symbols = extract(source);
    let widget = find(&symbols, "Widget");
    assert_eq!(widget.kind, ApiSymbolKind::Type, "class 仍是类型符号");
    assert_eq!(widget.face, SymbolFace::Both, "class 兼有类型与值含义");

    let constructor = find(&symbols, "new");
    assert_eq!(
        constructor.kind,
        ApiSymbolKind::Function,
        "构造器映射为 new"
    );
    assert_eq!(constructor.owner.as_deref(), Some("Widget"));
    assert_eq!(constructor.params[0].ty, ApiType::Str);

    let set_kind = find(&symbols, "setKind");
    assert_eq!(set_kind.kind, ApiSymbolKind::Function);
    assert_eq!(set_kind.owner.as_deref(), Some("Widget"));
    assert_eq!(set_kind.returns, ApiType::Bool);

    let open = find(&symbols, "open");
    assert_eq!(open.owner.as_deref(), Some("Widget"), "静态成员同 owner");

    for hidden in ["secret", "guarded", "value"] {
        assert!(
            !symbols.iter().any(|symbol| symbol.name == hidden),
            "非公共成员 `{hidden}` 零符号：{symbols:?}"
        );
    }
}

/// 正向：interface 的公共成员——方法签名与内联函数类型的属性签名入成员面；
/// 数据属性 / getter / setter / computed / 索引签名不进成员面。成员 `owner = interface 名`。
#[test]
fn extract_file的interface成员() {
    let source = r#"export interface Widget {
  run(input: string): boolean;
  node?: () => void;
  data: number;
  get value(): string;
  set value(next: string);
  [key: string]: unknown;
}
"#;
    let symbols = extract(source);
    let members: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.kind == ApiSymbolKind::Function)
        .collect();
    let names: Vec<&str> = members.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        ["run", "node"],
        "方法签名 + 函数类型属性：{symbols:?}"
    );
    assert!(
        members
            .iter()
            .all(|symbol| symbol.owner.as_deref() == Some("Widget")),
        "interface 成员 owner = interface 名"
    );
    assert_eq!(members[0].params[0].ty, ApiType::Str);
    assert_eq!(members[0].returns, ApiType::Bool);
    assert!(
        !symbols.iter().any(|symbol| symbol.name == "data"),
        "数据属性不进函数成员面"
    );
}

/// 正向：继承元数据——class / interface 的 `extends` 进 `ancestors`；`implements`
/// 不入（不提供实现）；import 绑定逐字段登记；`export default class` 记 default 名。
#[test]
fn extract_surface的继承元数据() {
    let source = r#"import { Base as Imported } from './base';
import * as ns from './ns';
class Local extends Imported {}
export interface Derived extends Local, ns.Remote {}
export interface Merged { a(): void }
export interface Merged { b(): void }
export class Widget extends Local implements Derived {}
export default class DefaultBase {}
"#;
    let surface = extract_surface("src/views/x.ts", source);
    let declaration = |name: &str| {
        surface
            .declarations
            .iter()
            .find(|declaration| declaration.name == name)
            .unwrap_or_else(|| panic!("声明 `{name}` 未登记：{:?}", surface.declarations))
    };
    assert_eq!(
        declaration("Local").ancestors,
        [super::ts::Ancestor {
            namespace: None,
            name: "Imported".to_owned(),
        }],
        "class extends 裸名祖先"
    );
    assert_eq!(
        declaration("Derived").ancestors,
        [
            super::ts::Ancestor {
                namespace: None,
                name: "Local".to_owned(),
            },
            super::ts::Ancestor {
                namespace: Some("ns".to_owned()),
                name: "Remote".to_owned(),
            },
        ],
        "interface extends 多条祖先（含命名空间限定）"
    );
    assert!(
        declaration("Widget").ancestors.len() == 1,
        "`implements` MUST NOT 进祖先链：{:?}",
        declaration("Widget").ancestors
    );
    assert_eq!(
        surface.imports["Imported"].imported.as_deref(),
        Some("Base"),
        "具名 import 记 imported 名"
    );
    assert!(surface.imports["ns"].namespace, "namespace import 标记在案");
    assert_eq!(
        surface.default_declaration.as_deref(),
        Some("DefaultBase"),
        "export default class 记声明名"
    );
    let merged: Vec<&str> = declaration("Merged")
        .members
        .iter()
        .map(|member| member.name.as_str())
        .collect();
    assert_eq!(merged, ["a", "b"], "同名 interface 声明合并成员");
}

/// 正向：class 表达式（`const <C> = class {…}` 与 emit 规定的 `<C>Constructor` 标注形态）
/// 与 class 声明同一取数；字段的函数初始化式也按成员抽取。
#[test]
fn extract_file的class表达式成员() {
    let source = r#"export const Impl: ImplConstructor = class {
  constructor() {}
  run(x: string): void {}
  handler = (y: boolean) => y;
};
"#;
    let symbols = extract(source);
    let implementation = find(&symbols, "Impl");
    assert_eq!(implementation.kind, ApiSymbolKind::Type);
    assert_eq!(implementation.face, SymbolFace::Both);

    for member in ["new", "run", "handler"] {
        let symbol = find(&symbols, member);
        assert_eq!(symbol.kind, ApiSymbolKind::Function, "`{member}` 是成员");
        assert_eq!(symbol.owner.as_deref(), Some("Impl"), "owner = 绑定名");
    }
}

/// 边界（声明成员口径）：`abstract` 方法与函数类型属性、可选的函数类型属性是抽象类 /
/// 类型面的公开声明，照常入集（签名取声明）；非 `abstract` 的无 body 重载签名与
/// `declare` 的函数声明仍不算实现。
#[test]
fn extract_file的声明成员与无body签名() {
    let source = r#"export abstract class Base {
  abstract run(param: string): void;
  abstract handler: (x: string) => boolean;
  optionalHook?: () => void;
  optionalMethod?(): void;
  concrete(): void {}
}
export class Overloaded {
  call(x: string): void;
  call(x: number): void;
}
export declare function ambient(): void;
"#;
    let symbols = extract(source);
    let run = find(&symbols, "run");
    assert_eq!(run.owner.as_deref(), Some("Base"), "abstract 方法入集");
    assert_eq!(run.kind, ApiSymbolKind::Function);
    assert_eq!(run.params.len(), 1, "签名取抽象方法的声明");
    let handler = find(&symbols, "handler");
    assert_eq!(
        handler.owner.as_deref(),
        Some("Base"),
        "abstract 函数类型属性入集"
    );
    assert_eq!(handler.params.len(), 1, "签名取类型注解");
    assert_eq!(handler.returns, ApiType::Bool, "返回类型取类型注解");
    let hook = find(&symbols, "optionalHook");
    assert_eq!(hook.owner.as_deref(), Some("Base"), "可选函数类型属性入集");
    assert_eq!(
        find(&symbols, "optionalMethod").owner.as_deref(),
        Some("Base"),
        "可选方法声明入集"
    );
    assert!(find(&symbols, "concrete").owner.as_deref() == Some("Base"));
    assert!(
        !symbols.iter().any(|symbol| symbol.name == "call"),
        "非 abstract 的无 body 重载签名不算实现：{symbols:?}"
    );
    assert!(
        !symbols.iter().any(|symbol| symbol.name == "ambient"),
        "declare 函数不是实现：{symbols:?}"
    );
}

// ---------------------------------------------------------------------------
// export const 三分类
// ---------------------------------------------------------------------------

/// 边界：`memo(...)` / `forwardRef(...)` / `lazy(...)` 形态 → 不产生 `Function` 符号
/// （组件留白，本期 `api = none` 形态）；`face = Value`，不冒充 `$defs` 类型；内层具名
/// 函数不改判。
#[test]
fn extract_file的memo组件不产操作() {
    for source in [
        "export const View = memo(() => null);\n",
        "export const View = memo(function V() { return null; });\n",
        "export const View = forwardRef((props, ref) => null);\n",
        "export const View = lazy(() => import('./x'));\n",
    ] {
        let symbols = extract(source);
        assert!(
            !symbols
                .iter()
                .any(|symbol| symbol.name == "View" && symbol.kind == ApiSymbolKind::Function),
            "组件留白 MUST NOT 产出操作：{source} → {symbols:?}"
        );
        let view = find(&symbols, "View");
        assert_eq!(view.kind, ApiSymbolKind::Type, "组件记为类型面");
        assert_eq!(view.face, SymbolFace::Value, "组件只有值含义，不冒充类型");
    }
}

/// 边界：`export const` 对象字面量与 `new Proxy(...)` → 零函数符号（排除）。
#[test]
fn extract_file的对象与proxy排除() {
    let object = extract("export const OBJ = { a: 1 };\n");
    assert!(
        !object
            .iter()
            .any(|symbol| symbol.kind == ApiSymbolKind::Function),
        "对象字面量不产操作：{object:?}"
    );

    let proxy = extract("export const P = new Proxy({}, {});\n");
    assert!(
        !proxy
            .iter()
            .any(|symbol| symbol.kind == ApiSymbolKind::Function),
        "Proxy 构造不产操作：{proxy:?}"
    );
}

/// 正向：`export const` 的初始化式是箭头函数 / 函数表达式时 → `Function` 符号（名字取
/// 绑定名、签名取初始化式 AST）；标量字面量初始化式仍不产符号。
#[test]
fn extract_file的箭头函数为操作() {
    let arrow = extract("export const f = (a: string) => a;\n");
    let f = find(&arrow, "f");
    assert_eq!(f.kind, ApiSymbolKind::Function, "箭头函数为操作");
    assert_eq!(f.face, SymbolFace::Value, "函数只有值含义");
    assert_eq!(f.params[0].ty, ApiType::Str, "参数类型如实");
    assert_eq!(f.returns, ApiType::Unknown(String::new()), "无返回注解");

    let asynchronous = extract("export const g = async (x: string): Promise<string> => x;\n");
    let g = find(&asynchronous, "g");
    assert_eq!(g.kind, ApiSymbolKind::Function);
    assert!(g.is_async, "async 箭头如实");
    assert_eq!(
        g.returns,
        ApiType::Str,
        "Promise<string> → 内层 Str（异步由 is_async 记）"
    );

    let expression = extract("export const h = function inner() {};\n");
    let h = find(&expression, "h");
    assert_eq!(h.kind, ApiSymbolKind::Function, "函数表达式为操作");
    assert_eq!(h.name, "h", "对外名取绑定名，不取内层函数名");
    assert!(h.params.is_empty(), "零参数如实");

    let literal = extract("export const x = 1;\n");
    assert!(
        !literal
            .iter()
            .any(|symbol| symbol.kind == ApiSymbolKind::Function),
        "字面量初始化式不产函数符号：{literal:?}"
    );
}

/// 边界：`export { … }` / `export * from` / `export type { … } from` → 零符号（本期透传
/// 不产出操作，与 `api-reexport` fence 的表达面无关）。
#[test]
fn extract_file的透传不产符号() {
    for source in [
        "export { a, b } from './x';\n",
        "export * from './y';\n",
        "export type { T } from './z';\n",
    ] {
        let symbols = extract(source);
        assert!(
            symbols.is_empty(),
            "透传形态零符号（{source}）：{symbols:?}"
        );
    }
}

/// 边界（D19-a）：非导出顶层声明**不抽**——`function f() {}` / `const x = 1` /
/// `interface I {}` / `class C {}` / `type T = string` / `enum E { A }`（全无 `export`）
/// → 零符号（取数面 = 导出面；混进私有符号会让 `apiMissing` / `apiUndeclared` 把私有
/// 符号当成公开承诺）。
#[test]
fn extract_file的非导出声明不抽() {
    let cases = [
        "function f() {}\n",
        "const x = 1;\n",
        "interface I {}\n",
        "class C {}\n",
        "type T = string;\n",
        "enum E { A }\n",
    ];
    for source in cases {
        let symbols = extract(source);
        assert!(
            symbols.is_empty(),
            "无 export 的顶层声明零符号（{source}）：{symbols:?}"
        );
    }

    // 混合源：只有 `export` 那条入表，非导出邻居不连带
    let mixed = extract(
        r#"function private_fn() {}
export function public_fn(): string { return ''; }
const private_const = 1;
export interface PublicIface {}
"#,
    );
    let names: Vec<&str> = mixed.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["public_fn", "PublicIface"],
        "只抽导出面（非导出邻居不连带）"
    );
}

/// 边界（D19-a）：`export default` 形态**本期不抽**——对外名字由导入方决定（`import X
/// from` 可任意命名），契约的 op / 类型名须是稳定标识符；反推名字即造第二套命名规则。
#[test]
fn extract_file的export_default不抽() {
    for source in [
        "export default function App() { return null; }\n",
        "export default () => null;\n",
        "export default class X {}\n",
        "export default 42;\n",
    ] {
        let symbols = extract(source);
        assert!(
            symbols.is_empty(),
            "export default 零符号（{source}）：{symbols:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Visibility
// ---------------------------------------------------------------------------

/// 正向（AC-5 / AC-9）：抽取出的符号默认 `External`；`unused` 只由 knip 降级（本取数器
/// 不造第二套死代码扫描）。
#[test]
fn extract_file的visibility默认为external() {
    let symbols = extract(
        r#"export function load(): string { return ''; }
"#,
    );
    assert_eq!(
        symbols[0].visibility,
        Visibility::External,
        "顶层 export 即 external（unused 由 knip 降级）"
    );
}

/// 正向（D19-b / D39 留白口径）：**生产面**值域 **⊆ `{External}`**——顶层 `export`
/// → `External`；同文件只有 `export` 无引用者 → **仍** `External`。产出集中
/// **不出现** `CrateOnly` / `TestOnly`（两值本期留白，判据需跨文件 import 反向事实）
/// 与 `Unused`（唯一产出点在被零调用的 `apply_knip_report` 内 ⇒ 生产面不可达）。
///
/// **接口面**（另一断言面）：把同一批符号喂给 `apply_knip_report` 后值域可扩到
/// `{External, Unused}`——两值域 MUST NOT 混谈：前者是「没跑过降级接口」的实况，
/// 后者是「接口正确」的证据（D39 显式留白）。
#[test]
fn extract_file的visibility值域仅两值() {
    let source_text = r#"export function load(): string { return ''; }
export interface Shape { x: number }
export const View = memo(() => null);
export enum Mode { A }
"#;
    let symbols = extract(source_text);
    assert_eq!(symbols.len(), 4, "四类导出形态各一条：{symbols:?}");

    // 生产面：值域 ⊆ {External}（未跑降级接口）
    for symbol in &symbols {
        assert_eq!(
            symbol.visibility,
            Visibility::External,
            "生产面值域 ⊆ {{External}}：{} 为 {:?}",
            symbol.name,
            symbol.visibility
        );
        for forbidden in [
            Visibility::CrateOnly,
            Visibility::TestOnly,
            Visibility::Unused,
        ] {
            assert_ne!(
                symbol.visibility, forbidden,
                "{} MUST NOT 产 {forbidden:?}（CrateOnly / TestOnly 本期留白、Unused 生产面不可达）",
                symbol.name
            );
        }
    }

    // 接口面：喂 knip 报告后值域扩到 {External, Unused}
    let mut degraded = symbols.clone();
    let report = json!({
        "files": { "src/x.ts": { "exports": [ { "name": "load" }, { "name": "Mode" } ] } }
    });
    apply_knip_report(&mut degraded, Some(&report));
    let degraded_range: Vec<Visibility> = degraded.iter().map(|symbol| symbol.visibility).collect();
    assert!(
        degraded_range.contains(&Visibility::Unused),
        "接口面可产 Unused（apply_knip_report 降级生效）: {degraded:?}"
    );
    assert!(
        degraded_range.contains(&Visibility::External),
        "未列出的符号保持 External（只降级不升级）: {degraded:?}"
    );
    for visibility in &degraded_range {
        assert!(
            matches!(visibility, Visibility::External | Visibility::Unused),
            "接口面值域 ⊆ {{External, Unused}}（实得 {visibility:?}）"
        );
    }
}

/// 异常（D19-b 反例在案）：`.test.` / `.spec.` / `__tests__` / `fixtures` 文件名族**不作**
/// `testOnly` proxy——文件名与引用关系无必然联系（`foo.test.ts` 可只被生产代码 import），
/// 用文件名冒充 `testOnly` 是伪判据。四形态同内容 `export function f() {}` → `visibility`
/// 全为 `External`。
///
/// 源码自证：`extract_file` 入参面恰 `(file, source)`，`ts.rs` 内零 `.test.` 判据
/// （零 `is_test_file` 形参、零 `contains(".test")`），故文件名不可能影响 `visibility`。
#[test]
#[allow(non_snake_case)]
fn extract_file的文件名不作testOnly的proxy() {
    for file in [
        "src/views/foo.test.ts",
        "src/views/foo.spec.ts",
        "src/views/__tests__/a.ts",
        "src/views/fixtures/b.ts",
    ] {
        let symbols = extract_file(file, "export function f(): void {}\n");
        assert_eq!(symbols.len(), 1, "{file} 下一条导出：{symbols:?}");
        assert_eq!(
            symbols[0].visibility,
            Visibility::External,
            "文件名 `{file}` 不作 testOnly proxy（名字与引用关系无必然联系）"
        );
    }

    let source = include_str!("ts.rs");
    assert!(
        !source.contains("is_test_file"),
        "入参面零 `is_test_file` 形参（签名恰 (file, source)）"
    );
    assert!(
        !source.contains("Visibility::TestOnly"),
        "本文件零 TestOnly 产出点（本期留白，D19-b）"
    );
    assert!(
        !source.contains("Visibility::CrateOnly"),
        "本文件零 CrateOnly 产出点（本期留白，D19-b）"
    );
    let signature = source
        .lines()
        .find(|line| line.contains("pub fn extract_file"))
        .unwrap_or_else(|| panic!("extract_file 签名必须可检出"));
    assert_eq!(
        signature.trim(),
        "pub fn extract_file(file: &str, source: &str) -> Vec<ApiSymbol> {",
        "签名恰 (file, source)：无测试文件形参"
    );
}

/// 边界（D19-b）：四值**词表封闭**（这一面测词表面，不测产出面）。`Visibility::ALL` 仍是
/// 四值、`testOnly` 仍是词表成员（封闭不变）、`ts.rs` 内零 `TestOnly` 构造点——**MUST NOT**
/// 断言「取数器产得出 `TestOnly`」（本期不产出）。四值词表的逐值 `as_str()` 与去重断言在
/// `extract/mod.rs` 章节，本节只留这一条否定断言。
#[test]
#[allow(non_snake_case)]
fn extract_file不产testOnly的否定断言() {
    assert_eq!(
        Visibility::ALL.len(),
        4,
        "词表封闭不变（两语言共用同一枚举）"
    );

    let source = include_str!("ts.rs");
    assert!(
        !source.contains("Visibility::TestOnly"),
        "取数器 MUST NOT 产 TestOnly（本期留白，D19-b）"
    );
    // 词面仍在枚举上（四值封闭：TestOnly 是词表成员，只是本取数器不产）
    assert!(
        Visibility::ALL
            .iter()
            .any(|value| value.as_str() == "testOnly"),
        "TestOnly 仍是词表成员（封闭四值）"
    );
}

// ---------------------------------------------------------------------------
// apply_knip_report
// ---------------------------------------------------------------------------

/// 正向（AC-6 / R-10）：knip 报告列出 `f` 为未使用导出 → 该符号降为 `Unused`；
/// 未列出的符号保持原值（只降级不升级）。
#[test]
fn apply_knip_report降级未使用导出() {
    let mut symbols = extract(
        "export function f(): string { return ''; }\nexport function g(): string { return ''; }\n",
    );
    let report = json!({
        "files": {
            "src/views/x.ts": {
                "exports": [{"name": "f", "line": 1}]
            }
        }
    });
    apply_knip_report(&mut symbols, Some(&report));

    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::Unused,
        "knip 报的未使用导出降为 unused"
    );
    assert_eq!(
        find(&symbols, "g").visibility,
        Visibility::External,
        "未列出的符号保持原值（只降级不升级）"
    );
}

/// 边界：`None` / `Some({})` → 符号集与 `visibility` 逐字段不变。
#[test]
fn apply_knip_report无报告不降级() {
    let baseline = extract(
        r#"export function f(): string { return ''; }
"#,
    );

    let mut without = baseline.clone();
    apply_knip_report(&mut without, None);
    assert_eq!(without, baseline, "None → 逐字段不变");

    let mut empty = baseline.clone();
    apply_knip_report(&mut empty, Some(&json!({})));
    assert_eq!(empty, baseline, "空报告 → 逐字段不变");
}

/// 异常：报文形态异常（非对象 / 非 `null` 标量 / 缺 `files` / `exports` 非数组 / 名字
/// 缺失）→ 不 panic、零降级；`exports` 数组项为字符串时同判。
#[test]
fn apply_knip_report报文异常不panic() {
    let baseline = extract(
        r#"export function f(): string { return ''; }
"#,
    );

    let reports = [
        json!([1, 2, 3]),
        json!("just a string"),
        json!(null),
        json!({"files": {}}),
        json!({"files": {"src/views/x.ts": {"exports": "not an array"}}}),
        json!({"files": {"src/views/x.ts": {"exports": [{"no_name": 1}]}}}),
    ];
    for report in reports {
        let mut symbols = baseline.clone();
        apply_knip_report(&mut symbols, Some(&report));
        assert_eq!(symbols, baseline, "异常报文零降级（{report}）");
    }

    let mut as_strings = baseline.clone();
    apply_knip_report(
        &mut as_strings,
        Some(&json!({"files": {"src/views/x.ts": {"exports": ["f"]}}})),
    );
    assert_eq!(
        find(&as_strings, "f").visibility,
        Visibility::Unused,
        "数组项为字符串时同判"
    );
}

// ---------------------------------------------------------------------------
// 参数与返回类型
// ---------------------------------------------------------------------------

/// 正向（AC-5）：可选参数标 `optional`、类型逐项映射；`Promise<T>` 归内层 `T`；异步
/// 组合可判。
#[test]
fn extract_file的参数与返回类型() {
    let symbols = extract("export function f(a: string, b?: number): boolean { return true; }\n");
    let symbol = find(&symbols, "f");
    assert_eq!(symbol.params.len(), 2);
    assert_eq!(symbol.params[0].ty, ApiType::Str, "string → Str");
    assert!(!symbol.params[0].optional, "必填参数");
    assert_eq!(symbol.params[1].ty, ApiType::Float, "number → Float");
    assert!(symbol.params[1].optional, "`b?:` → optional");

    let asynchronous = extract("export async function g(): Promise<string> { return ''; }\n");
    let symbol = find(&asynchronous, "g");
    assert!(symbol.is_async, "async 标记");
    assert_eq!(
        symbol.returns,
        ApiType::Str,
        "Promise<string> → 内层 Str（异步由 is_async 记）"
    );

    // `Promise<void>` → 内层 `void` 不可归类 ⇒ `Unknown("")`，`is_async` 仍为真
    let voided = extract(
        "export async function v(): Promise<void> {}
",
    );
    let voided_symbol = find(&voided, "v");
    assert!(voided_symbol.is_async, "async 标记");
    assert_eq!(
        voided_symbol.returns,
        ApiType::Unknown(String::new()),
        "Promise<void> → Unknown(\"\")"
    );

    // 与 `extract::ApiType` 同一逻辑词汇（D43）：TS 侧不产 Rust 侧专有形（`OwnedString`
    // / `Int` 只由 Rust 取数器产出）
    for produced in [&symbols, &asynchronous] {
        for item in produced {
            assert!(
                item.params
                    .iter()
                    .all(|param| !matches!(param.ty, ApiType::OwnedString | ApiType::Int)),
                "TS 取数器不产 `OwnedString` / `Int`（参数位）：{:?}",
                item.params
            );
            assert!(
                !matches!(item.returns, ApiType::OwnedString | ApiType::Int),
                "返回位同口径：{:?}",
                item.returns
            );
        }
    }
}

/// 边界：数组 / `Array<T>` / `Record<K, V>` / 联合 `| null` 的形态映射。
#[test]
fn extract_file的容器类型映射() {
    let source = r#"export function f_list(a: string[]): number[] { return []; }
export function f_generic(a: Array<string>): number { return 0; }
export function f_record(a: Record<string, number>): void {}
export function f_union(a: string | null): void {}
"#;
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "f_list").params[0].ty,
        ApiType::List(Box::new(ApiType::Str)),
        "string[] → List(Str)"
    );
    assert_eq!(
        find(&symbols, "f_list").returns,
        ApiType::List(Box::new(ApiType::Float)),
        "number[] → List(Float)"
    );
    assert_eq!(
        find(&symbols, "f_generic").params[0].ty,
        ApiType::List(Box::new(ApiType::Str)),
        "Array<T> → List"
    );
    assert_eq!(
        find(&symbols, "f_record").params[0].ty,
        ApiType::Map(Box::new(ApiType::Float)),
        "Record<K, V> → Map(V)"
    );
    assert_eq!(
        find(&symbols, "f_union").params[0].ty,
        ApiType::Optional(Box::new(ApiType::Str)),
        "`string | null` → Optional(Str)"
    );
}

// ---------------------------------------------------------------------------
// source_type 分派 / 异常 / 行号 / 规模
// ---------------------------------------------------------------------------

/// 边界：`.ts` / `.tsx` 接受 TS 语法面，`.js` / `.jsx` 走纯 JS 源型（TS 注解在纯 JS
/// 源上即语法错 → 零符号）；含 JSX 的 `.tsx` 源不 panic。
#[test]
fn extract_file的source_type分派() {
    let typed = "export function load(a: string): string { return a; }\n";
    for file in ["x.ts", "x.tsx"] {
        let symbols = extract_file(file, typed);
        assert_eq!(symbols.len(), 1, "{file} 下 TS 源可抽");
        assert_eq!(symbols[0].name, "load");
    }

    let plain = "export function load(a) { return a; }\n";
    for file in ["x.js", "x.jsx"] {
        let symbols = extract_file(file, plain);
        assert_eq!(symbols.len(), 1, "{file} 下纯 JS 源可抽");
        assert_eq!(symbols[0].name, "load");
    }
    assert!(
        extract_file("x.js", typed).is_empty(),
        "纯 JS 源型不接受 TS 注解（语法错即零符号）"
    );

    let jsx = "export function view(): JSX.Element { return <div />; }\n";
    let symbols = extract_file("src/views/x.tsx", jsx);
    assert_eq!(symbols.len(), 1, "含 JSX 的 .tsx 源不 panic");
    assert_eq!(symbols[0].name, "view");
}

/// 异常：空源 → 空 `Vec`；未闭合括号 / 非法 token → 空 `Vec`；100 KB 单文件不 panic。
#[test]
fn extract_file语法错源与规模() {
    assert!(extract("").is_empty(), "空源零符号");
    assert!(
        extract("export function f( {").is_empty(),
        "未闭合括号 → 解析失败即零符号"
    );
    assert!(
        extract("export function @@() {}").is_empty(),
        "非法 token → 零符号"
    );

    let mut big = String::new();
    for index in 0..3000 {
        big.push_str(&format!(
            "export function op{index}(a: string): string {{ return a; }}\n"
        ));
    }
    assert!(big.len() > 100_000, "夹具应超 100 KB");
    let symbols = extract(&big);
    assert_eq!(symbols.len(), 3000, "大文件不 panic、不截断");
}

/// 边界（int 边界）：首行 `export function` → `line == 1`；第 500 行 → `line == 500`；
/// 500 个 `export function` → 符号数 500、无重复。
#[test]
fn extract_file行号与规模() {
    let first_line = extract("export function f(): void {}\n");
    assert_eq!(first_line[0].line, 1, "首行声明 line == 1");

    let mut padded = String::new();
    for index in 0..499 {
        padded.push_str(&format!("// 填充 {index}\n"));
    }
    padded.push_str("export function f(): void {}\n");
    let symbols = extract(&padded);
    assert_eq!(find(&symbols, "f").line, 500, "第 500 行声明 line == 500");

    let mut many = String::new();
    for index in 0..500 {
        many.push_str(&format!("export function op{index}(): void {{}}\n"));
    }
    let symbols = extract(&many);
    assert_eq!(symbols.len(), 500, "500 条无截断");
    let mut names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 500, "500 条无重复");
}

// ---------------------------------------------------------------------------
// 源码自证：取数面 = 导出面、值域留白、文件名族不作 proxy（AC-20 ⑤ / ④ / ⑥）
// ---------------------------------------------------------------------------

/// 边界（AC-20 ⑤ / 本变更）：TS 导出形态**单一分派点**——`ts.rs` 内 `match statement`
/// 恰 1 处（四臂：`ExportDeclaration` / `ExportNamedDeclaration` / `ExportFromDeclaration`
/// / `ExportAllDeclaration`）；元数据遍是**只读**的（import 绑定 + class / interface
/// 声明 + 全量顶层声明符号索引），不产出导出符号，故 `Statement::` 命中为 **13** 条
/// （分派四臂 4 + 元数据遍 9）。`export default` 只进元数据、不进声明面；箭头 / 函数
/// 表达式已接进声明面（AST 形态）；未被具名导出点名的声明仍零符号。
#[test]
fn ts取数面为导出面且非导出分支零命中() {
    let source = include_str!("ts.rs");
    assert_eq!(
        source.matches("match statement").count(),
        2,
        "`match statement` 恰 2 处（实现导出集分派点 + 协议声明集分派点，两集合各一）"
    );
    assert_eq!(
        source.matches("Statement::").count(),
        17,
        "`Statement::` = 实现导出集 13 + 协议声明集 4"
    );
    for present in [
        "Statement::ExportDeclaration",
        "Statement::ExportNamedDeclaration",
        "Statement::ExportFromDeclaration",
        "Statement::ExportAllDeclaration",
        "Statement::ImportDeclaration",
        "Statement::FunctionDeclaration",
        "Statement::ClassDeclaration",
        "Statement::VariableDeclaration",
        "Statement::TSTypeAliasDeclaration",
        "Statement::TSInterfaceDeclaration",
        "Statement::TSEnumDeclaration",
        "Statement::ExportDefaultDeclaration",
    ] {
        assert!(
            source.contains(present),
            "`ts.rs` 命中在案：`{present}`（分派臂 / 元数据遍）"
        );
    }

    // 行为面：未被具名导出点名的顶层声明与 export default 零符号；箭头 const 是操作
    for probe in [
        "function f() {}\n",
        "const x = 1;\n",
        "export default function App() { return null; }\n",
        "export default class App {}\n",
    ] {
        assert!(
            extract(probe).is_empty(),
            "未点名声明 / export default 零符号：{probe:?}"
        );
    }
    let arrow = extract("export const h = (a: string) => a;\n");
    assert_eq!(arrow.len(), 1, "箭头 const 进声明面：{arrow:?}");
    assert_eq!(arrow[0].kind, ApiSymbolKind::Function);
}

/// 边界（AC-20 ④，TS 侧留白）：`ts.rs` 内 `CrateOnly` / `TestOnly` **零命中**（两值
/// 本期留白），`pub fn apply_knip_report` **恰 1 处**（`unused` 的唯一降级来源）。
#[test]
fn ts侧visibility留白两值且降级单点() {
    let source = include_str!("ts.rs");
    for (label, needle) in [
        ("CrateOnly", "Visibility::CrateOnly"),
        ("TestOnly", "Visibility::TestOnly"),
    ] {
        assert_eq!(
            source.matches(needle).count(),
            0,
            "`ts.rs` 零 `{label}` 产出点（本期留白，D19-b）"
        );
    }
    assert_eq!(
        source.matches("pub fn apply_knip_report").count(),
        1,
        "`apply_knip_report` 恰一处（unused 的唯一降级来源）"
    );
    let unused_code_lines = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| line.contains("Visibility::Unused"))
        .count();
    assert_eq!(
        unused_code_lines, 1,
        "`Unused` 的产出点只在 apply_knip_report 内恰一处（注释不计）"
    );
    // `External` 的产出点即导出面过滤（本文件两处：函数 / 类型各自的符号构造）
    assert!(
        source.matches("Visibility::External").count() >= 1,
        "导出面过滤即 `External` 产出点"
    );
}

/// 异常（AC-20 ⑥ / D19-b 反例在案）：产品侧 `ts.rs` 内 `.test.` / `.spec.` /
/// `__tests__` / `fixtures` 四族**零非注释命中**；`used_by` 在产品 `.rs` 内
/// **零命中**（本期留白，需 import 反向图）。
#[test]
fn ts侧文件名族与used_by作零非注释命中() {
    let source = include_str!("ts.rs");
    for family in [".test.", ".spec.", "__tests__", "fixtures", "used_by"] {
        // 非注释命中计数（doc 注释里的禁令说明不算产出点）
        let hits = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| line.contains(family))
            .count();
        assert_eq!(
            hits, 0,
            "`ts.rs` 内 `{family}` 非注释命中须为 0（文件名族不作 proxy / used_by 留白）"
        );
    }

    // 全 `api/` 产品面同样零 `used_by`（留白是全局口径，不只 ts.rs）
    for (path, product) in [
        ("extract/mod.rs", include_str!("mod.rs")),
        ("extract/rust.rs", include_str!("rust.rs")),
        ("extract/ts.rs", source),
        ("check.rs", include_str!("../check.rs")),
        ("../mod.rs", include_str!("../mod.rs")),
    ] {
        assert!(
            !product.contains("used_by"),
            "产品 `.rs` 内零 `used_by`（本期留白）：{path}"
        );
    }
}

// ---------------------------------------------------------------------------
// D39 显式留白：`apply_knip_report` 零产品调用者
// ---------------------------------------------------------------------------

/// 递归收集产品 `.rs`（排除 `*_test.rs` 与构建产物目录）的（路径，行）二元组。
fn scan_product_rs(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .map(|name| name == "target" || name == "node_modules")
                .unwrap_or(false);
            if !skip {
                scan_product_rs(&path, out);
            }
            continue;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if !name.ends_with(".rs") || name.ends_with("_test.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let display = path.to_string_lossy().replace('\\', "/");
        for line in text.lines() {
            out.push((display.clone(), line.to_owned()));
        }
    }
}

/// 边界（**D39** 显式留白）：源码自证——产品 `.rs`（滤 `*_test.rs`）内对
/// `apply_knip_report(` 的调用**零命中**（只有定义）；`api/mod.rs` 内 `knip` 一词
/// **零命中**；`Visibility::Unused` 的产出点唯一（本函数体内），故生产面不可达；
/// 两处 doc 各写明「本期生产面不产出 `Unused`（knip 未接线）+ 零调用者的预留接口」。
#[test]
fn apply_knip_report零产品调用者() {
    // ① 产品面零调用者（定义行不算）
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    let callers: Vec<&(String, String)> = hits
        .iter()
        .filter(|(path, line)| {
            !path.ends_with("api/extract/ts.rs")
                && !line.trim_start().starts_with("//")
                && line.contains("apply_knip_report(")
        })
        .collect();
    assert!(
        callers.is_empty(),
        "`apply_knip_report` 零产品调用者（D39 显式留白，不是缺陷）：{callers:?}"
    );

    // ② `api/mod.rs` 内 `knip` 零命中（装载面不读 knip）
    assert_eq!(
        include_str!("../mod.rs").matches("knip").count(),
        0,
        "`api/mod.rs` 内零 `knip`（装载面不读）"
    );

    // ③ `Visibility::Unused` 的产出点唯一（本文件体内，注释不计）
    let source = include_str!("ts.rs");
    let production_lines = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| line.contains("Visibility::Unused"))
        .count();
    assert_eq!(
        production_lines, 1,
        "`Unused` 的产出点唯一（`apply_knip_report` 体内），故生产面不可达"
    );

    // ④ 两处 doc 各写明留白（枚举 doc 与模块 doc）
    let extract_source = include_str!("mod.rs");
    for (label, text) in [
        ("extract/mod.rs", extract_source),
        ("extract/ts.rs", source),
    ] {
        assert!(
            text.contains("未接线") || text.contains("零产品调用者"),
            "`{label}` 的 doc 写明留白（MUST NOT 用「已实现」掩盖）：{label}"
        );
    }
}

// ---------------------------------------------------------------------------
// extract_surface：单文件三面（声明 / 具名 re-export / 通配 re-export）
// ---------------------------------------------------------------------------

/// 正向（AC-1，表驱动 6 行）：六类导出声明各产一条符号（名字 + `kind`），`named` /
/// `star` 两面均空。
#[test]
fn extract_surface声明面六形态() {
    let cases = [
        (
            "export function f(): string { return ''; }\n",
            "f",
            ApiSymbolKind::Function,
        ),
        (
            "export interface I { x: number }\n",
            "I",
            ApiSymbolKind::Type,
        ),
        ("export class C {}\n", "C", ApiSymbolKind::Type),
        ("export type T = string;\n", "T", ApiSymbolKind::Type),
        ("export enum E { A }\n", "E", ApiSymbolKind::Enum),
        (
            "export const V = memo(() => null);\n",
            "V",
            ApiSymbolKind::Type,
        ),
    ];
    for (source, name, kind) in cases {
        let surface = extract_surface("src/views/x.ts", source);
        assert_eq!(
            surface.symbols.len(),
            1,
            "一条声明（{source:?}）：{surface:?}"
        );
        assert_eq!(surface.symbols[0].name, name, "名字如实：{source:?}");
        assert_eq!(surface.symbols[0].kind, kind, "`kind` 如实：{source:?}");
        assert!(surface.named.is_empty(), "声明面不产具名名单：{source:?}");
        assert!(surface.star.is_empty(), "声明面不产通配名单：{source:?}");
    }
}

/// 正向（AC-1）：`export { A, B as C } from './x'` ⇒ `named` 恰 2 条（`local` /
/// `exported` / `specifier` 逐字段），`symbols` / `star` 空。
#[test]
fn extract_surface具名面逐字段() {
    let surface = extract_surface("src/views/x.ts", "export { A, B as C } from './x';\n");
    assert!(surface.symbols.is_empty(), "具名透传不产声明符号");
    assert!(surface.star.is_empty(), "具名透传不产通配名单");
    assert_eq!(
        surface.named.len(),
        2,
        "两个 specifier：{:?}",
        surface.named
    );
    let pairs: Vec<(&str, &str, &str)> = surface
        .named
        .iter()
        .map(|export| {
            (
                export.local.as_str(),
                export.exported.as_str(),
                export.specifier.as_str(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        vec![("A", "A", "./x"), ("B", "C", "./x")],
        "`A as B` 形态：local 是目标名、exported 是对外名"
    );
}

/// 正向（AC-1）：`export type { T } from './z'` ⇒ `named` 恰 1 条（`local == exported
/// == "T"`、specifier 逐字、`type_only == true`）；type 轴来自 AST `export_kind`。
#[test]
fn extract_surface具名面type形态() {
    let surface = extract_surface("src/views/x.ts", "export type { T } from './z';\n");
    assert!(surface.symbols.is_empty() && surface.star.is_empty());
    assert_eq!(surface.named.len(), 1, "一条具名 type 透传");
    assert_eq!(surface.named[0].local, "T");
    assert_eq!(surface.named[0].exported, "T");
    assert_eq!(surface.named[0].specifier, "./z");
    assert!(
        surface.named[0].type_only,
        "语句级 export type 标 type-only"
    );

    let mixed = extract_surface("src/views/x.ts", "export { type T, V } from './z';\n");
    assert_eq!(mixed.named.len(), 2);
    assert!(mixed.named[0].type_only, "specifier 级 type 标 type-only");
    assert!(!mixed.named[1].type_only, "值 specifier 不标");

    let starred = extract_surface("src/views/x.ts", "export type * from './z';\n");
    assert_eq!(starred.star.len(), 1);
    assert!(starred.star[0].type_only, "export type * 标 type-only");
}

/// 正向（AC-1，逐值迭代 2 行）：`export * from './y'` ⇒ `star == ["./y"]`；两条
/// `export *` ⇒ 两条按语句序；`symbols` 空。
#[test]
fn extract_surface通配面按语句序() {
    let specifiers = |surface: &super::ts::ExportSurface| {
        surface
            .star
            .iter()
            .map(|star| star.specifier.clone())
            .collect::<Vec<String>>()
    };

    let single = extract_surface("src/views/x.ts", "export * from './y';\n");
    assert_eq!(specifiers(&single), vec!["./y".to_owned()], "单条通配如实");
    assert!(!single.star[0].type_only, "值通配不标 type-only");
    assert!(single.symbols.is_empty() && single.named.is_empty());

    let double = extract_surface(
        "src/views/x.ts",
        "export * from './first';\nexport * from './second';\n",
    );
    assert_eq!(
        specifiers(&double),
        vec!["./first".to_owned(), "./second".to_owned()],
        "两条通配按语句序"
    );
}

/// 正向（AC-1）：混合源（声明 + 具名 + 通配）⇒ 三面各自如实、互不串味，`symbols`
/// 顺序 = 声明语句序。
#[test]
fn extract_surface三面同源互不串味() {
    let surface = extract_surface(
        "src/views/x.ts",
        "export function first(): string { return ''; }\n\
         export { A } from './a';\n\
         export interface Second { x: number }\n\
         export * from './b';\n",
    );
    let names: Vec<&str> = surface
        .symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect();
    assert_eq!(names, vec!["first", "Second"], "声明面按语句序、不串透传");
    assert_eq!(surface.named.len(), 1, "具名面如实");
    assert_eq!(surface.named[0].local, "A");
    assert_eq!(
        surface
            .star
            .iter()
            .map(|star| star.specifier.as_str())
            .collect::<Vec<&str>>(),
        vec!["./b"],
        "通配面如实"
    );
}

/// 正向（AC-5）：`extract_surface("views/x.ts", src)` ⇒ 每符号 `file == "views/x.ts"`；
/// `extract_file` 同值（`file` 形参是符号事实的唯一来源）。
#[test]
fn extract_surface的file落值() {
    for file in ["views/x.ts", "views/x.tsx", "crates/x/src/lib.rs"] {
        let surface = extract_surface(file, "export function f(): void {}\n");
        assert_eq!(surface.symbols.len(), 1);
        assert_eq!(surface.symbols[0].file, file, "`file` 取形参逐字");
        let direct = extract_file(file, "export function f(): void {}\n");
        assert_eq!(direct[0].file, file, "`extract_file` 同值");
    }
}

/// 正向（AC-7 闸 3 的正向面）：`extract_file(file, source)` 与
/// `extract_surface(file, source).symbols` 逐字段相等（含 `file` / `line` / `kind`）。
#[test]
fn extract_file等于声明面() {
    let source = "export function f(): string { return ''; }\n\
                  export { A } from './a';\n\
                  export * from './b';\n";
    let direct = extract_file("views/x.ts", source);
    let surface = extract_surface("views/x.ts", source);
    assert_eq!(direct, surface.symbols, "单文件面 = 声明面（零第二套抽取）");
    assert_eq!(direct.len(), 1, "透传不进单文件面：{direct:?}");
}

/// 正向（本文件具名导出）：无 `from` 的 `export { A, B as C }` 按名字取回本文件顶层
/// 声明——六类声明各产符号，别名改对外名、class / interface 成员 owner 同步改名；
/// 声明在导出语句之后同样可达（元数据遍先建索引）。
#[test]
fn extract_surface本文件具名导出按名字取回() {
    let surface = extract_surface(
        "src/views/x.ts",
        "export { f, g as h, I, C as D, T, E, later };\n\
         function f(): string { return ''; }\n\
         const g = (a: string) => a;\n\
         interface I { run(): void }\n\
         class C { own(): void {} }\n\
         type T = string;\n\
         enum E { A }\n\
         function later(): void {}\n",
    );
    assert!(surface.named.is_empty(), "本文件具名导出不进透传面");
    assert!(surface.star.is_empty(), "本文件具名导出不进通配面");
    let members: Vec<(&str, Option<&str>, ApiSymbolKind)> = surface
        .symbols
        .iter()
        .map(|symbol| (symbol.name.as_str(), symbol.owner.as_deref(), symbol.kind))
        .collect();
    assert_eq!(
        members,
        vec![
            ("f", None, ApiSymbolKind::Function),
            ("h", None, ApiSymbolKind::Function),
            ("I", None, ApiSymbolKind::Type),
            ("run", Some("I"), ApiSymbolKind::Function),
            ("D", None, ApiSymbolKind::Type),
            ("own", Some("D"), ApiSymbolKind::Function),
            ("T", None, ApiSymbolKind::Type),
            ("E", None, ApiSymbolKind::Enum),
            ("later", None, ApiSymbolKind::Function),
        ],
        "按 specifier 序取回、别名与成员 owner 同步：{surface:?}"
    );
}

/// 正向（type-only）：`export type { … }` 把取回的符号面收窄为类型并置 `type_only`；
/// 函数值面 → `Type`，interface 成员同批收窄；specifier 级 `type` 只作用于该条。
#[test]
fn extract_surface本文件具名导出type_only收窄() {
    let surface = extract_surface(
        "src/views/x.ts",
        "interface I { run(): void }\n\
         function f(): void {}\n\
         export type { I, f as F };\n",
    );
    let interface = find(&surface.symbols, "I");
    assert_eq!(interface.face, SymbolFace::Type);
    assert!(interface.type_only, "statement 级 export type 标 type-only");
    let member = find(&surface.symbols, "run");
    assert_eq!(member.face, SymbolFace::Type);
    assert!(member.type_only, "interface 成员同批收窄");
    let function = find(&surface.symbols, "F");
    assert_eq!(function.face, SymbolFace::Type, "函数值面收窄为 Type");
    assert!(function.type_only);

    let mixed = extract_surface(
        "src/views/x.ts",
        "function f(): void {}\nfunction g(): void {}\nexport { type f, g };\n",
    );
    let f = find(&mixed.symbols, "f");
    let g = find(&mixed.symbols, "g");
    assert!(f.type_only, "specifier 级 type 标 type-only");
    assert!(!g.type_only, "值 specifier 不标");
    assert_eq!(f.face, SymbolFace::Type);
    assert_eq!(g.face, SymbolFace::Value);
}

/// 正向（import 绑定）：`import { A } from './x'; export { A as B }` ⇒ 转成指向来源的
/// 具名透传（local = 来源名、exported = 对外名）；default / namespace 绑定没有稳定
/// 导出名，零产出。
#[test]
fn extract_surface本文件具名导出import绑定转透传() {
    let surface = extract_surface(
        "src/views/x.ts",
        "import { A } from './a';\nimport { B as C } from './b';\nexport { A as X, C };\n",
    );
    assert!(surface.symbols.is_empty(), "import 绑定不在本文件声明面");
    let pairs: Vec<(&str, &str, &str, bool)> = surface
        .named
        .iter()
        .map(|export| {
            (
                export.local.as_str(),
                export.exported.as_str(),
                export.specifier.as_str(),
                export.type_only,
            )
        })
        .collect();
    assert_eq!(
        pairs,
        vec![("A", "X", "./a", false), ("B", "C", "./b", false)],
        "import 本地名换成来源名、对外名如实：{:?}",
        surface.named
    );

    let defaulted = extract_surface(
        "src/views/x.ts",
        "import D from './d';\nimport * as ns from './n';\nexport { D, ns };\n",
    );
    assert!(
        defaulted.symbols.is_empty() && defaulted.named.is_empty(),
        "default / namespace 绑定没有稳定导出名：{defaulted:?}"
    );
}

/// 边界（本文件具名导出）：已由声明自带 `export` 的名字不因同名单重复入集；别名照常
/// 新增对外名；`export { X as default }` 不产出（对外名不是稳定标识符）；声明不可判
/// （字面量初始化式）与绑定不存在 ⇒ 零符号、零 panic。
#[test]
fn extract_surface本文件具名导出边界() {
    let in_place = extract_surface(
        "src/views/x.ts",
        "export function f(): void {}\nexport { f };\n",
    );
    assert_eq!(
        in_place.symbols.len(),
        1,
        "同名不重复入集：{:?}",
        in_place.symbols
    );

    let aliased = extract_surface(
        "src/views/x.ts",
        "export function f(): void {}\nexport { f as g };\n",
    );
    let names: Vec<&str> = aliased
        .symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect();
    assert_eq!(names, vec!["f", "g"], "别名新增对外名");

    for source in [
        "function f(): void {}\nexport { f as default };\n",
        "const literal = 1;\nexport { literal };\n",
        "export { missing };\n",
        "export { \"x-y\" as A };\n",
    ] {
        let surface = extract_surface("src/views/x.ts", source);
        assert!(
            surface.symbols.is_empty() && surface.named.is_empty(),
            "边界源零产出（{source:?}）：{surface:?}"
        );
    }
}

/// 异常（留白 ①）：`export * as ns from './x'` ⇒ 三面全空（臂内 `exported.is_some()`
/// 退回 `None`：命名空间对象不是符号）。
#[test]
fn extract_surface留白星别名零产出() {
    let surface = extract_surface("src/views/x.ts", "export * as ns from './x';\n");
    assert!(surface.symbols.is_empty(), "命名空间对象零符号");
    assert!(surface.named.is_empty(), "不冒充具名面");
    assert!(surface.star.is_empty(), "不冒充通配面");
}

/// 异常（留白 ③，表驱动 4 行）：`export default` 四形态 ⇒ 三面皆空（对外名字由导入方
/// 决定，反推名字即造第二套命名规则；具名 default 声明只进元数据索引，供后续
/// `export { Name }` 取回）。
#[test]
fn extract_surface留白export_default零产出() {
    for source in [
        "export default function App() { return null; }\n",
        "export default () => null;\n",
        "export default class X {}\n",
        "export default 42;\n",
    ] {
        let surface = extract_surface("src/views/x.ts", source);
        assert!(
            surface.symbols.is_empty(),
            "export default 零符号（{source:?}）"
        );
        assert!(surface.named.is_empty(), "不进具名面（{source:?}）");
        assert!(surface.star.is_empty(), "不进通配面（{source:?}）");
    }
}

/// 异常（逐值迭代 3 值）：空源 / 未闭合括号 / 非法 token ⇒ 三面全空、零 panic
/// （`panicked = true` 即不猜）。
#[test]
fn extract_surface异常源三面全空() {
    for source in ["", "export function f( {", "export function @@() {}"] {
        let surface = extract_surface("src/views/x.ts", source);
        assert!(
            surface.symbols.is_empty() && surface.named.is_empty() && surface.star.is_empty(),
            "异常源三面全空（{source:?}）：{surface:?}"
        );
    }
}

/// 边界（名单形态 3 行）：字符串字面量 `local`（`export { "x-y" as A }`）跳过该条、
/// 其余照收；`export {}` ⇒ `named` 空；`export { A as A }` ⇒ `local == exported`。
#[test]
fn extract_surface名单形态边界() {
    let mixed = extract_surface("src/views/x.ts", "export { \"x-y\" as A, B } from './x';\n");
    assert_eq!(
        mixed.named.len(),
        1,
        "字符串字面量名字不是合法标识符：{:?}",
        mixed.named
    );
    assert_eq!(mixed.named[0].local, "B");
    assert_eq!(mixed.named[0].exported, "B");

    let empty = extract_surface("src/views/x.ts", "export {} from './x';\n");
    assert!(empty.named.is_empty(), "空名单零条");

    let same = extract_surface("src/views/x.ts", "export { A as A } from './x';\n");
    assert_eq!(same.named.len(), 1);
    assert_eq!(
        same.named[0].local, same.named[0].exported,
        "`A as A` 两名相等"
    );
}

/// 边界（字符串边界 3 行）：`from ''`（空 specifier）/ 超长 specifier（>1000 chars）/
/// 含 emoji 与换行的 specifier ⇒ 原样进 `specifier`（或 `star`），零 panic——本文件不
/// 解释 specifier（解析归 `TsResolver`）。
#[test]
fn named_export的specifier边界() {
    let empty = extract_surface("src/views/x.ts", "export { A } from '';\n");
    assert_eq!(empty.named.len(), 1);
    assert_eq!(empty.named[0].specifier, "", "空 specifier 原样进字段");

    let long = format!("./{}", "a".repeat(1200));
    let source = format!("export {{ A }} from '{long}';\n");
    let wide = extract_surface("src/views/x.ts", &source);
    assert_eq!(wide.named.len(), 1);
    assert_eq!(
        wide.named[0].specifier, long,
        "超长 specifier 原样（零截断）"
    );

    let odd = extract_surface("src/views/x.ts", "export { A } from './a\\nb🎯';\n");
    assert_eq!(odd.named.len(), 1, "特殊字符不 panic：{:?}", odd.named);
    assert_eq!(
        odd.named[0].specifier, "./a\nb🎯",
        "转义换行与 emoji 原样进 specifier"
    );

    let starred = extract_surface("src/views/x.ts", "export * from '';\n");
    assert_eq!(
        starred
            .star
            .iter()
            .map(|star| star.specifier.as_str())
            .collect::<Vec<&str>>(),
        vec![""],
        "通配面同样原样"
    );
}

/// 边界（规模迭代 3 夹具）：500 条具名 re-export ⇒ `named.len() == 500`；1000 条
/// `export *` ⇒ `star.len() == 1000`；100 KB 声明源 ⇒ `symbols` 不截断。
#[test]
fn extract_surface规模() {
    let mut named = String::new();
    for index in 0..500 {
        named.push_str(&format!("export {{ op{index} }} from './x';\n"));
    }
    let surface = extract_surface("src/views/x.ts", &named);
    assert_eq!(surface.named.len(), 500, "500 条具名 re-export 零截断");

    let mut star = String::new();
    for index in 0..1000 {
        star.push_str(&format!("export * from './m{index}';\n"));
    }
    let surface = extract_surface("src/views/x.ts", &star);
    assert_eq!(surface.star.len(), 1000, "1000 条通配零截断");

    let mut big = String::new();
    for index in 0..3000 {
        big.push_str(&format!(
            "export function op{index}(a: string): string {{ return a; }}\n"
        ));
    }
    assert!(big.len() > 100_000, "夹具应超 100 KB");
    let surface = extract_surface("src/views/x.ts", &big);
    assert_eq!(surface.symbols.len(), 3000, "大文件不截断");
}

/// 边界（AC-7 闸 1 零改动）：`ts.rs` 内
/// `pub fn extract_file(file: &str, source: &str) -> Vec<ApiSymbol> {` 首行**逐字**在案
/// 且恰 1 处（接口未删、签名未变）。
#[test]
fn 闸一extract_file签名逐字() {
    let source = include_str!("ts.rs");
    let expected = "pub fn extract_file(file: &str, source: &str) -> Vec<ApiSymbol> {";
    assert_eq!(
        source.matches(expected).count(),
        1,
        "闸 1：`extract_file` 签名逐字且恰 1 处"
    );
    let line = source
        .lines()
        .find(|line| line.contains("pub fn extract_file("))
        .expect("`extract_file` 定义在案");
    assert_eq!(line.trim(), expected, "闸 1：定义行逐字相等");
}

/// 边界（AC-7 闸 2 机械面）：`fn exported_item` 定义恰 1 处（导出形态单一分派点）、
/// 兜底臂 `_ => ExportedItem::None` 恰 1 条（留白显式登记）。
#[test]
fn 闸二单一分派点机械锚() {
    let source = include_str!("ts.rs");
    assert_eq!(
        source.matches("fn exported_item").count(),
        1,
        "导出形态分派函数恰 1 处定义"
    );
    assert_eq!(
        source.matches("_ => ExportedItem::None").count(),
        1,
        "兜底臂恰 1 条（其余形态显式留白，MUST NOT 另开第二处 `match`）"
    );
    assert_eq!(
        source.matches("match statement").count(),
        2,
        "`match statement` 恰 2 处（实现导出集 + 协议声明集）"
    );
    for arm in [
        "Statement::ExportDeclaration",
        "Statement::ExportNamedDeclaration",
        "Statement::ExportFromDeclaration",
        "Statement::ExportAllDeclaration",
    ] {
        assert!(source.contains(arm), "四臂之一在案：`{arm}`");
    }
}

/// 边界（AC-7 封闭面）：`ExportedItem` 五变体（`Declaration` / `Local` / `Named` /
/// `Star` / `None`）恰 5 个、枚举**私有**（零 `pub enum ExportedItem` 命中）、定义恰 1 处。
#[test]
fn exported_item五变体封闭且私有() {
    let source = include_str!("ts.rs");
    assert_eq!(
        source.matches("enum ExportedItem").count(),
        1,
        "定义恰 1 处"
    );
    assert!(
        !source.contains("pub enum ExportedItem"),
        "`ExportedItem` 保持私有（MUST NOT 为可测性升格）"
    );
    let block = source
        .split_once("enum ExportedItem<'a, 'b> {")
        .expect("`ExportedItem` 定义在案")
        .1
        .split_once("\n}")
        .expect("枚举收口")
        .0;
    let variants: Vec<&str> = block
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .map(|line| {
            line.split('(')
                .next()
                .unwrap_or(line)
                .trim_end_matches(',')
                .trim()
        })
        .collect();
    assert_eq!(
        variants,
        vec!["Declaration", "Local", "Named", "Star", "None"],
        "五变体封闭（MUST NOT 扩第六态）"
    );
}

// ---------------------------------------------------------------------------
// `Promise<T>` 内层与 `throw` 字段：C2 / DD8
// ---------------------------------------------------------------------------

/// 边界（AC-7）：`Promise<T>` 直取内层 `T`——union 外层可空 → `Optional`；嵌套两层递归剥；
/// `Record<K, V>` 在 `Promise` 内仍归 `Map`；无实参的 `Promise` 落 `Unknown("")`。
#[test]
fn extract_file的Promise边界() {
    let source = r#"export async function nullable(): Promise<string> | null { return null; }
export async function nested(): Promise<Promise<string>> { return ''; }
export async function record(): Promise<Record<string, number>> { return {}; }
export async function bare(): Promise { return; }
"#;
    let symbols = extract(source);

    let nullable = find(&symbols, "nullable");
    assert_eq!(
        nullable.returns,
        ApiType::Optional(Box::new(ApiType::Str)),
        "`Promise<string> | null` 由 union 外层判可空"
    );
    assert!(nullable.is_async, "async 另记在 `is_async`");

    assert_eq!(
        find(&symbols, "nested").returns,
        ApiType::Str,
        "`Promise<Promise<string>>` 内层递归剥两层"
    );
    assert_eq!(
        find(&symbols, "record").returns,
        ApiType::Map(Box::new(ApiType::Float)),
        "`Promise<Record<string, number>>` → Map(Float)"
    );

    let bare = find(&symbols, "bare");
    assert_eq!(
        bare.returns,
        ApiType::Unknown(String::new()),
        "无实参的 `Promise` 走 `generic_argument` 兜底 ⇒ `Unknown(\"\")`"
    );
    assert!(bare.is_async, "`Promise` 无实参时仍记 async");
}

/// 修改（AC-7）：TS 抽取面产出的每个符号 `throw` 恒 `None`（`Promise<T>` 只改 `returns`
/// 与 `is_async` 两轴）；`ts.rs` 三处符号构造点各补 `throw: None` 且代码面零 `Outcome`；
/// 本文件无 `ApiSymbol` 字面量（只经 `find` 读符号），零 `ApiType::Outcome` 引用。
#[test]
fn TS抽取符号的throw字段恒None() {
    let source = r#"export async function f(): Promise<string> { return ''; }
export function g(a: string): void {}
export interface I { a: string; }
export class C { m(): Promise<number> { return null as any; } }
"#;
    let symbols = extract(source);
    assert!(!symbols.is_empty(), "夹具有符号产出");
    assert!(
        symbols.iter().all(|symbol| symbol.throw.is_none()),
        "TS 抽取面不产错误通道：{:?}",
        symbols
            .iter()
            .map(|symbol| (&symbol.name, &symbol.throw))
            .collect::<Vec<_>>()
    );

    let f = find(&symbols, "f");
    assert!(f.is_async, "`async` 记 `is_async`");
    assert_eq!(f.returns, ApiType::Str, "`Promise<string>` 只改 `returns`");
    assert_eq!(f.throw, None, "`Promise` 不再是错误面");

    let ts = include_str!("ts.rs");
    assert_eq!(
        ts.matches("throw: None").count(),
        7,
        "七处符号构造点（实现侧三处 + 协议声明集四处）各补 `throw: None`"
    );
    assert_eq!(
        ts.matches("Outcome").count(),
        0,
        "`ts.rs` 代码面零 `Outcome` 指称"
    );

    let this = include_str!("ts_test.rs");
    let literals = this
        .lines()
        .filter(|line| line.trim() == "ApiSymbol {")
        .count();
    assert_eq!(
        literals, 0,
        "本文件无 `ApiSymbol` 字面量（只经 `find` 读符号，无须字面量补字段）"
    );
}

// ---------------------------------------------------------------------------
// extract_protocol：协议声明集反向只认 `export declare`（op / class / interface / type /
// reexport / 见证 / 链接；有体实现函数不进声明集）
// ---------------------------------------------------------------------------

/// 正向：`export declare function/const` = op、`export declare class` = class（`face = Both`）、
/// `export interface/type` = type、`export type { X as A } from` = reexport +
/// `import type … from './y.i'` 链接、`satisfies typeof apiGen.x` 见证；有体实现函数
/// 不进声明集。
#[test]
fn extract_protocol只读declare声明面与见证() {
    let source = concat!(
        "import type * as apiGen from './alpha.i';\n",
        "import type { Other } from './other.i';\n",
        "export declare function load(id: string): Promise<string>;\n",
        "export declare const version: string;\n",
        "export declare class Widget {\n",
        "  public kind: string;\n",
        "  public run(): void;\n",
        "  constructor();\n",
        "}\n",
        "export interface Session { id: string }\n",
        "export type Alias = string;\n",
        "export type { Thing as AliasThing } from './other.i';\n",
        "export function implemented(): string { return ''; }\n",
        "load satisfies typeof apiGen.load;\n",
        "export const Widget: typeof apiGen.Widget = class {};\n",
    );
    let set = extract_protocol("src/a.i.ts", source).expect("合法协议应 Ok");
    let names = set.names();
    for expected in ["load", "version", "Widget", "Session", "Alias"] {
        assert!(
            names.contains(&expected.to_owned()),
            "`{expected}` 进协议声明集：{names:?}"
        );
    }
    assert!(
        !names.contains(&"implemented".to_owned()),
        "有体实现函数不进协议声明集：{names:?}"
    );
    assert!(set.witnessed, "`satisfies typeof apiGen.x` 记为见证（S2）");
    assert!(
        set.constructor_claimed,
        "`export const X: typeof apiGen.X = class {{…}}` 记为构造面认领（S3）"
    );

    let load = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "load")
        .expect("load 在案");
    assert_eq!(
        load.kind,
        ApiSymbolKind::Function,
        "`export declare function` = op"
    );
    assert!(load.is_async, "`Promise<T>` 返回类型判 async");
    assert_eq!(load.returns, ApiType::Str, "`Promise<string>` 取 T");
    assert_eq!(load.params.len(), 1, "一个形参");
    assert_eq!(load.params[0].name, "id", "形参名原样");
    assert_eq!(load.file, "src/a.i.ts", "file 是协议文件");

    let version = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "version")
        .expect("version 在案");
    assert_eq!(
        version.kind,
        ApiSymbolKind::Function,
        "`export declare const` = op"
    );

    let widget = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "Widget")
        .expect("Widget 在案");
    assert_eq!(
        widget.kind,
        ApiSymbolKind::Type,
        "`export declare class` 是 Type"
    );
    assert_eq!(widget.face, SymbolFace::Both, "class 兼有值与类型面");

    let session = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "Session")
        .expect("Session 在案");
    assert_eq!(
        session.kind,
        ApiSymbolKind::Type,
        "`export interface` 是 Type"
    );
    assert_eq!(session.face, SymbolFace::Type, "interface 只作类型含义");

    assert!(
        set.imports
            .iter()
            .any(|import| import.path == "./alpha.i" && import.protocol),
        "`import type * as apiGen from './alpha.i'` 是协议链接（S1）：{:?}",
        set.imports
    );
    assert!(
        set.imports
            .iter()
            .any(|import| import.path == "./other.i" && import.protocol),
        "`import type {{ Other }} from './other.i'` 是协议依赖事实：{:?}",
        set.imports
    );
    let alias = set
        .reexports
        .iter()
        .find(|reexport| reexport.name == "Thing")
        .expect("`export type { Thing as AliasThing }` 成 reexport");
    assert_eq!(alias.alias.as_deref(), Some("AliasThing"), "别名原样");
    assert_eq!(alias.target, "./other.i", "reexport 目标是 specifier");
}

/// 异常：语法错 ⇒ `ApiError::Syntax` 且文案点名协议文件。
#[test]
fn extract_protocolts语法错归syntax() {
    let error =
        extract_protocol("src/bad.i.ts", "export declare function (\n").expect_err("语法错应 Err");
    assert!(
        matches!(error, crate::api::ApiError::Syntax(_)),
        "语法错归 `ApiError::Syntax`：{error:?}"
    );
    assert!(
        error.message().contains("src/bad.i.ts"),
        "错误文案点名协议文件：{}",
        error.message()
    );
}
