import { getVersion } from '@tauri-apps/api/app';
import { Channel } from '@tauri-apps/api/core';
import { useCallback, useEffect, useRef, useState } from 'react';

import { ipc } from '../lib/ipc';
import { notify } from '../lib/notify';
import type { UpdateDownloadEvent, UpdateInfo } from '../types/generated/bindings';
import type { BuildMode } from './use-app-environment';

type UpdateStatus = 'idle' | 'checking' | 'downloading' | 'installing' | 'up-to-date' | 'error';

export interface UpdateState {
  currentVersion: string | null;
  available: UpdateInfo | null;
  status: UpdateStatus;
  progress: number | null;
  error: string | null;
  /** 主动检查更新（仅 prod；启动静默检查之外的唯一手动入口） */
  check: () => void;
  /** 下载并安装（先重查取新鲜 Update；失败保留 error 态供「重试更新」） */
  start: () => void;
}

/**
 * 应用更新收口 hook：check / download / install 全部经 Rust 三命令（`ipc`），
 * 不再使用 JS 插件的 check / downloadAndInstall——安装器拉起前的关库钩子只在
 * Rust `UpdaterBuilder::on_before_exit` 一侧可注入。
 *
 * 启动检查仅 `mode === 'prod'` 发起（dev 构建 / mode 未就绪一律不判定，MUST NOT
 * 回落成「照常检查」），失败静默。主动「检查更新」失败与「已是最新版本」经
 * `notify` 门面呈现；下载 / 安装失败保留 error 态 + 「重试更新」（恢复动作非纯
 * 呈现）。Windows 上安装器接管重启，本进程在安装前退出——installing 为终态。
 */
export function useUpdater(mode: BuildMode | null = null): UpdateState {
  const [currentVersion, setCurrentVersion] = useState<string | null>(null);
  const [available, setAvailable] = useState<UpdateInfo | null>(null);
  const [status, setStatus] = useState<UpdateStatus>('idle');
  const [progress, setProgress] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const busyRef = useRef(false);

  useStartupVersion(setCurrentVersion);

  const runCheck = useCallback(
    async (silent: boolean): Promise<void> => {
      if (mode !== 'prod' || busyRef.current) return;
      busyRef.current = true;
      setStatus('checking');
      setError(null);
      setProgress(null);
      try {
        const info = await ipc.updateCheck();
        setAvailable(info);
        const upToDate = !silent && info === null;
        setStatus(upToDate ? 'up-to-date' : 'idle');
        if (upToDate) notify('info', '已是最新版本');
      } catch (err: unknown) {
        setStatus('idle');
        if (!silent) notify('error', `检查更新失败：${String(err)}`);
      } finally {
        busyRef.current = false;
      }
    },
    [mode],
  );

  useEffect(() => {
    void runCheck(true);
  }, [runCheck]);

  const check = useCallback(() => {
    void runCheck(false);
  }, [runCheck]);

  const start = useCallback(() => {
    if (mode !== 'prod' || busyRef.current) return;
    busyRef.current = true;
    setStatus('downloading');
    setError(null);
    setProgress(null);
    void performUpdate({ setAvailable, setStatus, setProgress, setError }).finally(() => {
      busyRef.current = false;
    });
  }, [mode]);

  return { currentVersion, available, status, progress, error, check, start };
}

/** 当前版本号：挂载拉取一次（取失败即不显示，不报错，与模式无关）。 */
function useStartupVersion(setCurrentVersion: (version: string) => void): void {
  useEffect(() => {
    let cancelled = false;
    void getVersion()
      .then((version) => {
        if (!cancelled) setCurrentVersion(version);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [setCurrentVersion]);
}

type UpdateCallbacks = {
  setAvailable: (brief: UpdateInfo | null) => void;
  setStatus: (status: UpdateStatus) => void;
  setProgress: (percent: number | null) => void;
  setError: (message: string) => void;
};

/**
 * 用户触发的更新执行：重查取新鲜 Update → download（Channel 逐块进度）→
 * install。`finished` 在 Rust 侧验签通过后才发；命令 resolve 与事件投递顺序
 * 不保证，download 返回后统一置 installing。
 */
async function performUpdate(cb: UpdateCallbacks): Promise<void> {
  try {
    const info = await ipc.updateCheck();
    cb.setAvailable(info);
    if (info === null) {
      cb.setStatus('idle');
      notify('info', '已是最新版本');
      return;
    }

    const channel = new Channel<UpdateDownloadEvent>();
    let received = 0;
    let total: number | null = null;
    channel.onmessage = (event) => {
      if (event.event === 'started') {
        received = 0;
        total = event.contentLength;
        cb.setProgress(total === null ? null : 0);
      } else if (event.event === 'progress') {
        received += event.chunkLength;
        if (total !== null) cb.setProgress(Math.min(100, Math.floor((received / total) * 100)));
      } else {
        cb.setStatus('installing');
      }
    };

    await ipc.updateDownload(channel);
    cb.setStatus('installing');
    await ipc.updateInstall();
  } catch (err: unknown) {
    cb.setStatus('error');
    cb.setError(String(err));
  }
}
