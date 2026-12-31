/**
 * The languages of the interface, and the match between a language of the system and one of them.
 *
 * A new language needs a row here, a catalog in `locales/` and a row in `public/locale-init.js`.
 */

/** Each language with the name that its own speakers use. English is first, the other rows have the order of a list. */
const LIST = [
  { id: 'en', name: 'English' },
  { id: 'ko', name: '한국어' },
  { id: 'zh-CN', name: '简体中文' },
  { id: 'zh-TW', name: '繁體中文' },
  { id: 'ja', name: '日本語' },
  { id: 'ru', name: 'Русский' },
  { id: 'ar', name: 'العربية', rightToLeft: true },
  { id: 'vi', name: 'Tiếng Việt' },
  { id: 'es', name: 'Español' },
  { id: 'fr', name: 'Français' },
  { id: 'de', name: 'Deutsch' },
  { id: 'hi', name: 'हिन्दी' },
  { id: 'bn', name: 'বাংলা' },
  { id: 'pt-BR', name: 'Português (Brasil)' },
  { id: 'id', name: 'Bahasa Indonesia' },
  { id: 'ur', name: 'اردو', rightToLeft: true },
  { id: 'tr', name: 'Türkçe' },
] as const;

export type Locale = (typeof LIST)[number]['id'];

export interface Language {
  readonly id: Locale;
  /** The name of the language in the language. */
  readonly name: string;
  readonly rightToLeft?: boolean;
}

export const LANGUAGES: readonly Language[] = LIST;

/** The language of a system that has none of the languages. A text without a translation is in this language too. */
export const DEFAULT_LOCALE: Locale = 'en';

/** The direction of the interface in a language. */
export function directionOf(locale: Locale): 'ltr' | 'rtl' {
  return LANGUAGES.find((language) => language.id === locale)?.rightToLeft ? 'rtl' : 'ltr';
}

/**
 * The language of the interface for a language tag, for example `es` for `es-MX` and `zh-TW` for `zh-Hant-HK`.
 * It is null if the interface does not have the language.
 */
export function matchLocale(tag: string | null | undefined): Locale | null {
  const [base, ...rest] = (tag ?? '').trim().toLowerCase().split(/[-_]/);
  if (base === 'zh') {
    const traditional = rest.includes('hant')
      || (!rest.includes('hans') && rest.some((part) => ['tw', 'hk', 'mo'].includes(part)));
    return traditional ? 'zh-TW' : 'zh-CN';
  }
  const code = base === 'in' ? 'id' : base; // old systems name Indonesian "in"
  return LANGUAGES.find((language) => language.id.split('-')[0] === code)?.id ?? null;
}
