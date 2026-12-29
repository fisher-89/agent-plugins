// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';

import { PreflightSection } from './preflight-section';

describe('PreflightSection：可折叠前置准备 7 条', () => {
  it('原生 details 在场且默认折叠，展开后含 7 条前置准备文案', () => {
    render(<PreflightSection />);

    const details = screen.getByTestId('settings-channel-preflight');
    expect(details.tagName).toBe('DETAILS');
    expect(details.hasAttribute('open')).toBe(false);

    const summary = details.querySelector('summary');
    if (summary === null) throw new Error('前置准备 details 缺 summary');
    expect(summary.textContent).toContain('前置准备');

    fireEvent.click(summary);
    details.setAttribute('open', '');

    const items = details.querySelectorAll('li');
    expect(items).toHaveLength(7);
    const text = details.textContent ?? '';
    for (const phrase of [
      '应用凭证',
      '权限申请',
      '版本发布审批',
      '可用范围',
      '企业套餐权益',
      'IP 白名单',
      '接口签名未开启才可用',
    ]) {
      expect(text).toContain(phrase);
    }
  });
});
