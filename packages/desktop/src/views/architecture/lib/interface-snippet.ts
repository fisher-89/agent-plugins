import type { SurfaceItemKind } from './surface-items';

/** 正则转义（标识符只含 ASCII 字母数字下划线，但转义保持通用）。 */
function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/** 协议里一个条目的声明行匹配式（Rust / TS 两侧的 native 写法，含 reexport）。 */
function declarationPatterns(name: string, kind: SurfaceItemKind): RegExp[] {
  const escaped = escapeRegExp(name);
  if (kind === 'function') {
    // Rust op 在 `trait Ops { … }` 块内以 `fn <name>(` 出现（`pub` 与否均可）；TS op 是 `export declare`。
    return [
      new RegExp(`(?:^|\\s)fn\\s+${escaped}\\s*[(<]`),
      new RegExp(`^export\\s+declare\\s+(?:function|const)\\s+${escaped}\\b`),
    ];
  }
  if (kind === 'class') {
    return [
      new RegExp(`^pub\\s+(?:struct|enum)\\s+${escaped}\\b`),
      new RegExp(`^export\\s+declare\\s+class\\s+${escaped}\\b`),
    ];
  }
  if (kind === 'reexport') {
    return [
      new RegExp(`^pub\\s+use\\s+\\S+::\\{?\\s*${escaped}\\b`),
      new RegExp(`^export\\s+type\\s+\\{[^}]*\\b${escaped}\\b[^}]*\\}\\s+from\\s+`),
    ];
  }
  return [
    new RegExp(`^pub\\s+(?:struct|enum|trait|type)\\s+${escaped}\\b`),
    new RegExp(`^export\\s+(?:interface|type)\\s+${escaped}\\b`),
  ];
}

function paragraphDeclares(paragraph: string, patterns: RegExp[]): boolean {
  return paragraph.split(/\r?\n/).some((line) => {
    const trimmed = line.trim();
    return patterns.some((pattern) => pattern.test(trimmed));
  });
}

/**
 * 协议全文 → 该条目所在的段落集合（以空行分段；文档注释 / 属性行与声明同一段，随段落
 * 一并保留）。找不到任何段落 → `null`。
 */
export function extractItemSnippet(
  source: string,
  kind: SurfaceItemKind,
  name: string,
): string | null {
  const patterns = declarationPatterns(name, kind);
  const paragraphs = source
    .split(/\r?\n\r?\n+/)
    .map((paragraph) => paragraph.trim())
    .filter((paragraph) => paragraph.length > 0);
  const matched = paragraphs.filter((paragraph) => paragraphDeclares(paragraph, patterns));
  return matched.length === 0 ? null : matched.join('\n\n');
}
