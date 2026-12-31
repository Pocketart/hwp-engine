/** The kinds of control codes, by the names of Hancom's list that the engine takes, with the last part of the key of their text. */
export const CONTROL_CODE_KINDS = [
  ['각주', 'footnote'], ['미주', 'endnote'], ['표', 'table'], ['그림', 'picture'], ['그리기', 'drawing'], ['글상자', 'textBox'],
  ['수식', 'equation'], ['차트', 'chart'], ['OLE 개체', 'ole'], ['양식 개체', 'form'],
  ['머리말', 'header'], ['꼬리말', 'footer'], ['쪽 번호 위치', 'pageNumberPlace'], ['쪽 번호', 'pageNumber'], ['새 쪽 번호', 'newPageNumber'], ['감추기', 'hide'],
  ['강제 쪽 나눔', 'pageBreak'], ['강제 줄 나눔', 'lineBreak'], ['구역 시작', 'section'], ['새 단 정의', 'columns'],
  ['개요 문단', 'outline'], ['문단 번호 모양', 'numbering'], ['탭', 'tab'], ['고정폭 빈 칸', 'fixedSpace'], ['묶음 빈 칸', 'noBreakSpace'],
  ['누름틀', 'field'], ['계산식', 'formula'], ['하이퍼링크', 'hyperlink'], ['책갈피', 'bookmark'], ['상호 참조', 'crossReference'],
  ['메모', 'comment'], ['교정 부호', 'proof'], ['숨은 설명', 'hiddenComment'], ['찾아보기', 'index'], ['제목 차례', 'contents'],
  ['글자 겹치기', 'overlap'], ['덧말', 'ruby'],
  ['전체 쪽수', 'totalPages'], ['개체 연결선', 'connector'], ['바탕쪽', 'masterPage'], ['현재 날짜', 'currentDate'], ['만든 날짜', 'createdDate'],
  ['파일 경로', 'filePath'], ['문서 요약', 'summary'], ['사용자 정보', 'userInfo'], ['메일 머지', 'mailMerge'], ['개인 정보', 'personalInfo'],
  ['차례', 'tableOfContents'], ['각주 번호', 'footnoteNumber'], ['미주 번호', 'endnoteNumber'], ['그림 번호', 'pictureNumber'], ['표 번호', 'tableNumber'],
  ['수식 번호', 'equationNumber'], ['새 각주 번호', 'newFootnoteNumber'], ['새 미주 번호', 'newEndnoteNumber'], ['새 그림 번호', 'newPictureNumber'], ['새 표 번호', 'newTableNumber'],
  ['새 수식 번호', 'newEquationNumber'],
] as const;
