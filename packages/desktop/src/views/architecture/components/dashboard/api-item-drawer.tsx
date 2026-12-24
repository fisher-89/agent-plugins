import { useMemo } from 'react';

import { StandardDrawer } from '@/components/standard/drawer';
import {
  Badge,
  Button,
  CodeBlock,
  CodeBlockContent,
  Separator,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from '@/components/ui';
import type { ArchiReexportAlias } from '@/types/generated/bindings';

import { shortName } from '../../lib/fqn';
import { extractItemSnippet } from '../../lib/interface-snippet';
import type { SurfaceItem, SurfaceItemKind } from '../../lib/surface-items';
import { useFileText } from './use-file-text';

const KIND_LABELS: Record<SurfaceItemKind, string> = {
  class: 'class',
  function: 'op',
  type: 'type',
  reexport: 'reexport',
};

function Placeholder({ text, testId }: { text: string; testId?: string }): React.JSX.Element {
  return (
    <div className="text-[13px] text-muted-foreground" data-testid={testId}>
      {text}
    </div>
  );
}

function ErrorBlock({ text }: { text: string }): React.JSX.Element {
  return (
    <div className="break-all rounded-md bg-fail-bg px-3 py-2 text-[13px] text-fail">{text}</div>
  );
}

/** 协议文件里该条目所在的段落（懒读 `apiPath`；未找到 ⇒ 指名缺盘态）。 */
function SnippetPanel({
  root,
  apiPath,
  item,
}: {
  root: string | null;
  apiPath: string | null;
  item: SurfaceItem;
}): React.JSX.Element {
  const file = useFileText(root, apiPath);
  const snippet = useMemo(
    () => (file.content === null ? null : extractItemSnippet(file.content, item.kind, item.name)),
    [file.content, item.kind, item.name],
  );
  return (
    <div className="flex flex-col gap-2" data-testid="archi-api-drawer-snippet">
      {apiPath === null && <Placeholder text="该元素无在盘协议文件" />}
      {apiPath !== null && file.loading && (
        <Placeholder text="读取中" testId="archi-api-drawer-loading" />
      )}
      {file.error !== null && <ErrorBlock text={file.error} />}
      {apiPath !== null && !file.loading && file.error === null && snippet === null && (
        <Placeholder
          text="协议文件中未找到该条目（可能尚未声明）"
          testId="archi-api-drawer-missing"
        />
      )}
      {snippet !== null && (
        <CodeBlock>
          <CodeBlockContent data-testid="archi-api-drawer-code">{snippet}</CodeBlockContent>
        </CodeBlock>
      )}
    </div>
  );
}

function DependenciesPanel({
  item,
  fqn,
  reexportedAs,
  onFocus,
}: {
  item: SurfaceItem;
  fqn: string;
  reexportedAs: ArchiReexportAlias[];
  onFocus: (fqn: string) => void;
}): React.JSX.Element {
  if (item.callers.length === 0) {
    const alias = reexportedAs.find((candidate) => candidate.name === item.name);
    if (alias !== undefined) {
      return (
        <div className="text-[13px] text-muted-foreground" data-testid="archi-api-drawer-deps">
          无直接引用；经{' '}
          <Button
            data-testid="archi-api-reexport-alias"
            onClick={() => onFocus(alias.element)}
            size="sm"
            title={alias.element}
            variant="ghost"
          >
            {alias.element}.{alias.alias}
          </Button>{' '}
          再导出
        </div>
      );
    }
    return <Placeholder text="无模块声明使用" testId="archi-api-drawer-no-deps" />;
  }
  return (
    <div className="flex flex-col items-start gap-0.5" data-testid="archi-api-drawer-deps">
      {item.callers.map((caller) => (
        <Button
          data-testid="archi-api-dependency"
          key={caller}
          onClick={() => onFocus(caller)}
          size="sm"
          title={caller}
          variant="ghost"
        >
          {shortName(caller, fqn)}
        </Button>
      ))}
    </div>
  );
}

export interface ApiItemDrawerProps {
  root: string | null;
  item: SurfaceItem | null;
  /** 协议文件路径（`api.apiPath`；「类型代码」页签的读面） */
  apiPath: string | null;
  /** 一跳再导出别名（父链扫描；0 引用时被引用页签据此呈「经 <element>.<alias> 再导出」） */
  reexportedAs: ArchiReexportAlias[];
  fqn: string;
  onClose: () => void;
  onFocus: (fqn: string) => void;
}

/** 接口条目详情抽屉：类型代码（协议原文）、被引用两个页签。 */
export function ApiItemDrawer({
  root,
  item,
  apiPath,
  reexportedAs,
  fqn,
  onClose,
  onFocus,
}: ApiItemDrawerProps): React.JSX.Element {
  if (item === null) return <></>;
  return (
    <StandardDrawer
      containerClassName="w-[640px] max-w-[85vw]"
      data-testid="archi-api-drawer"
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      open
      title={item.name}
      content={
        <div className="flex flex-col gap-2">
          <div className="flex items-center gap-2">
            <Badge variant="secondary" data-testid="archi-api-drawer-kind">
              {KIND_LABELS[item.kind]}
            </Badge>
            <span className="text-xs text-muted-foreground">引用 {item.callers.length}</span>
          </div>
          <Separator />
          <Tabs className="h-full" defaultValue="snippet">
            <TabsList variant="line">
              <TabsTrigger value="snippet">类型代码</TabsTrigger>
              <TabsTrigger value="deps">被引用</TabsTrigger>
            </TabsList>
            <TabsContent value="snippet">
              <SnippetPanel apiPath={apiPath} item={item} root={root} />
            </TabsContent>
            <TabsContent value="deps">
              <DependenciesPanel
                fqn={fqn}
                item={item}
                onFocus={onFocus}
                reexportedAs={reexportedAs}
              />
            </TabsContent>
          </Tabs>
        </div>
      }
    />
  );
}
