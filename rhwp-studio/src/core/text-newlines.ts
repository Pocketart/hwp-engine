/**
 * 코어와 같은 LF 입력을 커서·문자 수·Undo가 함께 소비한다.
 * The rules are the same as in `normalize_text_newlines` of the engine: a vertical tab and a form
 * feed become a line break, and control characters that a document cannot hold are removed.
 */
export function normalizeTextNewlines(text: string): string {
  return /[\u0000-\u0008\u000b-\u001d]/.test(text)
    ? text.replace(/\r\n?|[\u000b\u000c]/g, '\n').replace(/[\u0000-\u0008\u000e-\u001d]/g, '')
    : text;
}
