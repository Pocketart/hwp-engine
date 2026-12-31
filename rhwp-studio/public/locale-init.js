// Sets the language and the direction of the interface before the first paint, and loads the texts before the program.
//
// The program decides the same in src/i18n/resolve.ts, but it starts later. A policy of an extension permits no script
// in the page itself. tests/i18n-locale-init.test.ts compares the decisions.
(() => {
  const languages = [
    'en', 'ko', 'zh-CN', 'zh-TW', 'ja', 'ru', 'ar', 'vi', 'es', 'fr', 'de', 'hi', 'bn', 'pt-BR', 'id', 'ur', 'tr',
  ];
  const rightToLeft = ['ar', 'ur'];
  const match = (tag) => {
    const [base, ...rest] = String(tag || '').trim().toLowerCase().split(/[-_]/);
    if (base === 'zh') {
      const traditional = rest.includes('hant')
        || (!rest.includes('hans') && rest.some((part) => ['tw', 'hk', 'mo'].includes(part)));
      return traditional ? 'zh-TW' : 'zh-CN';
    }
    const code = base === 'in' ? 'id' : base;
    return languages.find((language) => language.split('-')[0] === code);
  };
  const stored = () => {
    try {
      return localStorage.getItem('rhwp-locale');
    } catch {
      return null;
    }
  };
  const query = new URLSearchParams(location.search).get('lang');
  const locale = [query, stored(), ...(navigator.languages || [])].map(match).find(Boolean) || 'en';

  const root = document.documentElement;
  root.lang = locale;
  root.dir = rightToLeft.includes(locale) ? 'rtl' : 'ltr';
  // The page contains Korean texts. styles/base.css hides them until the texts of the other language are there.
  if (locale !== 'ko') root.setAttribute('data-texts', 'waiting');

  // vite-i18n.ts writes the names of the files here. A script that the parser of the page adds runs before the next module,
  // which is the program. A script that `append` adds can run after it, and the program must then wait.
  const files = JSON.parse(document.currentScript.dataset.catalogs || '{}');
  if (files[locale]) document.write(`<script type="module" crossorigin src="${files[locale]}"></script>`);
})();
