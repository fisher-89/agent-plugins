import { Channel } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useCallback, useEffect, useRef, useState } from 'react';

import { ipc } from '../../../lib/ipc';
import type {
  DeviceAuthEvent,
  NotificationChannelRecord,
} from '../../../types/generated/bindings';

/** 渠道配置草稿（保存前只在本页态；接收人只由授权成功回填，不提供手输入口） */
export interface ChannelDraft {
  enabled: boolean;
  receiverId: string;
  receiverName: string | null;
}

export interface NotificationChannelState {
  loading: boolean;
  loadError: string | null;
  credentialsBuiltin: boolean;
  draft: ChannelDraft | null;
  actionError: string | null;
  actionNotice: string | null;
  authorizing: boolean;
  authPrompt: DeviceAuthEvent | null;
  setEnabled: (enabled: boolean) => void;
  save: () => Promise<void>;
  test: () => Promise<void>;
  authorize: () => Promise<void>;
}

const SAVE_NOTICE = '渠道配置已保存';
const TEST_NOTICE = '测试消息已发送：请在 WPS 协作中查看';
const AUTHORIZE_NOTICE = '授权成功：已回填接收人，保存后生效';

function draftOf(channel: NotificationChannelRecord): ChannelDraft {
  return {
    enabled: channel.enabled,
    receiverId: channel.receiverId,
    receiverName: channel.receiverName,
  };
}

/**
 * 打开授权验证链接（设置页是前端第二个登记调用点；打开失败静默吞掉——不打断呈现、
 * 不改用其他打开通道）。本文件是 `openUrl` 的唯一调用处。
 */
export function openVerifyLink(url: string): void {
  void openUrl(url).catch(() => {});
}

/** 取数：挂载 invoke("notification_channel_get") 一次（不带 workspace root） */
function useChannelConfig(): {
  loading: boolean;
  loadError: string | null;
  credentialsBuiltin: boolean;
  draft: ChannelDraft | null;
  setDraft: React.Dispatch<React.SetStateAction<ChannelDraft | null>>;
} {
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [credentialsBuiltin, setCredentialsBuiltin] = useState(false);
  const [draft, setDraft] = useState<ChannelDraft | null>(null);
  useEffect(() => {
    let alive = true;
    ipc.notificationChannelGet().then(
      (view) => {
        if (!alive) return;
        setDraft(draftOf(view.channel));
        setCredentialsBuiltin(view.credentialsBuiltin);
        setLoading(false);
      },
      (reason: unknown) => {
        if (!alive) return;
        setLoadError(String(reason));
        setLoading(false);
      },
    );
    return () => {
      alive = false;
    };
  }, []);
  return { loading, loadError, credentialsBuiltin, draft, setDraft };
}

/** 动作反馈面：失败一律 inline 置 error（零 toast），成功置 notice */
function useActionFeedback(): {
  actionError: string | null;
  actionNotice: string | null;
  begin: () => void;
  fail: (reason: unknown) => void;
  succeed: (notice: string) => void;
} {
  const [actionError, setActionError] = useState<string | null>(null);
  const [actionNotice, setActionNotice] = useState<string | null>(null);
  const begin = useCallback(() => {
    setActionError(null);
    setActionNotice(null);
  }, []);
  const fail = useCallback((reason: unknown) => {
    setActionError(String(reason));
  }, []);
  const succeed = useCallback((notice: string) => {
    setActionNotice(notice);
  }, []);
  return { actionError, actionNotice, begin, fail, succeed };
}

/** 保存动作：入参取当前草稿三字段；在飞期间不重复发起 */
function useChannelSave(
  draft: ChannelDraft | null,
  setDraft: React.Dispatch<React.SetStateAction<ChannelDraft | null>>,
  begin: () => void,
  fail: (reason: unknown) => void,
  succeed: (notice: string) => void,
): () => Promise<void> {
  const inFlight = useRef(false);
  return useCallback(async (): Promise<void> => {
    if (draft === null || inFlight.current) return;
    inFlight.current = true;
    begin();
    try {
      const record = await ipc.notificationChannelSave(
        draft.enabled,
        draft.receiverId,
        draft.receiverName,
      );
      setDraft(draftOf(record));
      succeed(SAVE_NOTICE);
    } catch (reason: unknown) {
      fail(reason);
    } finally {
      inFlight.current = false;
    }
  }, [draft, setDraft, begin, fail, succeed]);
}

/** 测试发送动作：不要求 enabled = true；在飞期间不重复发起 */
function useChannelTest(
  begin: () => void,
  fail: (reason: unknown) => void,
  succeed: (notice: string) => void,
): () => Promise<void> {
  const inFlight = useRef(false);
  return useCallback(async (): Promise<void> => {
    if (inFlight.current) return;
    inFlight.current = true;
    begin();
    try {
      await ipc.notificationChannelTest();
      succeed(TEST_NOTICE);
    } catch (reason: unknown) {
      fail(reason);
    } finally {
      inFlight.current = false;
    }
  }, [begin, fail, succeed]);
}

/** 设备码授权动作：`Channel<DeviceAuthEvent>` 构造唯一处；成功后回填接收人（不写库） */
function useChannelAuthorize(
  setDraft: React.Dispatch<React.SetStateAction<ChannelDraft | null>>,
  begin: () => void,
  fail: (reason: unknown) => void,
  succeed: (notice: string) => void,
): {
  authorizing: boolean;
  authPrompt: DeviceAuthEvent | null;
  authorize: () => Promise<void>;
} {
  const [authorizing, setAuthorizing] = useState(false);
  const [authPrompt, setAuthPrompt] = useState<DeviceAuthEvent | null>(null);
  const authorize = useCallback(async (): Promise<void> => {
    if (authorizing) return;
    setAuthorizing(true);
    begin();
    setAuthPrompt(null);
    const channel = new Channel<DeviceAuthEvent>();
    channel.onmessage = (event) => {
      setAuthPrompt(event);
      openVerifyLink(event.verificationUriComplete);
    };
    try {
      const receiver = await ipc.notificationChannelAuthorize(channel);
      setDraft((previous) =>
        previous === null
          ? previous
          : {
              ...previous,
              receiverId: receiver.receiverId,
              receiverName: receiver.receiverName,
            },
      );
      succeed(AUTHORIZE_NOTICE);
    } catch (reason: unknown) {
      fail(reason);
    } finally {
      setAuthorizing(false);
    }
  }, [authorizing, setDraft, begin, fail, succeed]);
  return { authorizing, authPrompt, authorize };
}

/**
 * 通知渠道取数与动作收口 hook：挂载取数一次（不带 workspace root——渠道配置是
 * user 维度全局库记录）；动作失败一律置 inline `actionError`（零 toast；后端已把
 * 已知失败映射成指引串，前端不解析错误码）。无定时轮询：取数挂载一次，动作后按
 * 返回刷新。
 */
export function useNotificationChannel(): NotificationChannelState {
  const config = useChannelConfig();
  const { actionError, actionNotice, begin, fail, succeed } = useActionFeedback();
  const save = useChannelSave(config.draft, config.setDraft, begin, fail, succeed);
  const test = useChannelTest(begin, fail, succeed);
  const { authorizing, authPrompt, authorize } = useChannelAuthorize(
    config.setDraft,
    begin,
    fail,
    succeed,
  );
  const setEnabled = useCallback(
    (enabled: boolean) => {
      config.setDraft((previous) => (previous === null ? previous : { ...previous, enabled }));
    },
    [config.setDraft],
  );
  return {
    loading: config.loading,
    loadError: config.loadError,
    credentialsBuiltin: config.credentialsBuiltin,
    draft: config.draft,
    actionError,
    actionNotice,
    authorizing,
    authPrompt,
    setEnabled,
    save,
    test,
    authorize,
  };
}
