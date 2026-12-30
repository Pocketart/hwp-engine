//! The records of a HWP stream.
//!
//! The header of a record has four bytes:
//! - bits 0 to 9: the kind (0 to 1023)
//! - bits 10 to 19: the level (0 to 1023)
//! - bits 20 to 31: the size (0 to 4095)
//!
//! If the size is 4095, the next four bytes have the true size.

use super::tags;

/// A record of a HWP stream. The writers own the data, and the parsers borrow it as a [`RecordRef`].
#[derive(Debug, Clone)]
pub struct Record<D = Vec<u8>> {
    /// The number of the kind of the record.
    pub tag_id: u16,
    /// The depth of the record in the tree.
    pub level: u16,
    /// The number of bytes of the data.
    pub size: u32,
    /// The data without the header.
    pub data: D,
}

/// A record whose data stays in the buffer of its stream.
pub type RecordRef<'a> = Record<&'a [u8]>;

impl<D> Record<D> {
    /// The name of the kind of the record.
    pub fn tag_name(&self) -> &'static str {
        tags::tag_name(self.tag_id)
    }
}

impl Record {
    /// Read all records of a stream. Each record has its own copy of the data.
    pub fn read_all(data: &[u8]) -> Result<Vec<Record>, RecordError> {
        let records = RecordRef::borrow_all(data)?;
        Ok(records.into_iter().map(RecordRef::to_owned).collect())
    }

    /// The same record for a parser.
    pub fn borrowed(&self) -> RecordRef<'_> {
        RecordRef {
            tag_id: self.tag_id,
            level: self.level,
            size: self.size,
            data: &self.data,
        }
    }
}

impl<'a> RecordRef<'a> {
    /// The same record with its own copy of the data.
    pub fn to_owned(self) -> Record {
        Record {
            tag_id: self.tag_id,
            level: self.level,
            size: self.size,
            data: self.data.to_vec(),
        }
    }

    /// Read all records of a stream. No data is copied.
    pub fn borrow_all(data: &'a [u8]) -> Result<Vec<Self>, RecordError> {
        let word = |at: usize| {
            let bytes = data.get(at..)?.first_chunk::<4>()?;
            Some(u32::from_le_bytes(*bytes))
        };
        let mut records: Vec<Self> = Vec::new();
        let mut pos = 0usize;

        // One to three bytes at the end are no header.
        while let Some(header) = word(pos) {
            pos += 4;
            let tag_id = (header & 0x3FF) as u16;
            let level = ((header >> 10) & 0x3FF) as u16;
            let mut size = header >> 20;

            // With the largest number, the next four bytes have the size.
            if size == 0xFFF {
                size = word(pos).ok_or_else(|| {
                    RecordError::IoError("the size of the last record is not complete".into())
                })?;
                pos += 4;
            }

            // The file gives the size, and `usize` has 32 bits in WebAssembly. Thus the sum can be too large.
            let Some(record_data) = pos
                .checked_add(size as usize)
                .and_then(|end| data.get(pos..end))
            else {
                // Numbers 0 to 15 are for no kind of record. If such a header after a true record goes past the end of the
                // stream, it is only filler after the last record, and Hancom's program opens the file. Without a true
                // record, the stream is damaged.
                if tag_id < tags::HWPTAG_BEGIN
                    && records
                        .iter()
                        .any(|record| record.tag_id >= tags::HWPTAG_BEGIN)
                {
                    while records
                        .last()
                        .is_some_and(|record| record.tag_id < tags::HWPTAG_BEGIN)
                    {
                        records.pop();
                    }
                    break;
                }
                return Err(RecordError::UnexpectedEof {
                    tag_id,
                    expected: size as usize,
                    available: data.len().saturating_sub(pos),
                });
            };
            pos += record_data.len();

            records.push(RecordRef {
                tag_id,
                level,
                size,
                data: record_data,
            });
        }

        Ok(records)
    }
}

impl<D> std::fmt::Display for Record<D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Record(tag={}/{}, level={}, size={})",
            self.tag_id,
            self.tag_name(),
            self.level,
            self.size
        )
    }
}

/// 레코드 파싱 에러
#[derive(Debug)]
pub enum RecordError {
    IoError(String),
    UnexpectedEof {
        tag_id: u16,
        expected: usize,
        available: usize,
    },
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecordError::IoError(e) => write!(f, "레코드 IO 오류: {}", e),
            RecordError::UnexpectedEof {
                tag_id,
                expected,
                available,
            } => write!(
                f,
                "레코드 데이터 부족: tag={}, 필요={}, 가용={}",
                tag_id, expected, available
            ),
        }
    }
}

impl std::error::Error for RecordError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_size_overflow_is_rejected() {
        // 헤더의 크기 필드가 0xFFF 면 다음 4바이트가 확장 크기다. 그 값이
        // 0xFFFFFFFF 여도 경계 검사가 통과해선 안 된다(wasm32 에서 pos+size
        // 랩어라운드로 무력화되던 경로). 할당 시도 없이 Err 로 끝나야 한다.
        let data = [0x00u8, 0x00, 0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
        assert!(
            Record::read_all(&data).is_err(),
            "확장 크기 오버플로 입력은 Err 여야 함"
        );
    }

    /// 기본 레코드 생성 헬퍼
    fn make_record_bytes(tag_id: u16, level: u16, data: &[u8]) -> Vec<u8> {
        let size = data.len() as u32;
        let header = (tag_id as u32) | ((level as u32) << 10) | (size << 20);
        let mut bytes = header.to_le_bytes().to_vec();
        bytes.extend_from_slice(data);
        bytes
    }

    /// 확장 크기 레코드 생성 헬퍼
    fn make_extended_record_bytes(tag_id: u16, level: u16, data: &[u8]) -> Vec<u8> {
        let size = data.len() as u32;
        let header = (tag_id as u32) | ((level as u32) << 10) | (0xFFF << 20);
        let mut bytes = header.to_le_bytes().to_vec();
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(data);
        bytes
    }

    #[test]
    fn test_read_single_record() {
        let data = [0x01, 0x02, 0x03, 0x04];
        let bytes = make_record_bytes(tags::HWPTAG_PARA_HEADER, 0, &data);

        let records = Record::read_all(&bytes).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].tag_id, tags::HWPTAG_PARA_HEADER);
        assert_eq!(records[0].level, 0);
        assert_eq!(records[0].size, 4);
        assert_eq!(records[0].data, data);
    }

    #[test]
    fn test_read_multiple_records() {
        let mut bytes = make_record_bytes(tags::HWPTAG_PARA_HEADER, 0, &[0x01, 0x02]);
        bytes.extend(make_record_bytes(
            tags::HWPTAG_PARA_TEXT,
            1,
            &[0x03, 0x04, 0x05],
        ));

        let records = Record::read_all(&bytes).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].tag_id, tags::HWPTAG_PARA_HEADER);
        assert_eq!(records[0].level, 0);
        assert_eq!(records[1].tag_id, tags::HWPTAG_PARA_TEXT);
        assert_eq!(records[1].level, 1);
        assert_eq!(records[1].data, [0x03, 0x04, 0x05]);
    }

    #[test]
    fn test_extended_size_record() {
        let data = vec![0xAA; 5000];
        let bytes = make_extended_record_bytes(tags::HWPTAG_PARA_TEXT, 0, &data);

        let records = Record::read_all(&bytes).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].size, 5000);
        assert_eq!(records[0].data.len(), 5000);
    }

    #[test]
    fn test_record_display() {
        let bytes = make_record_bytes(tags::HWPTAG_PARA_HEADER, 2, &[0x01]);
        let records = Record::read_all(&bytes).unwrap();
        let display = format!("{}", records[0]);
        assert!(display.contains("PARA_HEADER"));
        assert!(display.contains("level=2"));
    }

    #[test]
    fn a_borrowed_record_stays_in_the_buffer_of_the_stream() {
        let mut bytes = make_record_bytes(tags::HWPTAG_PARA_HEADER, 0, &[1, 2]);
        bytes.extend(make_extended_record_bytes(
            tags::HWPTAG_PARA_TEXT,
            1,
            &[3; 5000],
        ));
        let records = RecordRef::borrow_all(&bytes).unwrap();
        for (record, start) in records.iter().zip([4, 14]) {
            assert_eq!(record.data.as_ptr(), bytes[start..].as_ptr());
        }
        assert_eq!(records[1].data, [3; 5000]);
        // One to three bytes after the last record are no record.
        bytes.extend([0xFF; 3]);
        assert_eq!(RecordRef::borrow_all(&bytes).unwrap().len(), 2);
    }

    #[test]
    fn test_empty_data() {
        let records = Record::read_all(&[]).unwrap();
        assert!(records.is_empty());
    }

    #[test]
    fn test_zero_size_record() {
        let bytes = make_record_bytes(tags::HWPTAG_DOCUMENT_PROPERTIES, 0, &[]);
        let records = Record::read_all(&bytes).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].size, 0);
        assert!(records[0].data.is_empty());
    }

    #[test]
    fn test_truncated_data_error() {
        // 헤더는 크기 100을 가리키지만 데이터는 2바이트만
        let header = (tags::HWPTAG_PARA_TEXT as u32) | (100 << 20);
        let mut bytes = header.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0x01, 0x02]);

        let result = Record::read_all(&bytes);
        assert!(result.is_err());
    }
}
