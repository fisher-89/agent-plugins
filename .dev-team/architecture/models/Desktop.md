# Desktop

## 职能

桌面端 React 前端包根（`packages/desktop/src/`）：在 Tauri WebView 里运行的单页应用。本包根承接未归入任何子元素的共享代码——`lib/`（IPC 绑定封装、通知、解析与呈现辅助）、`hooks/`（跨视图复用的取数与状态 hook）、`types/dto.ts`、`styles/global.css`、`components/file/` 等——并作为与后端 `Backend` 相对的另一个包根。

## 环境背景

- **入口**：`index.html` → `src/main.tsx`（`/src/main.tsx` 模块引导），应用壳在 `Desktop.Shell`。
- **技术栈**：Vite + React + Tailwind + shadcn 原语层；路径别名 `@/` 指向 `src/`。
- **与后端只经生成的 IPC 绑定**：所有命令调用与出线 DTO 类型来自 `Desktop.GeneratedBindings`；业务代码不自行拼 invoke 而不经共享 `lib/ipc` 门面。
- **不归它管**：Rust 域规则归 `Backend.*`；页壳与路由归 `Desktop.Shell`；各视图、共享组件与生成物归各自子元素。

## 模块内共识

- **共享文件归属说明**：视图与组件元素之外的共享模块（`lib` / `hooks` / `types/dto` / `styles` / `components/file` / `components/standard/progress-overlay` 等）由包根兜底持有；视图引用它们形成的是「元素 → 包根」的共享依赖。
- **组件层不取数**：取数面收在视图根或共享 hooks，纯呈现组件不自行 invoke。
- **业务不吞错误**：命令 reject 经 `lib/notify` 以 toast 呈现原文，不静默。

## 特殊场景

- **欢迎态（无 workspace 记录）**：壳层不挂侧栏与路由，直接呈现欢迎屏（`Desktop.Views.Welcome`）。
- **多工作区**：收件箱是 user 维度，跨工作区条目点击先切根再跳转（顺序不可颠倒）。
