/**
 * Keeps the toolbar in one row. The groups that do not fit go into the panel of the button "More tools".
 *
 * The groups at the right go first. Thus nothing at the left moves when the tools of a context appear. A small window is
 * different: there, the groups with `data-gives-way="first"` go before all others, so that bold and the colors stay.
 *
 * A caret goes in and out of tables all the time. A window that is not small thus always keeps the room for the button of
 * the table tools, and that button never moves another tool.
 */
const SMALL_WINDOW = '(max-width: 767px)';
/** The button of the table tools with its margin, in CSS px (toolbar.css) */
const TABLE_TOOLS_WIDTH = 46;

/** For each group: does it stay in the row? */
export function fittingGroups(groups: { width: number; first?: boolean }[], room: number, small: boolean): boolean[] {
  const stays = groups.map(() => true);
  let used = groups.reduce((sum, group) => sum + group.width, 0);
  const fromRight = groups.map((_, index) => index).reverse();
  const order = small
    ? [...fromRight.filter((index) => groups[index].first), ...fromRight.filter((index) => !groups[index].first)]
    : fromRight;
  for (const index of order) {
    if (used <= room) break;
    stays[index] = false;
    used -= groups[index].width;
  }
  return stays;
}

export function initToolbarFit(toolbar: HTMLElement | null): void {
  if (!toolbar) return;
  const homes = [...toolbar.querySelectorAll<HTMLElement>('[data-toolbar-part]')];
  const context = toolbar.querySelector<HTMLElement>('#context-tools')!;
  const more = toolbar.querySelector<HTMLElement>('#tb-more')!;
  const moved = toolbar.querySelector<HTMLElement>('#tb-moved')!;
  const groups = homes.flatMap((home) => [...home.children].map((child) => {
    const element = child as HTMLElement;
    return { element, home, width: 0, first: element.dataset.givesWay === 'first' };
  }));
  const small = window.matchMedia(SMALL_WINDOW);

  const update = (): void => {
    const style = getComputedStyle(toolbar);
    const inside = toolbar.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    if (inside <= 0) return;
    for (const group of groups) {
      if (group.element.parentElement === group.home && group.element.offsetWidth > 0) group.width = group.element.offsetWidth;
    }
    // A hidden toolbox (View > Toolbox) needs no room, and its groups stay in it.
    const shown = groups.filter((group) => getComputedStyle(group.home).display !== 'none');
    const contextWidth = parseFloat(getComputedStyle(context).marginInlineStart)
      + [...context.children].reduce((sum, child) => sum + (child as HTMLElement).offsetWidth, 0);
    const contextRoom = small.matches ? contextWidth : Math.max(contextWidth, TABLE_TOOLS_WIDTH);
    const stays = fittingGroups(shown, inside - more.offsetWidth - contextRoom, small.matches);
    const outside = shown.filter((_, index) => !stays[index]).map((group) => group.element);
    if (outside.length === moved.children.length && outside.every((element, index) => moved.children[index] === element)) return;

    const focused = document.activeElement;
    for (const group of groups) if (!outside.includes(group.element)) group.home.append(group.element);
    moved.append(...outside);
    if (focused instanceof HTMLElement && document.activeElement !== focused && toolbar.contains(focused)) {
      (focused.getClientRects().length > 0 ? focused : more.querySelector('button'))?.focus({ preventScroll: true });
    }
  };

  const watch = new ResizeObserver(update);
  for (const element of [toolbar, context, ...homes, ...groups.map((group) => group.element)]) watch.observe(element);
  small.addEventListener('change', update);
  update();
}
