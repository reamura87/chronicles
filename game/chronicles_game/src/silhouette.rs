//! A second, translucent pass for only the hidden fragments of the player.
use super::*;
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
        .add_systems(Update, sync.after(figure::populate));
    }
}

fn setup(mut shaders: ResMut<Assets<Shader>>) {
    shaders.insert(
        SHADER.id(),
        Shader::from_wgsl(
            r#"
#import bevy_pbr::{
  forward_io::VertexOutput, mesh_view_bindings::view,
  view_transformations::depth_ndc_to_view_z, prepass_utils::prepass_depth,
}
@fragment
fn fragment(v:VertexOutput)->@location(0) vec4<f32> {
#ifdef DEPTH_PREPASS
    let occluder=prepass_depth(v.position,0u);
    let gap=depth_ndc_to_view_z(occluder)-depth_ndc_to_view_z(v.position.z);
    if gap<0.36 {discard;}
    let eye=normalize(view.world_position-v.world_position.xyz);
    let rim=pow(1.-abs(dot(eye,normalize(v.world_normal))),2.);
    return vec4<f32>(mix(vec3<f32>(0.24,0.74,0.83),vec3<f32>(0.99,0.95,0.67),rim),
        (0.24+0.48*rim)*smoothstep(0.36,0.72,gap));
#else
    return vec4<f32>(0.);
#endif
}
"#,
            "chronicles_player_outline.wgsl",
        ),
    );
}

#[derive(Component)]
struct CopyOf(Entity);

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn sync(
    mut commands: Commands,
    player: Res<market::Player>,
    views: Res<viewpoint::View>,
    roots: Query<&ResidentVisual, With<figure::Pose>>,
    parts: Query<(Entity, &ChildOf, &Mesh3d), With<MeshMaterial3d<StandardMaterial>>>,
    copies: Query<(Entity, &CopyOf)>,
    mut mats: ResMut<Assets<Ghost>>,
    mut cache: Local<Option<Handle<Ghost>>>,
) {
    let id = direct::actor(player.index);
    let visible =
        |parent: &ChildOf| !views.portrait() && roots.get(parent.parent()).is_ok_and(|r| r.0 == id);
    let mut seen = std::collections::HashSet::new();
    for (e, copy) in &copies {
        if parts.get(copy.0).is_ok_and(|(_, p, _)| visible(p)) {
            seen.insert(copy.0);
        } else {
            commands.entity(e).despawn();
        }
    }
    for (part, parent, mesh) in &parts {
        if !visible(parent) || seen.contains(&part) {
            continue;
        }
        let material = cache.get_or_insert_with(|| {
            mats.add(Ghost {
                base: StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    ..default()
                },
                extension: Through {},
            })
        });
        commands.spawn((
            ChildOf(part),
            CopyOf(part),
            mesh.clone(),
            MeshMaterial3d(material.clone()),
            bevy::pbr::NotShadowCaster,
            Transform::default(),
        ));
    }
}
