# Backend.Core.Orchestration.Finish

## 定位与功能

`finish_step` 工具协议的**单点**：工具名、两形态的描述与参数 schema、校验入口，以及收口载荷
（`FinishPayload`）的线形态。纯函数——零 IO、零运行时状态。

## 环境背景

引擎侧挂载与执行；本模块不认识 verdict / 动作语义——它只回答「这一步要收什么形状」。决策动作
与评估清单的实质校验入口在 `Protocol`（`validate_decision` / `validate_checklist`），本模块只
做形态分发。评估清单的 ID 集权威来自本轮 prompt 文本（由 prompt 现场解析派生），换 prompt 变
体、加 ID 自动跟随。

## 模块内共识

- **对照轴的两形态**：evaluator 清单形态 / decision 两动作形态——描述、参数与校验都随型而变。
- **收口载荷的外部 tag 线形态**：`{"evaluator": {...}}` / `{"decision": {...}}`；它同时是
  `SystemNotice{finish_step}` 的 payload 线形态（转录提取 `Transcript` 反序列化它）。
- **模型提交的 verdict 字段完全忽略**（不读不校验）——verdict 由 checklist 推导，prompt 里不
  要求模型自填。
- **与 `Ask` 三函数同名**（`description` / `parameters` / `validate`）——crate 根以 `finish_*`
  别名并列再导出（同名消歧）；本模块面保留原名。

## 特殊场景

- 描述两形态均 <500 字。
- `items` 为空即拒绝；`report` 超上限即拒绝（与报告字符上限同源）。
