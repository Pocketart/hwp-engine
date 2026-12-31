/** Hancom's 문서 통계, or the word count of Word and Google Docs. */
export interface DocumentCounts {
  characters: number;
  charactersWithoutSpaces: number;
  words: number;
  pages: number;
  tables: number;
  pictures: number;
  textBoxes: number;
}

/** Counts the text. The end of a paragraph is no character, and a word is what stands between two spaces. */
export function countText(text: string): Pick<DocumentCounts, 'characters' | 'charactersWithoutSpaces' | 'words'> {
  let characters = 0;
  let spaces = 0;
  let words = 0;
  let inWord = false;
  // One pass, because a report can have a million characters.
  for (const letter of text) {
    if (letter === '\r' || letter === '\n') { inWord = false; continue; }
    characters += 1;
    if (/\s/.test(letter)) { spaces += 1; inWord = false; continue; }
    if (!inWord) words += 1;
    inWord = true;
  }
  return { characters, charactersWithoutSpaces: characters - spaces, words };
}

/** The summary of a new document. The date is a text in the words of Hancom's program, because a file keeps it as a text. */
export function newDocumentSummary(now: Date): { author: string; lastSavedBy: string; createdAt: string; lastSavedAt: string; date: string } {
  const time = now.toISOString().replace(/\.\d+Z$/, 'Z');
  const two = (value: number) => String(value).padStart(2, '0');
  const day = '일월화수목금토'[now.getDay()];
  const date = `${now.getFullYear()}년 ${now.getMonth() + 1}월 ${now.getDate()}일 ${day}요일 ${now.getHours() < 12 ? '오전' : '오후'} ${now.getHours() % 12 || 12}:${two(now.getMinutes())}:${two(now.getSeconds())}`;
  return { author: '', lastSavedBy: '', createdAt: time, lastSavedAt: time, date };
}
