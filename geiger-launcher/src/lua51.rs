use anyhow::{bail, Context, Result};

pub const LUA51_HEADER_SIZE_T_4: [u8; 12] = [
    0x1B, 0x4C, 0x75, 0x61, 0x51, 0x00, 0x01, 0x04, 0x04, 0x04, 0x08, 0x00,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Op {
    Move = 0,
    LoadK = 1,
    LoadBool = 2,
    LoadNil = 3,
    GetUpval = 4,
    GetGlobal = 5,
    GetTable = 6,
    SetGlobal = 7,
    SetUpval = 8,
    SetTable = 9,
    NewTable = 10,
    SelfOp = 11,
    Add = 12,
    Sub = 13,
    Mul = 14,
    Div = 15,
    Mod = 16,
    Pow = 17,
    Unm = 18,
    Not = 19,
    Len = 20,
    Concat = 21,
    Jmp = 22,
    Eq = 23,
    Lt = 24,
    Le = 25,
    Test = 26,
    TestSet = 27,
    Call = 28,
    TailCall = 29,
    Return = 30,
    ForLoop = 31,
    ForPrep = 32,
    TForLoop = 33,
    SetList = 34,
    Close = 35,
    Closure = 36,
    Vararg = 37,
}

#[inline]
pub fn enc_abc(op: Op, a: u32, b: u32, c: u32) -> u32 {
    debug_assert!(a < 256 && b < 512 && c < 512);
    ((op as u32) & 0x3F) | ((a & 0xFF) << 6) | ((c & 0x1FF) << 14) | ((b & 0x1FF) << 23)
}

#[inline]
pub fn enc_abx(op: Op, a: u32, bx: u32) -> u32 {
    debug_assert!(a < 256 && bx < (1 << 18));
    ((op as u32) & 0x3F) | ((a & 0xFF) << 6) | ((bx & 0x3FFFF) << 14)
}

#[inline]
pub fn enc_asbx(op: Op, a: u32, sbx: i32) -> u32 {
    enc_abx(op, a, (sbx + 131_071) as u32)
}

#[inline]
pub fn rk_k(const_idx: u32) -> u32 {
    debug_assert!(const_idx < 256);
    0x100 | const_idx
}

#[inline]
pub fn opcode(ins: u32) -> u32 {
    ins & 0x3F
}

#[inline]
pub fn op_a(ins: u32) -> u32 {
    (ins >> 6) & 0xFF
}

#[inline]
pub fn op_b(ins: u32) -> u32 {
    (ins >> 23) & 0x1FF
}

#[inline]
pub fn op_c(ins: u32) -> u32 {
    (ins >> 14) & 0x1FF
}

#[inline]
pub fn op_bx(ins: u32) -> u32 {
    (ins >> 14) & 0x3FFFF
}

#[derive(Debug, Clone, PartialEq)]
pub enum LuaConst {
    Nil,
    Bool(bool),
    Number(f64),
    String(Vec<u8>),
}

impl LuaConst {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            LuaConst::String(raw) => {
                let trimmed = raw.strip_suffix(&[0]).unwrap_or(raw);
                std::str::from_utf8(trimmed).ok()
            }
            _ => None,
        }
    }

    pub fn as_num(&self) -> Option<f64> {
        match self {
            LuaConst::Number(v) => Some(*v),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LuaProto {
    pub source: Option<Vec<u8>>,
    pub linedefined: u32,
    pub lastlinedefined: u32,
    pub nups: u8,
    pub numparams: u8,
    pub is_vararg: u8,
    pub maxstacksize: u8,
    pub code: Vec<u32>,
    pub consts: Vec<LuaConst>,
    pub protos: Vec<LuaProto>,
    pub nlines: u32,
    pub lineinfo: Vec<u8>,
    pub locvars: Vec<(Option<Vec<u8>>, u32, u32)>,
    pub upvalues: Vec<Option<Vec<u8>>>,
}

impl LuaProto {
    pub fn add_num_const(&mut self, val: f64) -> u32 {
        for (i, c) in self.consts.iter().enumerate() {
            if let LuaConst::Number(x) = c {
                if *x == val {
                    return i as u32;
                }
            }
        }
        self.consts.push(LuaConst::Number(val));
        (self.consts.len() - 1) as u32
    }

    pub fn add_str_const(&mut self, s: &str) -> u32 {
        let mut raw = s.as_bytes().to_vec();
        raw.push(0);
        for (i, c) in self.consts.iter().enumerate() {
            if let LuaConst::String(existing) = c {
                if existing == &raw {
                    return i as u32;
                }
            }
        }
        self.consts.push(LuaConst::String(raw));
        (self.consts.len() - 1) as u32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LuaChunk {
    pub header: [u8; 12],
    pub proto: LuaProto,
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
    size_t_bytes: u8,
}

impl<'a> Cursor<'a> {
    fn read_u8(&mut self) -> Result<u8> {
        let b = *self.buf.get(self.pos).context("unexpected EOF reading u8")?;
        self.pos += 1;
        Ok(b)
    }

    fn read_u32(&mut self) -> Result<u32> {
        let s = self
            .buf
            .get(self.pos..self.pos + 4)
            .context("unexpected EOF reading u32")?;
        self.pos += 4;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn read_size_t(&mut self) -> Result<usize> {
        match self.size_t_bytes {
            4 => Ok(self.read_u32()? as usize),
            8 => {
                let s = self
                    .buf
                    .get(self.pos..self.pos + 8)
                    .context("unexpected EOF reading u64 size_t")?;
                self.pos += 8;
                Ok(u64::from_le_bytes(s.try_into().unwrap()) as usize)
            }
            other => bail!("unsupported size_t width {other}"),
        }
    }

    fn read_f64(&mut self) -> Result<f64> {
        let s = self
            .buf
            .get(self.pos..self.pos + 8)
            .context("unexpected EOF reading f64")?;
        self.pos += 8;
        Ok(f64::from_le_bytes(s.try_into().unwrap()))
    }

    fn read_bytes(&mut self, len: usize) -> Result<Vec<u8>> {
        let s = self
            .buf
            .get(self.pos..self.pos + len)
            .context("unexpected EOF reading bytes")?;
        self.pos += len;
        Ok(s.to_vec())
    }

    fn read_lstring(&mut self) -> Result<Option<Vec<u8>>> {
        let len = self.read_size_t()?;
        if len == 0 {
            Ok(None)
        } else {
            Ok(Some(self.read_bytes(len)?))
        }
    }

    fn read_proto(&mut self) -> Result<LuaProto> {
        let source = self.read_lstring()?;
        let linedefined = self.read_u32()?;
        let lastlinedefined = self.read_u32()?;
        let nups = self.read_u8()?;
        let numparams = self.read_u8()?;
        let is_vararg = self.read_u8()?;
        let maxstacksize = self.read_u8()?;

        let ncode = self.read_u32()? as usize;
        let mut code = Vec::with_capacity(ncode);
        for _ in 0..ncode {
            code.push(self.read_u32()?);
        }

        let nconsts = self.read_u32()? as usize;
        let mut consts = Vec::with_capacity(nconsts);
        for _ in 0..nconsts {
            let tag = self.read_u8()?;
            match tag {
                0 => consts.push(LuaConst::Nil),
                1 => {
                    let v = self.read_u8()? != 0;
                    consts.push(LuaConst::Bool(v));
                }
                3 => consts.push(LuaConst::Number(self.read_f64()?)),
                4 => {
                    let s = self.read_lstring()?.unwrap_or_default();
                    consts.push(LuaConst::String(s));
                }
                other => bail!("unsupported Lua constant tag {other}"),
            }
        }

        let nprotos = self.read_u32()? as usize;
        let mut protos = Vec::with_capacity(nprotos);
        for _ in 0..nprotos {
            protos.push(self.read_proto()?);
        }

        let nlines = self.read_u32()?;
        let lineinfo = self.read_bytes((nlines as usize) * 4)?;

        let nlocs = self.read_u32()? as usize;
        let mut locvars = Vec::with_capacity(nlocs);
        for _ in 0..nlocs {
            let name = self.read_lstring()?;
            let startpc = self.read_u32()?;
            let endpc = self.read_u32()?;
            locvars.push((name, startpc, endpc));
        }

        let nups_dbg = self.read_u32()? as usize;
        let mut upvalues = Vec::with_capacity(nups_dbg);
        for _ in 0..nups_dbg {
            upvalues.push(self.read_lstring()?);
        }

        Ok(LuaProto {
            source,
            linedefined,
            lastlinedefined,
            nups,
            numparams,
            is_vararg,
            maxstacksize,
            code,
            consts,
            protos,
            nlines,
            lineinfo,
            locvars,
            upvalues,
        })
    }
}

fn write_size_t(out: &mut Vec<u8>, val: usize, size_t_bytes: u8) -> Result<()> {
    match size_t_bytes {
        4 => out.extend_from_slice(&(val as u32).to_le_bytes()),
        8 => out.extend_from_slice(&(val as u64).to_le_bytes()),
        other => bail!("unsupported size_t width {other}"),
    }
    Ok(())
}

fn write_lstring(out: &mut Vec<u8>, s: &Option<Vec<u8>>, size_t_bytes: u8) -> Result<()> {
    match s {
        None => write_size_t(out, 0, size_t_bytes)?,
        Some(bytes) => {
            write_size_t(out, bytes.len(), size_t_bytes)?;
            out.extend_from_slice(bytes);
        }
    }
    Ok(())
}

fn serialize_proto(out: &mut Vec<u8>, p: &LuaProto, size_t_bytes: u8) -> Result<()> {
    write_lstring(out, &p.source, size_t_bytes)?;
    out.extend_from_slice(&p.linedefined.to_le_bytes());
    out.extend_from_slice(&p.lastlinedefined.to_le_bytes());
    out.push(p.nups);
    out.push(p.numparams);
    out.push(p.is_vararg);
    out.push(p.maxstacksize);

    out.extend_from_slice(&(p.code.len() as u32).to_le_bytes());
    for ins in &p.code {
        out.extend_from_slice(&ins.to_le_bytes());
    }

    out.extend_from_slice(&(p.consts.len() as u32).to_le_bytes());
    for c in &p.consts {
        match c {
            LuaConst::Nil => out.push(0),
            LuaConst::Bool(b) => {
                out.push(1);
                out.push(u8::from(*b));
            }
            LuaConst::Number(v) => {
                out.push(3);
                out.extend_from_slice(&v.to_le_bytes());
            }
            LuaConst::String(raw) => {
                out.push(4);
                write_size_t(out, raw.len(), size_t_bytes)?;
                out.extend_from_slice(raw);
            }
        }
    }

    out.extend_from_slice(&(p.protos.len() as u32).to_le_bytes());
    for sp in &p.protos {
        serialize_proto(out, sp, size_t_bytes)?;
    }

    out.extend_from_slice(&p.nlines.to_le_bytes());
    out.extend_from_slice(&p.lineinfo);

    out.extend_from_slice(&(p.locvars.len() as u32).to_le_bytes());
    for (name, spc, epc) in &p.locvars {
        write_lstring(out, name, size_t_bytes)?;
        out.extend_from_slice(&spc.to_le_bytes());
        out.extend_from_slice(&epc.to_le_bytes());
    }

    out.extend_from_slice(&(p.upvalues.len() as u32).to_le_bytes());
    for u in &p.upvalues {
        write_lstring(out, u, size_t_bytes)?;
    }

    Ok(())
}

impl LuaChunk {
    pub fn parse(raw: &[u8]) -> Result<Self> {
        let hdr: [u8; 12] = raw
            .get(0..12)
            .context("Lua chunk shorter than 12-byte header")?
            .try_into()
            .unwrap();
        if hdr[0..6] != LUA51_HEADER_SIZE_T_4[0..6] {
            bail!("unexpected Lua 5.1 signature {:02x?}", &hdr[0..6]);
        }
        if hdr[6] != 1 || hdr[7] != 4 || hdr[9] != 4 || hdr[10] != 8 || hdr[11] != 0 {
            bail!("unsupported Lua 5.1 layout header {:02x?}", hdr);
        }
        let size_t_bytes = hdr[8];
        if size_t_bytes != 4 && size_t_bytes != 8 {
            bail!("unsupported size_t width {size_t_bytes}");
        }
        let mut cursor = Cursor {
            buf: raw,
            pos: 12,
            size_t_bytes,
        };
        let proto = cursor.read_proto()?;
        if cursor.pos != raw.len() {
            bail!(
                "trailing bytes in Lua chunk: parsed {}, total {}",
                cursor.pos,
                raw.len()
            );
        }
        Ok(Self { header: hdr, proto })
    }

    pub fn serialize(&self) -> Result<Vec<u8>> {
        self.serialize_with_size_t(self.header[8])
    }

    pub fn serialize_with_size_t(&self, size_t_bytes: u8) -> Result<Vec<u8>> {
        if size_t_bytes != 4 && size_t_bytes != 8 {
            bail!("unsupported size_t width {size_t_bytes}");
        }
        let mut hdr = self.header;
        hdr[8] = size_t_bytes;
        let mut out = Vec::from(hdr);
        serialize_proto(&mut out, &self.proto, size_t_bytes)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instruction_encodings_match_lua51() {
        assert_eq!(enc_abc(Op::Return, 0, 2, 0), 0x0100001E);
        assert_eq!(enc_abx(Op::LoadK, 0, 14), (14 << 14) | 1);
        assert_eq!(enc_asbx(Op::Jmp, 0, 8), ((8 + 131_071) << 14) | 22);
        assert_eq!(rk_k(5), 261);
    }

    #[test]
    fn round_trip_4_and_8_byte_size_t() {
        let p = LuaProto {
            source: Some(b"@main.lua\0".to_vec()),
            linedefined: 0,
            lastlinedefined: 0,
            nups: 0,
            numparams: 0,
            is_vararg: 2,
            maxstacksize: 4,
            code: vec![enc_abx(Op::LoadK, 0, 0), enc_abc(Op::Return, 0, 2, 0)],
            consts: vec![
                LuaConst::String(b"hello\0".to_vec()),
                LuaConst::Number(2_147_483_647.0),
            ],
            protos: vec![],
            nlines: 0,
            lineinfo: vec![],
            locvars: vec![],
            upvalues: vec![],
        };
        let chunk = LuaChunk {
            header: LUA51_HEADER_SIZE_T_4,
            proto: p,
        };
        let b4 = chunk.serialize_with_size_t(4).unwrap();
        let b8 = chunk.serialize_with_size_t(8).unwrap();
        assert_eq!(b8[8], 8);
        assert_eq!(LuaChunk::parse(&b4).unwrap().proto, chunk.proto);
        assert_eq!(LuaChunk::parse(&b8).unwrap().proto, chunk.proto);
    }
}
