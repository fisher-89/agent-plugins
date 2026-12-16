# desktop-standard-components Specification

## Purpose

Desktop 前端标准组件层（`packages/desktop/src/components/standard/`）契约：`useOpen` 受控 / 非受控开合归一 hook，`StandardDialog` / `StandardDrawer` / `StandardSelect` / `StandardCombobox` 标准组件契约（trigger / footer / 值透出 / 透传双态 / 可选可填），`ProgressOverlay` 桌面级阻塞进度层契约（固定遮罩 + 子任务进度清单 + `#root` inert），`StandardPagination` 标准分页器契约（页码 / 上下页 / 摘要行），以及本层 colocated 单元测试纪律（role / 可及名 / 文本 / data-* 查询挂钩、零样式类名查询、产品源码零因测改动）。

## Requirements

### Requirement: useOpen 开合状态归一

`useOpen(outerOpen?, onOuterOpenChange?)` SHALL 归一受控与非受控开合状态并返回 `[open, setOpen]` 二元组：非受控（不传 `outerOpen`）初始态 SHALL 为 `outerOpen ?? false`；`outerOpen` prop 变化 SHALL 同步内部态（`outerOpen === undefined` 或与当前内部态相同 MUST NOT 干预，其余跟随外部 prop）；返回的变更函数 SHALL 先落内部态再以新值回调 `onOuterOpenChange?.(value)`，回调缺省（undefined）MUST NOT 报错。`StandardDialog` / `StandardDrawer` 的开合态 SHALL 经该 hook 归一，MUST NOT 各自另持第二份开合状态。

#### Scenario: 非受控初始闭合与开合回调

- **WHEN** 不传 `outerOpen` 挂载消费方并经返回的变更函数依次置 `true`、`false`
- **THEN** 初始呈闭合；置 `true` 后呈打开且 `onOuterOpenChange` 收到 `true`，置 `false` 后回闭合且收到 `false`

#### Scenario: 受控 prop 变化驱动开合

- **WHEN** 以 `outerOpen=true` 挂载后由外部重渲染为 `outerOpen=false`
- **THEN** 内部态随 prop 同步（打开 → 闭合）；`outerOpen` 与内部态同值的注入不重设内部态（无重复回调、无状态抖动）

#### Scenario: 回调缺省安全

- **WHEN** 不传 `onOuterOpenChange` 时经变更函数置 `true`
- **THEN** 内部态照常翻转为打开，全程无异常抛出

### Requirement: StandardDialog 标准对话框契约

`StandardDialog` SHALL 以 `title` / `content` 呈现对话框主体，并按入参双态收敛 trigger 与 footer：`trigger` 为 `undefined` 时 MUST NOT 渲染触发器节点（开合由 `open` / `onOpenChange` 受控承载），非 undefined 时以 `render={trigger}` 渲染 `DialogTrigger`；footer SHALL 双态——`onSubmit` 为函数时呈「取消」（DialogClose）与「提交」两按钮，否则仅呈「关闭」（DialogClose）。「提交」SHALL 以 `onSubmit(close)` 回调（`close` 为关窗函数），点击提交 MUST NOT 自动关窗，关窗时机由回调内显式调用 `close` 决定；`close` SHALL 关窗并经 `onOpenChange`（若在场）回报 `false`。开合态 SHALL 经 `useOpen` 归一。可选 `busy` 为 true 时（缺省 false）：footer 按钮 SHALL 禁用、X 关闭入口 SHALL 缺席，且取消 / 遮罩 / Esc 的关窗请求 MUST NOT 生效（开不受限）；进度呈现由调用方负责。

#### Scenario: trigger 可选双态

- **WHEN** 分别以带 `trigger` 与不带 `trigger` 挂载 `StandardDialog`
- **THEN** 带 trigger 时触发器在场且点击后开窗呈现 title / content；不带 trigger 时无触发器节点，以 `open=true` 受控直接呈现

#### Scenario: 提交回调收 close 且回调内显式关窗

- **WHEN** 带 `onSubmit` 打开对话框并点击「提交」，回调内暂不调 `close`，随后调用 `close()`
- **THEN** `onSubmit` 恰被调用一次且入参为函数；未调 `close` 前对话框保持打开，调用 `close()` 后内容退场且 `onOpenChange` 收到 `false`

#### Scenario: 无 onSubmit 仅「关闭」

- **WHEN** 不带 `onSubmit` 打开对话框
- **THEN** footer 仅「关闭」按钮（无「提交」/「取消」），点击「关闭」关窗且 `onSubmit` 零调用

#### Scenario: 取消关窗不触发提交

- **WHEN** 带 `onSubmit` 打开对话框并点击「取消」
- **THEN** 对话框关闭且 `onSubmit` 零调用

#### Scenario: busy 在飞面收敛

- **WHEN** 以 `busy=true` 打开对话框并点击提交 / 取消 / 按 Esc
- **THEN** footer 双按钮禁用且 X 关闭入口缺席，点击与 Esc 均不关窗、`onSubmit` 零调用（`busy` 复位后既有开合语义恢复）

### Requirement: StandardDrawer 标准抽屉契约

`StandardDrawer` SHALL 以 `title` / `content` 呈现抽屉主体（`swipeDirection="right"` 右侧滑出），footer SHALL 恒为「关闭」（DrawerClose）单按钮；`trigger` 可选语义 SHALL 与 `StandardDialog` 同式（undefined 不渲染触发器，开合由 `open` / `onOpenChange` 受控承载）；`containerClassName` SHALL 透传至 `DrawerContent` 的 `className`，其余未识别 props SHALL 同步透传内容容器；开合态 SHALL 经 `useOpen` 归一。

#### Scenario: trigger 开合与关闭

- **WHEN** 带 `trigger` 挂载 `StandardDrawer` 并点击触发器，再点击「关闭」
- **THEN** 点击触发器开窗呈现 title / content（`onOpenChange` 收到 `true`），点击「关闭」关窗（`onOpenChange` 收到 `false`）

#### Scenario: containerClassName 透传

- **WHEN** 以 `containerClassName="custom-x"` 挂载并打开抽屉
- **THEN** 抽屉内容容器携 `custom-x` 类名（类名为被检属性），title / footer 结构不变

#### Scenario: 无 trigger 受控开合

- **WHEN** 不带 `trigger` 以 `open=true` 受控挂载 `StandardDrawer`，再经外部置 `open=false`
- **THEN** 无触发器节点；`open=true` 时 title / content 在场，置 `false` 后退场，`onOpenChange` 随开合回报

### Requirement: StandardSelect 标准选择器契约

`StandardSelect<T extends string | number>` SHALL 以泛型值语义承载单选：`value: T | null`（null 呈 `placeholder` 占位，缺省「请选择」）；`items`（`{ value: string | number; label: string }[]`）逐项渲染 `SelectItem`；选中 SHALL 经 `onChange(value: T | null)` 回调选中值。`SelectValue` SHALL 透出 `data-testid`（入参 `data-testid`）与 `data-value={value}`（value 为 null 时该属性缺席），`id` / `className` 等未识别 props SHALL 透传 `SelectValue`；`disabled` SHALL 透传底层 `Select`。测试断言 SHALL 以 role / 可及名 / 文本 / data-* 挂钩承载。

#### Scenario: 选项渲染与选择回调

- **WHEN** 以 items 清单挂载并打开选择器、选中一项
- **THEN** 弹层逐项呈现各 item 的 label；选中后 `onChange` 收到该项 `value`（与入参同值同型）

#### Scenario: 值透出与 placeholder 双态

- **WHEN** 分别以 `value=null` 与 `value=<某项>` 挂载
- **THEN** null 时触发器呈占位文本（自定义 `placeholder` 优先、缺省「请选择」）且 `data-value` 属性缺席；非 null 时触发器呈该项 label 且 `data-value` = 选中值

#### Scenario: disabled 透传

- **WHEN** 以 `disabled=true` 挂载并尝试打开选择器
- **THEN** 底层 Select 处于禁用态，弹层不打开且 `onChange` 零调用

### Requirement: StandardCombobox 标准组合框契约

`StandardCombobox` SHALL 提供「可选可填」的单值输入控件，落在 `packages/desktop/src/components/standard/combobox.tsx`，底座 SHALL 为 `packages/desktop/src/components/ui/combobox.tsx`（`@base-ui/react/combobox` 的原语层包装），与 `StandardSelect` / `StandardDialog` 同层同风格：

- **取值语义**：`value: string`；`onChange: (value: string) => void`。输入框**任意键入** SHALL 逐键回调输入原文（受控），MUST NOT 因取值不在 `items` 中而拦截或回退——「建议」与「约束」在本组件内必须分开。
- **建议清单**：`items: string[]` SHALL 逐项渲染为可选条目；选中条目 SHALL 把该原文写入输入框并回调该值。`items` 为空数组时 SHALL 退化为**纯输入框**形态（不渲染建议弹层、不报错、不占位提示建议）——这是「目录取数失败即无建议」的降级落点。
- **留空语义**：清空输入 SHALL 以 `onChange('')` 回调（**空串 = 留空**，与 store 侧「`efforts` 空串 = 留空 = 不发」同型）；MUST NOT 用 `null` 承载留空（`null` 在 `StandardSelect` 表「未选择」，两控件的空态语义 MUST NOT 混用）。
- **值透出**：`data-testid` 与 `data-value={value}` SHALL 落在输入框元素上（`value` 为当前输入原文，`''` 时 `data-value` 呈空串而非缺席——留空本身是合法状态）；`id` / `className` / `placeholder` SHALL 透传输入框；`placeholder` 缺省「可输入或选择」。
- **禁用**：`disabled` SHALL 同时禁用输入框与建议弹层（不可键入、不可展开、`onChange` 零调用）。
- **弹层开合**：建议弹层的开合条件（聚焦 / 输入触发）由底座决定，本层 MUST NOT 另持一份开关状态；测试断言 SHALL 以 role / 文本 / `data-testid` 承载，弹层开合 SHALL 以异步收敛断言承载（`findByRole('listbox')` / `waitFor`），MUST NOT 以样式类名为查询条件。

#### Scenario: 自由输入与值透出

- **WHEN** 以 `items = ["deepseek-reasoner", "deepseek-chat"]` 挂载并逐字符键入 `my-custom-model`（不在清单内）
- **THEN** `onChange` 依次收到键入原文、最终为 `my-custom-model`（零拦截零回退）；输入框 `data-value` 等于当前原文，`data-testid` 落在输入框上

#### Scenario: 选中条目回填

- **WHEN** 展开建议清单并选中 `deepseek-reasoner`
- **THEN** 输入框呈该原文且 `onChange` 收到 `deepseek-reasoner`；再次展开时清单项与 `items` 逐项一致

#### Scenario: 清空即留空

- **WHEN** 输入框原有值 `low`，用户清空输入
- **THEN** `onChange` 收到空串（`data-value` 为空串），组件不报错、不自动回退到某项建议

#### Scenario: 空清单退化为纯输入框

- **WHEN** 以 `items = []` 挂载并聚焦 / 键入
- **THEN** 无建议弹层渲染（`listbox` 不在文档中），输入与回调照常工作

#### Scenario: disabled 全量禁用

- **WHEN** 以 `disabled=true` 挂载并尝试键入、聚焦展开建议
- **THEN** 输入框禁用、弹层不展开、`onChange` 零调用

### Requirement: standard 组件单元测试纪律

`packages/desktop/src/components/standard/` SHALL 以 colocated 单元测试直接锁定本层契约（`dailog.test.tsx` / `drawer.test.tsx` / `select.test.tsx` / `pagination.test.tsx` / `combobox.test.tsx` / `hooks/use-open.test.ts` 与源文件同目录落位），MUST NOT 仅依赖消费方测试间接覆盖。测试 SHALL 覆盖各契约分支（useOpen 受控 / 非受控 / 回调缺省；StandardDialog trigger 双态 / footer 双态 / 显式关窗；StandardDrawer trigger 双态 / 透传 / 受控开合；StandardSelect 值双态 / 选择回调 / disabled；StandardCombobox 自由输入 / 选中条目回填 / 清空即留空 / 空清单退化 / disabled；StandardPagination 页码渲染 / 翻页回调 / 越界与 disabled 边界 / 摘要行双态）。查询挂钩 SHALL 为 role / 可及名 / 文本 / `data-testid`（及语义 data-* 属性），MUST NOT 以样式类名作为查询条件（类名仅可作透传断言的被检属性）；base-ui 弹层开合 SHALL 以异步收敛断言（如 `findByRole('listbox')` / `waitFor`）承载。本层零进程边界，测试 MUST NOT mock 被测组件或 `src/components/ui/**` 底座；产品源码（六个被测文件）MUST NOT 因测试可测性改动。

#### Scenario: colocated 测试直达契约分支

- **WHEN** 检索 `packages/desktop/src/components/standard/` 目录测试文件
- **THEN** 六个测试文件在场（dailog / drawer / select / pagination / combobox / hooks/use-open 各一），受控与非受控开合、trigger 有无、footer 双态、value null 与非 null 分支、组合框的自由输入 / 选中条目 / 清空 / 空清单 / disabled 分支均有直接断言

#### Scenario: 无样式类名查询挂钩

- **WHEN** 检索该目录 `*.test.tsx` / `*.test.ts` 中的 `querySelector` / `getElementsByClassName` 与类名查询
- **THEN** 零类名查询挂钩（role / 可及名 / 文本 / data-testid 承载；类名仅出现在对已定位元素的属性断言中）

#### Scenario: 弹层异步收敛且产品源码零改动

- **WHEN** 运行该目录测试（`vp test`，含 `--sequence.shuffle`）并审查本变更 diff
- **THEN** 测试全绿且无重试依赖（Select / Combobox 弹层以 `findByRole('listbox')` 收敛、Dialog / Drawer 关窗以 `waitFor` 收敛）；`dailog.tsx` / `drawer.tsx` / `select.tsx` / `pagination.tsx` / `hooks/use-open.ts` 五个既有被测文件零改动（新增文件只有 `combobox.tsx` 与 `combobox.test.tsx`）

## Module Contract

### Function: `packages/desktop/src/components/standard/hooks/use-open.ts`

| 函数 | 签名 | 描述 |
|------|------|------|
| `useOpen` | `(outerOpen?: boolean, onOuterOpenChange?: (value: boolean) => void) => [boolean, (value: boolean) => void]` | 受控 / 非受控开合归一：非受控初始 `outerOpen ?? false`；`outerOpen` 变化同步内部态（undefined / 同值不干预）；变更函数先落内部态再回调 `onOuterOpenChange?.(value)`，回调缺省安全 |

### Component: `packages/desktop/src/components/standard/dailog.tsx`

| 组件 | Props | 描述 |
|------|-------|------|
| `StandardDialog` | `title: string`；`content: React.JSX.Element`；`trigger?: React.JSX.Element`；`onSubmit?: (close: () => void) => void`；`open?: boolean`；`onOpenChange?: (open: boolean) => void`；`busy?: boolean` | trigger 可选（`trigger !== undefined` 才渲染 `DialogTrigger`，`render={trigger}` 透传）；footer 双态（onSubmit 为函数 →「取消」+「提交」，否则「关闭」）；「提交」→ `onSubmit(close)` 显式关窗（点击本身不关窗）；开合经 `useOpen`；`busy` 在飞态：footer 禁用、X 缺席、取消 / 遮罩 / Esc 关闭请求不生效 |

### Component: `packages/desktop/src/components/standard/drawer.tsx`

| 组件 | Props | 描述 |
|------|-------|------|
| `StandardDrawer` | `title: string`；`content: React.JSX.Element`；`containerClassName?: string`；`trigger?: React.JSX.Element`；`open?: boolean`；`onOpenChange?: (open: boolean) => void` | 右侧滑出（`swipeDirection="right"`）；trigger 可选同 Dialog 式；footer 恒「关闭」单按钮；`containerClassName` 与未识别 props 透传 `DrawerContent`；开合经 `useOpen` |

### Component: `packages/desktop/src/components/standard/select.tsx`

| 组件 | Props | 描述 |
|------|-------|------|
| `StandardSelect<T extends string \| number>` | `value: T \| null`；`onChange: (value: T \| null) => void`；`items: { value: string \| number; label: string }[]`；`placeholder?: string`（缺省「请选择」）；`disabled?: boolean`；`data-testid?` / `id?` / `className?` | items 逐项渲染 `SelectItem`；选中经 `onChange` 收值；`SelectValue` 透出 `data-testid` 与 `data-value={value}`（null 缺席），`id` / `className` 等透传 `SelectValue`；`disabled` 透传底层 `Select` |

### Component: `packages/desktop/src/components/standard/pagination.tsx`

| 组件 | Props | 描述 |
|------|-------|------|
| `StandardPagination` | `page: number`（1 起）；`totalPages: number`（≥1，调用方由 total 推导）；`total?: number`（在场才呈摘要行）；`onPageChange: (page: number) => void`；`disabled?: boolean`；`data-testid?` / `className?` | 通用分页器：「上一页」/ 页码按钮 /「下一页」，当前页 `aria-current="page"`；`total` 在场时中间插摘要「第 {page} / {totalPages} 页（共 {total} 条）」，缺省不呈；页数 >7 时窗口缩为 `1 … p±1 … N`（省略号以 `PaginationEllipsis` 承载）；零取数零状态，页界与计数全由调用方推导传入 |

### Component: `packages/desktop/src/components/standard/progress-overlay.tsx`

| 组件 | Props | 描述 |
|------|-------|------|
| `ProgressOverlay` | `label: string`；`description?: string`；`steps?: readonly string[]` | 经 portal 挂 body 的桌面级阻塞进度层：固定满屏遮罩 + 子任务进度清单（`steps` 非空时逐项呈现，按到达序，末项 `data-status="active"` 呈进行中、其余 `done` 呈已完成；`steps` 为空时呈等待指示 `progress-overlay-pending`）；在场期间 `#root` 置 inert（覆盖层自身在 `#root` 外）收敛全桌面键盘 / 指针面，卸载还原；缺省说明为中立提示，场景文案经 `description` 传入；完成 / 失败后由调用方卸载 |

### Component: `packages/desktop/src/components/standard/` 测试面

| 文件 | 职责 | 关键契约 |
|------|------|----------|
| `dailog.test.tsx` | StandardDialog 契约单测 | trigger 双态 / footer 双态 / `onSubmit(close)` 显式关窗 / 取消与关闭零 onSubmit / `busy` 在飞面（双按钮禁用、X 缺席、点击与 Esc 不关窗、缺省复位）；role + 文本挂钩 |
| `drawer.test.tsx` | StandardDrawer 契约单测 | trigger 开合 / 恒「关闭」footer / `containerClassName` 透传（类名作被检属性）/ 受控 `open` / `onOpenChange` |
| `select.test.tsx` | StandardSelect 契约单测 | 选项渲染 / 选择回调 / `data-value` 与 placeholder 双态 / disabled 禁开；`findByRole('listbox')` 异步收敛 |
| `combobox.test.tsx` | StandardCombobox 契约单测 | 任意键入逐键回调（零拦截）/ 选中条目回填 / 清空回调空串 / `items` 空退化纯输入框（无 `listbox`）/ disabled 全量禁用 / `data-testid` 与 `data-value` 落输入框；`findByRole('listbox')` 异步收敛 |
| `pagination.test.tsx` | StandardPagination 契约单测 | 上一页 / 页码 / 下一页渲染与回调携目标页；`aria-current` 当前页；首页 / 末页越界回调不发；`disabled` 全量拦点击；`total` 在场呈摘要行、缺席不呈；`totalPages=1` 仍渲染；页多时窗口缩为 `1 … p±1 … N` |
| `progress-overlay.test.tsx` | ProgressOverlay 契约单测 | portal 挂 body / 文案与中立缺省说明 / 等待指示在场 / `#root` inert 置位与卸载还原 / description 可覆写 / `steps` 逐项呈现与末项进行中 |
| `hooks/use-open.test.ts` | useOpen 契约单测 | 非受控初始态 / 开合回调 / 受控 prop 同步 / 回调缺省安全（`renderHook` 承载） |

### Component: `packages/desktop/src/components/standard/combobox.tsx`（新）

| 项 | Props | 描述 |
|------|------|----------|
| `StandardCombobox` | `value: string`；`onChange: (value: string) => void`；`items: string[]`；`placeholder?: string`（缺省「可输入或选择」）；`disabled?: boolean`；`data-testid?` / `id?` / `className?` | 「可选可填」单值控件：任意键入逐键回调原文（建议不构成约束）；选中条目把原文写入并回调；清空回调空串（**空串 = 留空**，不用 `null`）；`items` 空 ⇒ 退化纯输入框；`data-testid` / `data-value` 落输入框，`id` / `className` / `placeholder` 透传；`disabled` 同时禁输入与弹层；弹层开合由底座管理，本层零第二份开关状态 |

### Component: `packages/desktop/src/components/ui/combobox.tsx`（新）

| 项 | 形态 | 描述 |
|------|------|----------|
| 原语层包装 | `@base-ui/react/combobox`（`Root` / `Trigger` / `Input` / `Popup` / `Item` 等）薄包装 | 与 `ui/select.tsx` 同层同风格：只组装原语与样式，承载零业务语义（无建议来源、无留空策略）；供标准层 `StandardCombobox` 单独消费，产品视图 MUST NOT 直引本文件 |
