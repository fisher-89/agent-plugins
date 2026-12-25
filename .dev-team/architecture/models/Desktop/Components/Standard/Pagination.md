# Desktop.Components.Standard.Pagination

## 职能

通用分页器（`StandardPagination`）：页码按钮 + 上一页 / 下一页 + 可选摘要行。页界与计数由调用方推导传入——本组件零取数、零状态。

## 环境背景

- 底座是原语层 `ui/pagination` 的容器原语（Pagination / PaginationContent / PaginationItem / PaginationEllipsis）+ `ui/button`。
- 消费面：变更清单、探索清单、数据库记录扫描等分页列表。

## 模块内共识

- **页界口径**：`page` 1 起（当前页），`totalPages` ≥ 1（由调用方从 total 推导）；`total` 为过滤集全量计数，在场才呈摘要行（缺省不呈）。
- **页码窗口**：`totalPages ≤ 7` 全列；否则 `[1, …, p-1, p, p+1, …, N]`（首尾恒在，当前页邻域 ±1）。
- **越界保护**：上一页在 `page ≤ 1` 时禁用；`disabled` 整体禁用。

## 特殊场景

- **无数据**：调用方传 `totalPages = 1` 即可呈现单页分页，不另设空态。
