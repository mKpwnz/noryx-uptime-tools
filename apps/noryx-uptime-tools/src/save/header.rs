//! The CSIM envelope is four magic bytes followed by one numeric version byte.
use super::schema;

pub fn version(raw: &[u8]) -> Option<u8> {
    (raw.get(..4) == Some(b"CSIM"))
        .then(|| raw.get(4).copied())
        .flatten()
}
pub fn label(raw: &[u8]) -> String {
    version(raw).map_or_else(
        || "Unknown save format".into(),
        |version| format!("CSIM version {version}"),
    )
}
/// Keep the previously verified historical conversion range; do not infer layouts.
pub fn legacy(raw: &[u8]) -> bool {
    raw.len() > 5
        && version(raw)
            .is_some_and(|version| version == 32 || (48..schema::FIRST).contains(&version))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn magic_is_separate_from_the_numeric_version_byte() {
        for (byte, number) in [(b'3', 51), (b':', 58), (b'C', 67), (b'D', 68), (255, 255)] {
            let raw = [b'C', b'S', b'I', b'M', byte, 0xc0];
            assert_eq!(version(&raw), Some(number));
            assert_eq!(label(&raw), format!("CSIM version {number}"));
        }
        assert_eq!(
            version(b"CSIM68"),
            Some(54),
            "ASCII decimal digits are not the version encoding"
        );
        assert_eq!(version(b"CSIM"), None);
        assert_eq!(version(b"OTHER"), None);
    }
    #[test]
    fn future_or_unrecognized_versions_are_never_native_conversion_candidates() {
        for version in [0, 31, 33, 47, 67, 68, 69, 90, 255] {
            assert!(!legacy(&[b'C', b'S', b'I', b'M', version, 0xc0]));
        }
        for version in [32, 48, 51, 58, 66] {
            assert!(legacy(&[b'C', b'S', b'I', b'M', version, 0xc0]));
        }
        assert!(!legacy(b"CSIM3"));
        assert!(!legacy(b"OTHER0"));
    }
}
