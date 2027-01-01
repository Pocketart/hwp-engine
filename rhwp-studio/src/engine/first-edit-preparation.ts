/** The place of the next edit, as far as the engine must know it. */
export interface EditPlace {
  section: number;
  /** In a table or a box. */
  inObject: boolean;
}

type Work = () => void;

const QUIET_MS = 150;
const whenIdle = (work: Work): void => {
  if (typeof requestIdleCallback === 'function') requestIdleCallback(work, { timeout: 2000 });
  else setTimeout(work);
};

/**
 * The engine opens a file without the data that makes the layout after an edit short. Thus the first letter that moves
 * a line in a long document would wait. This class asks for the data before it, while the person does not type.
 */
export class FirstEditPreparation {
  private timer: ReturnType<typeof setTimeout> | undefined;
  private last = '';
  private disposed = false;
  private readonly prepare: (place: EditPlace) => boolean;
  private readonly place: () => EditPlace | null;
  private readonly idle: (work: Work) => void;

  /** `prepare` does one step. Its answer says if there is one more. */
  constructor(
    prepare: (place: EditPlace) => boolean,
    place: () => EditPlace | null,
    idle: (work: Work) => void = whenIdle,
  ) {
    this.prepare = prepare;
    this.place = place;
    this.idle = idle;
  }

  caretMoved(): void {
    const place = this.place();
    const now = place ? `${place.section} ${place.inObject}` : '';
    if (now === this.last) return;
    this.last = now;
    this.pagesChanged();
  }

  pagesChanged(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.idle(() => this.step()), QUIET_MS);
  }

  dispose(): void {
    this.disposed = true;
    clearTimeout(this.timer);
  }

  private step(): void {
    const place = this.disposed ? null : this.place();
    if (place && this.prepare(place)) this.idle(() => this.step());
  }
}
