/**
 * Changes the page setup of one section or of all sections.
 *
 * Only the changed fields go to a section. A new left margin for the whole document thus leaves a wide section wide.
 */
import type { PageBorderFillSettings, PageDef } from './types';
import { pageBodyViolation } from './page-body-limits.ts';

export type PageScope = 'section' | 'document';

export interface PageSetupTarget {
  getSectionCount(): number;
  getPageDef(section: number): PageDef;
  setPageDef(section: number, def: PageDef): unknown;
  getPageBorderFill(section: number): PageBorderFillSettings;
  setPageBorderFill(section: number, settings: PageBorderFillSettings): unknown;
  runInBatch<T>(work: () => T): T;
}

export interface PageChange {
  /** The reason why a section cannot have these values. Nothing changes then. */
  refused: string | null;
  /** False if all sections have these values already. */
  needed: boolean;
  apply(): void;
}

export function sectionsOf(target: Pick<PageSetupTarget, 'getSectionCount'>, section: number, scope: PageScope): number[] {
  return scope === 'section' ? [section] : Array.from({ length: target.getSectionCount() }, (_, index) => index);
}

function plan<T extends object>(
  sections: number[], fields: Partial<T>, read: (section: number) => T, refuse: (next: T) => string | null,
  write: (section: number, next: T) => void, inBatch: (work: () => void) => void,
): PageChange {
  const changes: { section: number; next: T }[] = [];
  for (const section of sections) {
    const present = read(section);
    const next = { ...present, ...fields };
    if (JSON.stringify(next) === JSON.stringify(present)) continue;
    const refused = refuse(next);
    if (refused) return { refused, needed: false, apply: () => {} };
    changes.push({ section, next });
  }
  return {
    refused: null,
    needed: changes.length > 0,
    apply: () => inBatch(() => { for (const { section, next } of changes) write(section, next); }),
  };
}

export function planPageDef(target: PageSetupTarget, sections: number[], fields: Partial<PageDef>): PageChange {
  return plan<PageDef>(sections, fields, (section) => target.getPageDef(section), pageBodyViolation,
    (section, next) => { target.setPageDef(section, next); }, (work) => target.runInBatch(work));
}

export function planPageBorder(target: PageSetupTarget, sections: number[], fields: Partial<PageBorderFillSettings>): PageChange {
  return plan<PageBorderFillSettings>(sections, fields, (section) => target.getPageBorderFill(section), () => null,
    (section, next) => { target.setPageBorderFill(section, next); }, (work) => target.runInBatch(work));
}
