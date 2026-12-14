import { describe, expect, it } from 'vite-plus/test';

import { extractItemSnippet, functionAlias } from './interface-snippet';

const TS_SOURCE = [
  '// 生成于 archi-api 0.1.0 —— 勿手改',
  '',
  'export interface Session {',
  '  id: string;',
  '}',
  '',
  'export interface Widget {',
  '  kind: string;',
  '  label: () => string;',
  '}',
  '',
  'export interface WidgetConstructor {',
  '  new (kind: string): Widget;',
  '  build (): string;',
  '}',
  '',
  'export type ElementToString = (payload: Session) => string;',
  '',
  '// 透传自 Backend.Core.Agent',
  "export type { AgentInput } from '../agent';",
].join('\n');

const RUST_SOURCE = [
  '// 生成于 archi-api 0.1.0 —— 勿手改',
  '',
  'use serde::{Deserialize, Serialize};',
  '',
  '/// 出线载荷：一个 id。',
  '#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]',
  'pub struct Payload {',
  '    pub id: String,',
  '}',
  '',
  '/// 内部 class',
  '#[derive(Debug, Clone)]',
  'pub struct Widget {',
  '    pub(crate) kind: String,',
  '}',
  '',
  'pub trait WidgetProtocol {',
  '    fn label(&self) -> String;',
  '    fn new(kind: &str) -> Widget;',
  '}',
  '',
  'impl Payload {',
  '    pub fn new() -> Self {',
  '        Self',
  '    }',
  '}',
  '',
  '// 透传自 Backend.Core.Agent',
  'pub use crate::agent::AgentInput;',
  '',
  '// 函数类型别名',
  'pub type ElementToString = fn(Payload) -> String;',
  '',
  '// 签名见证',
  'const _: ElementToString = super::element_to_string;',
].join('\n');

describe('extractItemSnippet：TS 生成物', () => {
  it('类型条目应抽出其 interface 段落', () => {
    expect(extractItemSnippet(TS_SOURCE, 'type', 'Session')).toBe(
      'export interface Session {\n  id: string;\n}',
    );
  });

  it('class 条目应同时抽出实例 interface 与 Constructor interface', () => {
    const snippet = extractItemSnippet(TS_SOURCE, 'class', 'Widget');
    expect(snippet).toContain('export interface Widget {');
    expect(snippet).toContain('export interface WidgetConstructor {');
    expect(snippet).not.toContain('export interface Session');
  });

  it('函数条目应按别名 PascalCase 抽出 `export type <F>`', () => {
    expect(extractItemSnippet(TS_SOURCE, 'function', 'element_to_string')).toBe(
      'export type ElementToString = (payload: Session) => string;',
    );
  });

  it('透传条目应抽出 `export type { X } from` 及其注释', () => {
    const snippet = extractItemSnippet(TS_SOURCE, 'reexport', 'AgentInput');
    expect(snippet).toContain('// 透传自 Backend.Core.Agent');
    expect(snippet).toContain("export type { AgentInput } from '../agent';");
  });

  it('未命中应返回 null', () => {
    expect(extractItemSnippet(TS_SOURCE, 'type', 'Missing')).toBeNull();
  });
});

describe('extractItemSnippet：Rust 生成物', () => {
  it('类型条目应带 doc 注释与 derive 一并抽出', () => {
    const snippet = extractItemSnippet(RUST_SOURCE, 'type', 'Payload');
    expect(snippet).toContain('/// 出线载荷：一个 id。');
    expect(snippet).toContain('#[derive(');
    expect(snippet).toContain('pub struct Payload {');
    expect(snippet).toContain('impl Payload {');
    expect(snippet).not.toContain('pub struct Widget');
  });

  it('class 条目应抽出 struct 与 Protocol trait', () => {
    const snippet = extractItemSnippet(RUST_SOURCE, 'class', 'Widget');
    expect(snippet).toContain('pub struct Widget {');
    expect(snippet).toContain('pub trait WidgetProtocol {');
    expect(snippet).not.toContain('pub struct Payload');
  });

  it('函数条目应抽出类型别名与见证行', () => {
    const snippet = extractItemSnippet(RUST_SOURCE, 'function', 'element_to_string');
    expect(snippet).toContain('pub type ElementToString = fn(Payload) -> String;');
    expect(snippet).toContain('const _: ElementToString = super::element_to_string;');
  });

  it('透传条目应抽出 `pub(crate) use` / `pub use` 行', () => {
    const snippet = extractItemSnippet(RUST_SOURCE, 'reexport', 'AgentInput');
    expect(snippet).toContain('pub use crate::agent::AgentInput;');
  });
});

describe('functionAlias：与后端命名同算法', () => {
  it('按下划线分段逐段大写首字符；无下划线只大写首字符', () => {
    expect(functionAlias('element_to_string')).toBe('ElementToString');
    expect(functionAlias('load')).toBe('Load');
    expect(functionAlias('archi_rel_dir')).toBe('ArchiRelDir');
    expect(functionAlias('')).toBe('');
  });
});
