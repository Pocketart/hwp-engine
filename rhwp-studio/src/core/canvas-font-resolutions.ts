import { fontPolicyRevision } from './font-policy.ts';

/** More CSS fonts than the pages of a long document use. */
const MAX_FONTS = 4096;

/**
 * Keeps the CSS font that the browser gets for each CSS font of the engine.
 *
 * A page sets the same few fonts again for each letter that a person types, and to resolve one takes about 1 ms. The
 * answers stay until the font policy changes. Each font session of a host has its own answers, because it has its own
 * font programs.
 */
export class CanvasFontResolutions {
  private revision = -1;
  private readonly sessions = new Map<object | null, Map<string, string>>();

  private readonly resolveFont: (font: string) => string;
  private readonly session: () => object | null;

  constructor(resolveFont: (font: string) => string, session: () => object | null = () => null) {
    this.resolveFont = resolveFont;
    this.session = session;
  }

  resolve(font: string): string {
    const revision = fontPolicyRevision();
    if (revision !== this.revision) {
      this.sessions.clear();
      this.revision = revision;
    }
    const session = this.session();
    let known = this.sessions.get(session);
    if (!known) this.sessions.set(session, known = new Map());
    const before = known.get(font);
    if (before !== undefined) return before;
    const resolved = this.resolveFont(font);
    if (known.size >= MAX_FONTS) known.clear();
    known.set(font, resolved);
    return resolved;
  }
}
