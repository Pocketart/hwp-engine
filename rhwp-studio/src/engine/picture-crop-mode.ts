/**
 * The crop mode of the editor. It shows the full picture over the page, with the parts that go away dim,
 * and eight handles. Enter or a click outside confirms, Escape cancels. The document changes one time, at the end.
 */
import type { EventBus } from '@/core/event-bus';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { ObjectPropsRef } from './object-props';
import { t } from '../i18n/index.ts';
import { showToast } from '../ui/toast.ts';
import {
  cropCuts, cropView, dragCropWindow, isCropped,
  type CropBox, type CropCuts, type CropView, type PictureCropValues,
} from './picture-crop.ts';
import { getRotatedCursor } from './picture-resize.ts';

export type CropRef = ObjectPropsRef & { noteRef?: unknown; pageIndex?: number };

/** What the crop mode needs from the editor. */
export interface CropHost {
  container: HTMLElement;
  wasm: WasmBridge;
  eventBus: EventBus;
  zoom(): number;
  /** The upper left corner of a page in the scrolled content, in pixels of the screen. */
  pageOrigin(pageIndex: number): { x: number; y: number };
  selectedPicture(): CropRef | null;
  boxOf(ref: CropRef): { pageIndex: number; x: number; y: number; w: number; h: number } | null;
  /** One undo step. */
  record(name: string, change: (wasm: WasmBridge) => boolean): void;
  hideSelection(): void;
  showSelection(): void;
  focusEditor(): void;
  /** Gives a shortcut to the editor, after the crop ended. */
  sendKey(event: KeyboardEvent): void;
}

const HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];
/** Mouse clicks on these elements do not end the crop: its own buttons, and the zoom at the foot of the window. */
const KEEPS_CROP = '[data-cmd^="insert:picture-crop"], #status-bar';

interface ActiveCrop {
  ref: CropRef;
  crop: PictureCropValues;
  pageIndex: number;
  frame: CropBox;
  view: CropView;
  window: CropBox;
  layer: HTMLDivElement;
  picture: HTMLDivElement;
  hole: HTMLDivElement;
  handles: Map<string, HTMLDivElement>;
  url: string;
  stop: AbortController;
}

/** Why the selected object cannot get a crop, as a message for the user. */
function refusalMessage(reason: string): string {
  switch (reason) {
    case 'rotated': return t('ui.pictureCrop.rotated');
    case 'protected': return t('ui.pictureCrop.protected');
    case 'relativeSize': return t('ui.pictureCrop.relativeSize');
    case 'noImage': return t('ui.pictureCrop.noImage');
    default: return t('ui.pictureCrop.notHere');
  }
}

export class PictureCropMode {
  private active: ActiveCrop | null = null;

  constructor(private readonly host: CropHost) {}

  get isActive(): boolean { return this.active !== null; }

  /** The button starts the crop, and a second click confirms it. */
  toggle(): void {
    if (this.active) this.confirm();
    else this.start();
  }

  start(): void {
    if (this.active) return;
    const ref = this.host.selectedPicture();
    const crop = ref && this.read(ref);
    const box = ref && this.host.boxOf(ref);
    if (!ref || !crop || !box) return;
    let url: string;
    try {
      const bytes = this.host.wasm.getPictureCropImage(ref);
      // The browser finds the format of a bitmap itself, but it needs the name of the SVG format.
      const type = bytes[0] === 0x3c ? 'image/svg+xml' : '';
      url = URL.createObjectURL(new Blob([bytes as BlobPart], { type }));
    } catch (error) {
      console.warn('[PictureCropMode] The picture has no data:', error);
      showToast({ message: refusalMessage('noImage'), durationMs: 5000 });
      return;
    }
    const frame = { x: box.x, y: box.y, w: box.w, h: box.h };
    const view = cropView(crop, frame);
    const { layer, picture, hole, handles } = this.createLayer(url, crop);
    const stop = new AbortController();
    this.active = {
      ref, crop, pageIndex: box.pageIndex, frame, view, window: view.window, layer, picture, hole, handles, url, stop,
    };
    const { signal } = stop;
    document.addEventListener('pointerdown', (event) => this.onPointerDown(event), { capture: true, signal });
    window.addEventListener('keydown', (event) => this.onKeyDown(event), { capture: true, signal });
    this.host.hideSelection();
    this.draw();
    // The editor gets no text while the crop is active, also not from an input method.
    layer.focus({ preventScroll: true });
    this.host.eventBus.emit('picture-crop-mode-changed', true);
    this.host.eventBus.emit('object-hint-changed', t('ui.pictureCrop.hint'));
  }

  /** Gives the full picture back. It is one undo step, as a crop. */
  reset(): void {
    this.end();
    const ref = this.host.selectedPicture();
    const crop = ref && this.read(ref);
    if (!ref || !crop) return;
    if (isCropped(crop)) this.apply(ref, crop, { left: 0, top: 0, right: 0, bottom: 0 });
    else showToast({ message: t('ui.pictureCrop.notCropped'), durationMs: 4000 });
  }

  confirm(): void {
    const state = this.active;
    if (!state) return;
    const cuts = cropCuts(state.crop, state.view, state.window);
    this.end();
    this.apply(state.ref, state.crop, cuts, state.frame);
  }

  cancel(): void {
    this.end();
  }

  /** The editor draws its selection again: after a zoom, a new layout or a change by another program. */
  refresh(): void {
    const state = this.active;
    if (!state) return;
    const box = this.host.boxOf(state.ref);
    const same = box && (['x', 'y', 'w', 'h'] as const).every((key) => Math.abs(box[key] - state.frame[key]) < 0.2);
    if (!box || !same || !this.sameCrop(state)) {
      // The document under the crop is not the one that the user saw.
      this.cancel();
      return;
    }
    state.pageIndex = box.pageIndex;
    this.host.hideSelection();
    this.draw();
  }

  private sameCrop(state: ActiveCrop): boolean {
    try {
      return JSON.stringify(this.host.wasm.getPictureCrop(state.ref)) === JSON.stringify(state.crop);
    } catch {
      return false;
    }
  }

  /** The crop of the picture. If it cannot get one, the user sees the reason. */
  private read(ref: CropRef): PictureCropValues | null {
    let reason = 'notHere';
    // The engine has no place for these pictures, and a picture of the text could get the crop.
    if (ref.type === 'image' && !ref.noteRef) {
      try {
        const result = this.host.wasm.getPictureCrop(ref);
        if (!('reason' in result)) return result;
        reason = result.reason;
      } catch (error) {
        console.warn('[PictureCropMode] No crop for this picture:', error);
      }
    }
    showToast({ message: refusalMessage(reason), durationMs: 5000 });
    return null;
  }

  private apply(ref: CropRef, crop: PictureCropValues, cuts: CropCuts, frame: CropBox | null = this.host.boxOf(ref)): void {
    const changed = (['left', 'top', 'right', 'bottom'] as const).some((side) => cuts[side] !== crop[side]);
    if (changed) {
      const shown = frame ? { shownWidth: frame.w * 75, shownHeight: frame.h * 75 } : {};
      try {
        this.host.record('cropPicture', (wasm) => wasm.cropPicture(ref, { ...cuts, ...shown }).changed);
      } catch (error) {
        console.warn('[PictureCropMode] The crop failed:', error);
        showToast({ message: t('ui.pictureCrop.failed'), durationMs: 5000 });
      }
    }
    this.host.showSelection();
  }

  private end(): void {
    const state = this.active;
    if (!state) return;
    this.active = null;
    state.stop.abort();
    state.layer.remove();
    URL.revokeObjectURL(state.url);
    this.host.eventBus.emit('picture-crop-mode-changed', false);
    this.host.eventBus.emit('object-hint-changed', null);
    this.host.showSelection();
    this.host.focusEditor();
  }

  private createLayer(url: string, crop: PictureCropValues): Pick<ActiveCrop, 'layer' | 'picture' | 'hole' | 'handles'> {
    const element = (className: string, parent?: HTMLElement): HTMLDivElement => {
      const div = document.createElement('div');
      div.className = className;
      parent?.appendChild(div);
      return div;
    };
    const layer = element('picture-crop');
    layer.tabIndex = -1;
    layer.setAttribute('role', 'group');
    layer.setAttribute('aria-label', t('ui.pictureCrop.hint'));
    const picture = element('picture-crop-full', layer);
    const image = document.createElement('img');
    image.src = url;
    image.alt = '';
    image.draggable = false;
    image.style.transform = `scale(${crop.horzFlip ? -1 : 1}, ${crop.vertFlip ? -1 : 1})`;
    picture.appendChild(image);
    // The shadow of the visible part makes the rest dim.
    const hole = element('picture-crop-window', picture);
    const handles = new Map<string, HTMLDivElement>();
    for (const dir of HANDLES) {
      const handle = element(`picture-crop-handle picture-crop-${dir}`, layer);
      handle.dataset.dir = dir;
      handle.style.cursor = getRotatedCursor(dir, 0);
      this.dragWith(handle, dir);
      handles.set(dir, handle);
    }
    layer.addEventListener('contextmenu', (event) => { event.preventDefault(); event.stopPropagation(); });
    // The editor must not see mouse events of the layer. It would move the cursor or the picture.
    for (const type of ['mousedown', 'mousemove', 'mouseup', 'click', 'dblclick']) {
      layer.addEventListener(type, (event) => event.stopPropagation());
    }
    this.host.container.querySelector('#scroll-content')?.appendChild(layer);
    return { layer, picture, hole, handles };
  }

  private dragWith(handle: HTMLDivElement, dir: string): void {
    handle.addEventListener('pointerdown', (event) => {
      const state = this.active;
      if (!state || event.button !== 0) return;
      event.preventDefault();
      state.layer.focus({ preventScroll: true });
      handle.setPointerCapture(event.pointerId);
      const from = { x: event.clientX, y: event.clientY };
      const start = state.window;
      const zoom = this.host.zoom();
      const move = (now: PointerEvent): void => {
        state.window = dragCropWindow(
          { full: state.view.full, window: start }, dir, (now.clientX - from.x) / zoom, (now.clientY - from.y) / zoom,
        );
        this.draw();
      };
      const drag = new AbortController();
      const { signal } = drag;
      handle.addEventListener('pointermove', move, { signal });
      handle.addEventListener('pointerup', (now) => { move(now); drag.abort(); }, { signal });
      handle.addEventListener('pointercancel', () => { state.window = start; this.draw(); drag.abort(); }, { signal });
    });
  }

  private onPointerDown(event: PointerEvent): void {
    const state = this.active;
    const target = event.target as HTMLElement | null;
    if (!state || !target || state.layer.contains(target) || target.closest(KEEPS_CROP)) return;
    const { container } = this.host;
    // A drag of the scroll bar only moves the page.
    if (target === container && (event.offsetX >= container.clientWidth || event.offsetY >= container.clientHeight)) return;
    // A click on the page confirms and does no more. A click on a button confirms, and then the button works.
    if (container.contains(target)) {
      event.preventDefault();
      event.stopPropagation();
    }
    this.confirm();
  }

  private onKeyDown(event: KeyboardEvent): void {
    if (['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) return;
    const shortcut = event.ctrlKey || event.metaKey;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (event.key === 'Enter') this.confirm();
    else if (event.key === 'Escape' || (shortcut && event.key.toLowerCase() === 'z')) this.cancel();
    else if (shortcut) {
      this.confirm();
      this.host.sendKey(event);
    }
  }

  private draw(): void {
    const state = this.active;
    if (!state) return;
    const { full } = state.view;
    const zoom = this.host.zoom();
    const origin = this.host.pageOrigin(state.pageIndex);
    const place = (element: HTMLElement, x: number, y: number, w: number, h: number): void => {
      element.style.left = `${x}px`;
      element.style.top = `${y}px`;
      element.style.width = `${w}px`;
      element.style.height = `${h}px`;
    };
    place(state.layer, origin.x + full.x * zoom, origin.y + full.y * zoom, full.w * zoom, full.h * zoom);
    const { x, y, w, h } = state.window;
    const [left, top, width, height] = [(x - full.x) * zoom, (y - full.y) * zoom, w * zoom, h * zoom];
    place(state.hole, left, top, width, height);
    for (const [dir, handle] of state.handles) {
      handle.style.left = `${left + (dir.includes('w') ? 0 : dir.includes('e') ? width : width / 2)}px`;
      handle.style.top = `${top + (dir.includes('n') ? 0 : dir.includes('s') ? height : height / 2)}px`;
      // The handles of a side need room between the corners.
      const side = dir === 'n' || dir === 's' ? width : height;
      handle.hidden = dir.length === 1 && side < 48;
    }
  }
}
