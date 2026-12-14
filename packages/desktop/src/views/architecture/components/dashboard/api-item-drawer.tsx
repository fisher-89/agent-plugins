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

import { shortName } from '../../lib/fqn';
import {
  type FieldView,
  type FunctionView,
  interfaceItemDetail,
  type InterfaceItemDetail,
  type NamedFunction,
} from '../../lib/interface-detail';
import { extractItemSnippet } from '../../lib/interface-snippet';
import type { SurfaceItem, SurfaceItemKind } from '../../lib/surface-items';
import { useFileText } from './use-file-text';

const KIND_LABELS: Record<SurfaceItemKind, string> = {
  class: 'x-class',
  function: 'x-function',
  type: 'type',
  reexport: 'reexport',
};

function SectionTitle({ children }: { children: React.ReactNode }): React.JSX.Element {
  return <h3 className="m-0 text-[13px] font-medium text-muted-foreground">{children}</h3>;
}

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

function FieldsSection({ fields }: { fields: FieldView[] }): React.JSX.Element {
  if (fields.length === 0) return <Placeholder text="无属性" testId="archi-api-drawer-empty" />;
  return (
    <div className="flex flex-col gap-1" data-testid="archi-api-drawer-fields">
      {fields.map((field) => (
        <div className="flex flex-col gap-0.5" data-field={field.name} key={field.name}>
          <div className="wrap-break-word font-mono text-xs">
            {field.name}
            {field.required ? '' : '?'}: {field.type}
          </div>
          {field.description !== null && (
            <div className="text-[11px] text-muted-foreground">{field.description}</div>
          )}
        </div>
      ))}
    </div>
  );
}

function FunctionBlock({
  name,
  fn,
  testId,
}: {
  name: string | null;
  fn: FunctionView;
  testId?: string;
}): React.JSX.Element {
  const params = fn.params
    .map((param) => `${param.name}${param.optional ? '?' : ''}: ${param.type}`)
    .join(', ');
  const returns = fn.async ? `Promise<${fn.returns}>` : fn.returns;
  const prefix = name === null ? '' : `${name}: `;
  return (
    <div className="flex flex-col gap-0.5" data-testid={testId}>
      <div className="wrap-break-word font-mono text-xs">
        {prefix}({params}) =&gt; {returns}
      </div>
      {fn.description !== null && (
        <div className="text-[11px] text-muted-foreground">{fn.description}</div>
      )}
      {fn.params.length > 0 && (
        <div className="flex flex-col gap-0.5 pl-2" data-testid="archi-api-drawer-params">
          {fn.params.map((param) => (
            <div className="text-[11px]" key={param.name}>
              <span className="font-mono">
                {param.name}
                {param.optional ? '?' : ''}: {param.type}
              </span>
              {param.description !== null && (
                <span className="text-muted-foreground"> — {param.description}</span>
              )}
            </div>
          ))}
        </div>
      )}
      {fn.returnsDescription !== null && (
        <div className="text-[11px] text-muted-foreground">返回：{fn.returnsDescription}</div>
      )}
    </div>
  );
}

function MemberList({ members }: { members: NamedFunction[] }): React.JSX.Element | null {
  if (members.length === 0) return null;
  return (
    <div className="flex flex-col gap-1">
      {members.map((member) => (
        <FunctionBlock
          fn={member.function}
          key={member.name}
          name={member.name}
          testId="archi-api-drawer-member"
        />
      ))}
    </div>
  );
}

function ClassAttributes({
  detail,
}: {
  detail: Extract<InterfaceItemDetail, { kind: 'class' }>;
}): React.JSX.Element {
  return (
    <div className="flex flex-col gap-2">
      {detail.description !== null && (
        <div className="text-xs text-muted-foreground">{detail.description}</div>
      )}
      <SectionTitle>属性</SectionTitle>
      <FieldsSection fields={detail.fields} />
      {detail.constructor !== null && (
        <>
          <SectionTitle>构造器</SectionTitle>
          <FunctionBlock fn={detail.constructor} name="new" testId="archi-api-drawer-ctor" />
        </>
      )}
      {detail.methods.length > 0 && (
        <>
          <SectionTitle>方法</SectionTitle>
          <MemberList members={detail.methods} />
        </>
      )}
      {detail.statics.length > 0 && (
        <>
          <SectionTitle>静态方法</SectionTitle>
          <MemberList members={detail.statics} />
        </>
      )}
    </div>
  );
}

function TypeAttributes({
  detail,
}: {
  detail: Extract<InterfaceItemDetail, { kind: 'type' }>;
}): React.JSX.Element {
  const { shape } = detail;
  return (
    <div className="flex flex-col gap-2">
      {detail.description !== null && (
        <div className="text-xs text-muted-foreground">{detail.description}</div>
      )}
      {shape.shape === 'object' && (
        <>
          <SectionTitle>属性</SectionTitle>
          <FieldsSection fields={shape.fields} />
        </>
      )}
      {shape.shape === 'enum' && (
        <>
          <SectionTitle>取值</SectionTitle>
          <div className="flex flex-wrap gap-1" data-testid="archi-api-drawer-values">
            {shape.values.map((value) => (
              <Badge key={value} variant="secondary">
                {value}
              </Badge>
            ))}
          </div>
        </>
      )}
      {shape.shape === 'union' && (
        <>
          <SectionTitle>分支</SectionTitle>
          <div className="flex flex-col gap-0.5" data-testid="archi-api-drawer-branches">
            {shape.branches.map((branch, index) => (
              <div className="font-mono text-xs" key={`${branch}-${index}`}>
                {branch}
              </div>
            ))}
          </div>
        </>
      )}
      {shape.shape === 'scalar' && (
        <>
          <SectionTitle>类型</SectionTitle>
          <div className="font-mono text-xs" data-testid="archi-api-drawer-scalar">
            {shape.type}
          </div>
        </>
      )}
      {shape.shape === 'raw' && (
        <CodeBlock>
          <CodeBlockContent>{JSON.stringify(shape.schema, null, 2)}</CodeBlockContent>
        </CodeBlock>
      )}
    </div>
  );
}

function ItemAttributes({ detail }: { detail: InterfaceItemDetail }): React.JSX.Element {
  if (detail.kind === 'class') return <ClassAttributes detail={detail} />;
  if (detail.kind === 'function') {
    return <FunctionBlock fn={detail.function} name={null} testId="archi-api-drawer-op" />;
  }
  if (detail.kind === 'type') return <TypeAttributes detail={detail} />;
  return (
    <div className="flex flex-col gap-1">
      <SectionTitle>透传引用</SectionTitle>
      <div className="wrap-break-word font-mono text-xs" data-testid="archi-api-drawer-reexport">
        {detail.target ?? '—'}
      </div>
    </div>
  );
}

function AttributesPanel({
  root,
  schemaPath,
  item,
}: {
  root: string | null;
  schemaPath: string | null;
  item: SurfaceItem;
}): React.JSX.Element {
  const file = useFileText(root, schemaPath);
  const detail = useMemo(() => {
    if (file.content === null) return undefined;
    try {
      const parsed: unknown = JSON.parse(file.content);
      return interfaceItemDetail(parsed, item.kind, item.name);
    } catch {
      return null;
    }
  }, [file.content, item.kind, item.name]);
  return (
    <div className="flex flex-col gap-2" data-testid="archi-api-drawer-attributes">
      {file.loading && <Placeholder text="读取中" testId="archi-api-drawer-loading" />}
      {file.error !== null && <ErrorBlock text={file.error} />}
      {!file.loading && file.error === null && detail === undefined && (
        <Placeholder text="无接口定义文件" />
      )}
      {detail === null && (
        <Placeholder text="接口定义中无该条目" testId="archi-api-drawer-missing" />
      )}
      {detail !== undefined && detail !== null && <ItemAttributes detail={detail} />}
    </div>
  );
}

function SnippetPanel({
  root,
  generatedPath,
  item,
}: {
  root: string | null;
  generatedPath: string | null;
  item: SurfaceItem;
}): React.JSX.Element {
  const file = useFileText(root, generatedPath);
  const snippet = useMemo(
    () => (file.content === null ? null : extractItemSnippet(file.content, item.kind, item.name)),
    [file.content, item.kind, item.name],
  );
  return (
    <div className="flex flex-col gap-2" data-testid="archi-api-drawer-snippet">
      {generatedPath === null && <Placeholder text="该元素无生成物入口" />}
      {generatedPath !== null && file.loading && (
        <Placeholder text="读取中" testId="archi-api-drawer-loading" />
      )}
      {file.error !== null && <ErrorBlock text={file.error} />}
      {generatedPath !== null && !file.loading && file.error === null && snippet === null && (
        <Placeholder
          text="生成物中未找到该条目（可能尚未生成）"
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
  onFocus,
}: {
  item: SurfaceItem;
  fqn: string;
  onFocus: (fqn: string) => void;
}): React.JSX.Element {
  if (item.callers.length === 0) {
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
  schemaPath: string | null;
  generatedPath: string | null;
  fqn: string;
  onClose: () => void;
  onFocus: (fqn: string) => void;
}

/** 接口条目详情抽屉：属性 / 签名、生成物片段、被引用三个页签。 */
export function ApiItemDrawer({
  root,
  item,
  schemaPath,
  generatedPath,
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
          <Tabs className="h-full" defaultValue="attributes">
            <TabsList variant="line">
              <TabsTrigger value="attributes">属性 / 签名</TabsTrigger>
              <TabsTrigger value="snippet">类型代码</TabsTrigger>
              <TabsTrigger value="deps">被引用</TabsTrigger>
            </TabsList>
            <TabsContent value="attributes">
              <AttributesPanel item={item} root={root} schemaPath={schemaPath} />
            </TabsContent>
            <TabsContent value="snippet">
              <SnippetPanel generatedPath={generatedPath} item={item} root={root} />
            </TabsContent>
            <TabsContent value="deps">
              <DependenciesPanel fqn={fqn} item={item} onFocus={onFocus} />
            </TabsContent>
          </Tabs>
        </div>
      }
    />
  );
}
