// The first two cells of the nested table in `samples/2022년 국립국어원 업무계획.hwp`, section 0,
// paragraph 106.
export const nestedFile = 'samples/2022년 국립국어원 업무계획.hwp';
const cell = inner => ({
  sectionIndex: 0, paragraphIndex: 0, parentParaIndex: 106, controlIndex: 0, cellIndex: 2, cellParaIndex: 0,
  cellPath: [{ controlIndex: 0, cellIndex: 2, cellParaIndex: 0 }, { controlIndex: 0, cellIndex: inner, cellParaIndex: 0 }],
});
export const nestedCells = [cell(0), cell(1)];
export const nestedText = (wasm, pos) => {
  const path = JSON.stringify(pos.cellPath);
  const length = wasm.getCellParagraphLengthByPath(0, pos.parentParaIndex, path);
  return wasm.getTextInCellByPath(0, pos.parentParaIndex, path, 0, length);
};
