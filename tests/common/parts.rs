// Divides a check of many files into tests. nextest starts as many of them as the computer has processors, so a check
// starts no threads. Use it so:
//
//     #[macro_use]
//     mod parts {
//         include!("../common/parts.rs");
//     }
//     tests_of_parts!(check_part);

/// More parts than most computers have processors: a long document then stops few others.
pub const PARTS: usize = 48;

/// The files of one part. All parts have approximately the same number of bytes.
pub fn files_of_part<T>(
    part: usize,
    files: Vec<T>,
    path: impl Fn(&T) -> &std::path::Path,
) -> Vec<T> {
    assert!(files.len() >= PARTS, "only {} files", files.len());
    let mut files: Vec<(u64, T)> = files
        .into_iter()
        .map(|file| (std::fs::metadata(path(&file)).map_or(1, |data| data.len()), file))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| path(&a.1).cmp(path(&b.1))));
    let mut sizes = [(0, 0); PARTS];
    let mut selected = Vec::new();
    for (size, file) in files {
        let smallest = (0..PARTS).min_by_key(|&index| sizes[index]).unwrap();
        sizes[smallest] = (sizes[smallest].0 + size, sizes[smallest].1 + 1);
        if smallest == part {
            selected.push(file);
        }
    }
    selected
}

macro_rules! tests_of_parts {
    ($check:path) => {
        tests_of_parts!($check:
            part_00 0, part_01 1, part_02 2, part_03 3, part_04 4, part_05 5, part_06 6, part_07 7,
            part_08 8, part_09 9, part_10 10, part_11 11, part_12 12, part_13 13, part_14 14, part_15 15,
            part_16 16, part_17 17, part_18 18, part_19 19, part_20 20, part_21 21, part_22 22, part_23 23,
            part_24 24, part_25 25, part_26 26, part_27 27, part_28 28, part_29 29, part_30 30, part_31 31,
            part_32 32, part_33 33, part_34 34, part_35 35, part_36 36, part_37 37, part_38 38, part_39 39,
            part_40 40, part_41 41, part_42 42, part_43 43, part_44 44, part_45 45, part_46 46, part_47 47);
    };
    ($check:path: $($name:ident $part:literal),+) => {
        // No part is without a test.
        const _: () = assert!([$($part),+].len() == parts::PARTS);
        $(
            #[test]
            fn $name() {
                $check($part);
            }
        )+
    };
}
