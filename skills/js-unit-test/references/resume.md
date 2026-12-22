# 续跑与中断恢复

本 skill 不维护状态文件。所有进度判据来自磁盘，新会话再次调用时从阶段 0 重新进入，据下表自动推进到未完成的阶段。

| 产物 | 存在时的行为 |
|---|---|
| `openspec/test-profile.md` | 跳过阶段 0 的扫描，只做「过期判定」（见 `project-detection.md`） |
| `design.md` | 询问覆盖或沿用（见 `design-template.md` 的「已存在时」） |
| `test-design.md` | 询问覆盖或沿用；新写或改动后须过阶段 3 出口的用户确认（见 `test-design-template.md` 的「确认出口」） |
| 某节的测试文件 | 阶段 4 跳过该节（判定见下） |
| 突变配置 | 阶段 6 跳过生成，直接告知用户用既有配置 |

## 阶段 4 的续跑判定

一次拿到全部章节的落点状态（推荐）：

```
Bash: node <skill>/scripts/test-design-status.mjs --root <项目根> --change <name> --json
```

输出 `sections[]`：每项有 `left`、`files[]`（`path` / `exists` / `nonEmpty`）。判定规则：

```
该节右侧所有文件都「存在且非空」→ 跳过该节，直接下一节
任一文件不存在或为空 → 该节待生成（已存在的多文件只补缺的，不重写已有）
右侧文件列表为空 → 章节标题不精确，先按 test-design-template.md 修正标题
```

不依赖脚本时的等价判定：按 `### <左侧> -> <测试文件>` 逐节读 `test-design.md`，右侧以 ` / ` 切分，逐个检查文件存在且非空。

一批完成后不要回读已完成的章节，只保留在磁盘上。

## 粒度核对

`--verify` 可在续跑前顺手核对 `test-design.md` 的粒度：

```
Bash: node <skill>/scripts/test-design-status.mjs --root <项目根> --change <name> --verify --json
```

| 违规规则 | 含义 | 处置 |
|---|---|---|
| `internal-file-section` | 入口已声明模块内的非入口文件被立了文件级章节 | 回阶段 3 合并进模块级章节并登记 `## 间接覆盖` |
| `duplicate-module-section` | 同一模块出现多个章节 | 回阶段 3 合并为一节 |
| `module-without-entry` | 入口未声明 / 无入口的模块出了模块级章节 | 回阶段 3 改为文件级章节 |
| `module-test-location` | 模块级章节右侧首项不是入口同级测试文件 | 回阶段 3 修正落点 |
| `unknown-module` | 章节左侧既不是源文件路径，也不在模块模型里 | 检查模块 FQN 拼写，或改为文件级 |
| `not-a-test-file` | 右侧路径不是测试文件命名 | 回阶段 3 修正右侧 |

## 覆盖率回补中的续跑

阶段 5c 回补到阶段 2/3/4 时，已生成的测试文件仍按上表逐节跳过——只补缺失或需要改的节，不重写全部。
