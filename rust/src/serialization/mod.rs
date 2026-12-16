use crate::compression::{compress_vertices, decompress_vertices, CompressedPagePayload};
use crate::geometry::{BoundingSphere, Vertex};
use crate::hierarchy::{HierarchyGroup, LodHierarchy};
use crate::meshlets::{Meshlet, NormalCone};
use glam::{Vec3, Vec4};

pub const GPLUS_MAGIC: [u8; 8] = *b"GPLUS\x01\x00\x00";
pub const GPLUS_FORMAT_VERSION: u32 = 1;
const HEADER_SIZE: usize = 80;

#[derive(Clone, Debug)]
pub struct GplusResourceData {
    pub format_version: u32,
    pub source_hash: [u8; 32],
    pub hierarchy: LodHierarchy,
    pub material_names: Vec<String>,
}

fn write_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_f32(buf: &mut Vec<u8>, v: f32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_vec3(buf: &mut Vec<u8>, v: Vec3) {
    write_f32(buf, v.x);
    write_f32(buf, v.y);
    write_f32(buf, v.z);
}

fn write_vec4(buf: &mut Vec<u8>, v: Vec4) {
    write_f32(buf, v.x);
    write_f32(buf, v.y);
    write_f32(buf, v.z);
    write_f32(buf, v.w);
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| "Binary offset overflow".to_string())?;
        if end > self.data.len() {
            return Err(format!(
                "Unexpected EOF reading {len} bytes at offset {}",
                self.pos
            ));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f32(&mut self) -> Result<f32, String> {
        let b = self.read_bytes(4)?;
        let f = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if !f.is_finite() {
            return Err("Non-finite float encountered in .gplus payload".to_string());
        }
        Ok(f)
    }

    fn read_vec3(&mut self) -> Result<Vec3, String> {
        Ok(Vec3::new(self.read_f32()?, self.read_f32()?, self.read_f32()?))
    }

    fn read_vec4(&mut self) -> Result<Vec4, String> {
        Ok(Vec4::new(
            self.read_f32()?,
            self.read_f32()?,
            self.read_f32()?,
            self.read_f32()?,
        ))
    }
}

pub fn serialize_gplus(res: &GplusResourceData) -> Result<Vec<u8>, String> {
    let mut payload = Vec::new();

    // 1. Metadata & material names
    write_u32(&mut payload, res.hierarchy.max_lod_level);
    write_vec3(&mut payload, res.hierarchy.total_bounds.center);
    write_f32(&mut payload, res.hierarchy.total_bounds.radius);

    write_u32(&mut payload, res.material_names.len() as u32);
    for name in &res.material_names {
        let bytes = name.as_bytes();
        write_u32(&mut payload, bytes.len() as u32);
        payload.extend_from_slice(bytes);
    }

    // 2. Compressed vertex payload (single LZ4 page for v1; paged chunks supported via page_index)
    let compressed_verts = compress_vertices(&res.hierarchy.vertices)?;
    for f in compressed_verts.quant_origin {
        write_f32(&mut payload, f);
    }
    for f in compressed_verts.quant_scale {
        write_f32(&mut payload, f);
    }
    write_u32(&mut payload, compressed_verts.vertex_count);
    write_u32(&mut payload, compressed_verts.uncompressed_bytes);
    write_u32(&mut payload, compressed_verts.lz4_bytes.len() as u32);
    payload.extend_from_slice(&compressed_verts.lz4_bytes);

    // 3. Tangents (preserved alongside compressed vertex stream)
    write_u32(&mut payload, res.hierarchy.vertices.len() as u32);
    for v in &res.hierarchy.vertices {
        write_vec4(&mut payload, v.tangent);
    }

    // 4. Meshlets
    write_u32(&mut payload, res.hierarchy.meshlets.len() as u32);
    for m in &res.hierarchy.meshlets {
        write_u32(&mut payload, m.id);
        write_u32(&mut payload, m.lod_level);
        write_u32(&mut payload, m.material_index);
        write_vec3(&mut payload, m.bounds.center);
        write_f32(&mut payload, m.bounds.radius);
        write_vec3(&mut payload, m.normal_cone.axis);
        write_f32(&mut payload, m.normal_cone.cutoff);
        write_f32(&mut payload, m.geometric_error);
        write_u32(&mut payload, m.parent_node.unwrap_or(u32::MAX));
        write_u32(&mut payload, m.page_index);
        write_u32(&mut payload, m.local_vertices.len() as u32);
        for &vi in &m.local_vertices {
            write_u32(&mut payload, vi);
        }
        write_u32(&mut payload, m.local_indices.len() as u32);
        payload.extend_from_slice(&m.local_indices);
    }

    // 5. Hierarchy Groups
    write_u32(&mut payload, res.hierarchy.groups.len() as u32);
    for g in &res.hierarchy.groups {
        write_u32(&mut payload, g.id);
        write_u32(&mut payload, g.lod_level);
        write_vec3(&mut payload, g.bounds.center);
        write_f32(&mut payload, g.bounds.radius);
        write_vec3(&mut payload, g.parent_bounds.center);
        write_f32(&mut payload, g.parent_bounds.radius);
        write_f32(&mut payload, g.error);
        // Represent infinite parent_error safely as f32::MAX on disk
        let pe = if g.parent_error.is_infinite() {
            f32::MAX
        } else {
            g.parent_error
        };
        write_f32(&mut payload, pe);
        write_u32(&mut payload, g.meshlet_indices.len() as u32);
        for &mi in &g.meshlet_indices {
            write_u32(&mut payload, mi);
        }
        write_u32(&mut payload, g.parent_groups.len() as u32);
        for &pg in &g.parent_groups {
            write_u32(&mut payload, pg);
        }
        write_u32(&mut payload, g.child_groups.len() as u32);
        for &cg in &g.child_groups {
            write_u32(&mut payload, cg);
        }
    }

    let crc = crc32fast::hash(&payload);

    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
    out.extend_from_slice(&GPLUS_MAGIC);
    write_u32(&mut out, GPLUS_FORMAT_VERSION);
    write_u32(&mut out, 1); // flags: bit 0 = LZ4 compressed vertices
    out.extend_from_slice(&res.source_hash);
    write_u32(&mut out, res.material_names.len() as u32);
    write_u32(&mut out, res.hierarchy.meshlets.len() as u32);
    write_u32(&mut out, res.hierarchy.groups.len() as u32);
    write_u32(&mut out, 1); // page_count
    write_u32(&mut out, crc);
    out.extend_from_slice(&[0u8; 12]);
    debug_assert_eq!(out.len(), HEADER_SIZE);
    out.extend_from_slice(&payload);
    Ok(out)
}

pub fn deserialize_gplus(bytes: &[u8]) -> Result<GplusResourceData, String> {
    if bytes.len() < HEADER_SIZE {
        return Err(format!(
            "Invalid .gplus file: length {} is smaller than {HEADER_SIZE}-byte header",
            bytes.len()
        ));
    }

    let mut hdr = Cursor::new(&bytes[..HEADER_SIZE]);
    let magic = hdr.read_bytes(8)?;
    if magic != GPLUS_MAGIC {
        return Err("Invalid .gplus magic header".to_string());
    }
    let version = hdr.read_u32()?;
    if version != GPLUS_FORMAT_VERSION {
        return Err(format!("Unsupported .gplus format version {version}"));
    }
    let _flags = hdr.read_u32()?;
    let mut source_hash = [0u8; 32];
    source_hash.copy_from_slice(hdr.read_bytes(32)?);
    let _surface_count = hdr.read_u32()?;
    let expected_meshlets = hdr.read_u32()? as usize;
    let expected_groups = hdr.read_u32()? as usize;
    let _page_count = hdr.read_u32()?;
    let expected_crc = hdr.read_u32()?;

    let payload = &bytes[HEADER_SIZE..];
    let actual_crc = crc32fast::hash(payload);
    if actual_crc != expected_crc {
        return Err(format!(
            "Corrupted .gplus payload (CRC32 mismatch: expected {expected_crc:#010x}, got {actual_crc:#010x})"
        ));
    }

    let mut cur = Cursor::new(payload);
    let max_lod_level = cur.read_u32()?;
    let total_center = cur.read_vec3()?;
    let total_radius = cur.read_f32()?;
    let total_bounds = BoundingSphere {
        center: total_center,
        radius: total_radius,
    };

    let mat_count = cur.read_u32()? as usize;
    if mat_count > 4096 {
        return Err("Excessive material count in .gplus header".to_string());
    }
    let mut material_names = Vec::with_capacity(mat_count);
    for _ in 0..mat_count {
        let len = cur.read_u32()? as usize;
        if len > 4096 {
            return Err("Material name too long in .gplus payload".to_string());
        }
        let s_bytes = cur.read_bytes(len)?;
        let s = std::str::from_utf8(s_bytes)
            .map_err(|_| "Invalid UTF-8 in material name".to_string())?;
        material_names.push(s.to_string());
    }

    let quant_origin = [cur.read_f32()?, cur.read_f32()?, cur.read_f32()?];
    let quant_scale = [cur.read_f32()?, cur.read_f32()?, cur.read_f32()?];
    let vertex_count = cur.read_u32()?;
    let uncompressed_bytes = cur.read_u32()?;
    let lz4_len = cur.read_u32()? as usize;
    let lz4_bytes = cur.read_bytes(lz4_len)?.to_vec();

    let mut vertices: Vec<Vertex> = decompress_vertices(&CompressedPagePayload {
        quant_origin,
        quant_scale,
        vertex_count,
        lz4_bytes,
        uncompressed_bytes,
    })?;

    let tangent_count = cur.read_u32()? as usize;
    if tangent_count != vertices.len() {
        return Err("Tangent array length mismatch in .gplus payload".to_string());
    }
    for v in &mut vertices {
        v.tangent = cur.read_vec4()?;
    }

    let meshlet_count = cur.read_u32()? as usize;
    if meshlet_count != expected_meshlets {
        return Err("Meshlet count mismatch vs header".to_string());
    }
    let mut meshlets = Vec::with_capacity(meshlet_count);
    for _ in 0..meshlet_count {
        let id = cur.read_u32()?;
        let lod_level = cur.read_u32()?;
        let material_index = cur.read_u32()?;
        let m_center = cur.read_vec3()?;
        let m_radius = cur.read_f32()?;
        let cone_axis = cur.read_vec3()?;
        let cone_cutoff = cur.read_f32()?;
        let geometric_error = cur.read_f32()?;
        let parent_raw = cur.read_u32()?;
        let parent_node = if parent_raw == u32::MAX {
            None
        } else {
            Some(parent_raw)
        };
        let page_index = cur.read_u32()?;

        let lv_count = cur.read_u32()? as usize;
        if lv_count > 256 {
            return Err("Meshlet vertex count exceeds bounds".to_string());
        }
        let mut local_vertices = Vec::with_capacity(lv_count);
        for _ in 0..lv_count {
            let vi = cur.read_u32()?;
            if (vi as usize) >= vertices.len() {
                return Err("Meshlet vertex index out of bounds".to_string());
            }
            local_vertices.push(vi);
        }

        let li_count = cur.read_u32()? as usize;
        if li_count > 256 * 3 || li_count % 3 != 0 {
            return Err("Meshlet local index count invalid".to_string());
        }
        let local_indices = cur.read_bytes(li_count)?.to_vec();
        for &li in &local_indices {
            if (li as usize) >= local_vertices.len() {
                return Err("Meshlet local triangle index out of bounds".to_string());
            }
        }

        meshlets.push(Meshlet {
            id,
            lod_level,
            material_index,
            local_vertices,
            local_indices,
            bounds: BoundingSphere {
                center: m_center,
                radius: m_radius,
            },
            aabb: Default::default(),
            normal_cone: NormalCone {
                axis: cone_axis,
                cutoff: cone_cutoff,
            },
            geometric_error,
            parent_node,
            page_index,
            resident: true,
        });
    }

    let group_count = cur.read_u32()? as usize;
    if group_count != expected_groups {
        return Err("Hierarchy group count mismatch vs header".to_string());
    }
    let mut groups = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        let id = cur.read_u32()?;
        let lod_level = cur.read_u32()?;
        let bounds = BoundingSphere {
            center: cur.read_vec3()?,
            radius: cur.read_f32()?,
        };
        let parent_bounds = BoundingSphere {
            center: cur.read_vec3()?,
            radius: cur.read_f32()?,
        };
        let error = cur.read_f32()?;
        let pe_raw = cur.read_f32()?;
        let parent_error = if pe_raw >= f32::MAX * 0.5 {
            f32::INFINITY
        } else {
            pe_raw
        };

        let mi_count = cur.read_u32()? as usize;
        let mut meshlet_indices = Vec::with_capacity(mi_count);
        for _ in 0..mi_count {
            let mi = cur.read_u32()?;
            if (mi as usize) >= meshlets.len() {
                return Err("Group meshlet reference out of bounds".to_string());
            }
            meshlet_indices.push(mi);
        }

        let pg_count = cur.read_u32()? as usize;
        let mut parent_groups = Vec::with_capacity(pg_count);
        for _ in 0..pg_count {
            parent_groups.push(cur.read_u32()?);
        }

        let cg_count = cur.read_u32()? as usize;
        let mut child_groups = Vec::with_capacity(cg_count);
        for _ in 0..cg_count {
            child_groups.push(cur.read_u32()?);
        }

        groups.push(HierarchyGroup {
            id,
            lod_level,
            bounds,
            parent_bounds,
            error,
            parent_error,
            meshlet_indices,
            parent_groups,
            child_groups,
        });
    }

    let hierarchy = LodHierarchy {
        vertices,
        meshlets,
        groups,
        max_lod_level,
        total_bounds,
    };
    hierarchy.validate()?;

    Ok(GplusResourceData {
        format_version: version,
        source_hash,
        hierarchy,
        material_names,
    })
}
