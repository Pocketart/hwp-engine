/** The authors of the program, and the sentence that Hancom requires. The About window and the card in the status bar show them. */
import { t } from '../i18n/index.ts';

/**
 * Hancom requires this exact sentence in the user interface, the manual, the help and the source of a program that follows its published
 * documents: https://www.hancom.com/support/downloadCenter/hwpOwpml. Do not change it, and do not remove it from one of these places.
 */
export const HANCOM_NOTICE = '본 제품은 한글과컴퓨터의 한글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다.';

export function creditLines(): string[] {
  const notice = t('credits.notice.text');
  return [
    'rocket-hwp \u00A9 2026 Shaun "Hoseong" Cheon',
    t('credits.upstream.text'),
    ...(notice === HANCOM_NOTICE ? [] : [notice]),
    HANCOM_NOTICE,
  ];
}

export function createCredits(className: string): HTMLElement {
  const credits = document.createElement('div');
  credits.className = className;
  for (const line of creditLines()) {
    const row = document.createElement('div');
    row.textContent = line;
    if (line === HANCOM_NOTICE) row.lang = 'ko';
    credits.appendChild(row);
  }
  return credits;
}

/** Adds the card that opens when the pointer or the keyboard is on the button. A click opens the About window, also on a touch screen. */
export function installCredits(button: HTMLElement, openAbout: () => void): void {
  const card = createCredits('stb-credits-card');
  card.id = 'sb-credits-card';
  card.setAttribute('role', 'tooltip');
  button.setAttribute('aria-describedby', card.id);
  button.after(card);
  button.addEventListener('click', openAbout);
}
