//! Lossless inspection is separate from edit authorization. No Save, mod
//! registry, replacement values or write spans are synthesized on failure.
use super::*;

#[derive(Clone, Debug)]
pub struct Report {
    pub version: u8,
    pub rows: Vec<(String, String, String)>,
}
impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CSIM {} · Read only", self.version)
    }
}
impl Report {
    pub fn read(raw: &[u8]) -> Result<Self> {
        let version = format_version(raw).context("Invalid CSIM")?;
        let mut cursor = Cursor::new(&raw[5..]);
        let count = rmp::decode::read_map_len(&mut cursor)?;
        ensure!((1..=1024).contains(&count), "Unsupported root structure");
        let mut keys = BTreeSet::new();
        let mut rows = Vec::new();
        for _ in 0..count {
            let name = rmpv::decode::read_value_with_max_depth(&mut cursor, 8)?;
            let key = name.as_str().context("Expected named fields")?;
            ensure!(
                !key.is_empty() && key.len() <= 256 && keys.insert(key.to_owned()),
                "Duplicate or invalid root field"
            );
            let value = rmpv::decode::read_value_with_max_depth(&mut cursor, 128)?;
            let state = if let Err(error) = schema::check(version, key, &value) {
                format!("Unsupported · {error:#}")
            } else if schema::CORE.contains(&key) || schema::MODERN.contains(&key) {
                "Recognized".to_string()
            } else {
                "Additional field · no schema guarantee".to_string()
            };
            if key == "service_settings" {
                let mut analysis = analysis::Analysis::default();
                analysis.service_values(&value);
                for (id, reason) in analysis.unavailable {
                    rows.push((id, String::new(), reason));
                }
                for def in analysis.fields {
                    rows.push((
                        def.label,
                        analysis::text(&def.original),
                        "Recognized".into(),
                    ));
                }
            }
            rows.push((key.to_owned(), analysis::text(&value), state));
        }
        ensure!(
            cursor.position() as usize + 5 == raw.len(),
            "Unexpected trailing data"
        );
        for &key in schema::CORE.iter().chain(schema::MODERN) {
            if !keys.contains(key) {
                rows.push((
                    key.to_owned(),
                    String::new(),
                    "Missing required field".into(),
                ));
            }
        }
        rows.sort_by_key(|(_, _, s)| {
            if s == "Recognized" {
                1
            } else if s.starts_with("Additional") {
                2
            } else {
                0
            }
        });
        Ok(Self { version, rows })
    }
}
