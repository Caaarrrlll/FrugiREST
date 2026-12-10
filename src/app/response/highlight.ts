// Pretty-printing and static highlighting for small payloads (stream rows), without creating
// an editor per row.

import { jsonLanguage } from '@codemirror/lang-json';
import { classHighlighter, highlightCode } from '@lezer/highlight';

export interface Span {
  text: string;
  /** `tok-*` classes from the lezer class highlighter, styled in styles.css. */
  cls: string;
}

/** Pretty JSON when the text parses as JSON, otherwise the text as-is. */
export function prettyText(text: string): { text: string; json: boolean } {
  try {
    return { text: JSON.stringify(JSON.parse(text), null, 2), json: true };
  } catch {
    return { text, json: false };
  }
}

export function highlightJson(code: string): Span[] {
  const spans: Span[] = [];
  highlightCode(
    code,
    jsonLanguage.parser.parse(code),
    classHighlighter,
    (text, cls) => spans.push({ text, cls }),
    () => spans.push({ text: '\n', cls: '' }),
  );
  return spans;
}
