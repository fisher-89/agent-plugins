import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import { formatSchemaType, interfaceItemDetail, resolveRefTarget } from './interface-detail';

const SCHEMA = {
  $defs: {
    Session: {
      type: 'object',
      description: '会话',
      properties: {
        id: { type: 'string' },
        count: { type: 'integer' },
      },
      required: ['id'],
    },
    Color: {
      oneOf: [
        { type: 'string', const: 'red' },
        { type: 'string', const: 'blue' },
      ],
    },
    Either: {
      oneOf: [{ $ref: '#/$defs/Session' }, { type: 'string' }],
    },
    Count: { type: 'integer' },
    Up: { $ref: '../App/App.Other.schema.json#/$defs/Up' },
  },
  properties: {
    load: {
      'x-function': {
        description: '加载',
        params: [
          { name: 'id', schema: { type: 'string' } },
          { name: 'limit', schema: { type: 'integer' }, optional: true },
        ],
        returns: { $ref: '#/$defs/Session' },
      },
    },
    Runner: {
      type: 'object',
      'x-class': true,
      description: '运行器',
      'x-constructor': {
        'x-function': { params: [{ name: 'path', schema: { type: 'string' } }] },
      },
      'x-static': {
        open: { 'x-function': { params: [], returns: { type: 'boolean' } } },
      },
      properties: {
        kind: { type: 'string', description: '种类' },
        run: {
          'x-function': {
            params: [{ name: 'times', schema: { type: 'integer' } }],
            returns: { type: 'boolean' },
          },
        },
      },
      required: ['kind'],
    },
  },
};

describe('formatSchemaType：宽松类型文本', () => {
  it('应处理 $ref / 标量 / 数组 / 可空 / union / outcome', () => {
    expect(formatSchemaType({ $ref: '#/$defs/Session' })).toBe('Session');
    expect(formatSchemaType({ type: 'string' })).toBe('string');
    expect(formatSchemaType({ type: 'integer' })).toBe('number');
    expect(formatSchemaType({ type: 'array', items: { type: 'string' } })).toBe('string[]');
    expect(formatSchemaType({ type: ['string', 'null'] })).toBe('string | null');
    expect(formatSchemaType({ type: 'null' })).toBe('null');
    expect(formatSchemaType({ oneOf: [{ $ref: '#/$defs/Session' }, { type: 'null' }] })).toBe(
      'Session | null',
    );
    expect(formatSchemaType({ outcome: { $ref: '#/$defs/Session' } })).toBe(
      '{ ok: Session } | { err: string }',
    );
    expect(formatSchemaType({ type: 'object', additionalProperties: { type: 'string' } })).toBe(
      'Record<string, string>',
    );
    expect(
      formatSchemaType({ type: 'array', items: { oneOf: [{ type: 'string' }, { type: 'null' }] } }),
    ).toBe('(string | null)[]');
  });
});

describe('interfaceItemDetail：函数条目', () => {
  it('应解析入参（含 optional）与返回', () => {
    const detail = interfaceItemDetail(SCHEMA, 'function', 'load');
    expect(detail).toEqual({
      kind: 'function',
      name: 'load',
      function: {
        description: '加载',
        params: [
          { name: 'id', type: 'string', optional: false, description: null },
          { name: 'limit', type: 'number', optional: true, description: null },
        ],
        returns: 'Session',
        returnsDescription: null,
        async: false,
      },
    });
  });

  it('条目缺席应返回 null', () => {
    expect(interfaceItemDetail(SCHEMA, 'function', 'missing')).toBeNull();
  });
});

describe('interfaceItemDetail：class 条目', () => {
  it('应分离数据属性、构造器、方法与静态方法', () => {
    const detail = interfaceItemDetail(SCHEMA, 'class', 'Runner');
    expect(detail?.kind).toBe('class');
    if (detail?.kind !== 'class') return;
    expect(detail.description).toBe('运行器');
    expect(detail.fields).toEqual([
      { name: 'kind', type: 'string', required: true, description: '种类' },
    ]);
    expect(detail.constructor?.params).toEqual([
      { name: 'path', type: 'string', optional: false, description: null },
    ]);
    expect(detail.constructor?.returns).toBe('Runner');
    expect(detail.methods.map((member) => member.name)).toEqual(['run']);
    expect(detail.statics.map((member) => member.name)).toEqual(['open']);
  });

  it('应从 $defs 解析 x-class 条目', () => {
    const detail = interfaceItemDetail(
      {
        $defs: {
          Hidden: {
            type: 'object',
            'x-class': true,
            properties: { secret: { type: 'string' } },
          },
        },
      },
      'class',
      'Hidden',
    );
    expect(detail?.kind).toBe('class');
  });
});

describe('interfaceItemDetail：类型条目', () => {
  it('对象类型应出字段与必填标记', () => {
    const detail = interfaceItemDetail(SCHEMA, 'type', 'Session');
    expect(detail).toEqual({
      kind: 'type',
      name: 'Session',
      description: '会话',
      shape: {
        shape: 'object',
        fields: [
          { name: 'id', type: 'string', required: true, description: null },
          { name: 'count', type: 'number', required: false, description: null },
        ],
      },
    });
  });

  it('全 const 分支应归 enum，其余 union 归分支列表，标量归 scalar', () => {
    const color = interfaceItemDetail(SCHEMA, 'type', 'Color');
    expect(color?.kind === 'type' && color.shape).toEqual({
      shape: 'enum',
      values: ['red', 'blue'],
    });
    const either = interfaceItemDetail(SCHEMA, 'type', 'Either');
    expect(either?.kind === 'type' && either.shape).toEqual({
      shape: 'union',
      branches: ['Session', 'string'],
    });
    const count = interfaceItemDetail(SCHEMA, 'type', 'Count');
    expect(count?.kind === 'type' && count.shape).toEqual({
      shape: 'scalar',
      type: 'number',
    });
  });
});

describe('interfaceItemDetail：透传条目', () => {
  it('应给出 $ref 目标', () => {
    expect(interfaceItemDetail(SCHEMA, 'reexport', 'Up')).toEqual({
      kind: 'reexport',
      name: 'Up',
      target: '../App/App.Other.schema.json#/$defs/Up',
    });
  });
});

describe('interfaceItemDetail：function 条目为 op 指针', () => {
  const REF = './Orchestration/Ask.schema.json#/properties/validate';
  const OP_SCHEMA = {
    $defs: {},
    properties: {
      ask_validate: { $ref: REF },
    },
  };

  it('应在 properties.<k>.$ref 为字符串时返回 function-ref（target 逐字原文）', () => {
    expect(interfaceItemDetail(OP_SCHEMA, 'function', 'ask_validate')).toEqual({
      kind: 'function-ref',
      name: 'ask_validate',
      target: REF,
    });
  });

  it('应在第三态（无 x-function 且 $ref 非字符串）返回 null', () => {
    const cases: unknown[] = [
      { properties: { ask_validate: {} } },
      { properties: { ask_validate: { description: '只有说明' } } },
      { properties: { ask_validate: { $ref: 42 } } },
      { properties: { ask_validate: { $ref: null } } },
      { properties: { ask_validate: { $ref: {} } } },
      { properties: {} },
    ];
    for (const schema of cases) {
      expect(interfaceItemDetail(schema, 'function', 'ask_validate')).toBeNull();
    }
  });

  it('应在 $ref 为空串时仍按字符串判定返回 function-ref', () => {
    expect(interfaceItemDetail({ properties: { x: { $ref: '' } } }, 'function', 'x')).toEqual({
      kind: 'function-ref',
      name: 'x',
      target: '',
    });
  });
});

describe('resolveRefTarget：op 指针路径归一', () => {
  const SCHEMA_PATH = '.dev-team/architecture/models/Backend/Core/Orchestration.schema.json';

  it('应拆出目标路径（dirname + filePart 归一）与 op 名', () => {
    expect(
      resolveRefTarget(SCHEMA_PATH, './Orchestration/Ask.schema.json#/properties/validate'),
    ).toEqual({
      path: '.dev-team/architecture/models/Backend/Core/Orchestration/Ask.schema.json',
      op: 'validate',
    });
    const up = resolveRefTarget(
      SCHEMA_PATH,
      '../Orchestration/Ask.schema.json#/properties/validate',
    );
    expect(up).toEqual({
      path: '.dev-team/architecture/models/Backend/Orchestration/Ask.schema.json',
      op: 'validate',
    });
    expect(up?.path.includes('..')).toBe(false);
  });

  it('应把 . 与多重 .. 段归一干净', () => {
    const dot = resolveRefTarget(SCHEMA_PATH, '././A/../B.schema.json#/properties/run');
    expect(dot).toEqual({
      path: '.dev-team/architecture/models/Backend/Core/B.schema.json',
      op: 'run',
    });
    const multi = resolveRefTarget(SCHEMA_PATH, '../../a/../b.schema.json#/properties/run');
    expect(multi).toEqual({
      path: '.dev-team/architecture/models/b.schema.json',
      op: 'run',
    });
    expect(multi?.path.includes('..')).toBe(false);
    expect(multi?.path.split('/').includes('.')).toBe(false);
  });

  it('应在非法形态（空串 / 无 fragment / 非 op fragment / 空 op / 越界）返回 null', () => {
    const invalid = [
      '',
      './Ask.schema.json',
      './Ask.schema.json#/$defs/Validate',
      '#/properties/validate',
      './Ask.schema.json#/properties/',
      './Ask.schema.json#/properties/a/b',
      './Ask.schema.json#/validate',
      './Ask.js#/properties/run',
      '../../../../../../Outside/Ask.schema.json#/properties/run',
    ];
    for (const reference of invalid) {
      expect(resolveRefTarget(SCHEMA_PATH, reference)).toBeNull();
    }
  });

  it('应是纯函数（同入参两次逐字相等，且不依赖 invoke 装置）', () => {
    const first = resolveRefTarget(
      SCHEMA_PATH,
      './Orchestration/Ask.schema.json#/properties/validate',
    );
    const second = resolveRefTarget(
      SCHEMA_PATH,
      './Orchestration/Ask.schema.json#/properties/validate',
    );
    expect(second).toEqual(first);
  });

  it('源码自证零 IO：interface-detail.ts 不含 invoke / commands / tauri / fs 导入', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/interface-detail.ts'),
      'utf8',
    );
    for (const absent of ['commands.', 'invoke(', '@tauri-apps', "from 'node:fs'", "from 'fs'"]) {
      expect(source.includes(absent), `interface-detail.ts 零 ${absent}`).toBe(false);
    }
    expect(source).toContain('export function resolveRefTarget(');
    expect(source).toContain('export function interfaceItemDetail(');
  });
});

describe('InterfaceItemDetail 联合：function-ref 支与既有四支', () => {
  const REF = './Orchestration/Ask.schema.json#/properties/validate';

  it('应可类型收窄到 function-ref 支（target 为 string）', () => {
    const detail = interfaceItemDetail(
      { properties: { ask_validate: { $ref: REF } } },
      'function',
      'ask_validate',
    );
    if (detail?.kind !== 'function-ref') {
      throw new Error(`应落 function-ref 支，实际：${JSON.stringify(detail)}`);
    }
    const target: string = detail.target;
    expect(target).toBe(REF);
    expect(detail.name).toBe('ask_validate');
  });

  it('既有四支（class / function / type / reexport）应逐字不变', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/interface-detail.ts'),
      'utf8',
    );
    for (const branch of [
      "kind: 'class'",
      "kind: 'function'",
      "kind: 'function-ref'",
      "kind: 'type'",
      "kind: 'reexport'",
    ]) {
      expect(source, `联合声明含 ${branch}`).toContain(branch);
    }
    expect(
      interfaceItemDetail(
        { properties: { load: { 'x-function': { params: [] } } } },
        'function',
        'load',
      )?.kind,
    ).toBe('function');
    expect(
      interfaceItemDetail({ $defs: { Session: { type: 'object' } } }, 'type', 'Session')?.kind,
    ).toBe('type');
    expect(
      interfaceItemDetail(
        { $defs: { Up: { $ref: '../App/App.Other.schema.json#/$defs/Up' } } },
        'reexport',
        'Up',
      )?.kind,
    ).toBe('reexport');
    expect(
      interfaceItemDetail(
        { properties: { Runner: { type: 'object', 'x-class': true, properties: {} } } },
        'class',
        'Runner',
      )?.kind,
    ).toBe('class');
  });
});
