import { detectPlatformKind, type PlatformKind } from '../engine/navigation-keymap.ts';
import { isMacKey, letterOf, MAC_KEYS, OBJECT_KEYS } from './hancom-keys.ts';

/** 키보드 단축키 정의 */
export interface ShortcutDef {
  /** 키 문자 (소문자). 예: 'z', 'b', '=', '-' */
  key: string;
  /** 물리 키 코드. IME 입력 중 key가 Process일 때 사용한다. 예: 'KeyJ' */
  code?: string;
  /** Ctrl (Windows) 또는 Meta (Mac) */
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  /** 특정 플랫폼에서만 활성화해야 하는 단축키 */
  platform?: PlatformKind;
}

/** 기본 단축키 → 커맨드 ID 매핑 */
export const defaultShortcuts: [ShortcutDef, string][] = [
  // Keys of Hancom's program for Windows that are not free on a Mac. `MAC_KEYS` has the keys for a Mac.
  [{ key: 'o', code: 'KeyO', alt: true, platform: 'other' }, 'file:open'],
  [{ key: 's', code: 'KeyS', alt: true, platform: 'other' }, 'file:save'],
  [{ key: 'p', code: 'KeyP', alt: true, platform: 'other' }, 'file:print'],
  [{ key: 'h', code: 'KeyH', ctrl: true, platform: 'other' }, 'edit:find-replace'],
  [{ key: 'insert', alt: true, platform: 'other' }, 'table:insert-row-col'],
  [{ key: 'insert', ctrl: true, platform: 'other' }, 'format:toggle-outline'],
  [{ key: 'insert', ctrl: true, shift: true, platform: 'other' }, 'format:toggle-numbering'],
  [{ key: 'delete', ctrl: true, shift: true, platform: 'other' }, 'format:toggle-bullet'],
  [{ key: 'numpadsubtract', code: 'NumpadSubtract', ctrl: true, platform: 'other' }, 'format:level-increase'],
  [{ key: 'numpadadd', code: 'NumpadAdd', ctrl: true, platform: 'other' }, 'format:level-decrease'],
  [{ key: 'p', code: 'KeyP', alt: true, shift: true, platform: 'other' }, 'format:superscript'],
  [{ key: 's', code: 'KeyS', alt: true, shift: true, platform: 'other' }, 'format:subscript'],
  [{ key: 'h', code: 'KeyH', ctrl: true, shift: true, platform: 'other' }, 'table:row-sum'],
  [{ key: 'j', code: 'KeyJ', ctrl: true, shift: true, platform: 'other' }, 'table:row-average'],
  [{ key: 'b', code: 'KeyB', ctrl: true, shift: true, platform: 'other' }, 'table:column-average'],
  [{ key: 'k', code: 'KeyK', ctrl: true, shift: true, platform: 'other' }, 'table:row-product'],
  // The same keys on each computer.
  [{ key: 'enter', ctrl: true }, 'table:insert-row-below'],
  [{ key: 'y', code: 'KeyY', alt: true }, 'edit:delete-line-end'],
  [{ key: 'f5', ctrl: true, alt: true }, 'format:indent-decrease'],
  [{ key: 'f6', ctrl: true, alt: true }, 'format:indent-increase'],
  [{ key: 'f2' }, 'edit:find'],
  [{ key: 'f1' }, 'help:shortcuts'],
  [{ key: 'f10', ctrl: true }, 'insert:symbols'],

  // 편집
  [{ key: 'z', ctrl: true }, 'edit:undo'],
  [{ key: 'z', ctrl: true, shift: true }, 'edit:redo'],
  [{ key: 'y', ctrl: true }, 'edit:redo'],
  // 한글 IME에서는 e.key가 'ㅁ' 또는 조합 중 'Process'가 되므로 물리 KeyA로 보정한다.
  [{ key: 'a', code: 'KeyA', ctrl: true }, 'edit:select-all'],

  [{ key: 'e', code: 'KeyE', ctrl: true }, 'edit:delete'],
  [{ key: 'ㄷ', ctrl: true }, 'edit:delete'],
  // macOS Option+C가 문자 입력으로 해석되어도 물리 C 키를 한컴 호환 모양 복사로 처리한다.
  [{ key: 'c', code: 'KeyC', alt: true }, 'edit:format-copy'],
  [{ key: 'ㅊ', alt: true }, 'edit:format-copy'],
  [{ key: 'c', code: 'KeyC', ctrl: true, shift: true }, 'edit:copy-plain'],
  // The key handler lets the browser start the paste, because a page can not read the clipboard without a question.
  [{ key: 'v', code: 'KeyV', ctrl: true, shift: true }, 'edit:paste-plain'],
  [{ key: 'v', code: 'KeyV', ctrl: true, alt: true }, 'edit:paste-special'],
  [{ key: 'v', code: 'KeyV', ctrl: true, alt: true, shift: true }, 'edit:paste-match'],

  // 파일
  [{ key: 'n', alt: true }, 'file:new-doc'],
  [{ key: 'ㅜ', alt: true }, 'file:new-doc'],
  [{ key: 'o', ctrl: true }, 'file:open'],
  [{ key: 'ㅐ', ctrl: true }, 'file:open'],
  // 놓치면 브라우저의 페이지 저장(HTML)이 열리므로 한글 IME('ㄴ'/Process)도 물리 KeyS로 잡는다.
  [{ key: 's', code: 'KeyS', ctrl: true }, 'file:save'],
  // [Task #833] Ctrl+Shift+S → 다른 이름으로 저장 (한글 IME 'ㄴ'/Process 도 함께).
  [{ key: 's', code: 'KeyS', ctrl: true, shift: true }, 'file:save-as'],
  [{ key: 'ㄴ', ctrl: true, shift: true }, 'file:save-as'],
  [{ key: 'p', ctrl: true }, 'file:print'],

  // 서식
  [{ key: 'b', ctrl: true }, 'format:bold'],
  [{ key: 'i', ctrl: true }, 'format:italic'],
  [{ key: 'u', ctrl: true }, 'format:underline'],
  [{ key: 'l', alt: true }, 'format:char-shape'],
  [{ key: 'ㄹ', alt: true }, 'format:char-shape'],
  [{ key: 't', alt: true }, 'format:para-shape'],
  [{ key: 'ㅅ', alt: true }, 'format:para-shape'],
  // [#3682] 개체 속성 — 커맨드(shortcutLabel 'P')는 정의돼 있었으나 단축키 매핑이
  // 없어 어떤 경로로도 실행되지 않았다(차트/그림/도형 공통). 개체 선택 상태에서만
  // canExecute 가 참이므로 본문 타이핑의 'p' 와 충돌하지 않는다.

  // 서식 – 스타일
  [{ key: 'f6' }, 'format:style-dialog'],

  // 쪽
  [{ key: 'f7' }, 'file:page-setup'],

  // 줌
  [{ key: '=', ctrl: true }, 'view:zoom-in'],
  [{ key: '+', ctrl: true }, 'view:zoom-in'],
  [{ key: '+', ctrl: true, shift: true }, 'view:zoom-in'],
  [{ key: '-', ctrl: true }, 'view:zoom-out'],
  [{ key: '0', ctrl: true }, 'view:zoom-100'],

  // 도구 상자 (한글 2024 호환)
  [{ key: 'f1', ctrl: true }, 'view:toolbox-basic'],

  // 검색
  [{ key: 'f', ctrl: true }, 'edit:find'],
  [{ key: 'f2', ctrl: true }, 'edit:find-replace'],
  [{ key: 'l', ctrl: true }, 'edit:find-again'],
  [{ key: 'v', alt: true, shift: true }, 'edit:compare-documents'],
  [{ key: 'h', code: 'KeyH', ctrl: true, alt: true, shift: true }, 'edit:document-history'],
  [{ key: 'h', ctrl: true, shift: true }, 'edit:document-history'],
  // macOS 영문 입력에서 Option+G의 key는 ©가 되지만 물리 키는 KeyG로 유지된다.
  [{ key: 'g', code: 'KeyG', alt: true }, 'edit:goto'],
  [{ key: 'ㅎ', alt: true }, 'edit:goto'],

  // 입력
  [{ key: 'f10', alt: true }, 'insert:symbols'],

  // 쪽
  [{ key: 'enter', ctrl: true }, 'page:break'],
  [{ key: 'enter', ctrl: true, shift: true }, 'page:column-break'],
  [{ key: 'enter', ctrl: true, alt: true }, 'page:col-settings'],
  [{ key: 'enter', alt: true, shift: true }, 'page:section-break'],

  // 줄간격
  [{ key: 'a', alt: true, shift: true }, 'format:line-spacing-decrease'],
  [{ key: 'ㅁ', alt: true, shift: true }, 'format:line-spacing-decrease'],
  [{ key: 'z', alt: true, shift: true }, 'format:line-spacing-increase'],
  [{ key: 'ㅋ', alt: true, shift: true }, 'format:line-spacing-increase'],

  // 글꼴 크기
  [{ key: 'e', alt: true, shift: true }, 'format:font-size-increase'],
  [{ key: 'ㄷ', alt: true, shift: true }, 'format:font-size-increase'],
  [{ key: 'r', alt: true, shift: true }, 'format:font-size-decrease'],
  [{ key: 'ㄱ', alt: true, shift: true }, 'format:font-size-decrease'],
  // 글꼴 크기 — Ctrl+]/[ (한컴 호환, 브라우저 충돌 없음)
  [{ key: ']', ctrl: true }, 'format:font-size-increase'],
  [{ key: '[', ctrl: true }, 'format:font-size-decrease'],

  // 장평/자간 (한컴 호환)
  [{ key: 'j', code: 'KeyJ', alt: true, shift: true }, 'format:char-ratio-decrease'],
  [{ key: 'ㅓ', alt: true, shift: true }, 'format:char-ratio-decrease'],
  [{ key: 'k', code: 'KeyK', alt: true, shift: true }, 'format:char-ratio-increase'],
  [{ key: 'ㅏ', alt: true, shift: true }, 'format:char-ratio-increase'],
  [{ key: 'n', code: 'KeyN', alt: true, shift: true }, 'format:char-spacing-decrease'],
  [{ key: 'ㅜ', alt: true, shift: true }, 'format:char-spacing-decrease'],
  [{ key: 'w', code: 'KeyW', alt: true, shift: true }, 'format:char-spacing-increase'],
  [{ key: 'ㅈ', alt: true, shift: true }, 'format:char-spacing-increase'],

  // 문단 정렬
  // Ctrl+Shift+L: 왼쪽 정렬 (브라우저 주소창 포커스이나 편집 영역에서 양보)
  [{ key: 'l', ctrl: true, shift: true }, 'format:align-left'],
  // Ctrl+Shift+M: 양쪽 정렬 (브라우저 충돌 없음)
  [{ key: 'm', ctrl: true, shift: true }, 'format:align-justify'],
  // Ctrl+Shift+R: 브라우저 강제새로고침 충돌 → Alt+Shift+H로 재매핑 (Alt+Shift+R은 글꼴크기축소)
  // Ctrl+Shift+C: 브라우저 요소검사 충돌 → Alt+Shift+C로 재매핑
  // Ctrl+Shift+T: 브라우저 탭복원 충돌 → Alt+Shift+T로 재매핑
  [{ key: 'h', alt: true, shift: true }, 'format:align-right'],   // 오른쪽 정렬 (재매핑, H=rigHt)
  [{ key: 'ㅗ', alt: true, shift: true }, 'format:align-right'],
  [{ key: 'c', alt: true, shift: true }, 'format:align-center'],  // 가운데 정렬 (재매핑)
  [{ key: 'ㅊ', alt: true, shift: true }, 'format:align-center'],
  [{ key: 'd', alt: true, shift: true }, 'format:align-distribute'], // 배분 정렬 (재매핑)
  [{ key: 'ㅇ', alt: true, shift: true }, 'format:align-distribute'],

  // 표
  [{ key: 'enter', alt: true }, 'table:insert-row-col'],
  [{ key: 'delete', alt: true }, 'table:delete-row-col'],
  [{ key: 'a', ctrl: true, shift: true }, 'table:block-avg'],
  [{ key: 'p', ctrl: true, shift: true }, 'table:block-product'],
];

/** Does the event have the key? On a Mac, `ctrl` is Control or Command. */
function matches(def: ShortcutDef, e: KeyboardEvent, platform: PlatformKind): boolean {
  if (def.platform && def.platform !== platform) return false;
  if (!!def.ctrl !== (e.ctrlKey || e.metaKey) || !!def.shift !== e.shiftKey || !!def.alt !== e.altKey) return false;
  return e.key.toLowerCase() === def.key || (!!def.code && (e.code ?? '').toLowerCase() === def.code.toLowerCase());
}

/** A key for a selected object has no modifiers other than Shift. */
function isObjectKey(text: string, e: KeyboardEvent): boolean {
  if (e.ctrlKey || e.metaKey || e.altKey) return false;
  return text.startsWith('⇧') ? e.shiftKey && e.key === text.slice(1) : !e.shiftKey && letterOf(e) === text.toLowerCase();
}

/**
 * The command of the key, or null. Some keys have two commands, for example one in a table and one in the text:
 * the first one that can run now gets the key.
 */
export function matchShortcut(
  e: KeyboardEvent,
  shortcuts: [ShortcutDef, string][],
  platform: PlatformKind = detectPlatformKind(),
  canRun: (command: string) => boolean = () => true,
): string | null {
  const found: string[] = [];
  if (platform === 'mac') for (const [key, command] of MAC_KEYS) if (isMacKey(key, e)) found.push(command);
  for (const [def, command] of shortcuts) if (matches(def, e, platform)) found.push(command);
  for (const [key, command] of OBJECT_KEYS) if (isObjectKey(key, e)) found.push(command);
  return found.find(canRun) ?? found[0] ?? null;
}
