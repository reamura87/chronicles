//! One portable fire per expedition. The clock and fuel live in the save.
//! Its visible ring is reused across refuelling, rebases and loads.
use super::*;

#[derive(Component)]
pub(super) struct Ring {
    at: GroundPoint,
    origin: IVec2,
}

/// The rebased coordinates of a distant peak start over a kilometre from
/// zero. Cull relative to the camera target, including at the world seam.
fn nearby(control: &direct::Control, at: GroundPoint, target: Vec2) -> bool {
    (control.local(at) - target).abs().max_element() < terrain::LIMIT as f32 / 10.
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    folk: Option<Res<folk::Folk>>,
    control: Res<direct::Control>,
    rig: Option<Res<CameraRig>>,
    mats: Option<Res<surface::Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<Option<Handle<Mesh>>>,
    rings: Query<(Entity, &Ring)>,
) {
    let site = folk.and_then(|f| f.warmth.fire).filter(|fire| {
        control.cave.is_none()
            && control.water.clock < fire.until
            && rig
                .as_ref()
                .is_some_and(|r| nearby(&control, fire.at, r.target.xz()))
    });
    for (entity, ring) in &rings {
        if site.is_some_and(|f| f.at == ring.at && ring.origin == control.origin) {
            return;
        }
        commands.entity(entity).despawn();
    }
    let (Some(fire), Some(mats)) = (site, mats) else {
        return;
    };
    let p = control.local(fire.at);
    let mesh = cache.get_or_insert_with(|| meshes.add(town::fire_ring(profile::SEED)));
    commands
        .spawn((
            Ring {
                at: fire.at,
                origin: control.origin,
            },
            stand::mesh_pair(mesh.clone(), &mats),
            Transform::from_xyz(p.x, control.floor(p.x, p.y, false), p.y),
            Name::new("Api unggun"),
        ))
        .with_child((
            PointLight {
                color: Color::srgb(1., 0.48, 0.18),
                range: 4.,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_xyz(0., 0.45, 0.),
        ));
}

#[test]
fn campfire_stays_visible_after_rebasing_on_the_snow_shelf() {
    let at = GroundPoint {
        x: 71312060,
        z: -38632450,
    };
    let c = direct::Control {
        origin: planet::origin(at),
        ..default()
    };
    assert!(nearby(&c, at, c.local(at) + Vec2::Y));
    assert!(!nearby(&c, at, Vec2::ZERO));
}
