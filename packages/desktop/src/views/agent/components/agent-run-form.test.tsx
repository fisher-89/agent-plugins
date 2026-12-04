import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vite-plus/test';

import type { AgentInstanceRecord } from '../../../types/dto';
import { AgentRunForm } from './agent-run-form';

// AgentRunForm 为纯回调组件（onStart 以 vi.fn() 注入），无进程边界，不需要 Mock。
// AgentStartInput 形状由 onStart 入参类型承载（'./agent-run-form' 同源导出）。

type AgentStartInput = Parameters<React.ComponentProps<typeof AgentRunForm>['onStart']>[0];

/** agent 实例 fixture（serde camelCase 线格式；默认选择不在记录上） */
function agentInstance(
  id: number,
  name: string,
  engine: AgentInstanceRecord['engine'],
): AgentInstanceRecord {
  return { id, name, engine, providerId: null };
}

function mount(
  disabled = false,
  agents: AgentInstanceRecord[] = [],
  defaultAgentId: number | null = null,
) {
  const onStart = vi.fn();
  render(
    <AgentRunForm
      agents={agents}
      defaultAgentId={defaultAgentId}
      disabled={disabled}
      onStart={onStart}
    />,
  );
  return { onStart };
}

function typePrompt(value: string) {
  fireEvent.change(screen.getByTestId('agent-prompt'), { target: { value } });
}

function startButton(): HTMLButtonElement {
  return screen.getByTestId('agent-start');
}

/** StandardSelect（base-ui Select）读值：testid 落在 SelectValue span
 * （`data-value` 承载选中值），trigger 为其外层 button（role=combobox）。 */
function selectValue(testId: string): HTMLElement {
  return screen.getByTestId(testId);
}

function selectTrigger(testId: string): HTMLElement {
  const trigger = selectValue(testId).closest('button');
  if (!trigger) throw new Error(`${testId} 不在 trigger button 内`);
  return trigger;
}

/** 打开选择器（幂等：已开则不重复 mousedown——重复 mousedown 会 toggle 关闭）：
 * base-ui Select 以 mousedown 打开、开启动作为 frame 异步执行，以 listbox
 * 出现收敛最终态。 */
async function openSelect(testId: string): Promise<void> {
  if (screen.queryByRole('listbox')) return;
  fireEvent.mouseDown(selectTrigger(testId));
  await screen.findByRole('listbox');
}

/** 打开选择器并点选指定 label 项：pointerDown 先行满足 base-ui 鼠标选择守卫
 * （allowMouseSelectionRef），click 提交选中。option 查询收敛在 listbox 内。 */
async function pickOption(testId: string, label: string): Promise<void> {
  await openSelect(testId);
  const option = within(screen.getByRole('listbox')).getByRole('option', { name: label });
  fireEvent.pointerDown(option);
  fireEvent.click(option);
}

/** 选择器内可见选项 label 清单（弹层已开；顺序即渲染序）。 */
function optionLabels(): string[] {
  return within(screen.getByRole('listbox'))
    .getAllByRole('option')
    .map((option) => option.textContent ?? '');
}

describe('AgentRunForm：参数面默认值与 prompt 必填（AC-5）', () => {
  it('初始 permission-mode=bypassPermissions（默认档断言）', async () => {
    mount();

    expect(selectValue('agent-permission-mode').getAttribute('data-value')).toBe(
      'bypassPermissions',
    );
    // bare 认证前提提示初始不在场
    expect(screen.queryByTestId('bare-auth-note')).toBeNull();

    // 默认档即列表首项（bypassPermissions / acceptEdits / default）
    await openSelect('agent-permission-mode');
    expect(optionLabels()).toEqual(['bypassPermissions', 'acceptEdits', 'default']);
  });

  it('prompt 为空串时启动按钮禁用；输入任意非空后启用', () => {
    mount();

    expect(startButton().disabled).toBe(true);
    // 纯空白仍视为空
    typePrompt('   ');
    expect(startButton().disabled).toBe(true);

    typePrompt('你好');
    expect(startButton().disabled).toBe(false);
  });
});

describe('AgentRunForm：onStart 回调与档位切换', () => {
  it('填写后点击启动 → onStart 以 { prompt, permissionMode, agent } 恰调用一次（空清单 agent=null 缺省）', () => {
    const { onStart } = mount();

    typePrompt('帮我跑一轮');
    fireEvent.click(startButton());

    expect(onStart).toHaveBeenCalledTimes(1);
    expect(onStart).toHaveBeenCalledWith({
      prompt: '帮我跑一轮',
      permissionMode: 'bypassPermissions',
      agent: null,
    } satisfies AgentStartInput);
  });

  it('permission-mode 三档下拉含 default / acceptEdits / bypassPermissions 且均可选回填', async () => {
    mount();

    await openSelect('agent-permission-mode');
    const labels = optionLabels();
    expect(labels).toEqual(['bypassPermissions', 'acceptEdits', 'default']);

    for (const label of labels) {
      await pickOption('agent-permission-mode', label);
      expect(selectValue('agent-permission-mode').getAttribute('data-value')).toBe(label);
    }
  });
});

describe('AgentRunForm：agent 选择器（调试页 agent 选择，默认选中默认 agent）', () => {
  it('空清单：trigger 呈缺省占位（请选择）、data-value 缺席、弹层无 option（发起走后端缺省解析）', async () => {
    mount();

    expect(selectValue('agent-select').getAttribute('data-value')).toBeNull();
    expect(selectValue('agent-select').textContent).toBe('请选择');

    await openSelect('agent-select');
    expect(within(screen.getByRole('listbox')).queryAllByRole('option')).toHaveLength(0);
  });

  it('清单含当前工作区默认：初始即选中默认 agent（defaultAgentId，trigger 呈其 label）', async () => {
    mount(false, [agentInstance(3, 'cli-a', 'cli'), agentInstance(7, 'sdk-b', 'sdk')], 7);

    expect(selectValue('agent-select').getAttribute('data-value')).toBe('7');
    expect(selectValue('agent-select').textContent).toBe('sdk-b（sdk）');

    await openSelect('agent-select');
    const options = within(screen.getByRole('listbox')).getAllByRole('option');
    expect(options.map((option) => option.textContent)).toEqual(['cli-a（cli）', 'sdk-b（sdk）']);
  });

  it('切至显式 agent 后启动 → onStart 以 { prompt, permissionMode, agent: 3 } 恰调用一次', async () => {
    const { onStart } = mount(
      false,
      [agentInstance(3, 'cli-a', 'cli'), agentInstance(7, 'sdk-b', 'sdk')],
      7,
    );

    await pickOption('agent-select', 'cli-a（cli）');
    expect(selectValue('agent-select').getAttribute('data-value')).toBe('3');
    typePrompt('显式 agent 调试轮');
    fireEvent.click(startButton());

    expect(onStart).toHaveBeenCalledTimes(1);
    expect(onStart).toHaveBeenCalledWith({
      prompt: '显式 agent 调试轮',
      permissionMode: 'bypassPermissions',
      agent: 3,
    } satisfies AgentStartInput);
  });

  it('不显式选择直接发起 → onStart 携带当前工作区默认 agent（7）', () => {
    const { onStart } = mount(false, [agentInstance(7, 'sdk-b', 'sdk')], 7);

    typePrompt('清单外 agent 轮');
    fireEvent.click(startButton());
    expect(onStart).toHaveBeenCalledWith({
      prompt: '清单外 agent 轮',
      permissionMode: 'bypassPermissions',
      agent: 7,
    } satisfies AgentStartInput);
  });

  it('悬空默认 id（不在清单内）→ 不自动选中，发起携 null 交后端报错引导重设', () => {
    const { onStart } = mount(false, [agentInstance(3, 'cli-a', 'cli')], 999);

    expect(selectValue('agent-select').getAttribute('data-value')).toBeNull();
    typePrompt('悬空默认轮');
    fireEvent.click(startButton());
    expect(onStart).toHaveBeenCalledWith({
      prompt: '悬空默认轮',
      permissionMode: 'bypassPermissions',
      agent: null,
    } satisfies AgentStartInput);
  });
});

describe('AgentRunForm：禁用与输入保真（边界）', () => {
  it('disabled=true 时启动入口禁用且点击不触发 onStart', () => {
    const { onStart } = mount(true);

    typePrompt('你好');
    expect(startButton().disabled).toBe(true);
    fireEvent.click(startButton());

    expect(onStart).not.toHaveBeenCalled();
  });

  it('prompt 含换行 / emoji / 超长（>1000 字符）时 onStart 原样上抛', () => {
    const { onStart } = mount();
    const longPrompt = `多行 🎉\n"quoted" ${'长'.repeat(1000)}`;

    typePrompt(longPrompt);
    fireEvent.click(startButton());

    expect(onStart).toHaveBeenCalledWith({
      prompt: longPrompt,
      permissionMode: 'bypassPermissions',
      agent: null,
    } satisfies AgentStartInput);
  });

  it('无 cwd 输入、无 model 选择（AC-6 缺席断言，D9：cwd 由 invoke 隐含传 root）', () => {
    mount();

    expect(screen.queryByLabelText(/cwd/i)).toBeNull();
    expect(screen.queryByLabelText(/model/i)).toBeNull();
    expect(screen.queryByTestId('agent-cwd')).toBeNull();
    expect(screen.queryByTestId('agent-model')).toBeNull();
  });
});
