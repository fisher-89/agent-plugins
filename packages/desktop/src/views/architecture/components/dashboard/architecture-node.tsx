import '@xyflow/react/dist/style.css';
import { useMemo } from 'react';

import { FileViewerBlock, type FileViewerProps } from '@/components/file/file-viewer';
import {
  Alert,
  AlertDescription,
  AlertTitle,
  Card,
  CardContent,
  CardHeader,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  ItemGroup,
  ResizablePanel,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from '@/components/ui';
import type {
  ArchiApiFinding,
  ArchiDriftReport,
  ArchiDriftSuppressedEntry,
  ArchiElement,
  ArchiGraph,
  ArchiModulePage,
  ArchiRelation,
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

/**
 * 契约段（检查异常，位于右栏「警告」分段）：**本元素判据**（父级同一份 `apiFindings` 按
 * `element === fqn` 过滤后逐条列出 Alert，零命中时不渲染内容）。
 */
function ContractSection({
  element,
  findings,
}: {
  element: ArchiElement;
  findings: ArchiApiFinding[];
}): React.JSX.Element {
  const own = findings.filter((finding) => finding.element === element.fqn);
  return (
    <ItemGroup>
      {own.map((finding, index) => (
        <Alert variant="destructive" key={`${finding.kind}:${finding.target ?? ''}:${index}`}>
          <AlertTitle>
            {finding.kind}
            {finding.target === null ? '' : ` · ${finding.target}`}
          </AlertTitle>
          <AlertDescription>{finding.message}</AlertDescription>
        </Alert>
      ))}
    </ItemGroup>
  );
}

/**
 * 豁免段（屏蔽的异常，位于右栏「警告」分段；无豁免即不渲染内容）。
 *
 * 两种锚点形态都呈现：
 * - 成对锚点（关系边）：来自切片叶子边的 `exempt` 行，标题 `→ {to} 临时屏蔽（{kinds.join(' / ')}）`；
 *   `exemptKinds` 查不到该元素对时省去括号（`→ {to} 临时屏蔽`）。
 * - 单元素锚点（无 `from` / `to`，仅 `element`）：取自 `report.suppressed` 中 `element` 命中本元素
 *   的条目，同元素多条合并为一行，标题 `本元素 临时屏蔽（{kinds.join(' / ')}）`。
 * `reason` 均为裸文本——多条 suppressed 以 `\n` 拼接，原样落入 `AlertDescription`。
 */
function ExemptSection({
  element,
  relations,
  exemptKinds,
  suppressed,
}: {
  element: ArchiElement;
  relations: ArchiRelation[];
  exemptKinds: Map<string, string[]>;
  suppressed: ArchiDriftSuppressedEntry[];
}): React.JSX.Element | null {
  const exempt = relations.filter(
    (relation) =>
      relation.reason !== null && (relation.from === element.fqn || relation.to === element.fqn),
  );
  const elementEntries = suppressed.filter(
    (entry) => entry.element === element.fqn && entry.from === null && entry.to === null,
  );
  if (exempt.length === 0 && elementEntries.length === 0) return null;
  const elementKinds = [...new Set(elementEntries.map((entry) => entry.kind))];
  const elementBadge = elementKinds.length === 0 ? '' : `（${elementKinds.join(' / ')}）`;
  const elementReason = elementEntries.map((entry) => entry.reason).join('\n');
  return (
    <ItemGroup>
      {exempt.map((relation) => {
        const kinds = exemptKinds.get(`${relation.from}->${relation.to}`) ?? [];
        const badge = kinds.length === 0 ? '' : `（${kinds.join(' / ')}）`;
        return (
          <Alert variant="default" key={`${relation.from}->${relation.to}`}>
            <AlertTitle>
              → {relation.to} 临时屏蔽{badge}
            </AlertTitle>
            <AlertDescription>{relation.reason}</AlertDescription>
          </Alert>
        );
      })}
      {elementEntries.length > 0 && (
        <Alert variant="default" key={`element:${element.fqn}`}>
          <AlertTitle>本元素 临时屏蔽{elementBadge}</AlertTitle>
          <AlertDescription>{elementReason}</AlertDescription>
        </Alert>
      )}
    </ItemGroup>
  );
}

/** 警告分段内容：检查异常（本元素判据）+ 屏蔽的异常（成对 / 单元素锚点）。 */
function WarningsSection({
  element,
  findings,
  exemptKinds,
  relations,
  suppressed,
}: {
  element: ArchiElement;
  findings: ArchiApiFinding[];
  exemptKinds: Map<string, string[]>;
  relations: ArchiRelation[];
  suppressed: ArchiDriftSuppressedEntry[];
}): React.JSX.Element {
  return (
    <>
      <ContractSection element={element} findings={findings} />
      <ExemptSection
        element={element}
        exemptKinds={exemptKinds}
        relations={relations}
        suppressed={suppressed}
      />
    </>
  );
}

/** 文档分段页签：三条路径各自独立在盘事实——contractPath = 文档（.md）、
 * schemaPath = 接口（.schema.json，手写真相）、generatedPath = 生成物（.i.rs / .i.ts），
 * 只有一条在盘时只出那一条页签。 */
function docFilesOf(module: ArchiModuleState): FileViewerProps['files'] {
  const files: FileViewerProps['files'] = [];
  if (module.detail?.api?.contractPath) {
    files.push({ path: module.detail.api.contractPath, title: '文档' });
  }
  if (module.detail?.api?.schemaPath) {
    files.push({ path: module.detail.api.schemaPath, title: '接口契约' });
  }
  if (module.detail?.api?.generatedPath) {
    files.push({ path: module.detail.api.generatedPath, title: '接口代码' });
  }
  return files;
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
  findings,
  exemptKinds,
  relations,
  suppressed,
}: {
  focus: string;
  setFocusOverride: (focus: string) => void;
  driftError: string | null;
  root: string | null;
  focused: ArchiElement | null;
  module: ArchiModuleState;
  page: RelationGraphPage | null;
  markedSlice: ArchiGraph | null;
  findings: ArchiApiFinding[];
  exemptKinds: Map<string, string[]>;
  relations: ArchiRelation[];
  suppressed: ArchiDriftSuppressedEntry[];
}): React.JSX.Element {
  if (focused === null) {
    return (
      <div className="min-h-0 shrink-0 overflow-auto" data-testid="archi-drawer">
        <div className="text-[13px] text-muted-foreground">未选中元素</div>
      </div>
    );
  }
  return (
    <Tabs className="h-full">
      <TabsList variant="line" className="mb-2">
        <TabsTrigger value="doc">文档</TabsTrigger>
        <TabsTrigger value="api">公共面</TabsTrigger>
        <TabsTrigger value="relations">关系图</TabsTrigger>
        <TabsTrigger value="warnings">警告</TabsTrigger>
      </TabsList>
      <TabsContent value="doc">
        {root && <FileViewerBlock root={root} files={docFilesOf(module)} />}
      </TabsContent>
      <TabsContent value="api">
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
      <TabsContent value="warnings">
        <WarningsSection
          element={focused}
          exemptKinds={exemptKinds}
          findings={findings}
          relations={relations}
          suppressed={suppressed}
        />
      </TabsContent>
    </Tabs>
  );
}

/** 右栏（`Card` = 面板位 + 画布）：`CardHeader` 恒承载 `ModelInfo`，`CardContent` 是
 * 四分段视图（文档 / 公共面 / 关系图 / 警告）。 */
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
          <ModelInfo root={inspector.root} element={inspector.focused} />
        </CardHeader>
        <CardContent className="min-h-0 flex-1 rounded-md" data-testid="archi-canvas">
          <ArchitectureNodeViews
            focus={focus}
            setFocusOverride={props.setFocusOverride}
            driftError={props.driftError}
            root={inspector.root}
            focused={inspector.focused}
            findings={inspector.findings}
            exemptKinds={inspector.exemptKinds}
            relations={markedSlice?.relations ?? []}
            suppressed={report?.suppressed ?? []}
            module={module}
            page={page}
            markedSlice={markedSlice}
          />
        </CardContent>
      </Card>
    </ResizablePanel>
  );
}
