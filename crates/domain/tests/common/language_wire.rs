//! Serde wire helpers for `Language` / `UiConfig` without a TOML runtime dependency.

use domain::{Language, UiConfig};
use serde::Deserialize;
use serde::de::value::{Error as DeError, MapDeserializer, StringDeserializer};
use serde::ser::{Impossible, Serialize, Serializer};

struct VariantName;

fn unsupported() -> DeError {
    serde::ser::Error::custom("unsupported serializer method")
}

impl Serializer for VariantName {
    type Ok = String;
    type Error = DeError;
    type SerializeSeq = Impossible<String, DeError>;
    type SerializeTuple = Impossible<String, DeError>;
    type SerializeTupleStruct = Impossible<String, DeError>;
    type SerializeTupleVariant = Impossible<String, DeError>;
    type SerializeMap = Impossible<String, DeError>;
    type SerializeStruct = Impossible<String, DeError>;
    type SerializeStructVariant = Impossible<String, DeError>;

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Ok(variant.to_string())
    }

    fn serialize_bool(self, _v: bool) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_i8(self, _v: i8) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_i16(self, _v: i16) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_i32(self, _v: i32) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_i64(self, _v: i64) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_i128(self, _v: i128) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_u8(self, _v: u8) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_u16(self, _v: u16) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_u32(self, _v: u32) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_u64(self, _v: u64) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_u128(self, _v: u128) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_f32(self, _v: f32) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_f64(self, _v: f64) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_char(self, _v: char) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_str(self, _v: &str) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_bytes(self, _v: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_some<T: ?Sized + Serialize>(self, _v: &T) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _v: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _v: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(unsupported())
    }
    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Err(unsupported())
    }
    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Err(unsupported())
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Err(unsupported())
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Err(unsupported())
    }
    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Err(unsupported())
    }
    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Err(unsupported())
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Err(unsupported())
    }
}

/// Serializes `language` through serde's unit-variant hook, yielding the TOML token.
pub fn language_wire(language: Language) -> String {
    language
        .serialize(VariantName)
        .expect("language serializes")
}

/// Parses a serde string token such as TOML `language = "en"`.
pub fn parse_language_wire(code: &str) -> Option<Language> {
    Language::deserialize(StringDeserializer::<DeError>::new(code.to_string())).ok()
}

/// Parses a `[ui]` table containing only `language` (or an empty table when `None`).
pub fn parse_ui_language_table(code: Option<&str>) -> Option<UiConfig> {
    let entries: Vec<(&'static str, StringDeserializer<DeError>)> = code
        .map(|code| {
            (
                "language",
                StringDeserializer::<DeError>::new(code.to_string()),
            )
        })
        .into_iter()
        .collect();
    UiConfig::deserialize(MapDeserializer::<_, DeError>::new(entries.into_iter())).ok()
}
