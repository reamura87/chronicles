//! What the processor does in a frame, stage by stage, with `--passes`.
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::{ExtractSchedule, Render, RenderApp, RenderSet};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

const NAMES: [&str; 11] = [
    "game before update",
    "game update",
    "game after update",
    "game waits",
    "render extract",
    "render assets",
    "render queue",
    "render sort",
    "render prepare",
    "render passes",
    "render waits",
];
static SPENT: Mutex<([f64; NAMES.len()], u32)> = Mutex::new(([0.; NAMES.len()], 0));

/// How often a mesh went to the graphics card again, and how many bytes.
static SENT: Mutex<BTreeMap<String, (u32, usize)>> = Mutex::new(BTreeMap::new());

/// Counts the meshes that were written anew, by what they belong to.
fn sent(
    mut events: EventReader<AssetEvent<Mesh>>,
    meshes: Res<Assets<Mesh>>,
    owners: Query<(EntityRef, &Mesh3d, Option<&crate::figure::Part>, Option<&Name>)>,
    known: &bevy::ecs::component::Components,
) {
    let mut changed: HashMap<AssetId<Mesh>, String> = HashMap::default();
    for event in events.read() {
        if let AssetEvent::Modified { id } | AssetEvent::Added { id } = event {
            changed.insert(*id, "nothing drawn".into());
        }
    }
    if changed.is_empty() {
        return;
    }
    for (entity, mesh, part, name) in &owners {
        if let Some(owner) = changed.get_mut(&mesh.id()) {
            *owner = match (part, name) {
                (Some(part), _) => format!("figure {part:?}"),
                (_, Some(name)) => name.to_string(),
                _ => entity
                    .archetype()
                    .components()
                    .filter_map(|c| known.get_name(c))
                    .find(|n| n.contains("chronicles") && !n.starts_with("bevy"))
                    .map_or("unnamed".into(), |n| n.to_string()),
            };
        }
    }
    let mut all = SENT.lock().unwrap();
    for (id, owner) in changed {
        let Some(mesh) = meshes.get(id) else { continue };
        let bytes = mesh.get_vertex_buffer_size()
            + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len);
        let entry = all.entry(owner).or_default();
        entry.0 += 1;
        entry.1 += bytes;
    }
}

#[derive(Resource)]
struct Mark(Instant);

/// The time since the last mark belongs to stage `N`.
fn mark<const N: usize>(mut last: ResMut<Mark>) {
    let now = Instant::now();
    let mut all = SPENT.lock().unwrap();
    all.0[N] += now.duration_since(last.0).as_secs_f64() * 1000.;
    all.1 += u32::from(N == 0);
    last.0 = now;
}

pub(crate) fn install(app: &mut App) {
    app.insert_resource(Mark(Instant::now()))
        .add_systems(First, mark::<3>)
        .add_systems(PreUpdate, mark::<0>.after(bevy::ui::UiSystem::Focus))
        .add_systems(
            PostUpdate,
            mark::<1>.before(TransformSystem::TransformPropagate),
        )
        .add_systems(Last, (mark::<2>, sent));
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .insert_resource(Mark(Instant::now()))
        .add_systems(ExtractSchedule, mark::<10>)
        .add_systems(
            Render,
            (
                mark::<4>.before(RenderSet::PrepareAssets),
                mark::<5>
                    .after(RenderSet::PrepareAssets)
                    .before(RenderSet::Queue),
                mark::<6>
                    .after(RenderSet::Queue)
                    .before(RenderSet::PhaseSort),
                mark::<7>
                    .after(RenderSet::PhaseSort)
                    .before(RenderSet::Prepare),
                mark::<8>
                    .after(RenderSet::Prepare)
                    .before(RenderSet::Render),
                mark::<9>
                    .after(RenderSet::Render)
                    .before(RenderSet::Cleanup),
            ),
        );
}

pub(super) fn report() {
    let mut all = SPENT.lock().unwrap();
    let frames = f64::from(all.1.max(1));
    for (name, ms) in NAMES.iter().zip(all.0) {
        println!("pass {name} {:.2} ms", ms / frames);
    }
    *all = ([0.; NAMES.len()], 0);
    let mut sent: Vec<_> = std::mem::take(&mut *SENT.lock().unwrap())
        .into_iter()
        .collect();
    sent.sort_unstable_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
    for (owner, (n, bytes)) in sent.into_iter().take(12) {
        println!(
            "sent {owner}: {:.2} a frame, {:.0} KiB a frame, {:.0} KiB each",
            f64::from(n) / frames,
            bytes as f64 / frames / 1024.,
            bytes as f64 / f64::from(n) / 1024.
        );
    }
}
