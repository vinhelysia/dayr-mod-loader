use anyhow::{bail, Context, Result};

const CAR_MAGIC: &[u8; 4] = b"rac\x01";
const TAG_INDEX: u32 = 1;
const TAG_DATA: u32 = 2;

#[derive(Debug, Clone)]
pub struct CarArchive {
    pub entries: Vec<(String, Vec<u8>)>,
    pub trailer: Vec<u8>,
}

fn read_u32(buf: &[u8], pos: usize) -> Result<u32> {
    let slice = buf
        .get(pos..pos + 4)
        .context("unexpected EOF reading u32 from CAR")?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

impl CarArchive {
    pub fn parse(raw: &[u8]) -> Result<Self> {
        if raw.get(0..4) != Some(CAR_MAGIC) {
            bail!("invalid Corona CAR magic");
        }
        let idx_tag = read_u32(raw, 4)?;
        if idx_tag != TAG_INDEX {
            bail!("unexpected CAR index tag {idx_tag}");
        }
        let idx_len = read_u32(raw, 8)? as usize;
        let num_entries = read_u32(raw, 12)? as usize;

        let mut pos = 16usize;
        let mut max_end = 12usize + idx_len;
        let mut entries = Vec::with_capacity(num_entries);

        for _ in 0..num_entries {
            let etag = read_u32(raw, pos)?;
            if etag != TAG_INDEX {
                bail!("unexpected CAR entry tag {etag} at {pos}");
            }
            let data_off = read_u32(raw, pos + 4)? as usize;
            let name_len = read_u32(raw, pos + 8)? as usize;
            let name_bytes = raw
                .get(pos + 12..pos + 12 + name_len)
                .context("CAR entry name out of bounds")?;
            let name = String::from_utf8(name_bytes.to_vec())
                .context("CAR entry name is not valid UTF-8")?;
            let padded_name = (name_len + 4) & !3;
            pos += 12 + padded_name;

            let dtag = read_u32(raw, data_off)?;
            if dtag != TAG_DATA {
                bail!("unexpected CAR data tag {dtag} at {data_off}");
            }
            let dlen = read_u32(raw, data_off + 4)? as usize;
            let blen = read_u32(raw, data_off + 8)? as usize;
            let payload = raw
                .get(data_off + 12..data_off + 12 + blen)
                .context("CAR data payload out of bounds")?
                .to_vec();

            let chunk_end = data_off + 8 + dlen;
            if chunk_end > max_end {
                max_end = chunk_end;
            }
            entries.push((name, payload));
        }

        if pos != 12 + idx_len {
            bail!(
                "CAR index end mismatch: parsed {pos}, expected {}",
                12 + idx_len
            );
        }

        let trailer = raw.get(max_end..).unwrap_or(&[]).to_vec();
        Ok(Self { entries, trailer })
    }

    pub fn serialize(&self) -> Result<Vec<u8>> {
        let mut idx_size = 0usize;
        for (name, _) in &self.entries {
            let nlen = name.len();
            idx_size += 12 + ((nlen + 4) & !3);
        }
        let idx_len = 4 + idx_size;
        let data_base = 12 + idx_len;

        let mut idx_buf = Vec::with_capacity(idx_size);
        let mut data_buf = Vec::new();

        for (name, payload) in &self.entries {
            let nb = name.as_bytes();
            let padded = (nb.len() + 4) & !3;
            let data_off = u32::try_from(data_base + data_buf.len())
                .context("CAR archive exceeds 4 GiB offset limit")?;

            idx_buf.extend_from_slice(&TAG_INDEX.to_le_bytes());
            idx_buf.extend_from_slice(&data_off.to_le_bytes());
            idx_buf.extend_from_slice(&(nb.len() as u32).to_le_bytes());
            idx_buf.extend_from_slice(nb);
            idx_buf.resize(idx_buf.len() + (padded - nb.len()), 0);

            let dlen_unaligned = 4 + payload.len();
            let dlen_aligned = (dlen_unaligned + 3) & !3;
            data_buf.extend_from_slice(&TAG_DATA.to_le_bytes());
            data_buf.extend_from_slice(&(dlen_aligned as u32).to_le_bytes());
            data_buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            data_buf.extend_from_slice(payload);
            data_buf.resize(data_buf.len() + (dlen_aligned - dlen_unaligned), 0);
        }

        let mut out = Vec::with_capacity(data_base + data_buf.len() + self.trailer.len());
        out.extend_from_slice(CAR_MAGIC);
        out.extend_from_slice(&TAG_INDEX.to_le_bytes());
        out.extend_from_slice(&(idx_len as u32).to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        out.extend_from_slice(&idx_buf);
        out.extend_from_slice(&data_buf);
        out.extend_from_slice(&self.trailer);
        Ok(out)
    }

    pub fn round_trip_matches(&self, original: &[u8]) -> Result<bool> {
        Ok(self.serialize()?.as_slice() == original)
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.entries
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, data)| data.as_slice())
    }

    pub fn set(&mut self, name: &str, data: Vec<u8>) -> bool {
        if let Some((_, existing)) = self.entries.iter_mut().find(|(n, _)| n == name) {
            *existing = data;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn car_round_trip_synthetic() {
        let orig = CarArchive {
            entries: vec![
                ("main.lu".to_string(), b"\x1bLuaQ\x00abc".to_vec()),
                ("lib.a.lu".to_string(), b"1234567".to_vec()),
            ],
            trailer: vec![0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0],
        };
        let bytes = orig.serialize().unwrap();
        let parsed = CarArchive::parse(&bytes).unwrap();
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].0, "main.lu");
        assert_eq!(parsed.entries[1].1, b"1234567");
        assert!(parsed.round_trip_matches(&bytes).unwrap());
    }
}
