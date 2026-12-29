/** 管理员侧前置准备（静态文案，无接口无测试挂钩） */
const PREFLIGHT_ITEMS = [
  '应用凭证：在 WPS 开放平台创建企业自建应用，把应用 ID 与应用密钥注入发版构建环境（凭证构建期内置，页面不填）。',
  '权限申请：为应用申请用户基础信息读取（kso.user_base.read）与协作消息发送（kso.chat_message.readwrite）权限。',
  '版本发布审批：应用版本需在开放平台提交并审批通过，新申请的权限才生效。',
  '可用范围：把需要接收通知的成员加入应用可用范围（否则发送会报接收人不在可用范围内）。',
  '企业套餐权益：确认 WPS 365 企业套餐权益包含协作消息能力（否则发送会报权益不足）。',
  'IP 白名单：企业若开启开放平台 IP 白名单，需要放通调用来源。',
  '接口签名未开启才可用：开放平台开启接口签名校验后，本渠道的请求会被拒绝。',
];

/** 可折叠「前置准备」：原生 `<details>`（默认折叠），不新增标准组件 */
export function PreflightSection(): React.JSX.Element {
  return (
    <details
      className="rounded-lg border border-border bg-card px-4 py-3.5"
      data-testid="settings-channel-preflight"
    >
      <summary className="cursor-pointer text-sm font-medium">前置准备</summary>
      <ol className="mt-3 flex list-decimal flex-col gap-1.5 pl-5 text-sm text-muted-foreground">
        {PREFLIGHT_ITEMS.map((item) => (
          <li key={item}>{item}</li>
        ))}
      </ol>
    </details>
  );
}
