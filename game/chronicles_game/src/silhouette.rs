//! A second, translucent pass for only the hidden fragments of the player.
//!
//! Only from high above, where a roof hides them. Behind the player it made a
//! blue ghost of them at every bush, and showed through whoever stood before
//! them.
use super::*;
use settings::PlayerCamera;
use bevy::render::mesh::skinning::SkinnedMesh;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    render::{mesh::MeshVertexBufferLayoutRef, render_resource::*},
};

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("d1364559-4fae-43a5-b144-d973c802e995");
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Through {}
type Ghost = ExtendedMaterial<StandardMaterial, Through>;
impl MaterialExtension for Through {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = &mut d.depth_stencil {
            // Bevy uses reversed Z. Nearer fragments are already visible.
            depth.depth_compare = CompareFunction::Less;
            depth.depth_write_enabled = false;
        }
        Ok(())
    }
}
pub struct PlayerOutline;
impl Plugin for PlayerOutline {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Ghost> {
            prepass_enabled: false,
            shadows_enabled: false,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, sync.after(figure::populate).after(viewpoint::look));
    }
}

fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(
            r#"
#import bevy_pbr::{
  forward_io::VertexOutput, mesh_view_bindings::view, pbr_bindings::material,
  view_transformations::depth_ndc_to_view_z, prepass_utils::prepass_depth,
}
@fragment
fn fragment(v:VertexOutput)->@location(0) vec4<f32> {
#ifdef DEPTH_PREPASS
    let occluder=prepass_depth(v.position,0u);
    let gap=depth_ndc_to_view_z(occluder)-depth_ndc_to_view_z(v.position.z);
    // The colour's strength says how far off things begin to hide somebody.
    let least=material.base_color.a;
    if gap<least {discard;}
    let eye=normalize(view.world_position-v.world_position.xyz);
    let rim=pow(1.-abs(dot(eye,normalize(v.world_normal))),2.);
    return vec4<f32>(mix(vec3<f32>(0.24,0.74,0.83),vec3<f32>(0.99,0.95,0.67),rim),
        (0.24+0.48*rim)*smoothstep(least,2.*least,gap));
#else
    return vec4<f32>(0.);
#endif
}
"#,
            "chronicles_player_outline.wgsl",
        ),
    );
}

/// Metres from the player to whatever hides them. Somebody in their arms or
/// hand in hand with them does not.
const LEAST: [f32; 2] = [0.36, 0.95];

#[derive(Component)]
struct CopyOf(Entity);

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn sync(
    mut commands: Commands,
    player: Res<market::Player>,
    views: Res<viewpoint::View>,
    (together, control): (Option<Res<talk::Together>>, Option<Res<direct::Control>>),
    roots: Query<&ResidentVisual, With<figure::Pose>>,
    parts: Query<(
        Entity,
        &ChildOf,
        &Mesh3d,
        &figure::Part,
        Option<&SkinnedMesh>,
    )>,
    copies: Query<(Entity, &CopyOf)>,
    camera: Query<&Projection, With<PlayerCamera>>,
    mut mats: ResMut<Assets<Ghost>>,
    mut cache: Local<Option<Handle<Ghost>>>,
) {
    let id = direct::actor(player.index);
    let company = together.is_some_and(|t| t.pair(player.index).is_some());
    let least = LEAST[usize::from(company)];
    if let Some(handle) = cache.as_ref()
        && mats
            .get(handle)
            .is_some_and(|m| m.base.base_color.alpha() != least)
        && let Some(m) = mats.get_mut(handle)
    {
        m.base.base_color.set_alpha(least);
    }
    // Whoever rides is where the horse or the carriage is.
    let rides = control.is_some_and(|c| c.rides.is_some());
    let close = matches!(camera.single(), Ok(Projection::Perspective(_)));
    let visible = |parent: &ChildOf| {
        !rides
            && !close
            && !views.portrait()
            && roots.get(parent.parent()).is_ok_and(|r| r.0 == id)
    };
    // Only the skin, hair cap and outer garment contribute to the outline.
    // Avoid drawing the eyes, mouth and thousands of fine hair triangles twice.
    let mut seen = Vec::with_capacity(4);
    for (e, copy) in &copies {
        if parts.get(copy.0).is_ok_and(|(_, p, ..)| visible(p)) {
            seen.push(copy.0);
        } else {
            commands.entity(e).despawn();
        }
    }
    for (part, parent, mesh, kind, skin) in &parts {
        if !visible(parent)
            || seen.contains(&part)
            || !matches!(
                kind,
                figure::Part::Face | figure::Part::Hair | figure::Part::Wear | figure::Part::Waist
            )
        {
            continue;
        }
        let material = cache.get_or_insert_with(|| {
            mats.add(Ghost {
                base: StandardMaterial {
                    base_color: Color::BLACK.with_alpha(least),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    ..default()
                },
                extension: Through {},
            })
        });
        let mut outline = commands.spawn((
            ChildOf(part),
            CopyOf(part),
            mesh.clone(),
            MeshMaterial3d(material.clone()),
            bevy::pbr::NotShadowCaster,
            Transform::default(),
        ));
        // The joint attributes select Bevy's skinned pipeline. Every pass
        // using that buffer needs the same joint palette and inverse binds.
        if let Some(skin) = skin {
            outline.insert(skin.clone());
        }
    }
}

#[test]
fn player_overlay_shares_the_rig_and_disappears_in_studio() {
    let mut app = crate::tests::direct_app();
    app.init_resource::<Assets<Image>>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<Ghost>>()
        .add_systems(Update, sync.after(figure::populate).after(viewpoint::look));
    for keys in [&[][..], &[KeyCode::F2], &[KeyCode::F2]] {
        crate::tests::keys(&mut app, keys, 16);
        let world = app.world_mut();
        let mut copies = world.query::<(&CopyOf, Option<&SkinnedMesh>)>();
        let expected = if world.resource::<studio::Editor>().open {
            0
        } else {
            // The skin, the cap of the hair, the clothes and the waist.
            4
        };
        assert_eq!(copies.iter(world).count(), expected);
        for (source, copy) in copies.iter(world) {
            let original = world.get::<SkinnedMesh>(source.0);
            assert_eq!(original.is_some(), copy.is_some());
            if let Some(rig) = original {
                assert_eq!(rig.joints, copy.unwrap().joints);
                assert_eq!(rig.inverse_bindposes, copy.unwrap().inverse_bindposes);
            }
        }
    }

    // From behind the player nobody is seen through anything.
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<Entity, With<PlayerCamera>>();
    let eye = cameras.iter(world).next();
    let eye = eye.unwrap_or_else(|| world.spawn(PlayerCamera).id());
    let near = Projection::Perspective(PerspectiveProjection::default());
    world.entity_mut(eye).insert(near);
    crate::tests::keys(&mut app, &[], 16);
    let world = app.world_mut();
    assert_eq!(world.query::<&CopyOf>().iter(world).count(), 0);
}
