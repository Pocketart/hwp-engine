/**
 * Counts the changes of everything that decides which font a font name gives: the substitutions of the document, the
 * fonts of the computer, the loaded font programs and the fonts of the host.
 *
 * An answer about a font name is correct while this number is the same. Each place that changes one of these things
 * calls `fontPolicyChanged()`.
 */
let revision = 0;

export function fontPolicyRevision(): number { return revision; }

export function fontPolicyChanged(): void { revision += 1; }
