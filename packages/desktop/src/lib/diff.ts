import { diffArrays, diffWordsWithSpace } from 'diff';

interface DiffSegment {
  text: string;
  changed: boolean;
}

export interface DiffRow {
  kind: 'same' | 'removed' | 'added';
  /** 行在源文本（removed / same 取旧文本，added 取新文本）中的下标 */
  lineIndex: number;
  segments: Array<{ text: string; changed: boolean }>;
}

function toLines(text: string): string[] {
  if (text === '') return [];
  const body = text.endsWith('\n') ? text.slice(0, -1) : text;
  return body.split('\n');
}

function wordSegments(oldLine: string, newLine: string, side: 'old' | 'new'): DiffSegment[] {
  const segments: DiffSegment[] = [];
  for (const part of diffWordsWithSpace(oldLine, newLine)) {
    if (side === 'old' && part.added) continue;
    if (side === 'new' && part.removed) continue;
    if (part.value === '') continue;
    const changed = side === 'old' ? Boolean(part.removed) : Boolean(part.added);
    const last = segments.at(-1);
    if (last !== undefined && last.changed === changed) {
      last.text += part.value;
    } else {
      segments.push({ text: part.value, changed });
    }
  }
  return segments;
}

function sameRow(line: string, lineIndex: number): DiffRow {
  return { kind: 'same', lineIndex, segments: [{ text: line, changed: false }] };
}

function hunkRows(
  removed: string[],
  added: string[],
  oldStart: number,
  newStart: number,
): DiffRow[] {
  const paired = removed.length === added.length && removed.length > 0;
  const removedRows = removed.map((line, offset): DiffRow => {
    const counterpart = paired ? added[offset] : undefined;
    return {
      kind: 'removed',
      lineIndex: oldStart + offset,
      segments:
        counterpart === undefined
          ? [{ text: line, changed: false }]
          : wordSegments(line, counterpart, 'old'),
    };
  });
  const addedRows = added.map((line, offset): DiffRow => {
    const counterpart = paired ? removed[offset] : undefined;
    return {
      kind: 'added',
      lineIndex: newStart + offset,
      segments:
        counterpart === undefined
          ? [{ text: line, changed: false }]
          : wordSegments(counterpart, line, 'new'),
    };
  });
  return [...removedRows, ...addedRows];
}

/** 旧 / 新文本 → 对齐后的行序列（行级 diff + 等行数改动块的行内词级标记） */
export function diffRows(oldText: string, newText: string): DiffRow[] {
  const changes = diffArrays(toLines(oldText), toLines(newText));
  const rows: DiffRow[] = [];
  let oldIndex = 0;
  let newIndex = 0;
  let cursor = 0;
  while (cursor < changes.length) {
    const change = changes[cursor];
    if (change === undefined) break;
    if (!change.added && !change.removed) {
      for (const line of change.value) {
        rows.push(sameRow(line, oldIndex));
        oldIndex += 1;
        newIndex += 1;
      }
      cursor += 1;
      continue;
    }
    const removed: string[] = [];
    const added: string[] = [];
    while (cursor < changes.length) {
      const current = changes[cursor];
      if (current === undefined || (!current.added && !current.removed)) break;
      if (current.removed) removed.push(...current.value);
      else added.push(...current.value);
      cursor += 1;
    }
    rows.push(...hunkRows(removed, added, oldIndex, newIndex));
    oldIndex += removed.length;
    newIndex += added.length;
  }
  return rows;
}
