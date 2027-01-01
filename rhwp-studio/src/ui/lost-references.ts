/** The cross references that have no target, for the panel 검토. */
import { excerptOf, type Excerpt } from '@/core/find-text';
import type { CrossReferenceInfo } from '@/core/references';
import type { WasmBridge } from '@/core/wasm-bridge';

/** Only an update says that a target is there but has no such value, for example no number. */
let withoutValue: { generation: number; ids: ReadonlySet<number> } = { generation: -1, ids: new Set() };

export const lostReferences = {
  keep(wasm: WasmBridge, unresolved: readonly CrossReferenceInfo[]): void {
    withoutValue = { generation: wasm.documentGeneration, ids: new Set(unresolved.map(({ fieldId }) => fieldId)) };
  },
  /** All of them, in the order of the document, and the number of all references. */
  of(wasm: WasmBridge): { total: number; lost: CrossReferenceInfo[] } {
    const all = wasm.getCrossReferences();
    const ids = withoutValue.generation === wasm.documentGeneration ? withoutValue.ids : new Set<number>();
    return { total: all.length, lost: all.filter(({ found, fieldId }) => !found || ids.has(fieldId)) };
  },
};

/** The words around a reference. In a header or a footer, only its own text. */
export function textAround(wasm: WasmBridge, { place, start, end, text }: CrossReferenceInfo): Excerpt {
  const alone: Excerpt = ['', text, ''];
  if (place.headerFooter) return alone;
  const cellPath = place.cellPath.map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex }));
  const around = excerptOf(wasm, { sec: place.section, para: place.para, cellPath, charOffset: start, length: end - start }, text);
  return around[1] === text ? around : alone;
}
