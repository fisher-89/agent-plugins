import { describe, expect, it } from 'vite-plus/test';

import { formatSchemaType, interfaceItemDetail } from './interface-detail';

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
