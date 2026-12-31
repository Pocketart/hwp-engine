/**
 * The texts of the interface in the language of the user. `t('key')` gives a text.
 *
 * The editor loads only the catalog of the language in use. Other modules call `t()` while they load, so the catalog must be
 * there before them. In the page, `public/locale-init.js` loads it before the program. Without that script, or if it could
 * not load the file, this module waits for the catalog. A page around the editor then gets no answer to its first message,
 * because the browser reports the end of the load while the program waits.
 *
 * A catalog must import nothing. With an import from the main file, both files wait for each other.
 */

import { getLocale, hasCatalog, registerCatalog, setLocale, type Catalog } from './core.ts';
import { applyI18nToDom } from './dom.ts';
import { DEFAULT_LOCALE, type Locale } from './languages.ts';
import { collectBrowserSources, resolveLocale } from './resolve.ts';

export { formatMessage, getLocale, hasCatalog, hasTranslation, t, textIn, type Catalog, type MessageParams } from './core.ts';
export { applyI18nToDom, applyI18nToElement } from './dom.ts';
export { DEFAULT_LOCALE, directionOf, LANGUAGES, matchLocale, type Language, type Locale } from './languages.ts';

const CATALOGS: Record<Locale, () => Promise<{ default: Catalog }>> = {
  en: () => import('./locales/en.ts'),
  ko: () => import('./locales/ko.ts'),
  'zh-CN': () => import('./locales/zh-CN.ts'),
  'zh-TW': () => import('./locales/zh-TW.ts'),
  ja: () => import('./locales/ja.ts'),
  ru: () => import('./locales/ru.ts'),
  ar: () => import('./locales/ar.ts'),
  vi: () => import('./locales/vi.ts'),
  es: () => import('./locales/es.ts'),
  fr: () => import('./locales/fr.ts'),
  de: () => import('./locales/de.ts'),
  hi: () => import('./locales/hi.ts'),
  bn: () => import('./locales/bn.ts'),
  'pt-BR': () => import('./locales/pt-BR.ts'),
  id: () => import('./locales/id.ts'),
  ur: () => import('./locales/ur.ts'),
  tr: () => import('./locales/tr.ts'),
};

/** Loads the catalog of one more language, for example for a search under the names of two languages. */
export async function loadCatalog(locale: Locale): Promise<void> {
  if (!hasCatalog(locale)) registerCatalog(locale, (await CATALOGS[locale]()).default);
}

setLocale(resolveLocale(collectBrowserSources()));

/** A catalog that loads as a script of the page writes itself here. `vite-i18n.ts` adds this to each catalog. */
const loaded = (globalThis as { rhwpTexts?: Partial<Record<Locale, Catalog>> }).rhwpTexts?.[getLocale()];
if (loaded) {
  registerCatalog(getLocale(), loaded);
} else {
  try {
    await loadCatalog(getLocale());
  } catch (error) {
    // The computer can be offline, or a new version can have replaced the file. The editor starts in English.
    console.warn(`The texts in the language "${getLocale()}" did not load`, error);
    setLocale(DEFAULT_LOCALE);
    await loadCatalog(DEFAULT_LOCALE).catch(() => {});
  }
}

/** Puts the texts into the static markup. A second call changes nothing. */
export function initI18n(): Locale {
  applyI18nToDom();
  return getLocale();
}
