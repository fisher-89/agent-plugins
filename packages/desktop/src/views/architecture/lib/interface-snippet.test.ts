import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { describe, expect, it } from 'vite-plus/test';

import * as snippetModule from './interface-snippet';
import { extractItemSnippet } from './interface-snippet';

const TS_SOURCE = [
  '// >>> archi-protocol-header',
  '// <<<',
  '',
  'export interface Session {',
  '  id: string;',
  '}',
  '',
  'export declare class Widget {',
  '  public kind: string;',
  '  public label(): string;',
  '}',
  '',
  'export declare function element_to_string(payload: Session): string;',
  '',
  "export type { AgentInput } from './agent.i';",
].join('\n');

const RUST_SOURCE = [
  '// >>> archi-protocol-header',
  '// <<<',
  '',
  'use crate::agent::api_gen::AgentInput;',
  '',
  '/// 出线载荷：一个 id。',
  'pub struct Payload {',
  '    pub id: String,',
  '}',
  '',
  '/// 公共面',
  'pub trait Ops {',
  '    /// 转字符串',
  '    fn element_to_string(&self, payload: Payload) -> String;',
  '}',
  '',
  'impl Ops for () {',
  '    fn element_to_string(&self, payload: Payload) -> String {',
  '        super::element_to_string(payload)',
  '    }',
  '}',
  '',
  'pub use crate::agent::api_gen::AgentInput;',
].join('\n');

describe('extractItemSnippet：TS 协议', () => {
  it('类型条目应抽出其 interface 段落', () => {
    expect(extractItemSnippet(TS_SOURCE, 'type', 'Session')).toBe(
      'export interface Session {\n  id: string;\n}',
    );
  });

  it('class 条目应抽出 `export declare class` 段落', () => {
    const snippet = extractItemSnippet(TS_SOURCE, 'class', 'Widget');
    expect(snippet).toContain('export declare class Widget {');
    expect(snippet).not.toContain('export interface Session');
  });

  it('op 条目应抽出 `export declare function` 段落', () => {
    expect(extractItemSnippet(TS_SOURCE, 'function', 'element_to_string')).toContain(
      'export declare function element_to_string',
    );
  });

  it('透传条目应抽出 `export type { X } from` 行', () => {
    expect(extractItemSnippet(TS_SOURCE, 'reexport', 'AgentInput')).toContain(
      "export type { AgentInput } from './agent.i';",
    );
  });

  it('未命中应返回 null', () => {
    expect(extractItemSnippet(TS_SOURCE, 'type', 'Missing')).toBeNull();
  });
});

describe('extractItemSnippet：Rust 协议', () => {
  it('类型条目应带 doc 注释一并抽出', () => {
    const snippet = extractItemSnippet(RUST_SOURCE, 'type', 'Payload');
    expect(snippet).toContain('/// 出线载荷：一个 id。');
    expect(snippet).toContain('pub struct Payload {');
    expect(snippet).not.toContain('pub trait Ops');
  });

  it('op 条目应抽出 `pub trait Ops` 块内的 `fn <name>(` 行', () => {
    const snippet = extractItemSnippet(RUST_SOURCE, 'function', 'element_to_string');
    expect(snippet).toContain('pub trait Ops {');
    expect(snippet).toContain('fn element_to_string(');
  });

  it('透传条目应抽出 `pub use …::X;` 行', () => {
    expect(extractItemSnippet(RUST_SOURCE, 'reexport', 'AgentInput')).toContain(
      'pub use crate::agent::api_gen::AgentInput;',
    );
  });

  it('未命中应返回 null', () => {
    expect(extractItemSnippet(RUST_SOURCE, 'class', 'Ghost')).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// native 声明形态补全：Rust `pub enum/type` 与 TS `export declare const` / `export type`
// ---------------------------------------------------------------------------

const NATIVE_TS_SOURCE = [
  'export declare const VERSION: string;',
  '',
  'export type SessionId = string;',
  '',
  'export interface Session {',
  '  id: string;',
  '}',
].join('\n');

const NATIVE_RUST_SOURCE = [
  '/// 枚举类型',
  'pub enum Mode {',
  '    A,',
  '}',
  '',
  '/// 类型别名',
  'pub type SessionId = String;',
].join('\n');

describe('extractItemSnippet：native 声明形态补全', () => {
  it('TS `export declare const` 应按 op 命中', () => {
    expect(extractItemSnippet(NATIVE_TS_SOURCE, 'function', 'VERSION')).toBe(
      'export declare const VERSION: string;',
    );
  });

  it('TS `export type` / `export interface` 应按 type 命中', () => {
    expect(extractItemSnippet(NATIVE_TS_SOURCE, 'type', 'SessionId')).toBe(
      'export type SessionId = string;',
    );
    expect(extractItemSnippet(NATIVE_TS_SOURCE, 'type', 'Session')).toBe(
      'export interface Session {\n  id: string;\n}',
    );
  });

  it('Rust `pub enum` 应按 type 命中', () => {
    const snippet = extractItemSnippet(NATIVE_RUST_SOURCE, 'type', 'Mode');
    expect(snippet).toContain('pub enum Mode {');
    expect(snippet).toContain('/// 枚举类型');
  });

  it('Rust `pub type` 应按 type 命中', () => {
    const snippet = extractItemSnippet(NATIVE_RUST_SOURCE, 'type', 'SessionId');
    expect(snippet).toContain('pub type SessionId = String;');
    expect(snippet).toContain('/// 类型别名');
  });
});

describe('extractItemSnippet：未命中与旧伴生名', () => {
  it('名字不在源码 / 旧伴生名均应返回 null', () => {
    expect(extractItemSnippet(TS_SOURCE, 'type', 'Missing')).toBeNull();
    for (const retired of ['SessionProtocol', 'SessionConstructor', 'element_to_string']) {
      expect(
        extractItemSnippet(TS_SOURCE, 'type', retired),
        `旧伴生名 ${retired} 不成条目`,
      ).toBeNull();
    }
    for (const retired of ['WidgetProtocol', 'WidgetConstructor']) {
      expect(
        extractItemSnippet(RUST_SOURCE, 'type', retired),
        `旧伴生名 ${retired} 不成条目`,
      ).toBeNull();
    }
  });

  it('functionAlias 与旧伴生名退役：导出面与源码面零命中', () => {
    expect('functionAlias' in snippetModule).toBe(false);
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/lib/interface-snippet.ts'),
      'utf8',
    );
    for (const retired of ['functionAlias', 'Protocol', 'Constructor']) {
      expect(source, `interface-snippet.ts 零 ${retired}`).not.toContain(retired);
    }
  });
});

describe('extractItemSnippet：边界', () => {
  it('空源码应返回 null（不 panic）', () => {
    expect(extractItemSnippet('', 'function', 'load')).toBeNull();
    expect(extractItemSnippet('   \n\n  ', 'type', 'Session')).toBeNull();
  });

  it('无 `pub trait Ops` 块时 op 查不到应返回 null', () => {
    const source = ['/// 只有类型', 'pub struct Payload {', '    pub id: String,', '}'].join('\n');
    expect(extractItemSnippet(source, 'function', 'load')).toBeNull();
    expect(extractItemSnippet(source, 'type', 'Payload')).toContain('pub struct Payload');
  });

  it('同名两处（文件内重名非法态）应拼出两段完整片段而不抛异常', () => {
    const source = [
      'pub struct Dup {',
      '    pub a: String,',
      '}',
      '',
      'pub enum Dup {',
      '    A,',
      '}',
    ].join('\n');
    const snippet = extractItemSnippet(source, 'type', 'Dup');
    expect(snippet).toContain('pub struct Dup {');
    expect(snippet).toContain('pub enum Dup {');
  });

  it('注释块跨多行应连同声明整段抽出', () => {
    const source = [
      '/// 第一行说明',
      '/// 第二行说明',
      '/// 第三行说明',
      'fn multi_line(&self) -> String;',
    ].join('\n');
    const snippet = extractItemSnippet(source, 'function', 'multi_line');
    expect(snippet).toBe(source);
  });
});
