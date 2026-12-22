# 测试文件编写约定

## 命名规范

### 文件级（无模块 / 降级模块）

测试文件与源文件**同目录**（colocated），按扩展名决定名字：

| 源文件 | 测试文件 |
|---|---|
| `foo.ts` | `foo.test.ts` |
| `foo.tsx` | `foo.test.tsx` |
| `foo.js` | `foo.test.js` |
| `foo.jsx` | `foo.test.jsx` |
| `foo.mts` | `foo.test.mts` |
| `foo.cts` | `foo.test.cts` |

若源文件是 `index.ts` / `index.tsx`，测试文件命名沿用目录语义：放在同目录的 `index.test.ts`。

### 模块级（入口已声明）

测试文件由入口路径派生，与入口同级、同主干：

| 入口 | 测试文件 |
|---|---|
| `src/index.ts` | `src/index.test.ts` |
| `src/app.tsx` | `src/app.test.tsx` |
| `src/foo/bar.ts` | `src/foo/bar.test.ts` |
| `crates/x/src/lib.rs` | `crates/x/src/lib_test.rs` |

- 模块级测试文件只 import 入口公开面，不直接 import 模块内文件
- 模块级章节右侧首个路径即本测试文件；额外随动的既有测试文件由设计列出

**不要**把测试文件放到 `__tests__/` 或 `tests/` 目录——除非项目已有测试全部这么组织（此时跟随既有约定，并在阶段 7 简报中说明）。

## 导入风格

**跟随项目既有测试文件的导入来源**，先读一个同目录 / 同入口的已有测试文件确认：

- vite-plus 项目常用 `import { describe, it, expect, vi } from 'vite-plus/test'`；同时支持 `vitest` 风格（`vp test` 即 vitest）
- vitest 项目：`import { describe, it, expect, vi } from 'vitest'`
- 别名（如 `@/`）：与项目 tsconfig / vite 配置一致，优先沿用既有测试的别名写法

## 框架语法

### vite-plus / vitest

```ts
import { describe, it, expect, vi } from 'vite-plus/test'; // 或 'vitest'，跟随项目

describe('模块名', () => {
  it('应在输入为空时返回默认值', () => {
    expect(fn('')).toBe('default');
  });
});
```

- vite-plus 用与 vitest 相同的语法（`vp test` 即 vitest）
- 环境为 jsdom 时可直接操作 DOM

### jest

```ts
import { describe, it, expect, jest } from '@jest/globals';

describe('模块名', () => {
  it('应在输入为空时返回默认值', () => {
    expect(fn('')).toBe('default');
  });
});
```

项目若未配置 `injectGlobals: false`，全局变量可用；但**优先显式导入**，避免与 ESM 配置冲突。

### bun

```ts
import { describe, test, expect } from 'bun:test';
```

bun 用 `test()` 而非 `it()`。

## React 组件与 hook

```tsx
import { describe, it, expect } from 'vite-plus/test'; // 跟随项目
import { render, screen } from '@testing-library/react';
import { Button } from './button';

describe('Button', () => {
  it('应在被点击时触发回调', () => {
    let clicked = false;
    render(<Button onClick={() => { clicked = true; }}>提交</Button>);
    screen.getByText('提交').click();
    expect(clicked).toBe(true);
  });
});
```

- 文件用 `.test.tsx`
- 优先 `@testing-library/react`，避免直接操作内部实现
- 查询用 `screen.getByRole` / `getByText`，或组件既有的 `data-testid` / `data-*` 挂钩；避免 `container.querySelector` 与样式类名查询
- hook 测试用 `renderHook` + `act`；受控 / 非受控、可选回调缺省等状态组合逐档覆盖
- **异步断言不要紧跟 `findBy`**：`findBy` 只保证节点出现，后续 effect 副作用须用 `waitFor` 包住断言，否则负载下偶发 0 次
- 组件 / hook 的异步行为用 `waitFor` / `findBy`，不用固定 `setTimeout` 等待
- 共享的 `render` / `rerender` 封装时注意：`useCallback(..., [])` 闭包会捕获首个回调实例，rerender 传参需保持同一实例

## fixture 与测试数据

- 每个测试文件自带最小的 fixture 构造器（`makeX(overrides)` 或 `record(...)`），用 `Partial<T>` + 展开覆盖字段
- fixture 只填被测路径必需的字段，其余用默认值；不要复制大段真实数据
- 有状态的替身（如按命令名分发的 mock）在 `beforeEach` 里重置库存 / 状态

## 代码要求

| 要求 | 原因 |
|---|---|
| 与源文件同目录或与模块入口同级，按上面的命名规范 | colocated 便于定位与续跑比对 |
| 不引入新依赖 | 用项目已有的框架与断言库；补测试不改动依赖树 |
| 静态 `import`，不用 `import()` | 动态导入破坏静态分析与 mock 提升 |
| 不加 `skip` / `only` / TODO 占位 | 生成的测试应立即可执行 |
| 描述用中文 | 与项目既有测试风格一致，人工可读 |
| 标识符、路径、命令保持英文 | — |
| 用项目已有的断言风格 | 不混用 `assert` 与 `expect` |
| mock 用完即还原 | 见 `mock-rules.md` |
| 不为测试新增生产 export | 只测公开面；仅测试可见的导出会被死代码检查判为无用 |
| 测试代码满足项目 lint 约束 | 如函数长度上限、无 `any`、无非空断言（若项目对测试文件放宽则跟随） |

## 断言选择

| 场景 | 推荐 |
|---|---|
| 值相等 | `toBe`（原始值）/ `toEqual`（对象数组） |
| 误差 | `toBeCloseTo` |
| 异常 | `toThrow` / `rejects.toThrow` |
| DOM 存在 | `toBeInTheDocument` 或 `toBe(true)` / `not.toBeNull()`，与项目既有断言一致 |
| 调用次数 | `toHaveBeenCalledTimes` |
| 类型面 | 编译期断言（如 `expectTypeOf`），与项目既有用法一致 |

避免对实现细节断言（私有变量、内部调用顺序），优先断言**可观察的行为与返回**。

