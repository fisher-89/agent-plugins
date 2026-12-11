import { open } from '@tauri-apps/plugin-dialog';
import { useCallback } from 'react';
import { HashRouter } from 'react-router';

import { AppSidebar } from '@/components/app-sidebar';
import { NotificationBell } from '@/components/notification-bell';
import { Button } from '@/components/ui/button';
import { ScrollArea } from '@/components/ui/scroll-area';
import { Separator } from '@/components/ui/separator';
import { SidebarProvider, SidebarTrigger } from '@/components/ui/sidebar';
import { Toaster } from '@/components/ui/sonner';
import {
  useAppEnvironment,
  type AppEnvironment,
  type BuildMode,
} from '@/hooks/use-app-environment';
import { useUpdater, type UpdateState } from '@/hooks/use-updater';
import { useWorkspaces } from '@/hooks/use-workspaces';
import { WelcomeView } from '@/views/welcome-view';

import { AppRoutes } from './routes';

/**
 * 顶栏更新指示：当前版本号 + 更新入口。prod 无可用更新时呈「检查更新」手动
 * 入口；有新版本 →「更新到 vX」→ 下载进度 → 验签完成转「正在安装…」终态
 * （Windows 上 NSIS 安装器接管重启，其后无回调）；失败 →「重试更新」。
 * dev 构建不渲染检查 / 更新入口（不得检查生产 release）。
 */
function UpdateIndicator({ state, mode }: { state: UpdateState; mode: BuildMode | null }) {
  const canCheck = mode === 'prod';
  return (
    <>
      {state.currentVersion !== null && (
        <span className="text-xs text-muted-foreground">v{state.currentVersion}</span>
      )}
      {state.status === 'checking' ? (
        <span className="text-xs text-muted-foreground">检查中…</span>
      ) : state.status === 'installing' ? (
        <span className="text-xs text-muted-foreground">正在安装…</span>
      ) : state.status === 'downloading' ? (
        <span className="text-xs text-muted-foreground">下载中 {state.progress ?? 0}%</span>
      ) : state.status === 'error' ? (
        <Button onClick={state.start}>重试更新</Button>
      ) : state.available !== null ? (
        <Button onClick={state.start}>更新到 v{state.available.version}</Button>
      ) : (
        canCheck && (
          <>
            {state.status === 'up-to-date' && (
              <span className="text-xs text-muted-foreground">已是最新版本</span>
            )}
            <Button onClick={state.check}>检查更新</Button>
          </>
        )
      )}
    </>
  );
}

/**
 * 壳态顶栏：侧栏开关 + 应用名（dev 构建带 `DEV` 徽标）+ 更新指示 + 通知铃铛。
 * 徽标解决「两个 app 同跑，我看的是哪个库」——`title` 携数据根，悬停即见；prod
 * 构建与环境未就绪（`null`）不渲染。版本号不加 `-dev` 后缀（不动版本语义，免污染
 * tag 与 updater 比较）。铃铛随壳态挂载（欢迎态由本件的调用方不渲染保证）：
 * `root` / `onSelect` 直通收件箱的跨工作区跳转。
 */
function ShellHeader({
  environment,
  root,
  onSelect,
  update,
}: {
  environment: AppEnvironment | null;
  root: string;
  onSelect: (root: string) => void;
  update: UpdateState;
}): React.JSX.Element {
  return (
    <header className="flex flex-wrap items-center gap-3 border-b border-border bg-card px-4 py-2.5">
      <SidebarTrigger />
      <Separator className="mr-2 data-[orientation=vertical]:h-4" orientation="vertical" />
      <strong>Dev Team</strong>
      {environment?.mode === 'dev' && (
        <span
          className="rounded border border-amber-500/50 px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-amber-400"
          data-testid="dev-badge"
          title={environment.dataRoot}
        >
          DEV
        </span>
      )}
      <span className="flex-1" />
      <NotificationBell onSelect={onSelect} root={root} />
      <UpdateIndicator mode={environment?.mode ?? null} state={update} />
    </header>
  );
}

export default function App() {
  const workspaceState = useWorkspaces();
  // 构建模式单源（IPC `app_environment`）：未就绪 / 失败为 null → 不判定更新、
  // 无徽标，不阻塞其余取数。
  const environment = useAppEnvironment();
  const update = useUpdater(environment?.mode ?? null);

  // 对话框添加流经 useWorkspaces().add 入库；成功即以返回记录的 canonical
  // root 为当前根（清单为默认序，新记录未必居首）
  const pickAndAdd = useCallback(async () => {
    let selected: unknown;
    try {
      selected = await open({ directory: true, multiple: false });
    } catch {
      return; // 对话框调用失败：保持现状，不中断应用
    }
    if (typeof selected !== 'string') return; // 取消选择则保持现状
    const record = await workspaceState.add(selected);
    if (record === null) return; // 入库失败：toast 已呈现，不打开
  }, [workspaceState]);

  return (
    <>
      {workspaceState.root === null ? (
        <WelcomeView state={workspaceState} onAdd={pickAndAdd} />
      ) : (
        // 路由更新必须为同步优先级：流式 agent 的 useSyncExternalStore 更新会持续抢占
        // transition lane，默认 startTransition 会让切页被饿死数十秒（见性能 trace）
        <HashRouter useTransitions={false}>
          <SidebarProvider>
            <AppSidebar
              currentRoot={workspaceState.root}
              onAdd={pickAndAdd}
              onOpen={workspaceState.select}
              onRemove={workspaceState.remove}
              workspaces={workspaceState.workspaces}
            />
            <main className="flex-1 min-w-0 max-h-screen flex flex-col">
              <ShellHeader
                environment={environment}
                onSelect={workspaceState.select}
                root={workspaceState.root}
                update={update}
              />
              <ScrollArea className="mx-auto flex min-h-0 w-full flex-1 flex-col px-4 py-4">
                <AppRoutes root={workspaceState.root} />
              </ScrollArea>
            </main>
          </SidebarProvider>
        </HashRouter>
      )}
      <Toaster />
    </>
  );
}
