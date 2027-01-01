//! Studio v3 wire order with v2 read support. Changes to a record require a new format version.
//! The journal and exports compare the canonical bytes, independent of zstd version.
use super::super::{
    batch::Family,
    data::{Book, Deleted, Design, Item, Placement, Project},
};
use super::{Content, Document, LIMIT};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::io::Read;

const MAGIC: &[u8; 4] = b"NXRS";
const VERSION: u8 = 3;
const HEADER: usize = 4 + 1 + 4 + 32;

pub(super) fn legacy(data: &[u8]) -> bool {
    data.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'{')
}

pub(super) fn pack(raw: &[u8]) -> Result<Vec<u8>> {
    ensure!(raw.len() <= LIMIT as usize, "Studio document too large");
    let compressed = zstd::bulk::compress(raw, 1)?;
    ensure!(
        compressed.len() + HEADER <= LIMIT as usize,
        "Studio file too large"
    );
    let mut out = Vec::with_capacity(HEADER + compressed.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    let digest = Sha256::new()
        .chain_update(&out)
        .chain_update(&compressed)
        .finalize();
    out.extend_from_slice(&digest);
    out.extend_from_slice(&compressed);
    Ok(out)
}

pub(super) fn unpack(data: Vec<u8>) -> Result<Vec<u8>> {
    if legacy(&data) {
        return Ok(data);
    }
    ensure!(
        data.starts_with(MAGIC) && data.len() > HEADER,
        "Missing or truncated Rack Studio header"
    );
    ensure!(
        matches!(data[4], 2 | VERSION),
        "Unsupported Rack Studio format v{}. Open with a compatible version.",
        data[4]
    );
    let len = u32::from_le_bytes(data[5..9].try_into()?) as usize;
    ensure!(
        len > 0 && len <= LIMIT as usize,
        "Invalid Rack Studio document length"
    );
    let payload = &data[HEADER..];
    let digest = if data[4] == 2 {
        Sha256::digest(payload)
    } else {
        Sha256::new()
            .chain_update(&data[..9])
            .chain_update(payload)
            .finalize()
    };
    ensure!(
        digest[..] == data[9..HEADER],
        "Rack Studio file is damaged. Restore a verified copy."
    );
    ensure!(
        zstd::zstd_safe::find_frame_compressed_size(payload) == Ok(payload.len()),
        "Expected a single Studio frame"
    );
    let raw = zstd::bulk::decompress(payload, len)?;
    ensure!(raw.len() == len, "Truncated Rack Studio document");
    Ok(raw)
}

pub(super) fn encode<T: Wire>(value: &T) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    value.put(&mut out);
    ensure!(out.len() <= LIMIT as usize, "Studio document too large");
    Ok(out)
}
pub(super) fn decode<T: Wire + serde::de::DeserializeOwned>(data: &[u8]) -> Result<T> {
    if legacy(data) {
        return Ok(serde_json::from_slice(data)?);
    }
    let raw = unpack(data.to_vec())?;
    let mut rest = raw.as_slice();
    let value = T::read(&mut rest)?;
    ensure!(rest.is_empty(), "Unexpected data after Rack Studio record");
    Ok(value)
}

pub(super) trait Wire: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn read(data: &mut &[u8]) -> Result<Self>;
}
macro_rules! number {
    ($t:ty) => {
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn read(data: &mut &[u8]) -> Result<Self> {
                let mut bytes = [0; size_of::<Self>()];
                data.read_exact(&mut bytes)?;
                Ok(Self::from_le_bytes(bytes))
            }
        }
    };
}
number!(u8);
number!(u32);
number!(u64);
number!(i64);
impl Wire for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u64).put(out);
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        Ok(Self::try_from(u64::read(data)?)?)
    }
}
impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        match u8::read(data)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => bail!("Invalid Studio flag"),
        }
    }
}
impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(v) = self {
            v.put(out);
        }
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        bool::read(data)?.then(|| T::read(data)).transpose()
    }
}
impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        out.extend_from_slice(self.as_bytes());
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        let len = u32::read(data)? as usize;
        let s = data.split_off(..len).context("Truncated Studio text")?;
        Ok(std::str::from_utf8(s)?.to_owned())
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        for v in self {
            v.put(out);
        }
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        let n = u32::read(data)? as usize;
        ensure!(n <= data.len(), "Invalid Studio record count");
        let mut items = Vec::with_capacity(n.min(256));
        for _ in 0..n {
            items.push(T::read(data)?);
        }
        Ok(items)
    }
}
macro_rules! record {
    ($t:ident,$($field:ident),+) => {
        impl Wire for $t {
            fn put(&self,out:&mut Vec<u8>){
                $(self.$field.put(out);)+
            }
            fn read(data:&mut &[u8])->Result<Self>{
                Ok(Self{$($field:Wire::read(data)?,)+})
            }
        }
    };
}
impl Wire for Project {
    fn put(&self, out: &mut Vec<u8>) {
        if !self.uptime.is_empty() {
            u32::MAX.put(out);
            self.uptime.put(out);
        }
        self.name.put(out);
        self.folders.put(out);
        self.parents.put(out);
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        // MAX is outside the v2 string length limit.
        let uptime = if data.starts_with(&u32::MAX.to_le_bytes()) {
            u32::read(data)?;
            let version = String::read(data)?;
            ensure!(
                super::super::data::valid_name(&version),
                "Invalid target version"
            );
            version
        } else {
            String::new()
        };
        Ok(Self {
            uptime,
            name: Wire::read(data)?,
            folders: Wire::read(data)?,
            parents: Wire::read(data)?,
        })
    }
}
record!(
    Item, source, workshop, version, id, name, kind, height, cassettes
);
record!(Placement, start, item, fixed, link, local_name);
use super::super::sharing::{Requirement, Requirements};
record!(Requirement, id, version, workshop);
record!(Requirements, uptime, mods);
// The v2 design started with a bounded project index. Reserve its
// impossible maximum for the extended record, keeping legacy bytes stable.
impl Wire for Design {
    fn put(&self, out: &mut Vec<u8>) {
        if let Some(req) = &self.requirements {
            u64::MAX.put(out);
            1u8.put(out);
            req.put(out);
        }
        self.project.put(out);
        self.group.put(out);
        self.name.put(out);
        self.size.put(out);
        self.devices.put(out);
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        let id = u64::read(data)?;
        let (requirements, project) = if id == u64::MAX {
            ensure!(u8::read(data)? == 1, "Unknown design requirements format");
            let req = Requirements::read(data)?;
            req.validate()?;
            (Some(req), usize::read(data)?)
        } else {
            (None, usize::try_from(id)?)
        };
        Ok(Self {
            requirements,
            project,
            group: Wire::read(data)?,
            name: Wire::read(data)?,
            size: Wire::read(data)?,
            devices: Wire::read(data)?,
        })
    }
}
record!(Deleted, design, deleted_at);
record!(Family, name, items);
record!(Document, version, content);
impl Wire for Book {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(b'I');
        self.format.put(out);
        self.projects.put(out);
        self.plans.put(out);
        self.trash.put(out);
        self.templates.put(out);
        self.families.put(out);
        self.removal_epoch.put(out);
        self.active.put(out);
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        ensure!(u8::read(data)? == b'I', "Expected a Rack Studio index");
        Ok(Book {
            format: Wire::read(data)?,
            projects: Wire::read(data)?,
            plans: Wire::read(data)?,
            trash: Wire::read(data)?,
            templates: Wire::read(data)?,
            families: Wire::read(data)?,
            removal_epoch: Wire::read(data)?,
            active: Wire::read(data)?,
        })
    }
}
impl Wire for Content {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Content::Project { project, racks } => {
                out.push(b'P');
                project.put(out);
                racks.put(out);
            }
            Content::Rack(d) => {
                out.push(b'R');
                d.put(out);
            }
            Content::Template(d) => {
                out.push(b'T');
                d.put(out);
            }
        }
    }
    fn read(data: &mut &[u8]) -> Result<Self> {
        Ok(match u8::read(data)? {
            b'P' => Self::Project {
                project: Wire::read(data)?,
                racks: Wire::read(data)?,
            },
            b'R' => Self::Rack(Wire::read(data)?),
            b'T' => Self::Template(Wire::read(data)?),
            _ => bail!("Unknown Rack Studio document type"),
        })
    }
}
