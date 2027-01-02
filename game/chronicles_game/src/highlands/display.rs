//! One static mesh per visible erupting vent. Only a small material uniform
//! changes in animation. All times come from the saved, pausable water clock.
use super::{
    activity::{self, Event},
    massif::{Form, Summit},
    *,
};
use crate::{CameraRig, TICK_SECONDS, direct, terrain::land};
use bevy::{
    asset::RenderAssetUsages,
    render::{
        mesh::{Indices, PrimitiveTopology},
        render_resource::{AsBindGroup, ShaderRef},
        view::NoFrustumCulling,
    },
};
const SHADER: Handle<Shader> = bevy::asset::weak_handle!("8dd3a95a-fca9-4dce-825b-cc738bd17647");
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
struct Ejecta {
    #[uniform(0)]
    cycle: Vec4,
    #[uniform(1)]
    wind: Vec4,
}
impl Material for Ejecta {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline<Self>,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::render::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) struct Volcanism;
impl Plugin for Volcanism {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Ejecta> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, |mut shaders: ResMut<Assets<Shader>>| {
            shaders.insert(
                SHADER.id(),
                Shader::from_wgsl(include_str!("plume.wgsl"), "chronicles_plume.wgsl"),
            );
        })
        .add_systems(Update, animate.after(crate::viewpoint::sync));
    }
}
#[derive(Default)]
struct Batch {
    p: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Batch {
    fn particle(&mut self, p: Vec3, props: [f32; 4]) {
        let first = self.p.len() as u32;
        for uv in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
            self.p.push(p.to_array());
            self.uv.push(uv);
            self.color.push(props);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
        .with_inserted_indices(Indices::U32(self.idx))
    }
}

const HALF: i32 = 148;
fn distant(d: Vec2) -> f32 {
    smooth((d.abs().max_element() - (HALF - 34) as f32) / 30.)
}

/// Use exactly the same metre vertices and diagonals as the walking
/// surface near a flow. Interpolating between its banks would span gullies.
/// Only two scanlines of indices are retained during mesh generation.
fn drape(out: &mut Batch, path: &activity::Path, c: &direct::Control, v: Summit, center: IVec2) {
    let offset = (center - v.center).as_vec2();
    let nodes = &path.nodes[..=path.end];
    let mut lengths = [0.; activity::STEPS + 1];
    let mut min = Vec2::splat(f32::MAX);
    let mut max = Vec2::splat(f32::MIN);
    for (i, pair) in nodes.windows(2).enumerate() {
        lengths[i + 1] = lengths[i] + pair[0].p.distance(pair[1].p);
        for n in pair {
            let p = n.p - offset;
            if p.abs().max_element() < (HALF + 112) as f32 {
                min = min.min(p - n.width - 4.);
                max = max.max(p + n.width + 4.);
            }
        }
    }
    if min.x > max.x {
        return;
    }
    let lo = min.floor().as_ivec2().max(IVec2::splat(-HALF));
    let hi = max.ceil().as_ivec2().min(IVec2::splat(HALF));
    const EMPTY: u32 = u32::MAX;
    let mut row = [EMPTY; (2 * HALF + 1) as usize];
    let step = nodes[1].p.length() - nodes[0].p.length();
    let start = nodes[0].p.length();
    for z in lo.y..=hi.y {
        let mut left = EMPTY;
        let mut diagonal = EMPTY;
        for x in lo.x..=hi.x {
            let cell = &mut row[(x + HALF) as usize];
            let above = *cell;
            let at = IVec2::new(x, z);
            let q = offset + at.as_vec2();
            let ring = ((q.length() - start) / step).floor() as i32;
            let mut best = f32::MAX;
            let mut hit = None;
            for i in (ring - 2).max(0)..(ring + 3).min(path.end as i32) {
                let i = i as usize;
                let (a, b) = (nodes[i], nodes[i + 1]);
                let d = b.p - a.p;
                let t = ((q - a.p).dot(d) / d.length_squared()).clamp(0., 1.);
                let off = q - a.p - d * t;
                let width = a.width.lerp(b.width, t);
                let dist = off.length_squared();
                if dist < best && dist < (width + 2.5).powi(2) {
                    best = dist;
                    let side = dist.sqrt().copysign(d.perp_dot(off)) / width;
                    hit = Some((side, width, i, t));
                }
            }
            *cell = if let Some((u, width, i, t)) = hit {
                let surface = c.surface(center + at).site;
                let y = surface.bed + 0.08 + 0.22 * (1. - u * u).max(0.);
                let n = out.p.len() as u32;
                out.p.push([q.x, y, q.y]);
                out.uv.push([u, lengths[i].lerp(lengths[i + 1], t)]);
                out.color.push([
                    0.,
                    (i as f32 + t) / path.end as f32,
                    width,
                    1. - distant(at.as_vec2()),
                ]);
                n
            } else {
                EMPTY
            };
            if above != EMPTY && left != EMPTY {
                if diagonal != EMPTY {
                    out.idx.extend([diagonal, left, above]);
                }
                if *cell != EMPTY {
                    out.idx.extend([above, left, *cell]);
                }
            }
            diagonal = above;
            left = *cell;
        }
    }
}
/// Fuel on the hot verge. Pack the arrival fraction into the existing
/// eruption mesh so a moving front does not spawn one entity per flame.
fn verge(out: &mut Batch, path: &activity::Path, c: &direct::Control, v: Summit, center: IVec2) {
    let offset = (center - v.center).as_vec2();
    for (i, pair) in path.nodes[..=path.end].windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let vec = b.p - a.p;
        if (a.p - offset).abs().max_element() > HALF as f32 + vec.length() + a.width {
            continue;
        }
        let side = vec.normalize().perp();
        let count = (vec.length() / 2.).ceil() as i32;
        for j in 0..count {
            let seed = land().hash(i as i32, j, 9981);
            let t = (j as f32 + seed) / count as f32;
            let along = (i as f32 + t) / path.end as f32;
            for sign in [-1., 1.] {
                let q = a.p + vec * t + side * sign * (a.width.lerp(b.width, t) + 2.5 * seed);
                if (q - offset).abs().max_element() > HALF as f32 {
                    continue;
                }
                let p = v.center + q.round().as_ivec2();
                let site = planet::site(p.x, p.y);
                if site.ocean || site.water > 0. || site.summit.growth() < 0.25 {
                    continue;
                }
                let h = super::habitat(c, p, site);
                let fuel = h.grass.max(h.forest);
                let roll = land().hash(p.x, p.y, 9982);
                if roll >= fuel {
                    continue;
                }
                let base = c.surface(p).site;
                if base.water > 0. {
                    continue;
                }
                let pos = Vec3::new(q.x, base.bed, q.y);
                out.particle(pos, [4., along, roll, fuel]);
                out.particle(pos, [5., along, seed, fuel]);
            }
        }
    }
}

fn build(v: Summit, c: &direct::Control, near: Option<IVec2>) -> Mesh {
    let mut out = Batch::default();
    let paths = activity::channels(v, |paths| paths.paths.clone());
    // Parallel sections follow the actual contour rather than a straight
    // orange ray. Sample the same walking surface within the play window.
    for path in &paths {
        if path.end == 0 {
            continue;
        }
        if let Some(center) = near {
            drape(&mut out, path, c, v, center);
            verge(&mut out, path, c, v, center);
        }
        let mut previous = None;
        let mut length = 0.;
        let mut last = path.nodes[0].p;
        for i in 0..path.end {
            let (a, b) = (path.nodes[i], path.nodes[i + 1]);
            let dir = |k: usize| {
                (path.nodes[(k + 1).min(path.end)].p - path.nodes[k.saturating_sub(1)].p)
                    .normalize_or(Vec2::X)
                    .perp()
            };
            let (na, nb) = (dir(i), dir(i + 1));
            let count = 6;
            for j in 0..count + usize::from(i + 1 == path.end) {
                let f = j as f32 / count as f32;
                let p = a.p.lerp(b.p, f);
                let width = a.width.lerp(b.width, f);
                let side = na.lerp(nb, f) * width;
                length += p.distance(last);
                last = p;
                let first = out.p.len() as u32;
                for k in 0..=6 {
                    let x = k as f32 / 3. - 1.;
                    let q = p + side * x;
                    let g = v.center + q.round().as_ivec2();
                    let fade = near.map_or(1., |c| distant(q - (c - v.center).as_vec2()));
                    let h = planet::site(g.x, g.y).bed + 4.6;
                    out.p.push([q.x, h + 0.44 * (1. - x * x), q.y]);
                    out.uv.push([x, length]);
                    out.color
                        .push([0., (i as f32 + f) / path.end as f32, width, fade]);
                    if let Some(start) = previous
                        && k < 6
                    {
                        let prev = start + k;
                        let next = first + k;
                        out.idx
                            .extend([prev, next, prev + 1, prev + 1, next, next + 1]);
                    }
                }
                previous = Some(first);
            }
        }
    }
    let bed = planet::site(v.center.x, v.center.y).bed;
    let at = Vec3::Y * (bed + 4.);
    for i in 0..260 {
        let a = land().hash(v.center.x, i, 9976);
        let b = land().hash(v.center.y, i, 9977);
        let d = land().hash(v.center.x, i, 9978);
        let kind = if i < 86 {
            1.
        } else if i < 159 {
            2.
        } else {
            3.
        };
        out.particle(at, [kind, a, b, d]);
    }
    out.finish()
}
struct Active {
    key: (u64, IVec2, IVec2, Option<IVec2>),
    entity: Entity,
    handle: Handle<Ejecta>,
    last: Vec4,
}
#[derive(Default)]
struct Field {
    active: [Option<Active>; 9],
    quiet: Option<(u64, IVec2, u64)>,
}

fn animate(
    mut cmd: Commands,
    mut field: Local<Field>,
    c: Option<Res<direct::Control>>,
    (rig, view): (Option<Res<CameraRig>>, Option<Res<crate::viewpoint::View>>),
    (day, acc, aerial): (
        Res<crate::daylight::Day>,
        Res<crate::TickAccumulator>,
        Option<Res<Aerial>>,
    ),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Ejecta>>,
) {
    let (Some(c), Some(rig)) = (c, rig) else {
        return;
    };
    let c = crate::viewpoint::View::render_land(view.as_deref(), &c);
    let focus = view
        .as_deref()
        .and_then(crate::viewpoint::View::flight_eye)
        .unwrap_or(rig.target);
    let g = c.global(focus.x.round() as i32, focus.z.round() as i32);
    let tick = c.water.clock;
    let hidden = c.rushing() || c.cave.is_some();
    if hidden && field.active.iter().all(Option::is_none) {
        return;
    }
    let key = (land().0, g, tick);
    if field.quiet == Some(key) && !hidden {
        return;
    }
    let mut any = false;
    for (i, slot) in field.active.iter_mut().enumerate() {
        let sample = g + IVec2::new(i as i32 % 3 - 1, i as i32 / 3 - 1) * massif::CELL;
        let active = (!hidden)
            .then(|| Summit::at(sample))
            .flatten()
            .filter(|v| {
                v.form != Form::Horn && (v.center - g).as_vec2().length_squared() < 6600. * 6600.
            })
            .and_then(|v| Event::at(v, tick).filter(|e| e.age < 1.51).map(|e| (v, e)));
        let Some((v, event)) = active else {
            if let Some(old) = slot.take() {
                cmd.entity(old.entity).try_despawn();
            }
            continue;
        };
        any = true;
        let near = (aerial.is_none() && (v.center - g).as_vec2().length() < v.radius + 160.)
            .then(|| IVec2::new(g.x.div_euclid(128), g.y.div_euclid(128)) * 128 + IVec2::splat(64));
        let key = (land().0, v.center, c.origin, near);
        let time = event.age * (crate::DAY / 6) as f32 * TICK_SECONDS + acc.0;
        let cycle = Vec4::new(time, event.intensity, event.front, event.hot);
        let wind = activity::air(v).extend(day.light).extend(v.height);
        if let Some(live) = slot
            && live.key == key
        {
            if live.last != cycle
                && let Some(mat) = materials.get_mut(&live.handle)
            {
                mat.cycle = cycle;
                mat.wind = wind;
                live.last = cycle;
            }
            continue;
        }
        if let Some(old) = slot.take() {
            cmd.entity(old.entity).try_despawn();
        }
        let handle = materials.add(Ejecta { cycle, wind });
        let base = (v.center - c.origin).as_vec2();
        let mesh = meshes.add(build(v, c, near));
        let entity = cmd
            .spawn((
                Name::new("Lava, ejecta and ash"),
                Mesh3d(mesh),
                MeshMaterial3d(handle.clone()),
                Transform::from_xyz(base.x, 0., base.y),
                bevy::pbr::NotShadowCaster,
                NoFrustumCulling,
            ))
            .id();
        *slot = Some(Active {
            key,
            entity,
            handle,
            last: cycle,
        });
    }
    field.quiet = (!any && !hidden).then_some(key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_lava_uses_the_walking_grid_including_gully_edges() {
        crate::terrain::elsewhere(Some(4217));
        let summit = Summit::at(Summit::locate(Form::Strato, false).unwrap()).unwrap();
        let (_, bank) = activity::overlook(summit).unwrap();
        let mut path = activity::channels(summit, |channels| {
            channels.paths.iter().max_by_key(|p| p.end).unwrap().clone()
        });
        // Test a short section of a generated channel.
        let start = path.end / 2 - 1;
        path.nodes.copy_within(start..=start + 2, 0);
        path.end = 2;
        let c = direct::Control::default();
        let mut batch = Batch::default();
        drape(&mut batch, &path, &c, summit, bank);
        assert!(!batch.idx.is_empty());
        for &[x, y, z] in &batch.p {
            let p = summit.center + IVec2::new(x as i32, z as i32);
            let height = c.surface(p).site.bed;
            assert!((0.07..0.31).contains(&(y - height)));
        }
        for tri in batch.idx.chunks_exact(3) {
            let [a, b, d] = [0, 1, 2].map(|i| Vec3::from(batch.p[tri[i] as usize]));
            assert_eq!((b - a).cross(d - a).y, 1.);
        }
        crate::terrain::elsewhere(None);
    }
}
