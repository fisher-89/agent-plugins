import {
  Alert,
  Badge,
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from '@/components/ui';
import { type ArchiElement } from '@/types/generated/bindings';

import { useArchiModule } from '../hooks/use-archi-module';

export type CanvasMode = 'full' | 'incremental';

export interface ElementDrawerProps {
  /** 观察根（当前工作根；`null` 时取数不发起） */
  root: string | null;
  /** 当前聚焦元素 */
  element: ArchiElement | null;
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

export function ModelInfo({ root, element }: ElementDrawerProps): React.JSX.Element {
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
    </div>
  );
}
