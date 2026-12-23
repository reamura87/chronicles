//! Temporary presentation only. Looking around never writes vision,
//! camera zoom, selected identity, or movement into simulation state.
use super::*;
use bevy::render::camera::ScalingMode;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};

// One framing per studio shot. Zoom around the cursor by shifting the
// view direction, never pushing the near plane into the character.
#[derive(Default,Clone,Copy)]
struct Framing {
    steps: f32,
    offset: Vec2,
}

impl Framing {
    fn zoom(self) -> f32 { (self.steps * 0.18).exp() }

    fn scroll(&mut self, steps:f32, cursor:Vec2, limit:f32) {
        let before=self.zoom().max(1.);
        self.steps=(self.steps+steps).clamp(limit,12.);
        let after=self.zoom().max(1.);
        let bound=Vec2::splat((1.-after.recip())*0.64);
        self.offset=(self.offset+cursor*(before.recip()-after.recip())).clamp(-bound,bound);
    }
}

#[derive(Default,Resource)]
pub struct View {
    yaw: f32,
    pitch: f32,
    mode: Mode,
    full_length: bool,
    hair_panel: bool,
    eye_detail:bool,
    framing:[Framing;4],
    orbiting:bool,
    frame: Option<u8>,
    clock:f32,
    pub blink_preview:bool,
    overview:bool,
    survey:u8,
}

#[derive(Clone,Copy,Default,Eq,PartialEq)]
enum Mode { #[default] Iso, Shoulder, Portrait }

#[allow(clippy::too_many_arguments)] // independent Bevy inputs
pub fn look(editor:Res<studio::Editor>,keys:Res<ButtonInput<KeyCode>>, time: Res<Time>, mut view:ResMut<View>,control:Option<Res<direct::Control>>,
    windows:Query<&Window>, mouse:Option<Res<ButtonInput<MouseButton>>>,
    scroll:Option<Res<AccumulatedMouseScroll>>, motion:Option<Res<AccumulatedMouseMotion>>) {
    let mode=if editor.open { Mode::Portrait } else if keys.pressed(KeyCode::KeyT) {Mode::Shoulder}
        else if keys.pressed(KeyCode::KeyI) {Mode::Portrait}
        else {Mode::Iso};
    if mode!=Mode::Iso || control.is_some_and(|c|c.origin!=IVec2::ZERO)
        || keys.any_pressed([KeyCode::KeyW,KeyCode::KeyA,KeyCode::KeyS,KeyCode::KeyD,KeyCode::Escape]) {
        view.survey=0;
    } else if keys.just_pressed(KeyCode::F10) {
        view.survey=(view.survey+1)%6;
    }
    view.overview=mode==Mode::Iso && keys.pressed(KeyCode::F3);
    view.blink_preview=mode==Mode::Portrait && keys.pressed(KeyCode::KeyB);
    view.full_length=mode==Mode::Portrait && (keys.pressed(KeyCode::ShiftLeft) || editor.full);
    view.hair_panel=editor.hair_panel();
    view.eye_detail=editor.eye_detail() && !view.full_length;
    if !view.full_length {
        view.frame=None;
        view.clock=0.;
    } else if keys.just_pressed(KeyCode::Period) {
        view.frame=Some(view.frame.map_or(0,|f|(f+1)%24));
    } else if keys.pressed(KeyCode::KeyG) {
        view.frame=None;
        view.clock=(view.clock+time.delta_secs()*1.4).fract();
    } else {
        view.clock=0.;
    }
    if mode!=view.mode || (editor.open && keys.just_pressed(KeyCode::KeyC)) {
        view.mode=mode;
        view.yaw=0.;
        view.pitch=if mode==Mode::Shoulder {0.19} else {0.045};
    }
    if !editor.open || keys.just_pressed(KeyCode::KeyC) {
        view.framing=default();
        view.orbiting=false;
    }
    if editor.open {
        let orbit=i32::from(keys.pressed(KeyCode::KeyD))-i32::from(keys.pressed(KeyCode::KeyA));
        view.yaw+=orbit as f32*time.delta_secs()*1.55;
        let canvas=windows.single().ok().and_then(|w| editor.canvas_position(w).map(|pos|
            (pos-w.resolution.size()*0.5)*Vec2::new(1.,-1.)/w.height().max(1.)));
        if let (Some(cursor),Some(wheel))=(canvas,scroll) && wheel.delta.y!=0. {
            let unit=if wheel.unit==MouseScrollUnit::Line {1.} else {42.};
            let shot=view.shot();
            view.framing[shot].scroll(wheel.delta.y/unit,cursor,[-11.,-4.,-8.,-15.][shot]);
        }
        if let Some(buttons)=mouse {
            if buttons.just_pressed(MouseButton::Middle) {
                view.orbiting=canvas.is_some();
            }
            view.orbiting &= buttons.pressed(MouseButton::Middle);
            if view.orbiting && let Some(motion)=motion {
                view.yaw -= motion.delta.x * 0.006;
                view.pitch=(view.pitch+motion.delta.y*0.006).clamp(-1.51,1.51);
            }
        }
    } else if mode!=Mode::Iso {
        let axis=|a,b| (i32::from(keys.pressed(a))-i32::from(keys.pressed(b))) as f32;
        view.yaw+=axis(KeyCode::ArrowRight,KeyCode::ArrowLeft)*time.delta_secs()*1.8;
        view.pitch=(view.pitch+axis(KeyCode::ArrowDown,KeyCode::ArrowUp)*time.delta_secs()).clamp(-0.22,1.15);
    }
}

// Keep the near plane clear of the tall landmark. Shorten the boom
// before its first intersection with a padded box, even if the eye
// would end up on the far side. The low stalls sit below the focal line.
fn boom(focus: Vec3, ray: Vec3, requested: f32) -> f32 {
    let mut near=0_f32;
    let mut far=requested;
    for (start,dir,half) in [
        (focus.x,ray.x,0.90),(focus.y-1.8,ray.y,1.9),(focus.z+3.0,ray.z,1.08)
    ] {
        if dir.abs() < 1e-6 {
            if start.abs()>half {return requested;}
            continue;
        }
        let a=(-half-start)/dir;
        let b=(half-start)/dir;
        near=near.max(a.min(b));
        far=far.min(a.max(b));
        if near>far { return requested; }
    }
    near.max(0.12)
}

impl View {
    fn shot(&self)->usize {
        if self.eye_detail {3} else if self.full_length {1} else if self.hair_panel {2} else {0}
    }
    pub fn landmark(&self)->Option<Vec3> {
        let (x,z)=match self.survey {
            1=>(terrain::LAND.river(relief::FALL),relief::FALL),
            2=>(terrain::LAND.river(110.),110.),
            3=>(-55.,-21.),
            4=>(-18.,9.),
            5=>(terrain::LAND.river(13.)-1.5,13.),
            _=>return None,
        };
        Some(Vec3::new(x,terrain::LAND.height(x,z)+if self.survey==1 {3.7} else {1.8},z))
    }
    pub fn portrait(&self)->bool {self.mode==Mode::Portrait}
    /// The whole figure is in the picture, and not only the face.
    pub fn full_length(&self)->bool {self.full_length}
    pub fn study(&self) -> Option<f32> {
        if !self.full_length {return None;}
        self.frame.map(|f|f32::from(f)/24.).or_else(||(self.clock>0.).then_some(self.clock))
    }
    /// Whether the stride is shown frame by frame.
    pub fn framed(&self)->bool {self.frame.is_some()}
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub fn sync((control,survey,cut,mut held):(Res<direct::Control>,Option<Res<WaterSurvey>>,Option<Res<talk::Cut>>,Local<bool>),
    rig:Res<CameraRig>, view:Res<View>, player:Res<market::Player>, selection:Res<ResidentSelection>,
    roots:Query<(&ResidentVisual,&Transform,&figure::Pose),Without<Camera3d>>,
    mut camera:Query<(&mut Transform,&mut Projection),water_view::mirror::MainCamera>,
) {
    let Ok((mut t,mut projection))=camera.single_mut() else {return};
    // A conversation takes the camera for its own shot. Its far plane stops
    // where its fog closes, so the world behind is not drawn at all.
    if let Some(c)=cut.as_deref() && let Some((shot,fov))=c.shot {
        *t=shot;
        match &mut *projection {
            Projection::Perspective(p) => {p.fov=fov; p.far=c.far;}
            other => *other=Projection::Perspective(PerspectiveProjection {fov,near:0.035,far:c.far,..default()}),
        }
        *held=true;
        return;
    }
    // After a conversation every view starts again from its own lens.
    if std::mem::take(&mut *held) {
        *projection=Projection::Perspective(PerspectiveProjection {fov: 41_f32.to_radians(), near:0.035, ..default()});
    }
    if view.mode==Mode::Iso {
        let active=direct::actor(player.index);
        let center=roots.iter().find(|(r,_,_)|r.0==active)
            .map_or(rig.target,|(_,root,p)|root.translation+p.slip())+Vec3::Y*0.72;
        let (center,offset)=if let Some(point)=view.landmark() {
            (point,if view.survey==1 {Vec3::new(6.,15.,27.)} else {Vec3::new(10.,23.,24.)})
        } else if survey.is_some() && !view.overview {
            (center+Vec3::new(0.3,-1.0,-2.),Vec3::new(3.,28.,8.))
        } else {(center,Vec3::splat(if view.overview {42.} else {19.}))};
        *t=Transform::from_translation(center+offset).looking_at(center,Vec3::Y);
        let height=if view.overview {30.} else if view.survey!=0 {rig.distance*0.89} else {rig.distance*0.56};
        if !matches!(&*projection,Projection::Orthographic(o) if matches!(o.scaling_mode,ScalingMode::FixedVertical{viewport_height} if viewport_height==height)) {
            *projection=Projection::Orthographic(OrthographicProjection {
                scaling_mode:ScalingMode::FixedVertical {viewport_height:height},
                ..OrthographicProjection::default_3d()
            });
        }
        return;
    }
    let portrait=view.mode==Mode::Portrait;
    let id=direct::actor(if portrait {selection.0} else {player.index});
    // Softly after a head that bows or is thrown back.
    let (center,facing,scale,neck,lean)=roots.iter().find(|(r,_,_)|r.0==id)
        .map_or((rig.target,0.,1.,0.,Vec3::ZERO),|(_,root,p)|
            (root.translation+p.slip(),p.facing,root.scale.y,p.neck(),root.rotation*(p.lean()*root.scale)));
    let yaw=facing+view.yaw+if portrait {0.} else {std::f32::consts::PI};
    let rotation=Quat::from_rotation_y(yaw)*Quat::from_rotation_x(-view.pitch);
    // Keep the short eye shot outside the skull when orbiting past the
    // temples. Move its pivot back to the head centre for a rear view.
    let rear=if view.eye_detail {(1.-view.yaw.cos()*view.pitch.cos()).clamp(0.,1.)} else {0.};
    let focus=if view.eye_detail {
        roots.iter().find(|(r,_,_)|r.0==id)
            .map_or(center,|(_,root,p)|root.transform_point(p.eye_center()-Vec3::Z*(0.087*rear)))
    } else if view.full_length {
        // Make room for somebody who steps up to the camera.
        let near=rotation*Vec3::Z;
        center+Vec3::Y*0.89*scale+near*(0.75*lean.dot(near).max(0.))
    } else if view.hair_panel {center+(Vec3::Y*(1.494+neck)+rotation*Vec3::NEG_X*0.097)*scale+lean}
        else if portrait {center+Vec3::Y*(1.602+neck)*scale+lean}
        else {center+Vec3::Y*1.16*scale+rotation*Vec3::X*0.42};
    let distance=if view.eye_detail {(0.174+0.116*rear)*scale} else if view.full_length {3.05*scale}
        else if view.hair_panel {0.933*scale}
        else if portrait {0.534*scale} else {3.42};
    let lens=view.framing[view.shot()];
    let zoom=lens.zoom();
    let ray=rotation*Vec3::Z;
    let focus=if portrait && zoom<1. {
        let amount=((distance/scale/zoom-0.85)/2.2).clamp(0.,1.);
        focus.lerp(center+Vec3::Y*0.89*scale,amount)
    } else {focus};
    let distance=if portrait {distance/zoom.min(1.)} else {distance};
    let reach=if portrait {distance} else {
        let limit=boom(focus,ray,distance);
        let mut reach=limit;
        for i in 1..=32 {
            let d=limit*i as f32/32.;
            let p=focus+ray*d;
            if p.y<control.floor(p.x,p.z,true)+0.18 {
                reach=(d-limit/32.).max(0.12);
                break;
            }
        }
        reach
    };
    let eye=focus+ray*reach;
    let tangent=20.5_f32.to_radians().tan();
    let direction=basis_direction(lens.offset,tangent);
    *t=Transform::from_translation(eye).with_rotation(rotation*direction);
    let fov=2.*(tangent/zoom.max(1.)).atan();
    match &mut *projection {
        Projection::Perspective(p)=>p.fov=fov,
        other=>*other=Projection::Perspective(PerspectiveProjection {fov,near:0.035,..default()}),
    }
}

fn basis_direction(offset:Vec2, tangent:f32)->Quat {
    Quat::from_rotation_arc(Vec3::NEG_Z,(offset*(2.*tangent)).extend(-1.).normalize())
}

#[derive(Component)]
pub struct PortraitFill;

pub fn lighting(view:Res<View>,mut fog:Query<&mut DistanceFog>, mut cameras:Query<(&Transform,&mut Camera),water_view::mirror::MainCamera>,
    mut lights:Query<(&mut DirectionalLight,&mut Transform),Without<Camera3d>>,
    fill:Query<Entity,With<PortraitFill>>) {
    let Ok((camera,mut lens))=cameras.single_mut() else {return};
    let portrait=view.mode==Mode::Portrait;
    if let Ok(mut fog)=fog.single_mut(){
        let focus=if view.overview && view.survey==0 {72.} else if view.mode==Mode::Iso {33.} else {6.};
        fog.falloff=FogFalloff::Linear {start:focus-4.,end:focus+68.};
    }
    lens.clear_color=if portrait {
        ClearColorConfig::Custom(Color::srgb(0.15,0.18,0.19))
    } else {ClearColorConfig::Default};
    if let Ok(id)=fill.single()
        && let Ok((mut light,mut transform))=lights.get_mut(id) {
        light.illuminance=if portrait {4050.} else {0.};
        transform.rotation=camera.rotation*Quat::from_rotation_y(0.40)*Quat::from_rotation_x(0.10);
    }
}

pub fn hint(view:Res<View>, mut hud:Query<&mut Text,With<SimulationHud>>) {
    if let Ok(mut text)=hud.single_mut() {
        let text=text.bypass_change_detection();
        text.0.push_str(match view.mode {
            Mode::Iso if view.survey!=0=>"\nScenery   F10 Next   Esc Return",
            Mode::Iso if view.overview=>"\nTerrain overview   Release F3",
            Mode::Iso=>"\nIsometric   T View   I Portrait\nF2 Studio    F3 Terrain   F10 Scenery",
            Mode::Shoulder=>"\nThird person   Arrows to look",
            Mode::Portrait if view.blink_preview=>"\nPortrait   Blink preview",
            Mode::Portrait if view.full_length=>"\nFull body   G Walk   . Step",
            Mode::Portrait=>"\nPortrait   Arrows to orbit   Shift Full\nB Blink",
        });
    }
}

pub fn isolate(view:Res<View>, selection:Res<ResidentSelection>,
    mut cameras:Query<&mut RenderLayers,water_view::mirror::MainCamera>,
    mut roots:Query<(&ResidentVisual,&mut Visibility,&figure::Pose)>) {
    // Props remain in the world. Only the inspection lens excludes them.
    let layers=RenderLayers::layer(usize::from(view.mode==Mode::Portrait));
    for mut camera in &mut cameras {
        if *camera!=layers { *camera=layers.clone(); }
    }
    let inspected=direct::actor(selection.0);
    for (resident,mut visible,pose) in &mut roots {
        let next=if view.mode==Mode::Portrait && resident.0!=inspected || pose.buried() {
            Visibility::Hidden
        } else { Visibility::Inherited };
        if *visible!=next { *visible=next; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boom_shortens_before_landmark_and_recovers_in_open_space() {
        let origin=Vec3::Y*1.2;
        assert!((boom(origin,-Vec3::Z,3.42)-1.92).abs()<0.001);
        assert_eq!(boom(origin,Vec3::Z,3.42),3.42);
        assert_eq!(boom(origin+Vec3::X,-Vec3::Z,3.42),3.42);
    }
}
