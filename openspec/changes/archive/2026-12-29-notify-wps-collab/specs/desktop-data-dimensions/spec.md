## ADDED Requirements

### Requirement: 通知渠道配置归 user 维度

通知渠道配置（`NotificationChannelRecord`——外部 IM 渠道（WPS 协作）的启用开关与接收人，字段面见 desktop-notification-hub「通知渠道配置与命令面」）SHALL 归 **user 维度**：落全局库（与 `WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord` / `NotificationRecord` 同库），MUST NOT 落任何 workspace 库与 workspace repo。维度语义显式：渠道配置是用户级、跨工作区、不随当前根切换。记录 MUST NOT 携带任何凭证字段——应用凭证为构建期内置常量，不落库（见 desktop-notification-hub「应用凭证构建期内置与机密边界」）。

#### Scenario: 渠道配置归 user 维度

- **WHEN** 审查 `NotificationChannelRecord` 的落盘位置与消费方
- **THEN** 位于全局库（跨 workspace 用户级配置：切换当前根不丢、不随根重写），未落任何 workspace 库与 workspace repo；记录字段无凭证

#### Scenario: workspace 库零渠道配置

- **WHEN** 以 workspace 库 scope 查看模型清单
- **THEN** `NotificationChannelRecord` 不在其中；workspace 维度模型清单零变化

## Module Contract

| 模块（FQN） | 维度 | 关键契约 |
|---|---|---|
| `Backend.Infra.Store` | user | 全局库模型组补 `NotificationChannelRecord`（`native_model` 新 id = 21 / version = 1）；`MODEL_ENTRIES` 登记一行（user 维度）；`///` doc 派生表与字段说明；读写方法（get / upsert）；记录无凭证字段 |
