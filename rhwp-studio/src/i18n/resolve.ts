/**
 * Decides the language of the interface: the `lang` of the address, then the choice of the user, then the first language
 * of the system that the interface has, then English.
 *
 * `public/locale-init.js` makes the same decision before the first paint. `tests/i18n-locale-init.test.ts` compares them.
 */

import { DEFAULT_LOCALE, matchLocale, type Locale } from './languages.ts';

/** The entry of the choice of the user in the storage of the browser. Without it, the system decides. */
export const LOCALE_STORAGE_KEY = 'rhwp-locale';

/** The name of the language in the address, for a page that contains the editor. */
export const LOCALE_QUERY_PARAM = 'lang';

export interface LocaleSources {
  /** The query of the address, as `location.search`. */
  search?: string | null;
  /** The choice of the user. */
  stored?: string | null;
  /** The languages of the system in their order, as `navigator.languages`. */
  system?: readonly string[] | null;
}

export function resolveLocale({ search, stored, system }: LocaleSources): Locale {
  for (const tag of [new URLSearchParams(search ?? '').get(LOCALE_QUERY_PARAM), stored, ...(system ?? [])]) {
    const locale = matchLocale(tag);
    if (locale) return locale;
  }
  return DEFAULT_LOCALE;
}

export function collectBrowserSources(): LocaleSources {
  return {
    search: typeof location === 'undefined' ? null : location.search,
    stored: readStoredLocale(),
    system: systemLanguages(),
  };
}

export function systemLanguages(): readonly string[] {
  return typeof navigator === 'undefined' ? [] : navigator.languages ?? [];
}

/** The choice of the user, or null if the system decides or the browser has no storage. */
export function readStoredLocale(): Locale | null {
  try {
    return matchLocale(localStorage.getItem(LOCALE_STORAGE_KEY));
  } catch {
    return null;
  }
}

/** Keeps the choice of the user. With null, the system decides. A browser without storage does not keep it. */
export function storeLocale(locale: Locale | null): void {
  try {
    if (locale) localStorage.setItem(LOCALE_STORAGE_KEY, locale);
    else localStorage.removeItem(LOCALE_STORAGE_KEY);
  } catch {
    /* no storage */
  }
}
