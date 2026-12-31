/** The six things that a page can hide, in the order of the engine. */
export const PAGE_HIDE_KEYS = ['hideHeader', 'hideFooter', 'hideMasterPage', 'hideBorder', 'hideFill', 'hidePageNum'] as const;

export type PageHide = Record<(typeof PAGE_HIDE_KEYS)[number], boolean>;

/** The last control on a page decides. A page without one hides nothing. */
export function pageHideOf(hides: Partial<PageHide>[]): PageHide {
  const last = hides.at(-1);
  return Object.fromEntries(PAGE_HIDE_KEYS.map((key) => [key, last?.[key] === true])) as PageHide;
}

/** Hides these parts. If all of them are hidden already, it shows them again. The other parts stay. */
export function toggledPageHide(now: PageHide, keys: readonly (keyof PageHide)[]): PageHide {
  const hide = !keys.every((key) => now[key]);
  return { ...now, ...Object.fromEntries(keys.map((key) => [key, hide])) };
}
