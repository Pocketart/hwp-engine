//! A binary encoding of a model value for its digest.
//!
//! The engine compares digests only in one process and only for values of the same type, when a save decides whether it
//! can use the original bytes again. Thus the encoding must give different bytes for different values of one type, and
//! nothing more. It needs no names of fields, no escapes and no decimal numbers.
//!
//! - Each value starts with a tag for its kind. No kind has the tag [`tag::END`].
//! - The length is before a text and before bytes.
//! - Elements, entries and fields follow one after the other, and [`tag::END`] closes them.
//! - A field that `skip_serializing_if` leaves out has the tag [`tag::SKIPPED_FIELD`], thus each field keeps its place.
//! - A variant of an enumeration has its number.
//! - A floating-point number has all its bits, thus NaN and infinity are different.
//!
//! The value decides the order of the entries of a map.

use serde::ser::{self, Serialize};

/// It collects the bytes and gives them to the hash in large blocks.
pub(super) struct DigestWriter {
    hasher: blake3::Hasher,
    buffer: Vec<u8>,
}

const FLUSH_AT: usize = 64 * 1024;

impl DigestWriter {
    pub(super) fn new() -> Self {
        Self {
            hasher: blake3::Hasher::new(),
            // Most values are one small record. The buffer of a section grows to its full size in a few steps.
            buffer: Vec::with_capacity(1024),
        }
    }

    pub(super) fn finish(mut self) -> [u8; 32] {
        self.hasher.update(&self.buffer);
        *self.hasher.finalize().as_bytes()
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
        if self.buffer.len() >= FLUSH_AT {
            self.hasher.update(&self.buffer);
            self.buffer.clear();
        }
    }

    #[inline]
    fn tag(&mut self, tag: u8) {
        self.write(&[tag]);
    }

    /// Write a tag and a number of `N` bytes in one step.
    #[inline]
    fn number<const N: usize>(&mut self, tag: u8, value: [u8; N]) {
        let mut bytes = [0u8; 17];
        bytes[0] = tag;
        bytes[1..=N].copy_from_slice(&value);
        self.write(&bytes[..=N]);
    }

    fn len(&mut self, len: usize) {
        self.write(&(len as u64).to_le_bytes());
    }

    fn str(&mut self, value: &str) {
        self.len(value.len());
        self.write(value.as_bytes());
    }
}

mod tag {
    pub(super) const BOOL: u8 = 1;
    pub(super) const I8: u8 = 2;
    pub(super) const I16: u8 = 3;
    pub(super) const I32: u8 = 4;
    pub(super) const I64: u8 = 5;
    pub(super) const I128: u8 = 6;
    pub(super) const U8: u8 = 7;
    pub(super) const U16: u8 = 8;
    pub(super) const U32: u8 = 9;
    pub(super) const U64: u8 = 10;
    pub(super) const U128: u8 = 11;
    pub(super) const F32: u8 = 12;
    pub(super) const F64: u8 = 13;
    pub(super) const CHAR: u8 = 14;
    pub(super) const STR: u8 = 15;
    pub(super) const BYTES: u8 = 16;
    pub(super) const NONE: u8 = 17;
    pub(super) const SOME: u8 = 18;
    pub(super) const UNIT: u8 = 19;
    pub(super) const UNIT_STRUCT: u8 = 20;
    pub(super) const UNIT_VARIANT: u8 = 21;
    pub(super) const NEWTYPE_STRUCT: u8 = 22;
    pub(super) const NEWTYPE_VARIANT: u8 = 23;
    pub(super) const SEQ: u8 = 24;
    pub(super) const TUPLE: u8 = 25;
    pub(super) const TUPLE_STRUCT: u8 = 26;
    pub(super) const TUPLE_VARIANT: u8 = 27;
    pub(super) const MAP: u8 = 28;
    pub(super) const STRUCT: u8 = 29;
    pub(super) const STRUCT_VARIANT: u8 = 30;
    pub(super) const SKIPPED_FIELD: u8 = 31;
    pub(super) const END: u8 = 32;
}

#[derive(Debug)]
pub(super) struct DigestError(String);

impl std::fmt::Display for DigestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DigestError {}

impl ser::Error for DigestError {
    fn custom<T: std::fmt::Display>(msg: T) -> Self {
        Self(msg.to_string())
    }
}

type Result<T = ()> = std::result::Result<T, DigestError>;

impl<'a> ser::Serializer for &'a mut DigestWriter {
    type Ok = ();
    type Error = DigestError;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;

    fn serialize_bool(self, v: bool) -> Result {
        self.write(&[tag::BOOL, u8::from(v)]);
        Ok(())
    }
    fn serialize_i8(self, v: i8) -> Result {
        self.number(tag::I8, v.to_le_bytes());
        Ok(())
    }
    fn serialize_i16(self, v: i16) -> Result {
        self.number(tag::I16, v.to_le_bytes());
        Ok(())
    }
    fn serialize_i32(self, v: i32) -> Result {
        self.number(tag::I32, v.to_le_bytes());
        Ok(())
    }
    fn serialize_i64(self, v: i64) -> Result {
        self.number(tag::I64, v.to_le_bytes());
        Ok(())
    }
    fn serialize_i128(self, v: i128) -> Result {
        self.number(tag::I128, v.to_le_bytes());
        Ok(())
    }
    fn serialize_u8(self, v: u8) -> Result {
        self.write(&[tag::U8, v]);
        Ok(())
    }
    fn serialize_u16(self, v: u16) -> Result {
        self.number(tag::U16, v.to_le_bytes());
        Ok(())
    }
    fn serialize_u32(self, v: u32) -> Result {
        self.number(tag::U32, v.to_le_bytes());
        Ok(())
    }
    fn serialize_u64(self, v: u64) -> Result {
        self.number(tag::U64, v.to_le_bytes());
        Ok(())
    }
    fn serialize_u128(self, v: u128) -> Result {
        self.number(tag::U128, v.to_le_bytes());
        Ok(())
    }
    fn serialize_f32(self, v: f32) -> Result {
        self.number(tag::F32, v.to_bits().to_le_bytes());
        Ok(())
    }
    fn serialize_f64(self, v: f64) -> Result {
        self.number(tag::F64, v.to_bits().to_le_bytes());
        Ok(())
    }
    fn serialize_char(self, v: char) -> Result {
        self.number(tag::CHAR, u32::from(v).to_le_bytes());
        Ok(())
    }
    fn serialize_str(self, v: &str) -> Result {
        self.tag(tag::STR);
        self.str(v);
        Ok(())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result {
        self.tag(tag::BYTES);
        self.len(v.len());
        self.write(v);
        Ok(())
    }
    fn serialize_none(self) -> Result {
        self.tag(tag::NONE);
        Ok(())
    }
    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result {
        self.tag(tag::SOME);
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result {
        self.tag(tag::UNIT);
        Ok(())
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result {
        self.tag(tag::UNIT_STRUCT);
        Ok(())
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
    ) -> Result {
        self.number(tag::UNIT_VARIANT, variant_index.to_le_bytes());
        Ok(())
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result {
        self.tag(tag::NEWTYPE_STRUCT);
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
        value: &T,
    ) -> Result {
        self.number(tag::NEWTYPE_VARIANT, variant_index.to_le_bytes());
        value.serialize(self)
    }
    fn serialize_seq(self, _len: Option<usize>) -> Result<Compound<'a>> {
        self.tag(tag::SEQ);
        Ok(Compound(self))
    }
    fn serialize_tuple(self, _len: usize) -> Result<Compound<'a>> {
        self.tag(tag::TUPLE);
        Ok(Compound(self))
    }
    fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<Compound<'a>> {
        self.tag(tag::TUPLE_STRUCT);
        Ok(Compound(self))
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Compound<'a>> {
        self.number(tag::TUPLE_VARIANT, variant_index.to_le_bytes());
        Ok(Compound(self))
    }
    fn serialize_map(self, _len: Option<usize>) -> Result<Compound<'a>> {
        self.tag(tag::MAP);
        Ok(Compound(self))
    }
    fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Compound<'a>> {
        self.tag(tag::STRUCT);
        Ok(Compound(self))
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Compound<'a>> {
        self.number(tag::STRUCT_VARIANT, variant_index.to_le_bytes());
        Ok(Compound(self))
    }
}

pub(super) struct Compound<'a>(&'a mut DigestWriter);

impl Compound<'_> {
    fn part<T: ?Sized + Serialize>(&mut self, value: &T) -> Result {
        value.serialize(&mut *self.0)
    }

    fn skipped_field(&mut self) -> Result {
        self.0.tag(tag::SKIPPED_FIELD);
        Ok(())
    }

    fn end(self) -> Result {
        self.0.tag(tag::END);
        Ok(())
    }
}

impl ser::SerializeSeq for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result {
        self.part(value)
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

impl ser::SerializeTuple for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result {
        self.part(value)
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

impl ser::SerializeTupleStruct for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result {
        self.part(value)
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

impl ser::SerializeTupleVariant for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result {
        self.part(value)
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

impl ser::SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result {
        self.part(key)
    }
    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result {
        self.part(value)
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

impl ser::SerializeStruct for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, _key: &'static str, value: &T) -> Result {
        self.part(value)
    }
    fn skip_field(&mut self, _key: &'static str) -> Result {
        self.skipped_field()
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

impl ser::SerializeStructVariant for Compound<'_> {
    type Ok = ();
    type Error = DigestError;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, _key: &'static str, value: &T) -> Result {
        self.part(value)
    }
    fn skip_field(&mut self, _key: &'static str) -> Result {
        self.skipped_field()
    }
    fn end(self) -> Result {
        Compound::end(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest<T: Serialize>(value: T) -> [u8; 32] {
        let mut writer = DigestWriter::new();
        value.serialize(&mut writer).unwrap();
        writer.finish()
    }

    #[test]
    fn different_values_of_one_type_have_different_digests() {
        #[derive(serde::Serialize)]
        struct Fields {
            #[serde(skip_serializing_if = "Option::is_none")]
            first: Option<u8>,
            #[serde(skip_serializing_if = "Option::is_none")]
            second: Option<u8>,
        }
        let fields = |first, second| digest(Fields { first, second });
        assert_ne!(fields(Some(1), None), fields(None, Some(1)));
        assert_ne!(fields(None, None), fields(Some(0), None));

        let lists = |lists: &[&[u8]]| digest(lists);
        let all = [
            lists(&[&[1, 2]]),
            lists(&[&[1], &[2]]),
            lists(&[&[1, 2], &[]]),
            lists(&[&[], &[1, 2]]),
            lists(&[]),
        ];
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a != b), "value {i}");
        }

        assert_ne!(digest(("ab", "c")), digest(("a", "bc")));
        assert_ne!(digest(Some(None::<u8>)), digest(None::<Option<u8>>));
        assert_ne!(digest([0.0_f64]), digest([-0.0_f64]));
    }

    #[test]
    fn a_field_has_no_name_and_a_byte_has_only_its_tag() {
        #[derive(serde::Serialize)]
        struct Raw {
            a_long_name_of_a_field: Vec<u8>,
        }
        let mut writer = DigestWriter::new();
        let raw = Raw {
            a_long_name_of_a_field: vec![tag::END; 1000],
        };
        raw.serialize(&mut writer).unwrap();
        // The tags for the start and the end of the structure and of the list come in addition.
        assert_eq!(writer.buffer.len(), 2 * 1000 + 4);
    }
}
