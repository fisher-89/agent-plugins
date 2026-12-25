# Desktop.GeneratedBindings

## 职能

IPC 绑定生成物中继（`packages/desktop/src/types/generated/`）：承接 `cargo run -p export-bindings` 产出的 TypeScript 投影——`bindings.ts`（tauri-specta 生成的 typed invoke 包装 + 命令面 + 出线 DTO 类型）与 `bindings.zod.ts`（specta-zod 纯 schema 产物）——以及手写生成期自检桩 `bindings.zod.check.ts`。本元素是生成物的落脚点，不是手写代码的归属地。

## 环境背景

- **产出方**：`Backend.Tools.ExportBindings`（`pnpm run bindings:export` 顺带跑 `bindings:zod-check`）；类型唯一源是 `bindings.ts`，`bindings.zod.ts` 只出 schema（零 `export type`、零类型推断）。
- **入口 / 协议均显式留白**：生成物没有手写入口，也没有接口协议面。

## 模块内共识

- **生成物勿手改**：文件头有生成标识；内容不对时重新导出，不改产物。
- **zod 产物禁区**：装饰器（default / transform / catch / pipe / refine）一律禁用——两侧装饰冲突会让 `z.intersection` 抛错，soft-report 链路 MUST NOT 在自身内部崩掉。
- **`bindings.zod.check.ts` 是手写件**：只 import 纯 schema 产物、零断言，判据是「能编译」——守住 strict 化未退化、递归引用已 getter 化、产物零类型别名三件事。

## 特殊场景

- **运行时校验消费方**：前端 `lib/ipc` 拿两张产物做「参数面 strict / 结果面与信封面 soft-report」分级校验；校验失配是报告而不是崩溃。
- **导出内容漂移**：后端命令面或 DTO 改动后忘记导出 → `bindings.ts` 与 Rust 面不一致，由重新导出与 `tsc` 暴露。
