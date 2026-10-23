//! Reading captures: INRIA-style `.ply` and the compact `.splat`.
//!
//! A 3DGS ply stores, per vertex, `x y z nx ny nz` then `f_dc_0..2`, `f_rest_0..44`, `opacity`,
//! `scale_0..2`, `rot_0..3` (all raw: colours need `0.5 + C₀·f_dc`, opacity a sigmoid, scales an
//! exponential, rotations a normalisation). Higher-order spherical harmonics (`f_rest_*`) are
//! view-dependent; this renderer keeps the view-independent DC term, which is what a composited
//! capture needs at a fixed camera path, and skips the rest while parsing so a 1M-splat capture
//! costs 56 bytes a splat instead of 248.
//!
//! Anything else that has `x y z` is accepted too: a plain point cloud with `red/green/blue`
//! colours renders as round dots, and `scale_*`/`rot_*` are used when present. Nothing here
//! trusts the file: counts, offsets and strides are checked, and a malformed capture is an error
//! with the reason, never a panic.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// The SH DC basis constant (0.28209479177387814 = 1/(2√π)).
pub const SH_C0: f32 = 0.282_094_8;

/// The most splats one capture may hold (≈ 700 MB of the renderer's arrays).
pub const MAX_SPLATS: usize = 12_000_000;
/// The largest capture file read.
pub const MAX_FILE_BYTES: u64 = 8 << 30;

/// A capture in structure-of-arrays form: what the renderer needs, nothing else.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gaussians {
    pub pos: Vec<[f32; 3]>,
    /// Per-axis standard deviations, in the capture's units (already `exp`-ed).
    pub scale: Vec<[f32; 3]>,
    /// Rotation as a unit quaternion `(w, x, y, z)`.
    pub rot: Vec<[f32; 4]>,
    /// Linear colour from the SH DC term (`0.5 + C₀·f_dc`), unclamped, non-negative.
    pub rgb: Vec<[f32; 3]>,
    /// Opacity in 0–1 (already `sigmoid`-ed).
    pub alpha: Vec<f32>,
}

impl Gaussians {
    pub fn len(&self) -> usize {
        self.pos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    /// Axis-aligned bounds `(min, max)` of the centres, or `None` when empty.
    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let first = *self.pos.first()?;
        let mut lo = first;
        let mut hi = first;
        for p in &self.pos {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        Some((lo, hi))
    }

    /// Diagonal of the bounds, a scale-free size for defaults.
    pub fn extent(&self) -> f32 {
        match self.bounds() {
            Some((lo, hi)) => {
                let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            }
            None => 0.0,
        }
    }

    /// The centre of the bounds.
    pub fn centre(&self) -> [f32; 3] {
        match self.bounds() {
            Some((lo, hi)) => [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5],
            None => [0.0; 3],
        }
    }

    /// Drop splats whose numbers are unusable (NaN/inf), so the renderer can trust the arrays.
    pub(crate) fn sanitise(&mut self) {
        let n = self.pos.len();
        let mut keep = Vec::with_capacity(n);
        for i in 0..n {
            let p = self.pos[i];
            let s = self.scale[i];
            let q = self.rot[i];
            let c = self.rgb[i];
            let a = self.alpha[i];
            let ok = p.iter().chain(s.iter()).chain(q.iter()).chain(c.iter()).all(|v| v.is_finite()) && a.is_finite();
            if ok {
                keep.push(i);
            }
        }
        if keep.len() == n {
            return;
        }
        let pick = |v: &mut Vec<[f32; 3]>| {
            let src = std::mem::take(v);
            *v = keep.iter().filter_map(|&i| src.get(i).copied()).collect();
        };
        pick(&mut self.pos);
        pick(&mut self.scale);
        pick(&mut self.rgb);
        let src = std::mem::take(&mut self.rot);
        self.rot = keep.iter().filter_map(|&i| src.get(i).copied()).collect();
        let src = std::mem::take(&mut self.alpha);
        self.alpha = keep.iter().filter_map(|&i| src.get(i).copied()).collect();
        // a NaN never survives; a zero-size splat is invisible, not a reason to reindex
    }
}

/// What a ply property holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Ty {
    fn parse(s: &str) -> Option<Ty> {
        Some(match s {
            "char" | "int8" => Ty::I8,
            "uchar" | "uint8" => Ty::U8,
            "short" | "int16" => Ty::I16,
            "ushort" | "uint16" => Ty::U16,
            "int" | "int32" => Ty::I32,
            "uint" | "uint32" => Ty::U32,
            "float" | "float32" => Ty::F32,
            "double" | "float64" => Ty::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Ty::I8 | Ty::U8 => 1,
            Ty::I16 | Ty::U16 => 2,
            Ty::I32 | Ty::U32 | Ty::F32 => 4,
            Ty::F64 => 8,
        }
    }

    fn read(self, b: &[u8], at: usize) -> Option<f64> {
        let s = b.get(at..at + self.size())?;
        Some(match self {
            Ty::I8 => *s.first()? as i8 as f64,
            Ty::U8 => *s.first()? as f64,
            Ty::I16 => i16::from_le_bytes([s[0], s[1]]) as f64,
            Ty::U16 => u16::from_le_bytes([s[0], s[1]]) as f64,
            Ty::I32 => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
            Ty::U32 => u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
            Ty::F32 => f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
            Ty::F64 => f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
        })
    }
}

/// One property of an element, with its byte offset inside a fixed-size binary record.
#[derive(Clone, Debug)]
struct Prop {
    name: String,
    ty: Ty,
    /// True for `property list …` (an element per record, so its size is not fixed).
    is_list: bool,
    /// Byte offset in the binary record.
    offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Ascii,
    BinaryLe,
    BinaryBe,
}

struct Header {
    format: Format,
    /// The vertex element's count and properties, and where its data starts.
    count: usize,
    props: Vec<Prop>,
    stride: usize,
    data_at: u64,
}

fn parse_header(bytes: &[u8]) -> Result<Header, String> {
    // The header is ascii and ends at `end_header`; a binary body after it may be anything.
    const NEEDLE: &[u8] = b"end_header";
    let window = &bytes[..bytes.len().min(1 << 20)];
    let pos = window.windows(NEEDLE.len()).position(|w| w == NEEDLE).ok_or_else(|| "ply: no end_header".to_string())?;
    let mut data_at = (pos + NEEDLE.len()) as u64;
    while let Some(&b) = bytes.get(data_at as usize) {
        if b == b'\r' || b == b' ' || b == b'\t' {
            data_at += 1;
        } else {
            if b == b'\n' {
                data_at += 1;
            }
            break;
        }
    }
    let text = std::str::from_utf8(&bytes[..pos + NEEDLE.len()]).map_err(|_| "ply header is not utf-8".to_string())?;
    let mut lines = text.lines();
    let magic = lines.next().ok_or_else(|| "ply: empty file".to_string())?;
    if magic.trim() != "ply" {
        return Err(format!("not a ply file (starts with `{}`)", magic.chars().take(16).collect::<String>()));
    }
    let mut format = None;
    let mut elements: Vec<(String, usize, Vec<Prop>)> = Vec::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() || line.starts_with("comment") || line.starts_with("obj_info") || line == "end_header" {
            continue;
        }
        let mut it = line.split_whitespace();
        match it.next() {
            Some("format") => {
                let f = it.next().unwrap_or_default();
                format = Some(match f {
                    "ascii" => Format::Ascii,
                    "binary_little_endian" => Format::BinaryLe,
                    "binary_big_endian" => Format::BinaryBe,
                    other => return Err(format!("ply: unsupported format `{other}`")),
                });
            }
            Some("element") => {
                let name = it.next().unwrap_or_default().to_string();
                let count: usize = it.next().and_then(|c| c.parse().ok()).ok_or_else(|| format!("ply: element `{name}` has no valid count"))?;
                elements.push((name, count, Vec::new()));
            }
            Some("property") => {
                let (_, _, props) = elements.last_mut().ok_or_else(|| "ply: property before any element".to_string())?;
                let first = it.next().unwrap_or_default();
                if first == "list" {
                    // `property list <count-ty> <item-ty> <name>`
                    let _ = it.next();
                    let _ = it.next();
                    let name = it.next().unwrap_or("").to_string();
                    props.push(Prop { name, ty: Ty::F32, is_list: true, offset: 0 });
                } else {
                    let ty = Ty::parse(first).ok_or_else(|| format!("ply: unknown type `{first}`"))?;
                    let name = it.next().ok_or_else(|| "ply: property without a name".to_string())?;
                    props.push(Prop { name: name.to_string(), ty, is_list: false, offset: 0 });
                }
            }
            Some(_) | None => {}
        }
    }
    let format = format.ok_or_else(|| "ply: no format line".to_string())?;

    // Assign record offsets, and find the vertex element (everything before it must be
    // skippable without reading it).
    let mut skip_bytes = 0u64;
    for (name, count, props) in &mut elements {
        let mut off = 0usize;
        let mut has_list = false;
        for p in props.iter_mut() {
            p.offset = off;
            if p.is_list {
                has_list = true;
            } else {
                off += p.ty.size();
            }
        }
        if name == "vertex" {
            if has_list {
                return Err("ply: list properties in the vertex element are not supported".to_string());
            }
            if *count > MAX_SPLATS {
                return Err(format!("ply: {count} vertices is more than the {MAX_SPLATS} this renderer holds"));
            }
            return Ok(Header { format, count: *count, props: props.clone(), stride: off, data_at: data_at + skip_bytes });
        }
        if has_list && format != Format::Ascii {
            return Err(format!("ply: element `{name}` before `vertex` has a list property, so its size is unknown"));
        }
        if format != Format::Ascii {
            skip_bytes += (off as u64).saturating_mul(*count as u64);
            if data_at + skip_bytes > MAX_FILE_BYTES {
                return Err("ply: header offsets out of range".to_string());
            }
        }
    }
    Err("ply: no vertex element".to_string())
}

/// Read a capture: `.splat` by extension, otherwise ply.
pub fn load(path: &Path) -> Result<Gaussians, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!("{}: {:.1} GB is larger than the {:.0} GB cap", path.display(), meta.len() as f64 / 1e9, MAX_FILE_BYTES as f64 / 1e9));
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut g = match ext.as_str() {
        "splat" => parse_splat(path)?,
        _ => parse_ply(path)?,
    };
    if g.is_empty() {
        return Err(format!("{}: no splats (is this a gaussian capture?)", path.display()));
    }
    // A capture with no scale property renders as dots a little smaller than the scene.
    let fallback = (g.extent() * 0.002).max(1e-6);
    for s in &mut g.scale {
        if s.iter().all(|v| *v <= 0.0) {
            *s = [fallback; 3];
        }
    }
    g.sanitise();
    if g.is_empty() {
        return Err(format!("{}: every splat had non-finite values", path.display()));
    }
    Ok(g)
}

fn parse_ply(path: &Path) -> Result<Gaussians, String> {
    let mut f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut head = vec![0u8; 1 << 16];
    let n = f.read(&mut head).map_err(|e| format!("{}: {e}", path.display()))?;
    head.truncate(n);
    let h = parse_header(&head)?;
    let mut g = Gaussians::default();
    g.pos.reserve(h.count);
    g.scale.reserve(h.count);
    g.rot.reserve(h.count);
    g.rgb.reserve(h.count);
    g.alpha.reserve(h.count);

    match h.format {
        Format::Ascii => {
            f.seek(SeekFrom::Start(0)).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut br = BufReader::new(f);
            read_ascii(&mut br, &h, &mut g).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(g)
        }
        Format::BinaryLe => {
            f.seek(SeekFrom::Start(h.data_at)).map_err(|e| format!("{}: {e}", path.display()))?;
            read_binary(&mut f, &h, &mut g).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(g)
        }
        Format::BinaryBe => Err(format!("{}: big-endian ply is not supported (convert to little-endian)", path.display())),
    }
}

/// What one vertex row carries, resolved by name.
struct Slots {
    x: usize,
    y: usize,
    z: usize,
    dc: [Option<usize>; 3],
    rgb: [Option<usize>; 3],
    rgb_byte: bool,
    opacity: Option<usize>,
    scale: [Option<usize>; 3],
    rot: [Option<usize>; 4],
}

impl Slots {
    fn of(props: &[Prop]) -> Result<Slots, String> {
        let at = |name: &str| props.iter().position(|p| p.name == name);
        let (x, y, z) = match (at("x"), at("y"), at("z")) {
            (Some(x), Some(y), Some(z)) => (x, y, z),
            _ => return Err("ply: vertex element has no x/y/z".to_string()),
        };
        let rgb_byte = ["red", "green", "blue"].iter().filter_map(|n| at(n)).any(|i| props.get(i).map(|p| p.ty == Ty::U8).unwrap_or(false));
        Ok(Slots {
            x,
            y,
            z,
            dc: [at("f_dc_0"), at("f_dc_1"), at("f_dc_2")],
            rgb: [at("red"), at("green"), at("blue")],
            rgb_byte,
            opacity: at("opacity"),
            scale: [at("scale_0"), at("scale_1"), at("scale_2")],
            rot: [at("rot_0"), at("rot_1"), at("rot_2"), at("rot_3")],
        })
    }
}

fn push_vertex(g: &mut Gaussians, v: &[f64], slots: &Slots, props: &[Prop]) -> Result<(), String> {
    let num = |i: usize| v.get(i).copied().unwrap_or(f64::NAN);
    let p = [num(slots.x) as f32, num(slots.y) as f32, num(slots.z) as f32];

    let mut rgb = [0.5f32; 3];
    if let (Some(a), Some(b), Some(c)) = (slots.dc[0], slots.dc[1], slots.dc[2]) {
        for (k, i) in [a, b, c].iter().enumerate() {
            rgb[k] = (0.5 + SH_C0 * num(*i) as f32).max(0.0);
        }
    } else if let (Some(a), Some(b), Some(c)) = (slots.rgb[0], slots.rgb[1], slots.rgb[2]) {
        let scale = if slots.rgb_byte { 1.0 / 255.0 } else { 1.0 };
        for (k, i) in [a, b, c].iter().enumerate() {
            rgb[k] = (num(*i) as f32 * scale).max(0.0);
        }
    } else if let Some(i) = props.iter().position(|p| p.name == "intensity") {
        let v = num(i) as f32;
        rgb = [v, v, v];
    }

    let alpha = match slots.opacity {
        Some(i) => 1.0 / (1.0 + (-num(i) as f32).exp()),
        None => 1.0,
    };

    let mut scale = [0.0f32; 3];
    let mut any_scale = false;
    for k in 0..3 {
        if let Some(i) = slots.scale[k] {
            scale[k] = (num(i) as f32).exp().max(0.0);
            any_scale = true;
        }
    }
    if !any_scale {
        scale = [0.0; 3]; // the loader fills in a scene-relative default
    }

    let mut rot = [1.0f32, 0.0, 0.0, 0.0];
    let mut any_rot = false;
    for k in 0..4 {
        if let Some(i) = slots.rot[k] {
            rot[k] = num(i) as f32;
            any_rot = true;
        }
    }
    if any_rot {
        let n = (rot[0] * rot[0] + rot[1] * rot[1] + rot[2] * rot[2] + rot[3] * rot[3]).sqrt();
        if !(n > 1e-12) || !n.is_finite() {
            return Err("ply: a rotation quaternion is zero".to_string());
        }
        rot = [rot[0] / n, rot[1] / n, rot[2] / n, rot[3] / n];
    }

    g.pos.push(p);
    g.scale.push(scale);
    g.rot.push(rot);
    g.rgb.push(rgb);
    g.alpha.push(alpha.clamp(0.0, 1.0));
    Ok(())
}

fn read_binary<R: Read>(f: &mut R, h: &Header, g: &mut Gaussians) -> Result<(), String> {
    let slots = Slots::of(&h.props)?;
    if h.stride == 0 {
        return Err("ply: vertex element has no properties".to_string());
    }
    let mut buf = vec![0u8; h.stride];
    for _ in 0..h.count {
        f.read_exact(&mut buf).map_err(|e| format!("truncated vertex data: {e}"))?;
        let mut vals = Vec::with_capacity(h.props.len());
        for p in &h.props {
            let v = p.ty.read(&buf, p.offset).ok_or_else(|| "ply: short vertex record".to_string())?;
            vals.push(v);
        }
        push_vertex(g, &vals, &slots, &h.props)?;
    }
    Ok(())
}

fn read_ascii<R: BufRead>(reader: &mut R, h: &Header, g: &mut Gaussians) -> Result<(), String> {
    let slots = Slots::of(&h.props)?;
    // Skip to the vertex data: the header lines, then the records of elements before it.
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Err("ply: file ended inside the header".to_string());
        }
        if line.trim() == "end_header" {
            break;
        }
    }
    for _ in 0..h.count {
        line.clear();
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Err("ply: fewer vertex rows than the header says".to_string());
        }
        let mut vals = Vec::with_capacity(h.props.len());
        for tok in line.split_whitespace().take(h.props.len()) {
            vals.push(tok.parse::<f64>().map_err(|_| format!("ply: `{tok}` is not a number"))?);
        }
        if vals.len() < h.props.len() {
            return Err("ply: a vertex row has too few values".to_string());
        }
        push_vertex(g, &vals, &slots, &h.props)?;
    }
    Ok(())
}

/// The compact `.splat` format: 32 bytes a splat — position (3×f32), scale (3×f32), colour
/// (4×u8), rotation (4×u8, `(v−128)/128` as `w, x, y, z`).
fn parse_splat(path: &Path) -> Result<Gaussians, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    const REC: usize = 32;
    if bytes.len() % REC != 0 {
        return Err(format!("{}: {} bytes is not a whole number of 32-byte splats", path.display(), bytes.len()));
    }
    let n = bytes.len() / REC;
    if n > MAX_SPLATS {
        return Err(format!("{}: {n} splats is more than the {MAX_SPLATS} this renderer holds", path.display()));
    }
    let mut g = Gaussians::default();
    g.pos.reserve(n);
    g.scale.reserve(n);
    g.rot.reserve(n);
    g.rgb.reserve(n);
    g.alpha.reserve(n);
    for r in bytes.chunks_exact(REC) {
        let f = |i: usize| f32::from_le_bytes([r[i * 4], r[i * 4 + 1], r[i * 4 + 2], r[i * 4 + 3]]);
        let c = |i: usize| r.get(24 + i).copied().unwrap_or(255);
        let q = |i: usize| (r.get(28 + i).copied().unwrap_or(128) as f32 - 128.0) / 128.0;
        g.pos.push([f(0), f(1), f(2)]);
        g.scale.push([f(3).abs(), f(4).abs(), f(5).abs()]);
        g.rgb.push([c(0) as f32 / 255.0, c(1) as f32 / 255.0, c(2) as f32 / 255.0]);
        g.alpha.push(c(3) as f32 / 255.0);
        let q = [q(0), q(1), q(2), q(3)];
        let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        g.rot.push(if len > 1e-6 { [q[0] / len, q[1] / len, q[2] / len, q[3] / len] } else { [1.0, 0.0, 0.0, 0.0] });
    }
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_temp(name: &str, body: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ec-splat-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let p = dir.join(name);
        std::fs::write(&p, body).expect("write");
        p
    }

    fn sigmoid(x: f32) -> f32 {
        1.0 / (1.0 + (-x).exp())
    }

    #[test]
    fn ascii_ply_takes_the_3dgs_activations() {
        let body = "\
ply
format ascii 1.0
comment made by the test
element vertex 2
property float x
property float y
property float z
property float nx
property float ny
property float nz
property float f_dc_0
property float f_dc_1
property float f_dc_2
property float opacity
property float scale_0
property float scale_1
property float scale_2
property float rot_0
property float rot_1
property float rot_2
property float rot_3
end_header
1 2 3 0 0 0 1 0 0 0 0 0 0 2 0 0 0
-1 0 0 0 0 0 0 0.5 -0.5 5 0.1 -0.2 0 1 0 0 0
";
        let g = load(&write_temp("a.ply", body.as_bytes())).expect("parse");
        assert_eq!(g.len(), 2);
        assert_eq!(g.pos[0], [1.0, 2.0, 3.0]);
        // 0.5 + C0*f_dc
        assert!((g.rgb[0][0] - (0.5 + SH_C0)).abs() < 1e-5, "{:?}", g.rgb[0]);
        assert!((g.rgb[1][2] - (0.5 - SH_C0 * 0.5)).abs() < 1e-5, "{:?}", g.rgb[1]);
        // opacity is a sigmoid, scale an exponential, rotation a normalisation
        assert!((g.alpha[0] - 0.5).abs() < 1e-6, "{}", g.alpha[0]);
        assert!((g.alpha[1] - sigmoid(5.0)).abs() < 1e-6);
        assert!((g.scale[1][0] - 0.1f32.exp()).abs() < 1e-6, "{:?}", g.scale[1]);
        assert!((g.rot[1][0] - 1.0).abs() < 1e-6 && g.rot[1][1].abs() < 1e-6);
    }

    #[test]
    fn binary_ply_reads_the_same_values() {
        let mut body = Vec::new();
        body.extend_from_slice(
            b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n",
        );
        for v in [1.5f32, -2.0, 0.25] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&[255u8, 128, 0]);
        let g = load(&write_temp("b.ply", &body)).expect("parse");
        assert_eq!(g.len(), 1);
        assert_eq!(g.pos[0], [1.5, -2.0, 0.25]);
        assert!((g.rgb[0][0] - 1.0).abs() < 1e-6 && (g.rgb[0][2]).abs() < 1e-6);
        // no scale property: a small default relative to the scene
        assert!(g.scale[0][0] > 0.0, "{:?}", g.scale[0]);
        assert!((g.alpha[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_mesh_ply_skips_its_face_element() {
        let mut body = Vec::new();
        body.extend_from_slice(
            b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n",
        );
        for v in [0.0f32, 0.0, 2.0] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&[3u8]); // a face with 3 indices
        body.extend_from_slice(&[0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let g = load(&write_temp("c.ply", &body)).expect("parse");
        assert_eq!(g.pos[0], [0.0, 0.0, 2.0]);
    }

    #[test]
    fn splat_records_parse() {
        let mut body = Vec::new();
        for v in [0.0f32, 1.0, 2.0, 0.1, 0.2, 0.3] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&[255u8, 0, 0, 128]);
        body.extend_from_slice(&[128u8, 128, 128, 128]);
        let g = load(&write_temp("d.splat", &body)).expect("parse");
        assert_eq!(g.pos[0], [0.0, 1.0, 2.0]);
        assert_eq!(g.scale[0], [0.1, 0.2, 0.3]);
        assert!((g.alpha[0] - 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(g.rot[0], [1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn broken_captures_are_errors_not_crashes() {
        let cases: [(&str, &[u8]); 6] = [
            ("notply.ply", b"hello"),
            ("noheader.ply", b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\n"),
            ("noxyz.ply", b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float a\nend_header\n1\n"),
            ("short.ply", b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nend_header\n1 2 3\n"),
            ("trunc.ply", b"ply\nformat binary_little_endian 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nend_header\n"),
            ("odd.splat", b"12345"),
        ];
        for (name, body) in cases {
            let p = write_temp(name, body);
            assert!(load(&p).is_err(), "{name} should fail: {:?}", load(&p));
        }
        // a nonexistent path too
        assert!(load(Path::new("/nonexistent/x.ply")).is_err());
    }

    #[test]
    fn a_huge_vertex_count_is_refused_before_allocating() {
        let body = b"ply\nformat ascii 1.0\nelement vertex 999999999999\nproperty float x\nproperty float y\nproperty float z\nend_header\n";
        let e = load(&write_temp("huge.ply", body)).unwrap_err();
        assert!(e.contains("vertices"), "{e}");
    }

    #[test]
    fn non_finite_splats_are_dropped() {
        let body = "\
ply
format ascii 1.0
element vertex 2
property float x
property float y
property float z
end_header
0 0 0
nan 0 0
";
        let g = load(&write_temp("nan.ply", body.as_bytes())).expect("parse");
        assert_eq!(g.len(), 1);
    }
}
