/** The lines around a page, a comment and between columns. The numbers are those of the file. */
export const LINE_KINDS = [['0', 'none'], ['1', 'solid'], ['2', 'dash'], ['3', 'dot'], ['4', 'dashDot'], ['5', 'dashDotDot'], ['6', 'longDash'], ['8', 'double'], ['12', 'wave']] as const;
/** In mm. The file stores the place in this list. */
export const LINE_WIDTHS = [0.1, 0.12, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 1, 1.5, 2, 3, 4, 5];
