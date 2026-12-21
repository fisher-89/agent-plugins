# Backend.Core.Orchestration.Transcript

## 定位与功能

转录提取：从 agent 事件序列里取「末条 assistant 文本 / 失败成因 / 收口载荷」。全部是纯函数
——零 IO、零状态；调用方 MUST NOT 自己扫事件。

## 环境背景

输入是会话落库的事件词表（`Backend.Core.Agent`）；本模块不依赖端口、不认识步骤与路由。收口载
荷的线形态定义在 `Finish`（`FinishPayload`），本模块只按「末条」口径把它从转录里取出。

## 模块内共识

- **收口载荷取「末条」而非「最后一条能解析的」**：末条 SystemNotice 不可反序列化时必须判
  「无载荷」——回退到前条会把一次失败的收口伪装成成功。
- **失败成因的判据顺序**：api_error 记因优先，失败 TurnDone subtype 兜底；都没有则返回
  「无」（通用文案由调用方回落）。
- **末条 assistant 文本**：只取末条 assistant 消息的文本块拼接，trim 后为空即不取。

## 特殊场景

- 无 assistant 消息 / 空白文本 / 空转录 ⇒ 返回「无」（不是空串）。
