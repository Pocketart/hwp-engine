/**
 * The headings of a document, for the outline panel.
 *
 * A document has an outline if its paragraphs use the outline numbers of Hancom's program. Most real documents do not:
 * their authors type "제1장", "Ⅰ." or "□", or put the number and the title into a small table. For these documents the
 * headings come from such signs. This reads the text only, and needs about 20 ms for 250 pages.
 */
export interface Heading {
  /** 1 is the first level. */
  level: number;
  number: string;
  title: string;
  /** From 1. 0 is not known. */
  page: number;
  section: number;
  paragraph: number;
}

export interface TextParagraph { section: number; paragraph: number; text: string; table?: boolean }

const LONGEST_TITLE = 48;
/** Small signs of private fonts: 1 to 10 in a black square */
const BOXED_ONE = 0xf02b1;
const TITLE_AFTER = String.raw`\s*[.．:]?\s*(?=\S)`;

/**
 * The signs. `rank` is for signs that always have this order, for example a chapter before a section.
 * `under` is for a sign that divides another one: "2-1." is directly under "2.", also after a "□" of it.
 */
const SIGNS: { kind: string; rank?: number; under?: string; sign: RegExp }[] = [
  { kind: 'part', rank: 1, sign: /^제\s*\d{1,3}\s*[편부](?=[\s.:]|$)/ },
  { kind: 'chapter', rank: 2, sign: /^제\s*\d{1,3}\s*장(?=[\s.:]|$)/ },
  { kind: 'section', rank: 3, sign: /^제\s*\d{1,3}\s*절(?=[\s.:]|$)/ },
  { kind: 'annex', rank: 0, sign: /^[[<〔【]?\s*(붙임|별첨|별지|첨부|부록|참고)\s*(제?\s*\d{1,2}(-\d{1,2})?\s*호?)?\s*(서식)?\s*[\]>〕】]?(?=[\s.:]|$)/ },
  { kind: 'roman', rank: 2, sign: new RegExp(`^([Ⅰ-Ⅻ]{1,3}|[IVX]{1,4}(?=\\s*[.．]))${TITLE_AFTER}`) },
  { kind: 'boxed', sign: new RegExp(`^[\\u{${BOXED_ONE.toString(16)}}-\\u{${(BOXED_ONE + 9).toString(16)}}]${TITLE_AFTER}`, 'u') },
  { kind: 'number3', rank: 7, under: 'number2', sign: /^\d{1,2}[.-]\d{1,2}[.-]\d{1,2}[.．]?\s+(?=[^\d\s])/ },
  { kind: 'number2', rank: 6, under: 'number', sign: /^\d{1,2}[.-]\d{1,2}[.．]?\s+(?=[^\d\s])/ },
  { kind: 'number', rank: 5, sign: /^\d{1,2}[.．]\s*(?=[^\d\s.])/ },
  { kind: 'letter', sign: /^[가나다라마바사아자차카타파하][.．]\s*(?=\S)/ },
  { kind: 'square', sign: /^[□■❏◆]\s*(?=\S)/ },
];
/** In a small table, the first cell can be only the number: "1 | 모집 개요". */
const TABLE_NUMBER = /^([Ⅰ-Ⅻ]{1,3}|[IVX]{1,4}|\d{1,2})[.．]?\s+(?=[^\d\s])/;

/** A line of a table of contents ends with its page. */
const CONTENTS_LINE = /(\t|[·.…‥]{2,}|\s{3,})\s*\d{1,4}\s*$/;
/** "신청서를 제출한다." is an item of a list, not a title. */
const SENTENCE = /([다요까음임함됨것]\.|[,;])$/;

interface Sign { kind: string; rank?: number; under?: string }

/** The sign and the title of a paragraph, or null if it is not a heading. */
export function readHeading(text: string, table = false): (Sign & { number: string; title: string }) | null {
  if (text.length === 0 || CONTENTS_LINE.test(text)) return null;
  const line = text.replace(/[\s\ufffc]+/g, ' ').trim();
  const found: Sign & { sign: RegExp } | undefined = table && TABLE_NUMBER.test(line)
    ? { kind: 'table', rank: 0, sign: TABLE_NUMBER }
    : SIGNS.find(({ sign }) => sign.test(line));
  if (!found) return null;
  const sign = line.match(found.sign)![0];
  let title = line.slice(sign.length).replace(/^[\s.:]+/, '');
  // "□ 사업목적 : 참신한 아이디어 발굴을 통해 …" has the title before the colon.
  const colon = title.search(/\s*[:：]\s/);
  if (colon > 0 && (found.kind === 'square' || title.length > LONGEST_TITLE / 2)) title = title.slice(0, colon);
  title = title.trim();
  if (title.length > LONGEST_TITLE || SENTENCE.test(title) || (title.length === 0 && found.rank === undefined)) return null;
  const code = sign.codePointAt(0)!;
  const number = found.kind === 'square' ? '' : code >= BOXED_ONE ? String(code - BOXED_ONE + 1) : sign.trim();
  return { kind: found.kind, rank: found.rank, under: found.under, number, title };
}

/** Finds the headings and their levels. A new sign after a heading is one level below it. */
export function findHeadings(paragraphs: Iterable<TextParagraph>): Omit<Heading, 'page'>[] {
  const above: Sign[] = [];
  const headings = [];
  for (const { section, paragraph, text, table } of paragraphs) {
    const found = readHeading(text, table);
    if (!found) continue;
    const known = above.findIndex((sign) => sign.kind === found.kind);
    const parent = above.findIndex((sign) => sign.kind === found.under);
    if (known >= 0) above.length = known;
    else if (parent >= 0) above.length = parent + 1;
    else while (above.length > 0 && found.rank !== undefined && (above.at(-1)!.rank ?? -1) >= found.rank) above.pop();
    above.push(found);
    headings.push({ level: above.length, number: found.number, title: found.title, section, paragraph });
  }
  return headings;
}

/** The part of the engine that the outline reads. */
export interface OutlineSource {
  getOutlineNavigation(): Heading[];
  getSectionCount(): number;
  getParagraphCount(section: number): number;
  getParagraphLength(section: number, paragraph: number): number;
  getTextRange(section: number, paragraph: number, offset: number, count: number): string;
  getControlTextPositions(section: number, paragraph: number): number[];
  getTableDimensions(section: number, paragraph: number, control: number): { rowCount: number; cellCount: number };
  getTextInCell(section: number, paragraph: number, control: number, cell: number, cellParagraph: number, offset: number, count: number): string;
  getPageOfPosition(section: number, paragraph: number): { ok: boolean; page?: number };
}

/** The text of a table with one row and few cells: the title of a chapter in a frame. */
function textOfSmallTable(source: OutlineSource, section: number, paragraph: number): string {
  for (const control of source.getControlTextPositions(section, paragraph).keys()) {
    try {
      const { rowCount, cellCount } = source.getTableDimensions(section, paragraph, control);
      if (rowCount > 2 || cellCount > 5) return '';
      return Array.from({ length: cellCount }, (_, cell) => source.getTextInCell(section, paragraph, control, cell, 0, 0, LONGEST_TITLE + 12)).join(' ');
    } catch { /* This control is not a table. */ }
  }
  return '';
}

function* textOf(source: OutlineSource): Generator<TextParagraph> {
  for (let section = 0; section < source.getSectionCount(); section++) {
    const count = source.getParagraphCount(section);
    for (let paragraph = 0; paragraph < count; paragraph++) {
      const length = source.getParagraphLength(section, paragraph);
      const text = length > 0 ? source.getTextRange(section, paragraph, 0, Math.min(length, 160)) : '';
      if (text.trim().length > 0) yield { section, paragraph, text };
      else yield { section, paragraph, text: textOfSmallTable(source, section, paragraph), table: true };
    }
  }
}

/** The outline of the document. `found` says that the headings come from signs in the text. */
export function readOutline(source: OutlineSource): { headings: Heading[]; found: boolean } {
  const outline = source.getOutlineNavigation().filter((heading) => heading.title.trim().length > 0);
  if (outline.length > 0) return { headings: outline, found: false };
  const headings = findHeadings(textOf(source)).map((heading) => {
    const at = source.getPageOfPosition(heading.section, heading.paragraph);
    return { ...heading, page: at.ok ? (at.page ?? -1) + 1 : 0 };
  });
  return { headings, found: true };
}

/** The place of the last entry that passes. The entries are in order, so the first one that fails ends the search. */
export function lastPlace<T>(entries: readonly T[], passes: (entry: T) => boolean): number {
  const end = entries.findIndex((entry) => !passes(entry));
  return (end < 0 ? entries.length : end) - 1;
}

/** The place of the heading that a position belongs to: the last one that is not after it. -1 is before the first one. */
export function headingAt(headings: readonly Heading[], section: number, paragraph: number): number {
  return lastPlace(headings, (heading) => heading.section < section || (heading.section === section && heading.paragraph <= paragraph));
}

/** One heading of the list, with its state. */
export interface OutlineRow { heading: Heading; index: number; key: string; hasChildren: boolean; open: boolean }

/** A name for each heading that stays when text before it changes. A title that comes again gets a number. */
function keysOf(headings: readonly Heading[]): string[] {
  const seen = new Map<string, number>();
  return headings.map(({ number, title }) => {
    const name = `${number} ${title}`;
    seen.set(name, (seen.get(name) ?? 0) + 1);
    return `${name}#${seen.get(name)}`;
  });
}

/** How many levels a long outline shows at first, so that the list has not more than `most` lines. */
export function firstLevels(headings: readonly Heading[], most = 60): number {
  const deepest = headings.reduce((level, heading) => Math.max(level, heading.level), 1);
  for (let level = deepest; level > 1; level--) {
    if (headings.filter((heading) => heading.level <= level).length <= most) return level;
  }
  return 1;
}

/** The lines of the list. `choice` has the headings that the user opened or closed. */
export function outlineRows(headings: readonly Heading[], choice: ReadonlyMap<string, boolean>): OutlineRow[] {
  const levels = firstLevels(headings);
  const keys = keysOf(headings);
  const rows: OutlineRow[] = [];
  let hiddenBelow = Infinity;
  headings.forEach((heading, index) => {
    if (heading.level > hiddenBelow) return;
    hiddenBelow = Infinity;
    const hasChildren = (headings[index + 1]?.level ?? 0) > heading.level;
    const open = hasChildren && (choice.get(keys[index]) ?? heading.level < levels);
    if (hasChildren && !open) hiddenBelow = heading.level;
    rows.push({ heading, index, key: keys[index], hasChildren, open });
  });
  return rows;
}
