# Backend.Tools.ExportBindings

## 职能

IPC 绑定导出工具：`cargo run -p export-bindings` 把壳层登记的命令面与出线 DTO 导出为前端 TypeScript 产物（`packages/desktop/src/types/generated/bindings.ts` 与 `bindings.zod.ts`）。它只做一次委托——调用壳包的绑定导出实现——自身不含导出逻辑。

## 环境背景

- **独立成员 crate 而非 `dev-team` 的 `src/bin` 目标**：app 包必须保持单 bin（多 bin 会被 `tauri build` 拖带进 release 产物并干扰 bundler 主二进制选择）。
- **构建步骤不是测试**：绑定导出是构建链路的一环（`pnpm run bindings:export` 显式驱动），检查链以此为入口。
- **公共面是 CLI 契约而非库 API**：无对外库面。

## 特殊场景

- **导出失败** → 错误写 stderr 并 `exit 1`（`bindings:export` 随之中断）。
- **产物勿手改** → 生成物内容漂移时重新跑导出，不在产物上做外科修补。
