//! Reuse the existing Bevy allocation when an animation changes the data
//! without changing how the mesh is drawn. Keep the normal asset events and
//! extraction so every camera and shadow pass sees the same pose.
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderSet,
    mesh::{
        RenderMesh, RenderMeshBufferInfo,
        allocator::{MeshAllocator, allocate_and_free_meshes},
    },
    render_asset::{ExtractedAssets, RenderAssets},
    render_resource::BufferSize,
    renderer::RenderQueue,
};

pub(super) fn install(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(
            Render,
            refresh
                .in_set(RenderSet::PrepareAssets)
                .before(allocate_and_free_meshes),
        );
    }
}

// A draw can retain both offsets only if all metadata held by RenderMesh
// remains valid. A change of clothing, topology or index width falls through.
fn compatible(mesh: &Mesh, gpu: &RenderMesh) -> bool {
    if gpu.vertex_count == 0
        || mesh.count_vertices() != gpu.vertex_count as usize
        || mesh.primitive_topology() != gpu.primitive_topology()
        || gpu.morph_targets.is_some()
        || mesh.morph_targets().is_some()
    {
        return false;
    }
    match (&gpu.buffer_info, mesh.indices()) {
        (RenderMeshBufferInfo::NonIndexed, None) => {}
        (
            RenderMeshBufferInfo::Indexed {
                count,
                index_format,
            },
            Some(indices),
        ) if *count as usize == indices.len() && *index_format == indices.into() => {}
        _ => return false,
    }
    let layout = &gpu.layout.0;
    layout.layout().array_stride == mesh.get_vertex_size()
        && mesh.attributes().map(|(a, _)| (a.id, a.format)).eq(layout
            .attribute_ids()
            .iter()
            .copied()
            .zip(layout.layout().attributes.iter().map(|a| a.format)))
}

// Write consecutive vertices to mapped memory once, instead of revisiting
// each cache line separately for position, normals, UVs, weights and so on.
// Attribute order is the mesh's own sorted order. No format conversions.
fn pack(mesh: &Mesh, bytes: &mut [u8]) {
    let mut sources: [&[u8]; 8] = [&[]; 8];
    let mut widths = [0; 8];
    let mut n = 0;
    for (a, data) in mesh.attributes() {
        if n == sources.len() {
            return mesh.write_packed_vertex_buffer_data(bytes);
        }
        sources[n] = data.get_bytes();
        widths[n] = a.format.size() as usize;
        n += 1;
    }
    macro_rules! rows {
        ($($col:literal : $width:literal),+) => {{
            for (i, row) in bytes.chunks_exact_mut(0 $(+ $width)+).enumerate() {
                let mut offset = 0;
                $(
                    let start = i * $width;
                    row[offset..offset + $width].copy_from_slice(&sources[$col][start..start + $width]);
                    offset += $width;
                )+
                debug_assert_eq!(offset, row.len());
            }
        }};
    }
    match &widths[..n] {
        [12, 12, 16] => rows!(0:12, 1:12, 2:16),
        [12, 12, 8, 16, 16] => rows!(0:12, 1:12, 2:8, 3:16, 4:16),
        [12, 12, 8, 8, 16, 16] => rows!(0:12, 1:12, 2:8, 3:8, 4:16, 5:16),
        [12, 12, 8, 16, 16, 16, 8] => rows!(0:12, 1:12, 2:8, 3:16, 4:16, 5:16, 6:8),
        [12, 12, 8, 8, 16, 16, 16, 8] => rows!(0:12, 1:12, 2:8, 3:8, 4:16, 5:16, 6:16, 7:8),
        _ => mesh.write_packed_vertex_buffer_data(bytes),
    }
}

fn refresh(
    mut changes: ResMut<ExtractedAssets<RenderMesh>>,
    meshes: Res<RenderAssets<RenderMesh>>,
    allocator: Res<MeshAllocator>,
    queue: Res<RenderQueue>,
) {
    let ExtractedAssets {
        extracted,
        modified,
        removed,
        ..
    } = &mut *changes;
    if modified.is_empty() {
        return;
    }
    extracted.retain(|(id, mesh)| {
        if !modified.contains(id)
            || removed.contains(id)
            || !meshes.get(*id).is_some_and(|gpu| compatible(mesh, gpu))
        {
            return true;
        }
        let Some(vertices) = allocator.mesh_vertex_slice(id) else {
            return true;
        };
        let stride = mesh.get_vertex_size();
        let Some(size) = BufferSize::new(mesh.get_vertex_buffer_size() as u64) else {
            return true;
        };
        if stride % 4 != 0 || size.get() > vertices.range.len() as u64 * stride {
            return true;
        }
        let indices = if let Some(data) = mesh.get_index_buffer_bytes() {
            let Some(slice) = allocator.mesh_index_slice(id) else {
                return true;
            };
            let count = mesh.indices().unwrap().len();
            if count == 0 || count > slice.range.len() || data.len() % 4 != 0 {
                return true;
            }
            let offset = slice.range.start as u64 * (data.len() / count) as u64;
            if offset % 4 != 0 {
                return true;
            }
            Some((slice.buffer, offset, data))
        } else {
            None
        };
        let offset = vertices.range.start as u64 * stride;
        let Some(mut buffer) = queue.write_buffer_with(vertices.buffer, offset, size) else {
            return true;
        };
        pack(mesh, buffer.as_mut());
        drop(buffer);
        if let Some((buffer, offset, data)) = indices {
            queue.write_buffer(buffer, offset, data);
        }
        // The allocator frees every id in modified, even if there is no
        // corresponding upload. Consume both together, leaving added intact
        // so preparation also cancels any older deferred version of this id.
        modified.remove(id);
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::{BaseMeshPipelineKey, Indices, VertexAttributeValues};

    #[test]
    fn reuse_requires_the_same_draw_layout_not_just_the_same_byte_count() {
        let mut m = Mesh::from(Cuboid::default());
        m.insert_indices(Indices::U32(vec![0, 1, 2, 2, 3, 0]));
        let indices = m.indices().unwrap();
        let gpu = RenderMesh {
            vertex_count: m.count_vertices() as u32,
            morph_targets: None,
            buffer_info: RenderMeshBufferInfo::Indexed {
                count: indices.len() as u32,
                index_format: indices.into(),
            },
            key_bits: BaseMeshPipelineKey::from_primitive_topology(m.primitive_topology()),
            layout: m.get_mesh_vertex_buffer_layout(&mut default()),
        };
        assert!(compatible(&m, &gpu));
        m.insert_indices(Indices::U16(vec![0, 1, 2, 2, 3, 0]));
        assert!(!compatible(&m, &gpu));
        m.insert_indices(Indices::U32(vec![3, 1, 2, 2, 3, 0]));
        assert!(compatible(&m, &gpu));
        let uv = m.remove_attribute(Mesh::ATTRIBUTE_UV_0).unwrap();
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv);
        assert!(!compatible(&m, &gpu));
    }

    #[test]
    fn every_animated_layout_matches_the_engine_byte_for_byte() {
        let mut m = Mesh::from(Cuboid::default());
        let n = m.count_vertices();
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1., 0., 0.4, 0.8]; n]);
        let check = |m: &Mesh| {
            let mut got = vec![0; m.get_vertex_buffer_size()];
            let mut expected = vec![0; got.len()];
            pack(m, &mut got);
            m.write_packed_vertex_buffer_data(&mut expected);
            assert_eq!(got, expected);
        };
        check(&m);
        let uv = m.remove_attribute(Mesh::ATTRIBUTE_UV_0).unwrap();
        check(&m);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[0., 0., 1., -1.]; n]);
        for _ in 0..2 {
            check(&m);
            m.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.5, 0.2]; n]);
            check(&m);
            m.remove_attribute(Mesh::ATTRIBUTE_UV_1);
            m.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1., 0., 0., 0.]; n]);
            m.insert_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(vec![[4, 6, 2, 0]; n]),
            );
        }
    }
}
