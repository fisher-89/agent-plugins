# Backend.Core.Archi.Api

## 定位与功能

契约面：接口装载与判据求值（`check` / `findings`）、声明抽取、协议格式化、路径派生
（`paths`）与生成物比对（`plans` / `artifact_check`）。

## 环境背景

只读盘（模型、源码、协议文件），**只出文本与结构、不落盘**；生成物写盘单点在 infra。
语言解析（Rust / TS）自带，零子进程。

## 模块内共识

- **协议文件是唯一凭据**：入口同级 `<入口主干>.i.rs` 手写，`trait Ops` 的方法 = op、
  `pub struct` / `enum` / `type` = type；签名写一次，默认体转发 `super::` 同名实现。
- **入口只有一种来源：模型显式 `entry`**（三态：未声明 / `"none"` / 有值）；`api` 三态：
  省略 = 由 `entry` 派生、`"none"` = 尚未定义 i 文件、路径 = 显式地址。
- **判据十一条**、档位由「类别 × 元素是否有代码」派生；结构 / 自相矛盾恒拦。
- **协议声明集是跨元素依赖的名字面**：relation 的 `apis ∪ types` 每个名字都要在目标协议
  声明集里；协议跨面 `use` 的名字也必须在对应 relation 的名单里。
- 生成物两类（Rust / TS 生成模块）落在实现入口同级；比对只出三类差异；写盘另处。
- `is_fqn` 是路径派生的前置判据（FQN 同时充当文件名叶段与目录段）；`element_path` 是元素
  模型文件（`<archi_models_dir>/<FQN 段链>/<叶段>.toml`）的唯一派生点——写面自动寻址与
  `misfiledElement` 判据共用这一条，MUST NOT 在别处另拼。

## 特殊场景

- 接口文件不在盘 = 「接口未就位」（提示）；在盘但校验失败 = 停摆。
- `check(CheckInput<'_>)` 带借用生命周期与跨 crate 的 `CheckError`，不进契约 op 声明面。
