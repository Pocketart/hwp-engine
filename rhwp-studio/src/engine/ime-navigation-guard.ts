import type { NavigationKeyInput } from './navigation-keymap';

type KeyInput = NavigationKeyInput & { isComposing?: boolean; keyCode?: number; repeat?: boolean };
type TimedKey = Pick<NavigationKeyInput, 'code' | 'key'> & { timeStamp?: number };

/** One physical IME navigation key can be forwarded again after compositionend. */
export class ImeNavigationGuard {
  private held: NavigationKeyInput | null = null;
  private replayed = false;
  private time?: number;

  queue(input: NavigationKeyInput, time?: number): void {
    this.held = { ...input };
    this.time = time;
    this.replayed = false;
  }

  markReplayed(): void {
    // A keyup before compositionend must not suppress the next physical press.
    this.replayed = this.held !== null;
  }

  consume(input: KeyInput): boolean {
    if (!this.replayed || !this.held || input.isComposing || input.keyCode === 229) return false;
    const held = this.held;
    this.reset();
    return !input.repeat
      && (input.code || input.key) === (held.code || held.key)
      && input.shiftKey === held.shiftKey
      && input.ctrlKey === held.ctrlKey
      && input.metaKey === held.metaKey
      && input.altKey === held.altKey;
  }

  release(input: TimedKey): void {
    // Chrome on a Mac makes three events of one key: a keydown for the input method, a keyup after the syllable, and then the
    // real keydown. All three have the same time. The person still holds the key, so the real keydown is not a new one.
    if (this.replayed && this.time !== undefined && input.timeStamp === this.time) return;
    if (this.held && (input.code || input.key) === (this.held.code || this.held.key)) this.reset();
  }

  reset(): void {
    this.held = null;
    this.time = undefined;
    this.replayed = false;
  }
}
