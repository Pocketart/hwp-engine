/** The short messages of the status bar. Each one goes away by itself. */
const SHOWN_MS = 5000;
let timer: ReturnType<typeof setTimeout> | undefined;

/** With `stays`, the message is for work that still runs. It stays until the next message. */
export function showStatusMessage(text: string, { stays = false } = {}): void {
  const place = document.getElementById('sb-message');
  if (!place) return;
  clearTimeout(timer);
  place.textContent = text;
  // Some work writes its progress into the element. Then this message is gone already.
  if (!stays) timer = setTimeout(() => { if (place.textContent === text) place.textContent = ''; }, SHOWN_MS);
}
