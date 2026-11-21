//! Lossless native save identity evidence from the checked JSON snapshot.
//!
//! The native `SaveUniversalId` is only correlation evidence. It is not a
//! profile ID, and this module deliberately avoids exposing its raw value in
//! `Debug` output or the normal save inventory.

use std::fmt;
use std::num::NonZeroU64;

use serde_json::Value;

/// Classification of the native identity field in one checked save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSaveIdentityStatus {
    /// The field or its containing object was absent.
    Missing,
    /// The field was present but did not use a supported lossless encoding.
    Invalid,
    /// The field used a supported encoding for zero, which is not an identity.
    Zero,
    /// The field encoded a nonzero unsigned 64-bit value.
    Known,
}

/// Opaque normalized key for guarding one registered watcher generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownNativeSaveIdentity(std::num::NonZeroU64);

impl KnownNativeSaveIdentity {
    /// Construct a watcher pin from a previously validated nonzero key.
    pub const fn new(value: std::num::NonZeroU64) -> Self {
        Self(value)
    }

    /// Compare against identity evidence from the watcher's checked parse.
    pub fn matches(&self, evidence: &NativeSaveEvidence) -> bool {
        evidence.key.as_ref().is_some_and(|key| key.value == self.0)
    }
}

/// Native identity evidence extracted from the same checked JSON value as the
/// typed save.
#[derive(Clone, PartialEq, Eq)]
pub struct NativeSaveEvidence {
    status: NativeSaveIdentityStatus,
    key: Option<NativeSaveKey>,
}

/// A normalized nonzero key and its original accepted representation.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct NativeSaveKey {
    value: NonZeroU64,
    representation: String,
    encoding: NativeSaveEncoding,
}

/// Accepted source token form, retained separately from its normalized value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeSaveEncoding {
    /// A JSON unsigned integer token.
    JsonUnsignedInteger,
    /// An ASCII decimal JSON string.
    DecimalString,
    /// A prefixed hexadecimal JSON string.
    HexString,
}

impl NativeSaveEvidence {
    pub(crate) fn from_common_state(value: Option<&Value>) -> Self {
        let Some(common) = value else {
            return Self::missing();
        };
        let Some(common) = common.as_object() else {
            return Self::invalid();
        };
        let Some(field) = common.get("SaveUniversalId") else {
            return Self::missing();
        };
        Self::from_value(field)
    }

    fn from_value(value: &Value) -> Self {
        let (number, representation, encoding) = match value {
            Value::Number(number) if number.is_u64() => {
                let Some(parsed) = number.as_u64() else {
                    return Self::invalid();
                };
                (
                    parsed,
                    number.to_string(),
                    NativeSaveEncoding::JsonUnsignedInteger,
                )
            }
            Value::String(text) => {
                if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                    if !(1..=16).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit())
                    {
                        return Self::invalid();
                    }
                    let Ok(number) = u64::from_str_radix(hex, 16) else {
                        return Self::invalid();
                    };
                    (number, text.clone(), NativeSaveEncoding::HexString)
                } else {
                    if !(1..=20).contains(&text.len()) || !text.bytes().all(|b| b.is_ascii_digit())
                    {
                        return Self::invalid();
                    }
                    let Ok(number) = text.parse::<u64>() else {
                        return Self::invalid();
                    };
                    (number, text.clone(), NativeSaveEncoding::DecimalString)
                }
            }
            _ => return Self::invalid(),
        };

        let Some(value) = NonZeroU64::new(number) else {
            return Self {
                status: NativeSaveIdentityStatus::Zero,
                key: None,
            };
        };
        Self {
            status: NativeSaveIdentityStatus::Known,
            key: Some(NativeSaveKey {
                value,
                representation,
                encoding,
            }),
        }
    }

    const fn missing() -> Self {
        Self {
            status: NativeSaveIdentityStatus::Missing,
            key: None,
        }
    }

    const fn invalid() -> Self {
        Self {
            status: NativeSaveIdentityStatus::Invalid,
            key: None,
        }
    }

    /// Return the classification without exposing a native value.
    pub const fn status(&self) -> NativeSaveIdentityStatus {
        self.status
    }

    /// Compare normalized identity evidence without exposing the native key.
    ///
    /// Accepted decimal and hexadecimal representations of the same nonzero
    /// value compare equal. Non-identifying classifications compare only by
    /// classification and therefore do not establish replica identity.
    pub fn same_identity(&self, other: &Self) -> bool {
        match (&self.key, &other.key) {
            (Some(left), Some(right)) => left.value == right.value,
            (None, None) => self.status == other.status,
            _ => false,
        }
    }

    pub(crate) fn key(&self) -> Option<&NativeSaveKey> {
        self.key.as_ref()
    }
}

impl NativeSaveKey {
    pub(crate) const fn value(&self) -> NonZeroU64 {
        self.value
    }

    pub(crate) fn representation(&self) -> &str {
        &self.representation
    }

    pub(crate) const fn encoding(&self) -> NativeSaveEncoding {
        self.encoding
    }
}

impl fmt::Debug for NativeSaveEvidence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NativeSaveEvidence")
            .field("status", &self.status)
            .field("key", &self.key.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl fmt::Debug for NativeSaveKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeSaveKey(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU64;

    fn parse(value: Value) -> NativeSaveEvidence {
        NativeSaveEvidence::from_common_state(Some(&serde_json::json!({
            "SaveUniversalId": value
        })))
    }

    #[test]
    fn test_native_save_identity_normalizes_supported_nonzero_encodings() {
        let hex = parse(Value::String("0x000000000000002a".into()));
        let decimal = parse(Value::String("42".into()));
        let integer = parse(Value::Number(42_u64.into()));
        for evidence in [&hex, &decimal, &integer] {
            assert_eq!(evidence.status(), NativeSaveIdentityStatus::Known);
            assert_eq!(
                evidence.key().unwrap().value(),
                NonZeroU64::new(42).unwrap()
            );
        }
        assert_eq!(hex.key().unwrap().representation(), "0x000000000000002a");
        assert_eq!(decimal.key().unwrap().representation(), "42");
        assert_eq!(integer.key().unwrap().representation(), "42");
        assert_ne!(
            decimal.key().unwrap().encoding(),
            integer.key().unwrap().encoding()
        );
    }

    #[test]
    fn test_native_save_identity_classifies_missing_zero_and_invalid_controls() {
        assert_eq!(
            NativeSaveEvidence::from_common_state(None).status(),
            NativeSaveIdentityStatus::Missing
        );
        assert_eq!(
            parse(Value::String("0".into())).status(),
            NativeSaveIdentityStatus::Zero
        );
        for value in [
            Value::Null,
            Value::Bool(true),
            Value::Number(serde_json::Number::from_f64(1.0).unwrap()),
            Value::String("".into()),
            Value::String("-1".into()),
            Value::String("18446744073709551616".into()),
            Value::String("0x10000000000000000".into()),
            Value::String("0xGG".into()),
            Value::String("١٢".into()),
        ] {
            assert_eq!(parse(value).status(), NativeSaveIdentityStatus::Invalid);
        }
        assert_eq!(
            parse(serde_json::from_str("1e0").unwrap()).status(),
            NativeSaveIdentityStatus::Invalid
        );
    }

    #[test]
    fn test_native_save_identity_debug_redacts_raw_value() {
        let evidence = parse(Value::String("0x123456789abcdef0".into()));
        assert!(!format!("{evidence:?}").contains("123456789abcdef0"));
        assert!(!format!("{:?}", evidence.key().unwrap()).contains("123456789abcdef0"));
    }

    #[test]
    fn test_checked_parser_keeps_malformed_native_identity_nonfatal() {
        let mut save: Value =
            serde_json::from_slice(include_bytes!("../../../data/test/save56_minimal.json"))
                .unwrap();
        save["CommonStateData"]["SaveUniversalId"] = Value::String("not-an-id".to_owned());
        let parsed = crate::parse_validated_save(&serde_json::to_vec(&save).unwrap()).unwrap();
        assert_eq!(
            parsed.native_save_evidence().status(),
            NativeSaveIdentityStatus::Invalid
        );
        assert!(format!("{parsed:?}").contains("Invalid"));
        assert!(!format!("{parsed:?}").contains("not-an-id"));
    }

    #[test]
    fn test_checked_compressed_mapping_captures_native_identity_without_legacy_field() {
        let mut save: Value =
            serde_json::from_slice(include_bytes!("../../../data/test/save56_minimal.json"))
                .unwrap();
        save["CommonStateData"]["SaveUniversalId"] = Value::String("0X000000000000002a".to_owned());
        let root_object = save.as_object_mut().unwrap();
        let version = root_object.remove("Version").unwrap();
        let mut common_state = root_object.remove("CommonStateData").unwrap();
        let common_state = common_state.as_object_mut().unwrap();
        let identity = common_state.remove("SaveUniversalId").unwrap();
        common_state.insert("WmU".into(), identity);
        root_object.insert("<h0".into(), Value::Object(common_state.clone()));
        let serialized = serde_json::to_vec(&save).unwrap();
        let without_outer = &serialized[1..serialized.len() - 1];
        let mapped = format!(
            "{{\"F2P\":{},{} }}",
            version,
            String::from_utf8_lossy(without_outer)
        );
        let compressed = lz4_flex::block::compress(mapped.as_bytes());
        let mut raw = Vec::with_capacity(16 + compressed.len());
        raw.extend_from_slice(&0xFEED_A1E5_u32.to_le_bytes());
        raw.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        raw.extend_from_slice(&(mapped.len() as u32).to_le_bytes());
        raw.extend_from_slice(&0_u32.to_le_bytes());
        raw.extend_from_slice(&compressed);

        let parsed = crate::validated::parse_validated_save_bytes(&raw).unwrap();
        let evidence = parsed.native_save_evidence();
        assert_eq!(evidence.status(), NativeSaveIdentityStatus::Known);
        assert_eq!(
            evidence.key().unwrap().value(),
            NonZeroU64::new(42).unwrap()
        );
        assert_eq!(
            evidence.key().unwrap().representation(),
            "0X000000000000002a"
        );
        assert!(!format!("{parsed:?}").contains("000000000000002a"));
    }
}
