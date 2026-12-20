//! A local roster editor. Never mutate a character's simulation identity.
use super::*;
use profile::{COUNT,Values};
use std::collections::BTreeMap;

#[derive(Resource,Default,Clone,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
pub struct Edits(pub BTreeMap<CharacterId,Values>);

#[derive(Resource,Default)]
pub struct Editor {
    pub open:bool,
    pub full:bool,
    row:usize,
    drag:Option<usize>,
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
    commands.spawn((ChildOf(root),Text::new("Tab: resident   H: body   B: blink\nHome: reset   F5: save   F2: exit"),
        TextFont{font_size:13.,..default()},TextColor(gold),place(20.,605.,269.,42.)));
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
        editor.open=!editor.open;
        editor.drag=None;
        editor.full=false;
        return;
    }
    if !editor.open {return;}
    if keys.just_pressed(KeyCode::Tab) {
        selection.0=(selection.0+1)%RESIDENTS.len();
        editor.drag=None;
        return;
    }
    if keys.just_pressed(KeyCode::KeyH) {editor.full=!editor.full;}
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
        title.0=format!("{}  /  CHARACTER STUDIO\n{:08X}   L{}  R{}",RESIDENTS[selection.0].name,p.seed as u32,p.origin.lineage,p.origin.region);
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
pub fn hide_hud(editor:Res<Editor>,keys:Res<ButtonInput<KeyCode>>,mut hidden:Local<bool>,mut hud:Query<&mut Visibility,With<HudBox>>) {
    if keys.just_pressed(KeyCode::F6) { *hidden=!*hidden; }
    for mut v in &mut hud { *v=if editor.open || *hidden {Visibility::Hidden} else {Visibility::Inherited}; }
}
