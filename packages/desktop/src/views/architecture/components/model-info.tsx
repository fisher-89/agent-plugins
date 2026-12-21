import { FileViewerDrawer } from '@/components/file/file-viewer';
import {
  Alert,
  Badge,
  Button,
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from '@/components/ui';
import {
  type ApiStatus,
  type ArchiApiFinding,
  type ArchiElement,
  type ArchiRelation,
} from '@/types/generated/bindings';

import { useArchiModule } from '../hooks/use-archi-module';

export type CanvasMode = 'full' | 'incremental';

export interface ElementDrawerProps {
  /** 观察根（当前工作根；`null` 时取数不发起） */
  root: string | null;
  /** 当前聚焦元素 */
  element: ArchiElement | null;
  /** 切片叶子边（`exempt` 边的 reason 行数据源） */
  relations: ArchiRelation[];
  /** 契约判据（父级同一份漂移报告，零新 invoke） */
  findings: ArchiApiFinding[];
  /** 豁免 `kind` 清单索引（键 = `from->to`；取自漂移报告的 `suppressed[]`，零新 invoke） */
  exemptKinds: Map<string, string[]>;
}

/** 概览 */
function Overview({ element }: { element: ArchiElement }): React.JSX.Element {
  return (
    <FieldGroup>
      <FieldSet>
        <FieldLegend className="flex" data-testid="archi-drawer-fqn">
          {element.fqn}
        </FieldLegend>
        <FieldContent>{element.summary ?? ''}</FieldContent>
        <FieldDescription>
          kind <Badge variant="secondary">{element.kind}</Badge>
        </FieldDescription>
      </FieldSet>
      <Field>
        <FieldLabel>源码</FieldLabel>
        {element.path.length === 0 ? (
          <FieldDescription>（未配置）</FieldDescription>
        ) : (
          element.path.map((filePath) => <FieldContent>{filePath}</FieldContent>)
        )}
      </Field>
    </FieldGroup>
  );
}

/**
 * 契约段（概览与文档之间）：**本元素判据**（父级同一份 `apiFindings` 按 `element === fqn`
 * 过滤后逐条列出，零命中时一句「本元素无漂移」）。
 *
 * 三路径不在这里渲：它们归右栏「文档」分段的页签，各自由非空事实决定。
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
    <div className="flex flex-col gap-1">
      <h3 className="m-0 text-[13px] font-medium text-muted-foreground">契约</h3>
      {own.length === 0 ? (
        <div
          className="text-[13px] text-muted-foreground"
          data-testid="archi-contract-drawer-empty"
        >
          本元素无漂移
        </div>
      ) : (
        own.map((finding, index) => (
          <div
            className="flex flex-col gap-0.5"
            data-kind={finding.kind}
            key={`${finding.kind}:${finding.target ?? ''}:${index}`}
          >
            <span className="text-[11px] text-muted-foreground">
              {finding.kind}
              {finding.target === null ? '' : ` · ${finding.target}`}
            </span>
            <span className="wrap-break-word text-xs">{finding.message}</span>
          </div>
        ))
      )}
    </div>
  );
}

/**
 * 入口文档段（仅 `api = none` 元素）：单条路径行（「查看」经通用 `read_file`）。
 */
function EntryDocSection({
  root,
  api,
  doc,
}: {
  root: string;
  api: ApiStatus;
  doc: string | null;
}): React.JSX.Element | null {
  if (api !== 'none') return null;
  return (
    <div className="flex flex-col gap-1">
      <h3 className="m-0 text-[13px] font-medium text-muted-foreground">入口文档</h3>
      {doc === null ? (
        <div className="text-[13px] text-muted-foreground" data-testid="archi-entry-doc-empty">
          无入口文档
        </div>
      ) : (
        <div className="flex items-center gap-1" data-testid="archi-entry-doc" title={doc}>
          <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-muted-foreground">
            {doc}
          </span>
          <FileViewerDrawer
            root={root}
            files={[{ path: doc }]}
            trigger={
              <Button variant="ghost" size="sm">
                查看
              </Button>
            }
          />
        </div>
      )}
    </div>
  );
}

/**
 * 豁免段（`exempt` 边的行；无豁免即整段隐藏）。
 *
 * 行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`；`exemptKinds` 查不到
 * 该元素对时省去括号（`已豁免：{reason}`）。`reason` 为裸文本——同 `(from, to)` 多条
 * suppressed 以 `\n` 拼接，`break-all` 自然折行；`[from -> to]` 前缀只给组级（叶级行
 * 自己已写 `{from} → {to}`）。
 */
function ExemptSection({
  element,
  relations,
  exemptKinds,
}: {
  element: ArchiElement;
  relations: ArchiRelation[];
  exemptKinds: Map<string, string[]>;
}): React.JSX.Element | null {
  const exempt = relations.filter(
    (relation) =>
      relation.reason !== null && (relation.from === element.fqn || relation.to === element.fqn),
  );
  if (exempt.length === 0) return null;
  return (
    <div className="flex flex-col gap-0.5">
      <h3 className="m-0 text-[13px] font-medium text-muted-foreground">豁免</h3>
      {exempt.map((relation) => {
        const kinds = exemptKinds.get(`${relation.from}->${relation.to}`) ?? [];
        const badge = kinds.length === 0 ? '' : `（${kinds.join(' / ')}）`;
        return (
          <div
            className="break-all text-xs text-muted-foreground"
            data-testid="archi-exempt-reason"
            key={`${relation.from}->${relation.to}`}
          >
            {relation.from} → {relation.to}：已豁免{badge}：{relation.reason}
          </div>
        );
      })}
    </div>
  );
}

export function ModelInfo({
  root,
  element,
  relations,
  findings,
  exemptKinds,
}: ElementDrawerProps): React.JSX.Element {
  const module = useArchiModule(root, element === null ? null : element.fqn);
  if (element === null) {
    return (
      <div className="min-h-0 shrink-0 overflow-auto" data-testid="archi-drawer">
        <div className="text-[13px] text-muted-foreground">未选中元素</div>
      </div>
    );
  }
  return (
    <div className="flex min-h-0 shrink-0 flex-col gap-2 overflow-auto" data-testid="archi-drawer">
      <Overview element={element} />
      {module.error !== null && (
        <Alert variant="destructive" data-testid="archi-drawer-error">
          {module.error}
        </Alert>
      )}
      {root !== null && module.detail !== null && (
        <>
          <ContractSection element={element} findings={findings} />
          <EntryDocSection root={root} api={element.api} doc={module.detail.doc} />
        </>
      )}
      <ExemptSection element={element} exemptKinds={exemptKinds} relations={relations} />
    </div>
  );
}
