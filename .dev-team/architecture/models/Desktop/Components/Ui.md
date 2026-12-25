# Desktop.Components.Ui

## 职能

shadcn 原语层（`packages/desktop/src/components/ui/`）：按钮、卡片、弹层、表格、滚动容器、气泡等无业务语义的通用原语，恒为被依赖方（不被任何上层语义反向驱动）。树内另有 `hooks/`（高亮代码 hook）与 `lib/`（高亮器）两处同层支撑件。

## 环境背景

- 目录入口 `index.ts` 以 `export *` 全量吞吐目录内每个非测试源文件（唯一「建入口但调用点直引」的例外——调用点按 `@/components/ui/<mod>` 直引模块名是刻意选择，勿据此判死代码；文件首行有注释说明）。
- 目录在 `knip.json` 的 `ignore` 与 `vite.config.ts` 的 `NO_STATIC_CHECK` 内：零死代码扫描、零格式化检查。

## 模块内共识

- **无 `export default`、具名导出无重名**：`export *` 安全性的前提（重名会被静默吞掉）；靠评审纪律守，无机械守卫。
- **入口只做透传**：`export *` 全量覆盖、零实现语句；新增原语模块须在 `index.ts` 追加一行 `export * from './<mod>'`（白名单会随引用变化腐烂，故不维护）。
- **零业务词汇**：原语不认识领域概念；业务封装放在 `Components.Standard` 一族或组件目录。

## 特殊场景

- **零引用模块在案**：`button-group` / `context-menu` / `input-group` / `marker` / `sheet` 等模块随 `export *` 进入公共面且不产生死代码报告——是已知缺口，清理属独立变更。
- **入口自身零调用者**：全仓没有 import 指向 `@/components/ui`——这是入口的唯一形态（目录元素入口）仍需在盘的成因，勿删。
