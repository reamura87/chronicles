//! Temporary presentation only. Looking around never writes vision,
//! camera zoom, selected identity, or movement into simulation state.
use super::*;
use bevy::pbr::CascadeShadowConfig;
use bevy::render::camera::ScalingMode;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};

pub(crate) mod flight;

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
    blink_pulse:f32,
    overview:bool,
    survey:u8,
    flight: Option<flight::Flight>,
    pub(crate) chart: bool,
}

#[derive(Clone,Copy,Default,Eq,PartialEq)]
enum Mode { #[default] Iso, Shoulder, Portrait }

#[allow(clippy::too_many_arguments)] // independent Bevy inputs
pub fn look(editor:Res<studio::Editor>,keys:Res<ButtonInput<KeyCode>>, time: Res<Time>, mut view:ResMut<View>,control:Option<Res<direct::Control>>,
    windows:Query<&Window>, mouse:Option<Res<ButtonInput<MouseButton>>>, cinema:Option<Res<cinema::Cinema>>,
    scroll:Option<Res<AccumulatedMouseScroll>>, motion:Option<Res<AccumulatedMouseMotion>>) {
    let mode=if editor.open { Mode::Portrait } else if keys.pressed(KeyCode::KeyT) {Mode::Shoulder}
        else if keys.pressed(KeyCode::KeyI) {Mode::Portrait}
        else {Mode::Iso};
    if mode!=Mode::Iso || control.is_some_and(|c|c.origin!=IVec2::ZERO)
        || keys.any_pressed([KeyCode::KeyW,KeyCode::KeyA,KeyCode::KeyS,KeyCode::KeyD,KeyCode::Escape]) {
        view.survey=0;
    } else if keys.just_pressed(KeyCode::F10)
        && !keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
    {
        view.survey=(view.survey+1)%6;
    }
    // Reproducible scenery view for the existing automated screenshot run.
    static SCENERY:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    if *SCENERY.get_or_init(||terrain::solo() && std::env::args().any(|a|a=="--capture-004")
        && std::env::args().any(|a|a=="--scenery-004")) {view.survey=6;}
    static FOREST:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    if *FOREST.get_or_init(||terrain::solo() && std::env::args().any(|a|a=="--capture-004")
        && std::env::args().any(|a|a=="--forest-004")) {view.survey=7;}
    static VISTA:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    if *VISTA.get_or_init(||terrain::solo() && std::env::args().any(|a|a=="--capture-004")
        && std::env::args().any(|a|a=="--vista-004")) {view.survey=8;}
    static COVERAGE:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    if *COVERAGE.get_or_init(||terrain::solo() && std::env::args().any(|a|a=="--capture-004")
        && std::env::args().any(|a|a=="--coverage-004")) {view.survey=9;}
    static RANGE:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    if *RANGE.get_or_init(||terrain::solo() && std::env::args().any(|a|a=="--capture-004")
        && std::env::args().any(|a|a=="--range-004")) {view.survey=10;}
    view.overview=mode==Mode::Iso && keys.pressed(KeyCode::F3);
    view.blink_preview=mode==Mode::Portrait && keys.pressed(KeyCode::KeyB);
    if mode!=Mode::Portrait {
        view.blink_pulse=0.;
    } else if keys.just_pressed(KeyCode::KeyB) {
        view.blink_pulse=0.001;
    } else if view.blink_pulse>0. {
        view.blink_pulse+=time.delta_secs().min(0.1);
        if view.blink_pulse>=0.28 {
            view.blink_pulse=0.;
        }
    }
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
        let mut tilt=axis(KeyCode::ArrowDown,KeyCode::ArrowUp)*time.delta_secs();
        if cinema.is_some_and(|c|c.held()) && let Some(motion)=motion {
            view.yaw-=motion.delta.x*0.0026;
            tilt+=motion.delta.y*0.0021;
        }
        view.pitch=(view.pitch+tilt).clamp(-1.32,1.15);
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
    /// As if somebody had turned the wheel over a place, for photographs.
    pub fn closer(&mut self,steps:f32,at:Vec2) {
        let shot=self.shot();
        self.framing[shot]=default();
        self.framing[shot].scroll(steps,at,0.);
    }
    fn shot(&self)->usize {
        if self.eye_detail {3} else if self.full_length {1} else if self.hair_panel {2} else {0}
    }
    pub fn landmark(&self)->Option<Vec3> {
        if let Some(flight) = &self.flight {
            return Some(flight.ground());
        }
        let (x,z)=match self.survey {
            1=>(terrain::land().river(relief::FALL),relief::FALL),
            2=>(terrain::land().river(110.),110.),
            3=>(-55.,-21.),
            4=>(-18.,9.),
            5|6=>(terrain::land().river(13.)-1.5,13.),
            _=>return None,
        };
        Some(Vec3::new(x,terrain::land().height(x,z)+if self.survey==1 {3.7} else {1.8},z))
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
    /// Blink eyelid closure (0..=1) while holding or tapping `B` in Studio/Portrait.
    pub fn blink_closure(&self)->f32 {
        if self.blink_preview {1.}
        else if self.blink_pulse>0. {figure::closure(self.blink_pulse)}
        else {0.}
    }
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub fn sync((control,survey,cut,cinema,settings,mut held):(Res<direct::Control>,Option<Res<WaterSurvey>>,Option<Res<talk::Cut>>,Option<Res<cinema::Cinema>>,Option<Res<settings::Settings>>,Local<bool>),
    rig:Res<CameraRig>, view:Res<View>, player:Res<market::Player>, selection:Res<ResidentSelection>,
    roots:Query<(&ResidentVisual,&Transform,&figure::Pose),Without<Camera3d>>,
    mut camera:Query<(&mut Transform,&mut Projection),water_view::mirror::MainCamera>,
) {
    let Ok((mut t,mut projection))=camera.single_mut() else {return};
    let cam_far=settings.as_deref().map_or(daylight::SKY_RADIUS+1000.,settings::Settings::camera_far);
    if let Some(flight) = &view.flight {
        *t = flight.transform();
        flight.lens(&mut projection, cam_far);
        *held = true;
        return;
    }
    // A conversation takes the camera for its own shot. Its far plane stops
    // where its fog closes, so the world behind is not drawn at all.
    if let Some(c)=cut.as_deref() && let Some((shot,fov))=c.shot {
        *t=shot;
        match &mut *projection {
            Projection::Perspective(p) => {
                p.fov=fov;
                p.far=c.far;
                if let Some(near)=c.near {p.near=near;}
            }
            other => *other=Projection::Perspective(PerspectiveProjection {fov,near:c.near.unwrap_or(0.035),far:c.far,..default()}),
        }
        *held=true;
        return;
    }
    // After a conversation every view starts again from its own lens.
    if std::mem::take(&mut *held) {
        *projection=Projection::Perspective(PerspectiveProjection {fov: 41_f32.to_radians(), near:0.035, ..default()});
    }
    if view.mode==Mode::Iso && !view.overview && view.survey==0 && survey.is_none()
        && let Some((shot,fov,near))=cinema.and_then(|c|c.shot.map(|s|(s.0,s.1,c.past.max(0.05)))) {
        *t=shot;
        match &mut *projection {
            Projection::Perspective(p)=>{p.fov=fov;p.near=near;p.far=cam_far;}
            other=>*other=Projection::Perspective(PerspectiveProjection {fov,near,far:cam_far,..default()}),
        }
        return;
    }
    if control.cave.is_none() && view.mode==Mode::Iso && highlands::filming() {
        let g=control.global(rig.target.x.round() as i32,rig.target.z.round() as i32);
        if let Some((shot,fov))=highlands::capture(&control,rig.target,g) {
            *t=shot;
            *projection=Projection::Perspective(PerspectiveProjection {fov,near:0.045,far:cam_far,..default()});
            return;
        }
    }
    if let Some(v)=control.cave && view.mode==Mode::Iso {
        let center=rig.target+Vec3::Y*1.54;
        let along=v.axis.as_vec2()*if v.level==1 {-1.} else {1.};
        let ray=Vec3::new(along.x,-0.065,along.y).normalize();
        let eye=control.cave_camera(center,center-ray*4.15);
        *t=Transform::from_translation(eye).looking_to(ray,Vec3::Y);
        *projection=Projection::Perspective(PerspectiveProjection {fov:1.15,near:0.035,far:cam_far,..default()});
        return;
    }
    if view.survey==10 {
        let inland= -terrain::land().geo().coast_dir;
        let eye=rig.target+Vec3::Y*38.;
        *t=Transform::from_translation(eye).looking_to(Vec3::new(inland.x,0.06,inland.y),Vec3::Y);
        *projection=Projection::Perspective(PerspectiveProjection {fov:0.84,near:0.1,far:cam_far,..default()});
        return;
    }
    if view.survey==9 {
        // Look across the diagonal seam, including cells still being streamed.
        let eye=rig.target+Vec3::Y*118.;
        *t=Transform::from_translation(eye).looking_to(Vec3::new(1.,-0.70,-1.),Vec3::Y);
        *projection=Projection::Perspective(PerspectiveProjection {fov:1.02,near:0.1,far:cam_far,..default()});
        return;
    }
    if view.survey==8 {
        let eye=rig.target+Vec3::Y*16.;
        *t=Transform::from_translation(eye).looking_at(eye+Vec3::new(1.,0.08,-0.28),Vec3::Y);
        *projection=Projection::Perspective(PerspectiveProjection {fov:0.94,near:0.05,far:cam_far,..default()});
        return;
    }
    if view.survey==7 {
        let eye=rig.target+Vec3::new(1.8,0.,2.1);
        let eye=eye.with_y(control.earth.height(eye.x,eye.z)+1.18);
        *t=Transform::from_translation(eye).looking_at(eye+Vec3::new(-0.58,0.16,-1.),Vec3::Y);
        *projection=Projection::Perspective(PerspectiveProjection {fov:1.15,near:0.05,far:cam_far,..default()});
        return;
    }
    if view.survey==6 && let Some(point)=view.landmark() {
        let eye=point+Vec3::new(-2.6,0.,3.8);
        let eye=eye.with_y(control.earth.height(eye.x,eye.z)+1.15);
        *t=Transform::from_translation(eye).looking_at(point-Vec3::Y*0.89,Vec3::Y);
        *projection=Projection::Perspective(PerspectiveProjection {fov:1.09,near:0.05,far:cam_far,..default()});
        return;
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
            if control.cave.is_none() && p.y<control.floor(p.x,p.z,true)+0.18 {
                reach=(d-limit/32.).max(0.12);
                break;
            }
        }
        reach
    };
    let eye=control.cave_camera(focus,focus+ray*reach);
    let tangent=20.5_f32.to_radians().tan();
    let direction=basis_direction(lens.offset,tangent);
    *t=Transform::from_translation(eye).with_rotation(rotation*direction);
    let fov=2.*(tangent/zoom.max(1.)).atan();
    match &mut *projection {
        Projection::Perspective(p)=>{p.fov=fov;p.far=cam_far;}
        other=>*other=Projection::Perspective(PerspectiveProjection {fov,near:0.035,far:cam_far,..default()}),
    }
}

fn basis_direction(offset:Vec2, tangent:f32)->Quat {
    Quat::from_rotation_arc(Vec3::NEG_Z,(offset*(2.*tangent)).extend(-1.).normalize())
}

#[derive(Component)]
pub struct PortraitFill;

/// The wall behind whoever sits for a portrait: grey, lighter behind them.
#[derive(Component)]
pub struct Backdrop;
/// How far from the camera it stands.
const WALL:f32=15.;

impl Backdrop {
    pub fn mesh()->Mesh {
        const N:usize=24;
        let mut m=Plane3d::new(Vec3::Z,Vec2::new(16.,9.)).mesh().subdivisions(N as u32).build();
        let colors:Vec<[f32;4]>=m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p|p.as_float3()).expect("a plane has points")
            .iter().map(|&[x,y,_]| {
                let far=Vec2::new(x/8.6,(y-0.5)/5.6).length();
                let light=(-far*far).exp();
                let floor=0.012*(-((y+4.6)/1.9).powi(2)).exp();
                (Vec3::new(0.0075,0.0080,0.0100)+Vec3::new(0.046,0.041,0.037)*light+floor).extend(1.).to_array()
            }).collect();
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR,colors);
        m
    }
}

type Behind=(With<Backdrop>,Without<Camera3d>,Without<DirectionalLight>);

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn lighting(view:Res<View>,cinema:Option<Res<cinema::Cinema>>,settings:Option<Res<settings::Settings>>,mut fog:Query<&mut DistanceFog>, mut cameras:Query<(&Transform,&mut Camera),water_view::mirror::MainCamera>,
    mut lights:Query<(&mut DirectionalLight,&mut Transform),Without<Camera3d>>,
    fill:Query<Entity,With<PortraitFill>>,
    mut wall:Query<(&mut Transform,&mut Visibility),Behind>) {
    let Ok((camera,mut lens))=cameras.single_mut() else {return};
    let portrait=view.mode==Mode::Portrait;
    for (mut at,mut seen) in &mut wall {
        seen.set_if_neq(if portrait {Visibility::Inherited} else {Visibility::Hidden});
        if portrait {*at=Transform::from_translation(camera.translation+camera.forward()*WALL).with_rotation(camera.rotation);}
    }
    if let Ok(mut fog)=fog.single_mut(){
        let focus=if view.overview && view.survey==0 {72.} else if view.mode==Mode::Iso && cinema.is_none_or(|c|c.shot.is_none()) {33.} else {6.};
        let (start,end)=settings.as_deref().map_or((focus-4.,focus+68.),|s|s.fog_bounds(focus));
        fog.falloff=FogFalloff::Linear {start,end};
    }
    lens.clear_color=if portrait {
        ClearColorConfig::Custom(Color::srgb(0.085,0.088,0.098))
    } else {ClearColorConfig::Default};
    if let Ok(id)=fill.single()
        && let Ok((mut light,mut transform))=lights.get_mut(id) {
        light.illuminance=if portrait {820.} else {0.};
        transform.rotation=camera.rotation*Quat::from_rotation_y(0.40)*Quat::from_rotation_x(0.10);
    }
}

// How far a shadow is moved off what casts it. Usually that is two
// centimetres, more than there is between a fringe and the forehead.
pub const CLOSE:f32=0.0025;

/// Fast horizontal behind-camera / view-cone culling helper for perspective play.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CameraCull {
    eye_xz: Vec2,
    fwd_xz: Vec2,
}

impl CameraCull {
    pub fn from_camera(
        camera: (&Transform, &Projection),
        view: &View,
        editor: Option<&studio::Editor>,
    ) -> Option<Self> {
        let Projection::Perspective(lens)=camera.1 else {return None;};
        let forward=camera.0.forward();
        // A steep lens includes ground behind the horizontal eye plane.
        if forward.xz().length() <= (lens.fov*0.5).tan()*forward.y.abs()+0.05
            || view.portrait()
            || view.overview
            || view.survey != 0
            || editor.is_some_and(|e| e.open)
        {
            return None;
        }
        Some(Self {
            eye_xz: camera.0.translation.xz(),
            fwd_xz: camera.0.forward().xz().normalize_or(Vec2::NEG_Y),
        })
    }

    /// True when `pos_xz` lies more than `margin` metres strictly behind the camera plane.
    pub fn behind(&self, pos_xz: Vec2, margin: f32) -> bool {
        (pos_xz - self.eye_xz).dot(self.fwd_xz) < -margin
    }

    /// True when `pos_xz` lies outside a widened forward horizontal cone.
    pub fn outside_cone(&self, pos_xz: Vec2, tan_half: f32, pad: f32) -> bool {
        let rel = pos_xz - self.eye_xz;
        let along = rel.dot(self.fwd_xz);
        along < -pad || (along > 0.0 && rel.perp_dot(self.fwd_xz).abs() > along * tan_half + pad)
    }
}

/// While somebody is looked at closely all of the sun's shadow map goes to
/// them, so that single strands of their hair cast shadows.
#[allow(clippy::too_many_arguments)]
pub fn shade(view:Res<View>, selection:Res<ResidentSelection>, camera:Query<(&Transform,&Projection),water_view::mirror::MainCamera>,
    roots:Query<(&ResidentVisual,&Transform)>,
    (settings, talk): (Option<Res<settings::Settings>>, Option<Res<talk::Talk>>),
    mut sun:Query<(&mut DirectionalLight,&mut CascadeShadowConfig),With<daylight::KeyLight>>,
    mut before:Local<Option<(f32,CascadeShadowConfig)>>) {
    let Ok((mut light,mut config))=sun.single_mut() else {return};
    let active=direct::actor(selection.0);
    let face=roots.iter().find(|(r,_)|r.0==active).map(|(_,t)|t.translation+Vec3::Y*1.6*t.scale.y);
    if let (true,Some(face),Ok(camera))=(view.portrait(),face,camera.single()) {
        if before.is_none() {*before=Some((light.shadow_depth_bias,config.clone()));}
        let far=camera.0.translation.distance(face);
        let bounds=vec![far+0.35,far+2.4];
        if config.bounds.len()!=2 || (config.bounds[0]-bounds[0]).abs()>0.005 {
            config.minimum_distance=(far-0.5).max(0.05);
            config.bounds=bounds;
            light.shadow_depth_bias=CLOSE;
        }
    } else {
        if let Some((bias,old))=before.take() {
            light.shadow_depth_bias=bias;
            *config=old;
        }
        if !talk.is_some_and(|t| t.still()) {
            let quality = settings
                .as_deref()
                .map_or(settings::LodQuality::Medium, |s| s.lod_quality);
            // Orthographic slices all cover the same screen area. Keep a single
            // tight map around the play plane instead of drawing three passes.
            let iso=matches!(camera.single(),Ok((_,Projection::Orthographic(_)))) && !view.overview;
            let desired: &[f32] = if iso { &[52.] } else { match quality {
                settings::LodQuality::Low => &[14.0, 48.0],
                settings::LodQuality::Medium => &[12.0, 32.0, 72.0],
                settings::LodQuality::High => &[14.0, 42.0, 105.0],
                settings::LodQuality::Max => &[14.0, 46.0, 130.0],
            }};
            if config.bounds.as_slice() != desired {
                config.minimum_distance = if iso { 10. } else { 0.1 };
                config.overlap_proportion = 0.2;
                config.bounds = desired.to_vec();
            }
        }
    }
}

pub fn hint(view:Res<View>, cinema:Option<Res<cinema::Cinema>>, mut hud:Query<&mut Text,With<SimulationHud>>) {
    if let Ok(mut text)=hud.single_mut() {
        let text=text.bypass_change_detection();
        text.0.push_str("\nM /  Peta perjalanan    Ctrl+F10  Terbang debug");
        text.0.push_str(match view.mode {
            Mode::Iso if view.survey!=0=>"\nScenery   F10 Next   Esc Return",
            Mode::Iso if view.overview=>"\nTerrain overview   Release F3",
            Mode::Iso if cinema.as_ref().is_some_and(|c|c.held())=>"\nMouse Look   Wheel Zoom   Esc Pointer\nT View   I Portrait   K High view   F2 Studio",
            Mode::Iso if cinema.as_ref().is_some_and(|c|c.on)=>"\nClick to look with the mouse   Wheel Zoom\nT View   I Portrait   K High view   F2 Studio",
            Mode::Iso=>"\nIsometric   T View   I Portrait   K Film\nF2 Studio    F3 Terrain   F10 Scenery",
            Mode::Shoulder=>"\nThird person   Arrows to look",
            Mode::Portrait if view.blink_preview=>"\nPortrait   Blink preview",
            Mode::Portrait if view.full_length=>"\nFull body   G Walk   . Step",
            Mode::Portrait=>"\nPortrait   Arrows to orbit   Shift Full\nB Blink",
        });
    }
}

pub fn isolate(view:Res<View>, selection:Res<ResidentSelection>,
    mut cameras:Query<&mut RenderLayers,water_view::mirror::MainCamera>,
    mut lamps:Query<&mut RenderLayers,(With<daylight::KeyLight>,Without<Camera3d>)>,
    mut roots:Query<(&ResidentVisual,&mut Visibility,&figure::Pose)>) {
    // Props remain in the world. Only the inspection lens excludes them.
    let layers=RenderLayers::layer(usize::from(view.mode==Mode::Portrait));
    for mut camera in &mut cameras {
        if *camera!=layers { *camera=layers.clone(); }
    }
    // What is not in the picture throws no shade into it either.
    let cast=if view.mode==Mode::Portrait {layers} else {RenderLayers::layer(0).with(1).with(landscape::SHADE)};
    for mut lamp in &mut lamps {
        if *lamp!=cast {*lamp=cast.clone();}
    }
    let inspected=direct::actor(selection.0);
    for (resident,mut visible,pose) in &mut roots {
        let next=if view.mode==Mode::Portrait && resident.0!=inspected
            || pose.buried()
            || (view.mode!=Mode::Portrait && pose.lod>=3) {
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

    #[test]
    fn camera_cull_hides_behind_and_preserves_in_front() {
        let cam_tf = Transform::from_xyz(0.0, 4.0, 0.0).looking_to(Vec3::NEG_Z, Vec3::Y);
        let persp = Projection::Perspective(PerspectiveProjection::default());
        let ortho = Projection::Orthographic(OrthographicProjection::default_3d());
        let view = View::default();

        let cull = CameraCull::from_camera((&cam_tf, &persp), &view, None).expect("active in perspective play");
        assert!(cull.behind(Vec2::new(0.0, 30.0), 10.0));
        assert!(!cull.behind(Vec2::new(0.0, -30.0), 10.0));
        assert!(!cull.behind(Vec2::new(0.0, 5.0), 10.0));
        assert!(cull.outside_cone(Vec2::new(50.0, -10.0), 1.25, 10.0));
        assert!(!cull.outside_cone(Vec2::new(5.0, -25.0), 1.25, 10.0));

        assert!(CameraCull::from_camera((&cam_tf, &ortho), &view, None).is_none());
        let portrait = View { mode: Mode::Portrait, ..View::default() };
        assert!(CameraCull::from_camera((&cam_tf, &persp), &portrait, None).is_none());
        let overview = View { overview: true, ..View::default() };
        assert!(CameraCull::from_camera((&cam_tf, &persp), &overview, None).is_none());
        let mut editor = studio::Editor::default();
        editor.open = true;
        assert!(CameraCull::from_camera((&cam_tf, &persp), &view, Some(&editor)).is_none());
    }
}
