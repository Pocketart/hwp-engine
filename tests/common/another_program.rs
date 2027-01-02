// What another program reads from our file: for the tests of the places and lines that all programs read.

/// Our own part for the layout of the screen gets another name, so the parser does not find it.
#[allow(dead_code)]
pub fn without_our_part(mut file: Vec<u8>) -> Vec<u8> {
    let in_hwp: Vec<u8> = "RhwpEditedLayout"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    for name in [b"rhwp-edited-layout".to_vec(), in_hwp] {
        let places: Vec<usize> = memchr::memmem::find_iter(&file, &name).collect();
        for at in places {
            file[at] = b'x';
        }
    }
    file
}

/// The name and the bytes of each part of the file but our own one. An edit and its undo give the same parts again. Our own
/// part then says only that the section had an edit.
#[allow(dead_code)]
pub fn all_other_parts(file: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::{Cursor, Read};
    let mut parts = Vec::new();
    if file.starts_with(b"PK") {
        let mut zip = zip::ZipArchive::new(Cursor::new(file)).unwrap();
        for number in 0..zip.len() {
            let mut entry = zip.by_index(number).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            parts.push((entry.name().unwrap().into_owned(), bytes));
        }
    } else {
        let mut compound = cfb::CompoundFile::open(Cursor::new(file)).unwrap();
        let streams = compound.walk().filter(|entry| entry.is_stream());
        let paths: Vec<_> = streams.map(|entry| entry.path().to_path_buf()).collect();
        for path in paths {
            let mut bytes = Vec::new();
            let mut stream = compound.open_stream(&path).unwrap();
            stream.read_to_end(&mut bytes).unwrap();
            parts.push((path.to_string_lossy().into_owned(), bytes));
        }
    }
    parts.retain(|(name, _)| !name.to_lowercase().contains("rhwpeditedlayout"));
    parts.retain(|(name, _)| !name.contains("rhwp-edited-layout"));
    parts
}
