import { CELL_KEYS, letterOf } from './hancom-keys.ts';

export interface CellBlockCtrlShiftSContext {
  inCellSelectionMode: boolean;
  blockSumEnabled: boolean;
  saveAsEnabled: boolean;
}

export type ContextualShortcutResolution =
  | { kind: 'dispatch'; commandId: 'table:block-sum' | 'file:save-as' }
  | { kind: 'consume' }
  | null;

export type CellBlockLetterShortcutResolution =
  | { kind: 'dispatch'; commandId: string }
  | null;

type CellBlockLetterImeGuardState = 'idle' | 'armed' | 'composition';
type CellBlockLetterImeFollowupEvent = 'compositionstart' | 'input' | 'compositionend';

/**
 * 한글 IME의 물리 S/M keydown은 preventDefault 뒤에도 composition/input을 이어서 낼 수 있다.
 * 셀 명령으로 소비한 IME keydown만 arm하고, 그 한 조합 스트림을 문서 입력 경로에서 격리한다.
 */
export class CellBlockLetterImeGuard {
  private state: CellBlockLetterImeGuardState = 'idle';
  private ghostText = '';

  arm(
    event: Pick<KeyboardEvent, 'key' | 'isComposing' | 'keyCode'>,
  ): boolean {
    const imeOwned = /^[ㄱ-ㅣ]$/.test(event.key)
      || event.key === 'Process'
      || event.isComposing
      || event.keyCode === 229;
    this.state = imeOwned ? 'armed' : 'idle';
    this.ghostText = '';
    return imeOwned;
  }

  consume(eventType: CellBlockLetterImeFollowupEvent, text = ''): boolean {
    if (this.state === 'idle') {
      if (eventType === 'input' && this.ghostText && text === this.ghostText) {
        this.ghostText = '';
        return true;
      }
      if (eventType === 'input') this.ghostText = '';
      return false;
    }

    if (this.state === 'armed') {
      this.state = eventType === 'compositionstart' ? 'composition' : 'idle';
      if (eventType === 'compositionend' && text) this.ghostText = text;
      return true;
    }

    if (text) this.ghostText = text;
    if (eventType === 'compositionend') this.state = 'idle';
    return true;
  }

  reset(): void {
    this.state = 'idle';
    this.ghostText = '';
  }
}

/**
 * Ctrl/Cmd+Shift+S는 일반 문맥에서는 다른 이름으로 저장이지만, F5 셀 블록에서는
 * 한컴 호환 블록 합계다. embed처럼 Save As 소유권이 없는 프로파일에서는 후순위
 * 표 명령으로 우회하지 않고 브라우저 기본 동작만 막는다.
 */
export function resolveCellBlockCtrlShiftS(
  event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey'>,
  context: CellBlockCtrlShiftSContext,
): ContextualShortcutResolution {
  const ctrlOrMeta = event.ctrlKey || event.metaKey;
  const isS = event.key.toLowerCase() === 's'
    || event.key === 'ㄴ'
    || event.code.toLowerCase() === 'keys';

  if (!ctrlOrMeta || !event.shiftKey || event.altKey || !isS) return null;
  if (!context.inCellSelectionMode) return null;
  if (!context.saveAsEnabled) return { kind: 'consume' };
  if (context.blockSumEnabled) {
    return { kind: 'dispatch', commandId: 'table:block-sum' };
  }
  return { kind: 'dispatch', commandId: 'file:save-as' };
}

/**
 * A letter for the selected cells, in each input language. Shift is permitted, because it only makes a capital letter.
 * With Control, Command or Option, the key belongs to another command.
 */
export function resolveCellBlockLetterShortcut(
  event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey'>,
  context: { inCellSelectionMode: boolean },
): CellBlockLetterShortcutResolution {
  if (!context.inCellSelectionMode || event.ctrlKey || event.metaKey || event.altKey) return null;

  const commandId = CELL_KEYS[letterOf(event)];
  return commandId ? { kind: 'dispatch', commandId } : null;
}
