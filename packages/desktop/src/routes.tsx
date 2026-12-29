import { Navigate, Route, Routes } from 'react-router';

import { AgentDebugView } from './views/agent';
import { AgentsView } from './views/agents';
import { ArchitectureView } from './views/architecture';
import { ChangeDetailView, ChangeListView } from './views/changes';
import { ConfigView } from './views/config';
import { DbInspectorView } from './views/db';
import { ExploreDetailView, ExploreLayout, ExploreListView } from './views/explores';
import { InfoView } from './views/info';
import { SettingsView } from './views/settings';

/** 壳态路由表：/ 与未知路径 replace 重定向 /changes，顶层页面与 change / explore 选中均由 URL 承载
 * （change 选中段 = change id——一切寻址以 id 为准，名恒展示面）；/architecture 的根取壳态当前根，
 * URL 不携根段（观察根 = 当前工作根）；/settings 是 user 维度全局配置页，不传 root */
export function AppRoutes({ root }: { root: string }) {
  return (
    <Routes>
      <Route path="/" element={<Navigate replace to="/changes" />} />
      <Route path="/changes" element={<ChangeListView root={root} />} />
      <Route path="/changes/:id" element={<ChangeDetailView root={root} />} />
      <Route path="/info" element={<InfoView root={root} />} />
      <Route path="/config" element={<ConfigView root={root} />} />
      <Route path="/architecture" element={<ArchitectureView root={root} />} />
      <Route path="/settings" element={<SettingsView />} />
      <Route path="/agents" element={<AgentsView root={root} />} />
      <Route path="/agent" element={<AgentDebugView root={root} />} />
      <Route path="/explores" element={<ExploreLayout root={root} />}>
        <Route index element={<ExploreListView root={root} />} />
        <Route path=":name" element={<ExploreDetailView root={root} />} />
      </Route>
      <Route path="/db" element={<DbInspectorView root={root} />} />
      <Route path="*" element={<Navigate replace to="/changes" />} />
    </Routes>
  );
}
