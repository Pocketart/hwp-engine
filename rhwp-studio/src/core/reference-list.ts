/** The list of the targets in the dialog 상호 참조: the search, and the same target after an edit. */
import type { ReferenceTarget } from './references.ts';

/** Letters without spaces and without case, because people write Korean with and without spaces. */
const plain = (text: string): string => text.normalize('NFKC').toLowerCase().replace(/\s+/gu, '');

export function findTargets(targets: readonly ReferenceTarget[], kind: ReferenceTarget['kind'], query: string): ReferenceTarget[] {
  const wanted = plain(query);
  return targets.filter((one) => one.kind === kind && (!wanted || plain(`${one.number}${one.text}`).includes(wanted)));
}

const samePlace = (one: ReferenceTarget, other: ReferenceTarget): boolean =>
  one.control === other.control && JSON.stringify(one.place) === JSON.stringify(other.place);

/** The chosen target in a list that is newer. An edit can move it or give it another number, but its text is the same. Undefined if two can be the right one. */
export function sameTarget(targets: readonly ReferenceTarget[], chosen: ReferenceTarget): ReferenceTarget | undefined {
  const alike = targets.filter((one) => one.kind === chosen.kind && one.text === chosen.text);
  const there = alike.find((one) => samePlace(one, chosen));
  if (there) return there;
  if (alike.length === 1) return alike[0];
  const numbered = alike.filter((one) => one.number === chosen.number);
  return numbered.length === 1 ? numbered[0] : undefined;
}
