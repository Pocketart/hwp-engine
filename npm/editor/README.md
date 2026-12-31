# @rhwp/editor

Puts the editor `rhwp-studio` into a web page. The editor runs in an `iframe`, and this package sends it commands and
documents.

```js
import { createEditor } from '@rhwp/editor'

const editor = await createEditor('#editor', { studioUrl: 'https://studio.example.org/' })
await editor.loadFile(bytes, 'letter.hwpx')
const saved = await editor.exportHwpx()
```

**Set `studioUrl`.** It is the address of your own build of `rhwp-studio`. Without it, the package opens the public editor
of rhwp, which does not have the changes of this fork.

The interface has the language of the user's system. To set another one, add it to the address, for example `?lang=ko`.

[index.d.ts](index.d.ts) describes all methods. This page describes only the one with a result that needs an explanation.

### editor.getHmlSaveState()

Says if the engine can save the open document as HML. If it cannot, `blockers` names each reason.

```js
const state = await editor.getHmlSaveState()
// {
//   sourceFormat: 'hwp',
//   hmlSavable: false,
//   blockers: [
//     { code: 'HML_SOURCE_REQUIRED', xmlPath: '/HWPML', message: 'HML source metadata is required', preserved: false }
//   ]
// }
```

`preserved` is true if the engine keeps that content unchanged.

The editor follows the format documents that Hancom publishes: "본 제품은 한글과컴퓨터의 한글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다."
