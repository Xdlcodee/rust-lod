use crate::geometry::Vertex;
use glam::{Vec2, Vec3, Vec4};

const PACKED_VERTEX_STRIDE: usize = 16;

#[derive(Clone, Debug)]
pub struct CompressedPagePayload {
    pub quant_origin: [f32; 3],
    pub quant_scale: [f32; 3],
    pub vertex_count: u32,
    pub lz4_bytes: Vec<u8>,
    pub uncompressed_bytes: u32,
}

/// Octahedral unit-vector encoding into 2 signed bytes (16 bits total).
pub fn encode_oct_normal(n: Vec3) -> [i8; 2] {
    let l1 = n.x.abs() + n.y.abs() + n.z.abs();
    let mut p = if l1 > 1e-6 {
        Vec2::new(n.x / l1, n.y / l1)
    } else {
        Vec2::ZERO
    };
    if n.z < 0.0 {
        let sx = if p.x >= 0.0 { 1.0 } else { -1.0 };
        let sy = if p.y >= 0.0 { 1.0 } else { -1.0 };
        p = Vec2::new((1.0 - p.y.abs()) * sx, (1.0 - p.x.abs()) * sy);
    }
    [
        (p.x.clamp(-1.0, 1.0) * 127.0).round() as i8,
        (p.y.clamp(-1.0, 1.0) * 127.0).round() as i8,
    ]
}

pub fn decode_oct_normal(enc: [i8; 2]) -> Vec3 {
    let fx = enc[0] as f32 / 127.0;
    let fy = enc[1] as f32 / 127.0;
    let mut n = Vec3::new(fx, fy, 1.0 - fx.abs() - fy.abs());
    if n.z < 0.0 {
        let sx = if n.x >= 0.0 { 1.0 } else { -1.0 };
        let sy = if n.y >= 0.0 { 1.0 } else { -1.0 };
        let nx = (1.0 - n.y.abs()) * sx;
        let ny = (1.0 - n.x.abs()) * sy;
        n.x = nx;
        n.y = ny;
    }
    n.normalize_or(Vec3::Y)
}

pub fn compress_vertices(vertices: &[Vertex]) -> Result<CompressedPagePayload, String> {
    if vertices.is_empty() {
        return Ok(CompressedPagePayload {
            quant_origin: [0.0; 3],
            quant_scale: [1.0; 3],
            vertex_count: 0,
            lz4_bytes: Vec::new(),
            uncompressed_bytes: 0,
        });
    }

    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    for v in vertices {
        min_p = min_p.min(v.position);
        max_p = max_p.max(v.position);
    }
    let span = (max_p - min_p).max(Vec3::splat(1e-5));
    let scale = span / 32767.0;

    let mut raw = Vec::with_capacity(vertices.len() * PACKED_VERTEX_STRIDE);
    for v in vertices {
        let rel = (v.position - min_p) / scale;
        let qx = rel.x.clamp(0.0, 32767.0).round() as i16;
        let qy = rel.y.clamp(0.0, 32767.0).round() as i16;
        let qz = rel.z.clamp(0.0, 32767.0).round() as i16;
        let oct = encode_oct_normal(v.normal);
        let u = (v.uv.x.clamp(-16.0, 16.0) * 2047.0).round() as i16;
        let vv = (v.uv.y.clamp(-16.0, 16.0) * 2047.0).round() as i16;
        let rgba = [
            (v.color.x.clamp(0.0, 1.0) * 255.0).round() as u8,
            (v.color.y.clamp(0.0, 1.0) * 255.0).round() as u8,
            (v.color.z.clamp(0.0, 1.0) * 255.0).round() as u8,
            (v.color.w.clamp(0.0, 1.0) * 255.0).round() as u8,
        ];

        raw.extend_from_slice(&qx.to_le_bytes());
        raw.extend_from_slice(&qy.to_le_bytes());
        raw.extend_from_slice(&qz.to_le_bytes());
        raw.push(oct[0] as u8);
        raw.push(oct[1] as u8);
        raw.extend_from_slice(&u.to_le_bytes());
        raw.extend_from_slice(&vv.to_le_bytes());
        raw.extend_from_slice(&rgba);
    }

    let lz4_bytes = lz4_flex::compress_prepend_size(&raw);
    Ok(CompressedPagePayload {
        quant_origin: min_p.to_array(),
        quant_scale: scale.to_array(),
        vertex_count: vertices.len() as u32,
        lz4_bytes,
        uncompressed_bytes: raw.len() as u32,
    })
}

pub fn decompress_vertices(payload: &CompressedPagePayload) -> Result<Vec<Vertex>, String> {
    if payload.vertex_count == 0 {
        return Ok(Vec::new());
    }
    let raw = lz4_flex::decompress_size_prepended(&payload.lz4_bytes)
        .map_err(|e| format!("LZ4 decompression failed: {e}"))?;
    let expected = payload.vertex_count as usize * PACKED_VERTEX_STRIDE;
    if raw.len() != expected {
        return Err(format!(
            "Decompressed vertex payload size mismatch: expected {expected}, got {}",
            raw.len()
        ));
    }

    let origin = Vec3::from_array(payload.quant_origin);
    let scale = Vec3::from_array(payload.quant_scale);
    let mut out = Vec::with_capacity(payload.vertex_count as usize);

    for chunk in raw.chunks_exact(PACKED_VERTEX_STRIDE) {
        let qx = i16::from_le_bytes([chunk[0], chunk[1]]) as f32;
        let qy = i16::from_le_bytes([chunk[2], chunk[3]]) as f32;
        let qz = i16::from_le_bytes([chunk[4], chunk[5]]) as f32;
        let oct = [chunk[6] as i8, chunk[7] as i8];
        let u = i16::from_le_bytes([chunk[8], chunk[9]]) as f32 / 2047.0;
        let v = i16::from_le_bytes([chunk[10], chunk[11]]) as f32 / 2047.0;
        let color = Vec4::new(
            chunk[12] as f32 / 255.0,
            chunk[13] as f32 / 255.0,
            chunk[14] as f32 / 255.0,
            chunk[15] as f32 / 255.0,
        );

        let position = origin + Vec3::new(qx, qy, qz) * scale;
        let normal = decode_oct_normal(oct);

        out.push(Vertex {
            position,
            normal,
            tangent: Vec4::new(1.0, 0.0, 0.0, 1.0),
            uv: Vec2::new(u, v),
            color,
        });
    }

    Ok(out)
}
