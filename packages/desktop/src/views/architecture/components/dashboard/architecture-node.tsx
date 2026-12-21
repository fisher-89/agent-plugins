import '@xyflow/react/dist/style.css';
import { useMemo } from 'react';

import { FileViewerBlock, type FileViewerProps } from '@/components/file/file-viewer';
import {
  Card,
  CardContent,
  CardHeader,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  ResizablePanel,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from '@/components/ui';
import type {
  ArchiApiFinding,
  ArchiDriftReport,
  ArchiElement,
  ArchiGraph,
  ArchiModulePage,
} from '@/types/generated/bindings';

import { useArchiModule, type ArchiModuleState } from '../../hooks/use-archi-module';
import { driftMarks } from '../../lib/drift-marks';
import { NodeRelationGraph } from '../graph/node-relation-graph';
import { type RelationGraphPage } from '../graph/use-relation-graph';
import { ModelInfo } from '../model-info';
import { ApiPanel } from './api-panel';

/** 右栏面板的入参（`CardHeader` 的元素信息面板装配面）。 */
interface InspectorInputs {
  root: string | null;
  focused: ArchiElement | null;
  findings: ArchiApiFinding[];
  exemptKinds: Map<string, string[]>;
}

interface ArchitectureNodeProps {
  focus: string | null;
  setFocusOverride: (focus: string) => void;
  driftError: string | null;
  report: ArchiDriftReport | null;
  inspector: InspectorInputs;
}

/** 页载荷三段齐聚才成页（缺一段即按「取数中」处理）。 */
function pageOf(module: ArchiModuleState): RelationGraphPage | null {
  if (module.detail === null || module.slice === null || module.rollup === null) return null;
  return { detail: module.detail, slice: module.slice, rollup: module.rollup };
}

/** 切片喂 `driftMarks`（与整图同形的空诊断壳；键同叶子 `(from, to)`）。 */
function markedSliceOf(
  slice: ArchiModulePage['slice'] | null,
  report: ArchiDriftReport | null,
): ArchiGraph | null {
  if (slice === null) return null;
  return driftMarks(report, {
    elements: slice.elements,
    relations: slice.relations,
    diagnostics: [],
  });
}

function ArchitectureNodeViews({
  focus,
  setFocusOverride,
  driftError,
  root,
  focused,
  module,
  page,
  markedSlice,
}: {
  focus: string;
  setFocusOverride: (focus: string) => void;
  driftError: string | null;
  root: string | null;
  focused: ArchiElement | null;
  module: ArchiModuleState;
  page: RelationGraphPage | null;
  markedSlice: ArchiGraph | null;
}): React.JSX.Element {
  const files: FileViewerProps['files'] = [];
  // 三条路径各自独立在盘事实：contractPath = 文档（.md）、schemaPath = 接口（.schema.json，
  // 手写真相）、generatedPath = 生成物（.i.rs / .i.ts）——只有一条在盘时只出那一条页签
  if (module.detail?.api?.contractPath) {
    files.push({ path: module.detail.api.contractPath, title: '文档' });
  }
  if (module.detail?.api?.schemaPath) {
    files.push({ path: module.detail.api.schemaPath, title: '接口契约' });
  }
  if (module.detail?.api?.generatedPath) {
    files.push({ path: module.detail.api.generatedPath, title: '接口代码' });
  }
  return (
    <Tabs className="h-full">
      <TabsList variant="line" className="mb-2">
        <TabsTrigger value="doc">文档</TabsTrigger>
        <TabsTrigger value="api">公共面</TabsTrigger>
        <TabsTrigger value="relations">关系图</TabsTrigger>
      </TabsList>
      <TabsContent value="doc">{root && <FileViewerBlock root={root} files={files} />}</TabsContent>
      <TabsContent value="api">
        {focused !== null && (
          <ApiPanel
            asset={module.detail?.assets.interface ?? null}
            error={module.error}
            fqn={focused.fqn}
            generatedPath={module.detail?.api.generatedPath ?? null}
            incoming={module.rollup?.incoming ?? []}
            key={focused.fqn}
            loading={module.loading}
            onFocus={setFocusOverride}
            root={root}
            schemaPath={module.detail?.api.schemaPath ?? null}
          />
        )}
      </TabsContent>
      <TabsContent value="relations">
        <NodeRelationGraph
          page={page}
          markedSlice={markedSlice}
          focus={focus}
          setFocusOverride={setFocusOverride}
          driftError={driftError}
        />
      </TabsContent>
    </Tabs>
  );
}

/** 右栏（`Card` = 面板位 + 画布）：`CardHeader` 恒承载 `ModelInfo`，`CardContent` 是
 * 三分段视图（文档 / 公共面 / 关系图）。 */
export function ArchitectureNode(props: ArchitectureNodeProps): React.JSX.Element {
  const { focus, report, inspector } = props;
  const module = useArchiModule(inspector.root, focus);
  const { detail, slice, rollup } = module;
  // 依赖按段列出：`module` 每渲染都是新对象，写成 `[module]` 会让力导布局每渲染重算
  const page = useMemo(
    () => pageOf({ detail, slice, rollup, loading: false, error: null }),
    [detail, slice, rollup],
  );
  const markedSlice = useMemo(() => markedSliceOf(slice, report), [slice, report]);
  if (focus === null) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>未选中任何元素</EmptyTitle>
          <EmptyDescription>在左侧点击选择任意元素</EmptyDescription>
        </EmptyHeader>
      </Empty>
    );
  }
  return (
    <ResizablePanel>
      <Card className="h-full flex flex-col">
        <CardHeader>
          <ModelInfo
            root={inspector.root}
            element={inspector.focused}
            relations={markedSlice?.relations ?? []}
            findings={inspector.findings}
            exemptKinds={inspector.exemptKinds}
          />
        </CardHeader>
        <CardContent className="min-h-0 flex-1 rounded-md" data-testid="archi-canvas">
          <ArchitectureNodeViews
            focus={focus}
            setFocusOverride={props.setFocusOverride}
            driftError={props.driftError}
            root={inspector.root}
            focused={inspector.focused}
            module={module}
            page={page}
            markedSlice={markedSlice}
          />
        </CardContent>
      </Card>
    </ResizablePanel>
  );
}
