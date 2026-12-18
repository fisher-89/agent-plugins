import { asRecord, textOf } from '@/lib/parse';

import type { SurfaceItemKind } from './surface-items';

/** 一个入参（名字、类型文本、可选、说明）。 */
interface ParamView {
  name: string;
  type: string;
  optional: boolean;
  description: string | null;
}

/** 一个函数签名视图（入参 / 返回 / 说明 / 异步）。 */
export interface FunctionView {
  description: string | null;
  params: ParamView[];
  returns: string;
  returnsDescription: string | null;
  async: boolean;
}

/** 一个具名函数成员（方法 / 构造器 / 静态方法）。 */
export interface NamedFunction {
  name: string;
  function: FunctionView;
}

/** 一个数据字段（类型文本 + 是否必填 + 说明）。 */
export interface FieldView {
  name: string;
  type: string;
  required: boolean;
  description: string | null;
}

/** 类型条目的形状摘要。 */
type TypeShape =
  | { shape: 'object'; fields: FieldView[] }
  | { shape: 'enum'; values: string[] }
  | { shape: 'union'; branches: string[] }
  | { shape: 'scalar'; type: string }
  | { shape: 'raw'; schema: unknown };

/** 单个接口条目的详情投影（抽屉「属性 / 入参返参」页签的渲染输入）。 */
export type InterfaceItemDetail =
  | {
      kind: 'class';
      name: string;
      description: string | null;
      fields: FieldView[];
      constructor: FunctionView | null;
      methods: NamedFunction[];
      statics: NamedFunction[];
    }
  | { kind: 'function'; name: string; function: FunctionView }
  | { kind: 'function-ref'; name: string; target: string }
  | { kind: 'type'; name: string; description: string | null; shape: TypeShape }
  | { kind: 'reexport'; name: string; target: string | null };

/** 路径段归一（`.` 跳过、`..` 弹栈；越界 ⇒ `null`）。 */
function normalizeRefPath(path: string): string | null {
  const segments: string[] = [];
  for (const segment of path.split('/')) {
    if (segment === '' || segment === '.') continue;
    if (segment === '..') {
      if (segments.length === 0) return null;
      segments.pop();
      continue;
    }
    segments.push(segment);
  }
  return segments.join('/');
}

/** 目录部分（`a/b/c.json` → `a/b`；无 `/` ⇒ 空串）。 */
function dirName(path: string): string {
  const index = path.lastIndexOf('/');
  return index >= 0 ? path.slice(0, index) : '';
}

/**
 * 外部 op 指针 `$ref` → 目标 schema 路径与 op 名（纯函数、零 IO）：拆
 * `filePart | '#/properties/<op>'`，目标路径 = `dirname(schemaPath)` + `filePart` 按
 * `.` / `..` 归一；非 `.schema.json#/properties/<op>` 形态 ⇒ `null`。
 */
export function resolveRefTarget(
  schemaPath: string,
  reference: string,
): { path: string; op: string } | null {
  const marker = '.schema.json#/properties/';
  const index = reference.indexOf(marker);
  if (index < 0) return null;
  const filePart = reference.slice(0, index + '.schema.json'.length);
  const op = reference.slice(index + marker.length);
  if (op.length === 0 || op.includes('/')) return null;
  const base = dirName(schemaPath);
  const path = normalizeRefPath(base === '' ? filePart : `${base}/${filePart}`);
  if (path === null) return null;
  return { path, op };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** `$ref` → 末段名（`#/$defs/X` 与跨元素形态同取法）。 */
function refName(reference: string): string {
  const index = reference.lastIndexOf('/');
  return index >= 0 ? reference.slice(index + 1) : reference;
}

function unionChoices(schema: Record<string, unknown>): unknown[] | null {
  const choices = schema.oneOf ?? schema.anyOf;
  return Array.isArray(choices) ? choices : null;
}

/** 单分支文本：标量 `const` 出字面量，其余走类型格式化。 */
function branchText(branch: unknown): string {
  const object = asRecord(branch);
  if ('const' in object) return JSON.stringify(object.const);
  return formatSchemaType(branch);
}

/** `type: [...]` 联合数组的文本形（含 null 时并入 `| null`）。 */
function typeListText(types: unknown[]): string {
  const names = types.filter((item): item is string => typeof item === 'string');
  const nullable = names.includes('null');
  const base = names.filter((name) => name !== 'null').map((name) => scalarOrCompositeType(name));
  const joined = base.length === 0 ? 'null' : base.join(' | ');
  if (nullable && base.length > 0) return `${base.join(' | ')} | null`;
  return joined;
}

function scalarOrCompositeType(type: string): string {
  if (type === 'string' || type === 'boolean') return type;
  if (type === 'integer' || type === 'number') return 'number';
  return type === 'null' ? 'null' : type;
}

/**
 * JSON Schema 片段 → 展示用类型文本（宽松投影：`$ref` → 末段名、`oneOf` / `anyOf` →
 * 联合、`outcome` 信封 → `{ ok } | { err }`、nullable 并入 `| null`）。只服务面板呈现，
 * 不追求与生成物逐字一致。
 */
export function formatSchemaType(schema: unknown): string {
  if (!isRecord(schema)) return 'unknown';
  if (typeof schema.$ref === 'string') return refName(schema.$ref);
  if ('const' in schema) return JSON.stringify(schema.const);
  if ('outcome' in schema) {
    return `{ ok: ${formatSchemaType(schema.outcome)} } | { err: string }`;
  }
  const choices = unionChoices(schema);
  if (choices !== null) return choices.map(branchText).join(' | ');
  if (Array.isArray(schema.type)) return typeListText(schema.type);
  switch (schema.type) {
    case 'string':
    case 'integer':
    case 'number':
    case 'boolean':
      return scalarOrCompositeType(schema.type);
    case 'array': {
      const items = formatSchemaType(schema.items);
      return items.includes(' | ') ? `(${items})[]` : `${items}[]`;
    }
    case 'object': {
      if (isRecord(schema.additionalProperties)) {
        return `Record<string, ${formatSchemaType(schema.additionalProperties)}>`;
      }
      return 'object';
    }
    case 'null':
      return 'null';
    default:
      return 'unknown';
  }
}

function paramViews(functionObject: Record<string, unknown>): ParamView[] {
  const params = Array.isArray(functionObject.params) ? functionObject.params : [];
  return params.map((raw) => {
    const param = asRecord(raw);
    const schema = isRecord(param.schema) ? param.schema : param;
    const type = formatSchemaType('schema' in param ? param.schema : raw);
    return {
      name: textOf(param.name) ?? 'arg',
      type,
      optional: param.optional === true,
      description: textOf(param.description) ?? textOf(schema.description),
    };
  });
}

/** `x-function` 包裹（或裸签名）→ 函数视图。 */
function functionView(value: unknown): FunctionView {
  const holder = asRecord(value);
  const raw = 'x-function' in holder ? holder['x-function'] : value;
  const functionObject = asRecord(raw);
  const returnsSchema = functionObject.returns;
  const returns = returnsSchema === undefined ? 'void' : formatSchemaType(functionObject.returns);
  return {
    description: textOf(functionObject.description),
    params: paramViews(functionObject),
    returns,
    returnsDescription: textOf(asRecord(returnsSchema).description),
    async: functionObject.async === true,
  };
}

function fieldType(raw: unknown): string {
  const schema = asRecord(raw);
  if ('x-function' in schema) {
    const fn = functionView(schema);
    const params = fn.params
      .map((param) => `${param.name}${param.optional ? '?' : ''}: ${param.type}`)
      .join(', ');
    const returns = fn.async ? `Promise<${fn.returns}>` : fn.returns;
    return `(${params}) => ${returns}`;
  }
  return formatSchemaType(raw);
}

function fieldViews(definition: Record<string, unknown>): FieldView[] {
  const properties = asRecord(definition.properties);
  const required = new Set(
    (Array.isArray(definition.required) ? definition.required : []).filter(
      (item): item is string => typeof item === 'string',
    ),
  );
  return Object.entries(properties).map(([name, raw]) => ({
    name,
    type: fieldType(raw),
    required: required.has(name),
    description: textOf(asRecord(raw).description),
  }));
}

function memberFunctions(table: unknown): NamedFunction[] {
  return Object.entries(asRecord(table))
    .filter(([, value]) => isRecord(value) && 'x-function' in value)
    .map(([name, value]) => ({ name, function: functionView(value) }));
}

function classDetail(
  name: string,
  definition: Record<string, unknown>,
): Extract<InterfaceItemDetail, { kind: 'class' }> {
  const properties = asRecord(definition.properties);
  const dataFields = Object.entries(properties).filter(
    ([, raw]) => !('x-function' in asRecord(raw)),
  );
  const fields = fieldViews({
    ...definition,
    properties: Object.fromEntries(dataFields),
  });
  const methods = memberFunctions(properties);
  const statics = memberFunctions(definition['x-static']);
  const constructorSource = definition['x-constructor'];
  const constructor =
    constructorSource === undefined ? null : { ...functionView(constructorSource), returns: name };
  return {
    kind: 'class',
    name,
    description: textOf(definition.description),
    fields,
    constructor,
    methods,
    statics,
  };
}

function typeShape(definition: Record<string, unknown>): TypeShape {
  const choices = unionChoices(definition);
  if (choices !== null) {
    if (choices.length > 0 && choices.every((choice) => 'const' in asRecord(choice))) {
      return {
        shape: 'enum',
        values: choices.map((choice) => String(asRecord(choice).const)),
      };
    }
    return { shape: 'union', branches: choices.map(branchText) };
  }
  const type = definition.type;
  if (
    typeof type === 'string' &&
    ['string', 'integer', 'number', 'boolean'].includes(type) &&
    !('enum' in definition)
  ) {
    return { shape: 'scalar', type: formatSchemaType(definition) };
  }
  if (type === 'object' || 'properties' in definition) {
    return { shape: 'object', fields: fieldViews(definition) };
  }
  return { shape: 'raw', schema: definition };
}

/**
 * schema 原文 + 条目形态 + 名字 → 详情投影；条目缺席 / 形态不符 → `null`。
 */
export function interfaceItemDetail(
  schema: unknown,
  kind: SurfaceItemKind,
  name: string,
): InterfaceItemDetail | null {
  if (!isRecord(schema)) return null;
  const properties = asRecord(schema.properties);
  const defs = asRecord(schema.$defs);
  if (kind === 'class') {
    const inline = properties[name];
    const definition = isRecord(inline) && inline['x-class'] === true ? inline : defs[name];
    return isRecord(definition) ? classDetail(name, definition) : null;
  }
  if (kind === 'function') {
    const property = asRecord(properties[name]);
    if ('x-function' in property) {
      return { kind: 'function', name, function: functionView(property) };
    }
    if (typeof property.$ref === 'string') {
      return { kind: 'function-ref', name, target: property.$ref };
    }
    return null;
  }
  if (kind === 'type') {
    const definition = defs[name];
    if (!isRecord(definition)) return null;
    return {
      kind: 'type',
      name,
      description: textOf(definition.description),
      shape: typeShape(definition),
    };
  }
  const definition = asRecord(defs[name]);
  return { kind: 'reexport', name, target: textOf(definition.$ref) };
}
