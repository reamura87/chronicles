//! A local roster editor. Never mutate a character's simulation identity.
use super::*;
use profile::{COUNT,Values};
use std::collections::BTreeMap;
use chronicles_mind::dialogue::perform::Cue;

#[derive(Resource,Default,Clone,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
pub struct Edits(pub BTreeMap<CharacterId,Values>);

#[derive(Resource,Default)]
pub struct Editor {
    pub open:bool,
    pub full:bool,
    pub hide_hair:bool,
    pub gust:bool,
    expression:usize,
    row:usize,
    drag:Option<usize>,
}
impl Editor {
    /// The face shown with E: none, then each of the talk's faces.
    fn cue(&self)->Option<Cue> {
        self.expression.checked_sub(1).and_then(|i|talk::FACES.get(i).copied())
    }

    /// The chosen face as the character with this face seed wears it, `t`
    /// real seconds in, so laughter and tremors move.
    pub(super) fn preview(&self,seed:u64,t:f32)->figure::face::Expression {
        self.cue().map(|cue|talk::studio_face(seed,cue,t)).unwrap_or_default()
    }
}

pub fn closed(editor:Res<Editor>)->bool { !editor.open }

const FIELDS:[&str;COUNT]=[
    "Nose height","Nose depth","Eye height","Eye spacing","Forehead","Head length",
    "Hair style","Hair colour","Skin tone","Stature","Eye size","Jaw width",
    "Brow angle","Eyelids","Smile / frown","Mouth opening",
];
const X:f32=34.;
const Y:f32=99.;
const STEP:f32=32.;
const WIDTH:f32=255.;

#[derive(Component)]
pub struct Panel;
#[derive(Component)]
pub struct Fill(usize);
#[derive(Component)]
pub struct Label(usize);
#[derive(Component)]
pub struct Title;

fn place(x:f32,y:f32,w:f32,h:f32)->Node {
    Node {position_type:PositionType::Absolute,left:Val::Px(x),top:Val::Px(y),
        width:Val::Px(w),height:Val::Px(h),..default()}
}

pub fn spawn(mut commands:Commands) {
    let root=commands.spawn((Panel,Node {display:Display::None,..place(14.,12.,295.,657.)},
        ZIndex(8),BackgroundColor(Color::srgb(0.048,0.069,0.083)))).id();
    let gold=Color::srgb(0.96,0.77,0.46);
    commands.spawn((ChildOf(root),Title,Text::new(""),TextFont{font_size:15.,..default()},
        TextColor(gold),place(20.,14.,265.,44.)));
    for i in 0..COUNT {
        let y=Y-12.+STEP*i as f32;
        commands.spawn((ChildOf(root),Label(i),Text::new(""),TextFont{font_size:13.,..default()},
            TextColor(Color::WHITE),place(20.,y-20.,258.,17.)));
        commands.spawn((ChildOf(root),place(20.,y,WIDTH,4.),BackgroundColor(Color::srgb(0.19,0.24,0.26))));
        commands.spawn((ChildOf(root),Fill(i),place(20.,y,1.,4.),BackgroundColor(gold),ZIndex(1)));
    }
    commands.spawn((ChildOf(root),Text::new("Tab  Resident    H  Body    V  Hair\nE  Expression    B  Blink    W  Wind\nA/D  Orbit    Ins  Noon    End  Live\nHome  Reset     F5  Save     F2  Exit"),
        TextFont{font_size:12.,..default()},TextColor(gold),place(20.,586.,269.,68.)));
}

fn hit(point:Vec2)->Option<usize> {
    let row=((point.y-Y)/STEP).round();
    (row>=0. && row<COUNT as f32 && (point.y-Y-row*STEP).abs()<12.
        && (X-5. ..=X+WIDTH+5.).contains(&point.x)).then_some(row as usize)
}

pub fn input(keys:Res<ButtonInput<KeyCode>>, mouse:Option<Res<ButtonInput<MouseButton>>>,
    windows:Query<&Window>, mut editor:ResMut<Editor>,mut selection:ResMut<ResidentSelection>,
    cast:Res<figure::Cast>,mut edits:ResMut<Edits>) {
    if keys.just_pressed(KeyCode::F2) || (editor.open && keys.just_pressed(KeyCode::Escape)) {
        editor.open = !editor.open;
        editor.drag=None;
        editor.full=false;
        editor.hide_hair=false;
        editor.gust=false;
        editor.expression=0;
        return;
    }
    if !editor.open {return;}
    editor.gust=keys.pressed(KeyCode::KeyW);
    if keys.just_pressed(KeyCode::Tab) {
        selection.0=(selection.0+1)%RESIDENTS.len();
        editor.drag=None;
        return;
    }
    if keys.just_pressed(KeyCode::KeyH) {editor.full = !editor.full;}
    if keys.just_pressed(KeyCode::KeyV) {editor.hide_hair = !editor.hide_hair;}
    if keys.just_pressed(KeyCode::KeyE) {
        editor.expression=(editor.expression+1)%(talk::FACES.len()+1);
    }
    let id=direct::actor(selection.0);
    if keys.just_pressed(KeyCode::Home) { edits.0.remove(&id); return; }
    let Some(p)=cast.profiles.get(&id) else {return};
    let mut values=p.sliders;
    if keys.just_pressed(KeyCode::ArrowUp) {editor.row=(editor.row+COUNT-1)%COUNT;}
    if keys.just_pressed(KeyCode::ArrowDown) {editor.row=(editor.row+1)%COUNT;}
    let delta=i16::from(keys.just_pressed(KeyCode::ArrowRight))-i16::from(keys.just_pressed(KeyCode::ArrowLeft));
    if delta!=0 {
        let i=editor.row;
        values[i]=(i16::from(values[i])+delta*if i==6 {25} else {2}).clamp(0,100) as u8;
    }
    if let Some(buttons)=mouse {
        if !buttons.pressed(MouseButton::Left) {editor.drag=None;}
        if let Some(pos)=windows.single().ok().and_then(Window::cursor_position) {
            if buttons.just_pressed(MouseButton::Left) {editor.drag=hit(pos);}
            if let Some(row)=editor.drag {
                editor.row=row;
                values[row]=((pos.x-X)/WIDTH*100.).round().clamp(0.,100.) as u8;
            }
        }
    }
    if values!=p.sliders { edits.0.insert(id,values); }
}

pub fn draw(editor:Res<Editor>,selection:Res<ResidentSelection>,cast:Res<figure::Cast>,
    mut panels:Query<&mut Node,(With<Panel>,Without<Fill>)>,
    mut bars:Query<(&Fill,&mut Node)>,mut labels:Query<(&Label,&mut Text),Without<Title>>,
    mut titles:Query<&mut Text,With<Title>>) {
    for mut panel in &mut panels { panel.display=if editor.open {Display::Flex} else {Display::None}; }
    if !editor.open {return;}
    let Some(p)=cast.profiles.get(&direct::actor(selection.0)) else {return};
    for mut title in &mut titles {
        let name=editor.cue().map_or_else(||"Neutral".to_owned(),|c|format!("{:?} / {}",c,c.name().get(chronicles_mind::lang::Lang::Id)));
        title.0=format!("{}  /  CHARACTER STUDIO\n{:08X}   L{}  R{}   {name}",RESIDENTS[selection.0].name,p.seed as u32,p.origin.lineage,p.origin.region);
    }
    for (bar,mut node) in &mut bars {
        node.width=Val::Px((WIDTH*f32::from(p.sliders[bar.0])/100.).max(3.));
    }
    for (label,mut text) in &mut labels {
        let i=label.0;
        text.0=format!("{} {:<20} {:>3}",if editor.row==i {">"} else {" "},FIELDS[i],p.sliders[i]);
    }
}

#[derive(Component)]
pub struct HudBox;

/// Exercise the normal studio controls with a fixed step. Save screenshots
/// under the build directory, keeping the art pipeline entirely procedural.
pub(super) fn capture_hair(
    mut commands:Commands, mut frame:Local<u32>, mut keys:ResMut<ButtonInput<KeyCode>>,
    mut selection:ResMut<ResidentSelection>, mut exit:EventWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot,save_to_disk};
    *frame+=1;
    match *frame {
        2 => {
            selection.0=1;
            keys.press(KeyCode::F2);
            keys.press(KeyCode::Insert);
        }
        3 => {
            keys.release(KeyCode::F2);
            keys.release(KeyCode::Insert);
        }
        20|43|70 => {
            let name=match *frame {20=>"portrait",43=>"wind",_=>"side"};
            let _=std::fs::create_dir_all("target/hair-preview");
            commands.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/hair-preview/{name}.png")));
        }
        22=>keys.press(KeyCode::KeyW),
        46=>{keys.release(KeyCode::KeyW);keys.press(KeyCode::KeyA);}
        62=>{keys.release(KeyCode::KeyA);}
        82=>{exit.write(AppExit::Success);}
        _=>{}
    }
}
