// Makes the documents that `tools/hancom_mac` shows to Hancom's program: real ones, after the edits of a person.
//
//     cargo run --profile release-test --example edited_documents -- OUT DOCUMENT...
//
// Each document gets numbers, signs, emojis and the letters of many languages in its paragraphs, cells, captions and notes,
// and formats of selections, as in `the_pages_after_edits_of_all_types`. OUT gets one file in the format of the document.
// Then make the PDFs and the saved files with Hancom's program, in the same folder, and add all of them:
//
//     cd OUT && tools/hancom_mac/export.sh . *.hwp *.hwpx
//     .venv/bin/python measure/add_document.py OUT --edited

use rhwp::DocumentCore;
use std::path::Path;

#[path = "../tests/common/characters.rs"]
mod characters;

fn main() {
    let mut names = std::env::args().skip(1);
    let out = names.next().expect("the folder for the documents");
    std::fs::create_dir_all(&out).unwrap();
    for (number, name) in names.enumerate() {
        let mut doc = DocumentCore::from_bytes(&std::fs::read(&name).unwrap()).unwrap();
        let written = characters::write_all(&mut doc, number).len();
        let formats = characters::format_all(&mut doc).len();
        let file = if name.ends_with('x') {
            doc.export_hwpx_native().unwrap()
        } else {
            doc.export_hwp_with_adapter_snapshot().unwrap()
        };
        let path = Path::new(&out).join(Path::new(&name).file_name().unwrap());
        std::fs::write(&path, file).unwrap();
        println!(
            "{}: {written} texts, {formats} formats, {} pages",
            path.display(),
            doc.page_count()
        );
    }
}
