import { useMemo } from 'react';

import { useArchiDrift } from '../hooks/use-archi-drift';
import { useArchiGraph } from '../hooks/use-archi-graph';
import { ArchitectureDashboard } from './dashboard/architecture-dashboard';
import { type CanvasMode } from './model-info';
import { StructureErrorPanel } from './structure-error-panel';

export interface ArchitectureCanvasProps {
  /** 观察根（`null` = 壳态无根：不发起取数） */
  root: string | null;
  /** 能力差异：`full` 全量只读 / `incremental` 增量可改档 */
  mode: CanvasMode;
}

/** 空模型提示（结构性早退分支，画布零节点零边）。 */
function ModelEmptyNotice(): React.JSX.Element {
  return (
    <div className="text-[13px] text-muted-foreground" data-testid="archi-canvas-empty">
      模型为空：先在 change 的 dev-design 阶段生成骨架。
    </div>
  );
}

export function ArchitecturePanel({ root, mode }: ArchitectureCanvasProps): React.JSX.Element {
  const { graph, loading, error } = useArchiGraph(root);
  // 漂移取数：与图同一观察根（判定恒全仓、无模式轴——`mode` 只承载写入口门控）；
  // 报告原样下传（边标记由右栏的切片消费，本层不喂整图）
  const { report, error: driftError } = useArchiDrift(root);
  // 豁免 `kind` 清单索引（右栏「警告」分段的成对锚点豁免行（`ExemptSection`）呈现）：
  // 报告已取回、零新 invoke；单元素锚点条目无对应边跳过（「警告」分段另按 `element` 直接读
  // `report.suppressed` 呈「本元素 临时屏蔽」行），同元素对多条按报告出现序去重追加
  const exemptKinds = useMemo(() => {
    const kinds = new Map<string, string[]>();
    for (const entry of report?.suppressed ?? []) {
      if (entry.from === null || entry.to === null) continue;
      const key = `${entry.from}->${entry.to}`;
      const list = kinds.get(key) ?? [];
      if (!list.includes(entry.kind)) list.push(entry.kind);
      kinds.set(key, list);
    }
    return kinds;
  }, [report]);
  if (loading && graph === null) {
    return (
      <div className="text-[13px] text-muted-foreground" data-testid="archi-canvas-loading">
        解析中…
      </div>
    );
  }
  if (error !== null) {
    return (
      <div
        className="break-all rounded-md bg-fail-bg px-3 py-2 text-[13px] text-fail"
        data-testid="archi-canvas-error"
      >
        {error}
      </div>
    );
  }
  if (graph === null) {
    return (
      <div className="text-[13px] text-muted-foreground" data-testid="archi-canvas-empty">
        无工作区根：无法解析架构模型。
      </div>
    );
  }
  // 全或无停摆：任何结构错 ⇒ 只渲错误面板（零图数据、零降级样式）
  if (graph.diagnostics.length > 0) {
    return (
      <div data-testid="archi-canvas">
        <StructureErrorPanel diagnostics={graph.diagnostics} />
      </div>
    );
  }
  // 模型为空
  if (graph.elements.length === 0) {
    return <ModelEmptyNotice />;
  }
  return (
    <ArchitectureDashboard
      graph={graph}
      root={root}
      mode={mode}
      driftError={driftError}
      report={report}
      apiFindings={report?.apiFindings ?? []}
      exemptKinds={exemptKinds}
    />
  );
}
