/**
 * The texts of the interface, without the document of the browser.
 *
 * A text comes from the catalog of the current language, then from the English catalog, and at last it is the key.
 */

import { DEFAULT_LOCALE, type Locale } from './languages.ts';

/** A flat table of keys and texts. */
export type Catalog = Readonly<Record<string, string>>;

/** The values for the names in a text: `{name}`. A value of `undefined` shows as the word, as in a template. */
export type MessageParams = Readonly<Record<string, string | number | undefined>>;

const catalogs = new Map<Locale, Catalog>();

let currentLocale: Locale = DEFAULT_LOCALE;

/** Adds the catalog of a language, or replaces it. */
export function registerCatalog(locale: Locale, catalog: Catalog): void {
  catalogs.set(locale, catalog);
}

export function hasCatalog(locale: Locale): boolean {
  return catalogs.has(locale);
}

/** Removes all catalogs, for a test. */
export function resetCatalogs(): void {
  catalogs.clear();
  currentLocale = DEFAULT_LOCALE;
}

export function getLocale(): Locale {
  return currentLocale;
}

export function setLocale(locale: Locale): void {
  currentLocale = locale;
}

/** Puts the values into a text. A name without a value stays as it is. */
export function formatMessage(template: string, params?: MessageParams): string {
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name: string) =>
    Object.prototype.hasOwnProperty.call(params, name) ? String(params[name]) : whole);
}

/** The text of a key in the current language. It never throws. */
export function t(key: string, params?: MessageParams): string {
  const text = catalogs.get(currentLocale)?.[key] ?? catalogs.get(DEFAULT_LOCALE)?.[key];
  return text === undefined ? key : formatMessage(text, params);
}

/** The text of a key in one language, for example for a search under two names. */
export function textIn(locale: Locale, key: string): string | undefined {
  return catalogs.get(locale)?.[key];
}

/** Tells whether the catalog of a language has a text of its own for a key. */
export function hasTranslation(key: string, locale: Locale = currentLocale): boolean {
  return catalogs.get(locale)?.[key] !== undefined;
}
