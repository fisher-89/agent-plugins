import { useMemo, useState } from 'react';

import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui';
import type { ArchiApiFinding, ArchiDriftReport, ArchiGraph } from '@/types/generated/bindings';

import { type CanvasMode } from '../model-info';
import { ArchitectureNode } from './architecture-node';
import { TreeColumn, type TreeMode } from './tree-column';

/** 缺省聚焦：首个顶层元素，无顶层则首个元素。 */
function defaultFocus(graph: ArchiGraph): string | null {
  const root = graph.elements.find((element) => !element.fqn.includes('.'));
  return root?.fqn ?? graph.elements[0]?.fqn ?? null;
}

/** 聚焦元素：显式覆盖仍在图内即用之，否则回落缺省聚焦。 */
function focusOf(graph: ArchiGraph, override: string | null): string | null {
  if (override !== null && graph.elements.some((element) => element.fqn === override)) {
    return override;
  }
  return defaultFocus(graph);
}

export function ArchitectureDashboard({
  graph,
  root,
  mode,
  driftError,
  report,
  apiFindings,
  exemptKinds,
}: {
  graph: ArchiGraph;
  root: string | null;
  mode: CanvasMode;
  driftError: string | null;
  /** 漂移报告（边标记的生产源；取数失败时为 null） */
  report: ArchiDriftReport | null;
  apiFindings: ArchiApiFinding[];
  /** 豁免 `kind` 清单索引（键 = `from->to`；取自漂移报告的 `suppressed[]`，零新 invoke） */
  exemptKinds: Map<string, string[]>;
}): React.JSX.Element {
  const [focusOverride, setFocusOverride] = useState<string | null>(null);
  const [treeMode, setTreeMode] = useState<TreeMode>('element');
  const focus = useMemo(() => focusOf(graph, focusOverride), [graph, focusOverride]);
  const focused =
    focus === null ? null : (graph.elements.find((element) => element.fqn === focus) ?? null);
  return (
    <ResizablePanelGroup className="flex h-full min-h-0 gap-2">
      <ResizablePanel defaultSize={300} minSize={200}>
        <TreeColumn
          root={root}
          canvasMode={mode}
          mode={treeMode}
          onModeChange={setTreeMode}
          elements={graph.elements}
          focused={focus}
          onFocus={setFocusOverride}
          findings={apiFindings}
        />
      </ResizablePanel>
      <ResizableHandle />
      <ArchitectureNode
        focus={focus}
        setFocusOverride={setFocusOverride}
        driftError={driftError}
        report={report}
        inspector={{
          root,
          focused,
          findings: apiFindings,
          exemptKinds,
        }}
      />
    </ResizablePanelGroup>
  );
}
