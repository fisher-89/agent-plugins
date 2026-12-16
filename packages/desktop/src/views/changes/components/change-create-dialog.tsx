import { type DialogTriggerProps, type UseRenderRenderProp } from '@base-ui/react';
import { Channel } from '@tauri-apps/api/core';
import { useCallback, useState } from 'react';

import { StandardDialog } from '@/components/standard/dailog';
import { ProgressOverlay } from '@/components/standard/progress-overlay';
import { Field, FieldGroup, FieldLabel, FieldDescription } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';

import { ipc } from '../../../lib/ipc';
import { notify } from '../../../lib/notify';
import { type CreateProgressEvent } from '../../../types/generated/bindings';

export interface ChangeCreateDialogProps {
  trigger: UseRenderRenderProp<DialogTriggerProps>;
  /** 当前 workspace root（建档入参） */
  root: string;
  /** 成功创建后回调（父层 refresh 清单并按铸出 id 导航进详情——`CreateOutcome.id`） */
  onCreated: (id: string) => void;
}

/** 本地同口径 kebab-case 校验（与写面同一正则字面量，spec 权威） */
const KEBAB_CASE_PATTERN = /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/;

/** 名称长度上限（与写面同宽） */
const MAX_NAME_LENGTH = 128;

/** 创建情景的进度说明（overlay 缺省为中立提示，场景文案由此传入） */
const CREATE_PROGRESS_DESCRIPTION = '创建 worktree 与安装依赖可能需要较长时间，请稍候';

/** Windows 保留设备名（与写面 foundation::windows_name 同口径；桌面目标
 * Windows，按可移植性无条件拦截——worktree 目录无法以这些名字创建） */
const WINDOWS_RESERVED_DEVICE_NAMES = new Set([
  'con',
  'prn',
  'aux',
  'nul',
  'conin$',
  'conout$',
  'com1',
  'com2',
  'com3',
  'com4',
  'com5',
  'com6',
  'com7',
  'com8',
  'com9',
  'lpt0',
  'lpt1',
  'lpt2',
  'lpt3',
  'lpt4',
  'lpt5',
  'lpt6',
  'lpt7',
  'lpt8',
  'lpt9',
]);

/** 名称是否命中 Windows 保留设备名（任意路径段；`.`/`:` 前词干；大小写不敏感） */
function isReservedName(name: string): boolean {
  return name.split(/[\\/]/).some((segment) => {
    const [stem = ''] = segment.split(/[.:]/);
    return WINDOWS_RESERVED_DEVICE_NAMES.has(stem.trimEnd().toLowerCase());
  });
}

/** 名称合法 + goal 非空白才放行提交（校验对象与提交值同为 trim 后串，
 * 本地放行 ⇒ 写面必过） */
function canSubmit(name: string, goal: string): boolean {
  const trimmedName = name.trim();
  const trimmedGoal = goal.trim();
  return (
    KEBAB_CASE_PATTERN.test(trimmedName) &&
    trimmedName.length <= MAX_NAME_LENGTH &&
    !isReservedName(trimmedName) &&
    trimmedGoal.length > 0
  );
}

/** 名称输入行：kebab-case 提示标签 + 单行输入 */
function NameField({
  value,
  onChange,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}): React.JSX.Element {
  return (
    <Field>
      <FieldLabel htmlFor="change-create-name-input">变更名</FieldLabel>
      <FieldDescription>
        kebab-case：小写字母 / 数字，以 `-` 连接，最长 128 字符；Windows 保留设备名（nul/con/com1
        等）不可用
      </FieldDescription>
      <Input
        id="change-create-name-input"
        data-testid="change-create-name"
        placeholder="例如 fix-login-retry"
        autoComplete="false"
        required
        disabled={disabled}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
    </Field>
  );
}

/** goal 输入行：必填提示标签 + 多行输入 */
function GoalField({
  value,
  onChange,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}): React.JSX.Element {
  return (
    <Field>
      <FieldLabel htmlFor="change-create-goal-input">最初目标</FieldLabel>
      <FieldDescription>写入 explore.md，作为提案阶段的探索上下文</FieldDescription>
      <Textarea
        id="change-create-goal-input"
        data-testid="change-create-goal"
        rows={4}
        disabled={disabled}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder="描述这次变更要解决的问题与预期结果"
        required
      />
    </Field>
  );
}

/** 工作流类型默认值（新建路径缺省 requirement；合法值权威仍在后端
 * `phase_table`，前端仅两字面选项） */
const DEFAULT_WORKFLOW_TYPE = 'requirement';

/** 类型选择行：普通 select（两字面选项，不抽共享组件） */
function WorkflowTypeField({
  value,
  onChange,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}): React.JSX.Element {
  return (
    <Field>
      <FieldLabel htmlFor="change-create-workflow-type">工作流类型</FieldLabel>
      <FieldDescription>
        requirement：完整需求流程；test-only：补测试 / 生成测试用例
      </FieldDescription>
      <select
        id="change-create-workflow-type"
        className="h-9 rounded-md border border-border bg-transparent px-2 text-sm disabled:pointer-events-none disabled:opacity-50"
        data-testid="change-create-workflow-type"
        disabled={disabled}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        <option value="requirement">requirement</option>
        <option value="test-only">test-only</option>
      </select>
    </Field>
  );
}

type CreateFormData = {
  name: string;
  goal: string;
  workflowType: string;
};

function CreateForm({
  data,
  onChange,
  error,
  busy,
}: {
  data: CreateFormData;
  onChange: (data: CreateFormData) => void;
  error: string | null;
  busy: boolean;
}): React.JSX.Element {
  const setProp = <T extends keyof CreateFormData>(key: T) => {
    return (value: CreateFormData[T]) => onChange({ ...data, [key]: value });
  };

  return (
    <FieldGroup>
      <NameField disabled={busy} onChange={setProp('name')} value={data.name} />
      <GoalField disabled={busy} onChange={setProp('goal')} value={data.goal} />
      <WorkflowTypeField
        disabled={busy}
        onChange={setProp('workflowType')}
        value={data.workflowType}
      />
      {error !== null && (
        <div
          className="mb-2 break-all rounded-md bg-fail-bg px-2 py-1.5 text-xs text-fail"
          data-testid="change-create-error"
        >
          {error}
        </div>
      )}
    </FieldGroup>
  );
}

export function ChangeCreateDialog({
  trigger,
  root,
  onCreated,
}: ChangeCreateDialogProps): React.JSX.Element {
  const [formData, setFormData] = useState<CreateFormData>({
    name: '',
    goal: '',
    workflowType: DEFAULT_WORKFLOW_TYPE,
  });
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [steps, setSteps] = useState<string[]>([]);

  const onSubmit = useCallback(
    (close: () => void) => {
      if (submitting) return;
      const { name, goal, workflowType } = formData;
      if (!canSubmit(name, goal)) {
        setError('校验不通过');
        return;
      }
      const trimmedName = name.trim();
      const trimmedGoal = goal.trim();
      setError(null);
      setSubmitting(true);
      setSteps([]);
      const channel = new Channel<CreateProgressEvent>();
      channel.onmessage = (event) => {
        setSteps((prev) => [...prev, event.step]);
      };
      ipc
        .createChange(channel, root, trimmedName, trimmedGoal, workflowType)
        .then((result) => {
          // 弹窗成功即关窗：警告（脏仓 / 依赖引导）是用户唯一可见的收口提示面
          if (result.warnings.length > 0) {
            notify('warning', `已创建变更「${trimmedName}」`, result.warnings.join('\n'));
          }
          onCreated(result.id);
          setFormData({ name: '', goal: '', workflowType: DEFAULT_WORKFLOW_TYPE });
          setSteps([]);
          setSubmitting(false);
          close();
        })
        .catch((err: unknown) => {
          setSteps([]);
          setSubmitting(false);
          setError(String(err));
        });
    },
    [formData, onCreated, root, submitting],
  );
  return (
    <>
      <StandardDialog
        title="新建变更"
        trigger={trigger}
        busy={submitting}
        content={
          <CreateForm busy={submitting} data={formData} onChange={setFormData} error={error} />
        }
        onSubmit={onSubmit}
      ></StandardDialog>
      {submitting && (
        <ProgressOverlay
          description={CREATE_PROGRESS_DESCRIPTION}
          label={`正在创建变更「${formData.name.trim()}」…`}
          steps={steps}
        />
      )}
    </>
  );
}
