/** The numbers that can start again in the text, in the order of Hancom's program. */
export const NEW_NUMBER_KINDS = ['page', 'picture', 'footnote', 'table', 'endnote', 'equation'] as const;
export type NewNumberKind = typeof NEW_NUMBER_KINDS[number];
