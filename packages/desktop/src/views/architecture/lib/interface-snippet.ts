import type { SurfaceItemKind } from './surface-items';

/** 正则转义（标识符只含 ASCII 字母数字下划线，但转义保持通用）。 */
function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * 函数类型别名 `<F>` 的派生算法（与后端 `naming::pascal_case` 逐字同源）：
 * 按 `_` 分段、每段首字符大写后拼接；无 `_` 时只大写首字符。
 */
export function functionAlias(name: string): string {
  const segments = name.split('_').filter((segment) => segment.length > 0);
  if (segments.length === 0) return name;
  return segments.map((segment) => segment.charAt(0).toUpperCase() + segment.slice(1)).join('');
}

/** 条目在生成物里可能出现的声明名（class 伴生 Protocol / Constructor 同取）。 */
function candidateNames(kind: SurfaceItemKind, name: string): string[] {
  if (kind === 'class') return [name, `${name}Protocol`, `${name}Constructor`];
  if (kind === 'function') return [functionAlias(name)];
  return [name];
}

/** 生成物里一个段落的声明行匹配式（TS 与 Rust 两侧形态，含透传）。 */
function declarationPatterns(id: string, kind: SurfaceItemKind): RegExp[] {
  const escaped = escapeRegExp(id);
  const patterns = [
    new RegExp(`^pub\\s+(?:struct|enum|trait|type)\\s+${escaped}(?:\\b|\\s|=|;|\\{|\\(|<)`),
    new RegExp(`^export\\s+(?:interface|type)\\s+${escaped}\\b`),
    new RegExp(`^impl\\s+${escaped}\\b`),
    new RegExp(`^const\\s+_:\\s+${escaped}\\b`),
  ];
  if (kind === 'reexport') {
    patterns.push(new RegExp(`^(?:pub|pub\\(crate\\))\\s+use\\s+\\S+::${escaped};`));
    patterns.push(new RegExp(`^export\\s+type\\s+\\{.*\\b${escaped}\\b`));
  }
  return patterns;
}

function paragraphDeclares(paragraph: string, patterns: RegExp[]): boolean {
  return paragraph.split(/\r?\n/).some((line) => {
    const trimmed = line.trim();
    return patterns.some((pattern) => pattern.test(trimmed));
  });
}

/**
 * 生成物全文 → 该条目所在的段落集合（以空行分段；文档注释 / derive 行与声明同一段，
 * 随段落一并保留）。找不到任何段落 → `null`。
 */
export function extractItemSnippet(
  source: string,
  kind: SurfaceItemKind,
  name: string,
): string | null {
  const patterns = candidateNames(kind, name).flatMap((id) => declarationPatterns(id, kind));
  const paragraphs = source
    .split(/\r?\n\r?\n+/)
    .map((paragraph) => paragraph.trim())
    .filter((paragraph) => paragraph.length > 0);
  const matched = paragraphs.filter((paragraph) => paragraphDeclares(paragraph, patterns));
  return matched.length === 0 ? null : matched.join('\n\n');
}
