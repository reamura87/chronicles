//! One streaming stereo source. The audio thread reads gains, heel contacts
//! and short blocks of speech without waiting for a lock or reading ECS.
use super::*;
use bevy::audio::{AddAudioSource, Decodable, Source};
use biome::Zone::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};
use terrain::smooth;

mod dread;
pub(crate) mod horse_audio;
pub(crate) mod fauna_audio;
pub(crate) mod timber_audio;
mod synth;
use synth::{Mixer, RATE};

/// Isolated preview with only the fauna bus audible.
pub(crate) fn gallery_audio(app: &mut App) {
    app.add_audio_source::<Sound>().add_systems(Startup, start).add_systems(
        PostStartup,
        |sound: Res<Sound>| sound.0.targets[MASTER].store(0.72_f32.to_bits(), Relaxed),
    );
}

pub struct Nature;
impl Plugin for Nature {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Sound>()
            .init_resource::<Volume>()
            .add_systems(Startup, start)
            .add_systems(
                Update,
                listen
                    .after(viewpoint::sync)
                    .after(figure::animate)
                    .after(weather::update),
            );
    }
}

#[derive(Resource)]
pub struct Volume {
    pub percent: u8,
    pub muted: bool,
}
impl Default for Volume {
    fn default() -> Self {
        Self {
            percent: 70,
            muted: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Foot {
    Stone = 1,
    Soil,
    Grass,
    Sand,
    Snow,
    Water,
}
fn foot(c: &direct::Control, p: Vec3) -> Foot {
    use ground_art::Finish::*;
    let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
    let g=c.global(x,z);
    if !planet::home(g.x,g.y) {
        let s=c.surface(g).site;
        return match s.zone() {
            _ if s.water>0.014=>Foot::Water,
            _ if s.summit.ice > 0.2=>Foot::Stone,
            _ if s.snow()>0.5 && s.snow_at(highlands::snow::up(c,g))>0.5=>Foot::Snow,
            _ if s.summit.lift > 0. => {
                let h=highlands::habitat(c,g,s);
                if h.scree>0.3 {Foot::Sand} else if h.rock>0.54 || h.grass<0.1 {Foot::Stone} else {Foot::Grass}
            }
            Polar|Tundra=>Foot::Snow,
            Alpine=>Foot::Stone,
            Desert|Badlands=>Foot::Sand,
            _ if s.bed<1.=>Foot::Sand,
            _=>Foot::Grass,
        };
    }
    if c.water.depth(p.x.round() as i32, p.z.round() as i32) > 0.014 {
        return Foot::Water;
    }
    let zone = biome::at(c.zone(), p.x, p.z);
    match landscape::underfoot(c, x, z) {
        // In the oldest towns the streets are trodden, not laid.
        Setts if roster::is_procedural() && roster::era() == chronicles_mind::era::Era::Paleolithic => Foot::Soil,
        Setts | Crag => Foot::Stone,
        _ if matches!(zone, Tundra | Polar)
            || (matches!(zone, Alpine | Taiga) && c.earth.height(p.x, p.z) > 2.7) =>
        {
            Foot::Snow
        }
        _ if matches!(zone, Desert | Badlands) || terrain::land().ocean(p.x, p.z) < 5. => Foot::Sand,
        Meadow => Foot::Grass,
        _ => Foot::Soil,
    }
}

const MASTER: usize = 0;
const WIND: usize = 1;
const BIRDS: usize = 2;
const INSECTS: usize = 3;
const STREAM: usize = 4;
const SURF: usize = 5;
const RAIN: usize = 6;
const ROAR: usize = 7;
const THUNDER: usize = 8;
/// How beside themselves the player is after a killing.
const DREAD: usize = 9;
/// Houses that burn near by, and a crowd that is beside itself.
const FIRE: usize = 10;
const CROWD: usize = 11;
const CHANNELS: usize = 12;
type Levels = [f32; CHANNELS];

fn environment(c: &direct::Control, p: Vec2, d: daylight::Day, time: f32) -> Levels {
    let g=c.global(p.x.floor() as i32,p.y.floor() as i32);
    let remote=(!planet::home(g.x,g.y)).then(||c.surface(g).site);
    let zone=remote.map_or_else(||biome::at(c.zone(),p.x,p.y),|s|s.zone());
    let cold = matches!(zone, Polar | Tundra | Alpine);
    let dry = matches!(zone, Desert | Badlands);
    let lush = matches!(zone, Rainforest | Tropical | Wetland);
    let land = terrain::land();
    let distance = (p.x - land.river(p.y)).abs() - land.width(p.y);
    let flow=|z:f32|smooth(c.water.depth(land.river(z).round() as i32,z.round() as i32)/0.34);
    let stream = if remote.is_some(){
        let mut volume=0.0_f32;
        for i in -2..=2 {for j in -2..=2 {
            let offset=IVec2::new(i,j)*3;
            let water=c.surface(g+offset);
            if !water.site.ocean {
                volume=volume.max(smooth(water.discharge/0.85)*(1.-offset.as_vec2().length()/10.));
            }
        }}
        volume
    }else{smooth(1. - distance.max(0.) / 10.)*flow(p.y)};
    let fz = land.fall_z();
    let falls = smooth(1. - p.distance(Vec2::new(land.river(fz), fz)) / 21.)*flow(fz-1.);
    let coast = remote.map_or_else(||smooth(1. - land.ocean(p.x, p.y).abs() / 14.),|s|smooth(1.-s.bed/5.));
    let gust = breeze::velocity(p, time).length();
    let wind = (0.30 + 0.53 * gust) * if cold || dry { 1.19 } else { 0.84 };
    let life = if remote.is_some_and(|s|s.ocean) {0.} else if cold {
        0.06
    } else if dry {
        0.21
    } else if lush {
        1.0
    } else {
        0.76
    };
    let birds = life * (0.67 * d.light + 0.58 * d.twilight).min(1.);
    let insects = life * (1. - d.light * if lush { 0.76 } else { 1. });
    [
        1.,
        wind,
        birds,
        insects,
        stream * (1. - 0.65 * coast),
        coast,
        0.,
        falls,
        0.,
        0.,
        0.,
        0.,
    ]
}

#[derive(Resource, Default)]
struct Bus {
    targets: [AtomicU32; CHANNELS],
    contact: AtomicU32,
    /// Blows, one bit each, see `dread`.
    happens: AtomicU32,
    /// Lock-free packed spatial fauna vocalizations.
    fauna: [AtomicU32; 4],
    fauna_cursor: AtomicU32,
    /// Lock-free packed procedural woodcutting & axe combat SFX.
    timber: [AtomicU32; 4],
    timber_cursor: AtomicU32,
    /// Hooves and horses that call, and wheels on soft and on hard ground.
    horses: [AtomicU32; 8],
    horse_cursor: AtomicU32,
    wheels: [AtomicU32; 2],
    speech: talk::voice::Channel,
    speech_gain: AtomicU32,
}
#[derive(Resource, Asset, TypePath, Clone, Default)]
pub(super) struct Sound(Arc<Bus>);
impl Sound {
    pub(super) fn speech(&self) -> &talk::voice::Channel {
        &self.0.speech
    }

    pub(super) fn trigger_fauna(
        &self,
        species: fauna::Species,
        variant: u8,
        gain: f32,
        pan: f32,
        pitch: f32,
    ) {
        if gain <= 0.015 {
            return;
        }
        let packed = fauna_audio::pack_call(species, variant, gain, pan, pitch);
        let slot = (self.0.fauna_cursor.fetch_add(1, Relaxed) as usize) % self.0.fauna.len();
        self.0.fauna[slot].store(packed, Relaxed);
    }

    pub(crate) fn trigger_timber(
        &self,
        sfx: timber_audio::TimberSfx,
        variant: u8,
        gain: f32,
        pan: f32,
        pitch: f32,
    ) {
        if gain <= 0.015 {
            return;
        }
        let packed = timber_audio::pack_sfx(sfx, variant, gain, pan, pitch);
        let slot = (self.0.timber_cursor.fetch_add(1, Relaxed) as usize) % self.0.timber.len();
        self.0.timber[slot].store(packed, Relaxed);
    }
}
impl Sound {
    pub(crate) fn trigger_horse(&self, sfx: horse_audio::Sfx, variant: u8, gain: f32, pan: f32, pitch: f32) {
        if gain <= 0.012 {
            return;
        }
        horse_audio::prepare();
        let slot = (self.0.horse_cursor.fetch_add(1, Relaxed) as usize) % self.0.horses.len();
        self.0.horses[slot].store(horse_audio::pack(sfx, variant, gain, pan, pitch), Relaxed);
    }

    pub(crate) fn rolls(&self, much: [f32; 2]) {
        for (to, x) in self.0.wheels.iter().zip(much) {
            to.store(x.min(1.).to_bits(), Relaxed);
        }
    }
}

/// What a hoof or a wheel comes down on here.
pub(crate) fn hoofed(c: &direct::Control, p: Vec3) -> chronicles_horse::voice::Floor {
    use chronicles_horse::voice::Floor;
    match foot(c, p) {
        Foot::Stone => Floor::Stone,
        Foot::Soil => Floor::Earth,
        Foot::Grass | Foot::Sand | Foot::Snow => Floor::Turf,
        Foot::Water => Floor::Water,
    }
}

/// What has just happened that can be heard, since the frame before.
#[derive(Default)]
struct Heard {
    strike: f32,
    haunted: Option<f32>,
    down: Vec<(CharacterId, f32)>,
}
impl Heard {
    /// Seconds until somebody who sinks or falls lies on the ground.
    const LANDS: f32 = 0.95;

    fn now(&mut self,blade:Option<&talk::blade::Blade>,ears:Vec3,
        roots:&Query<(&ResidentVisual, &Transform, &figure::Pose)>)->(u32,f32) {
        let mut out=0;
        let mut horror=0.;
        if let Some(b)=blade {
            let age=b.strike.map_or(0.,|s|s.age);
            if let Some(s)=b.strike {
                for (at,what) in [(s.times.hit,dread::STAB),(s.times.pulls,dread::DRAW)] {
                    if self.strike<at && age>=at {out|=what;}
                }
            }
            self.strike=age;
            if let Some(t)=b.haunted {
                horror=cinema::film::horror(t);
                let was=self.haunted.filter(|w|*w<t).unwrap_or(-0.01);
                let beats=|t:f32|cinema::film::beats(t);
                if beats(t).floor()>beats(was).floor() {out|=dread::LUB;}
                if (beats(t)-0.27).floor()>(beats(was)-0.27).floor() {out|=dread::DUB;}
            }
            self.haunted=b.haunted;
        }
        for (who,at,pose) in roots {
            let age=pose.direction.down.filter(|d|d.up.is_none()).map(|d|d.age);
            let before=self.down.iter().position(|(w,_)|*w==who.0);
            match (age,before) {
                (Some(age),Some(k))=>{
                    let was=std::mem::replace(&mut self.down[k].1,age);
                    if was<Self::LANDS && age>=Self::LANDS && at.translation.distance(ears)<16. {out|=dread::FALL;}
                }
                (Some(age),None)=>self.down.push((who.0.clone(),age)),
                (None,Some(k))=>{self.down.swap_remove(k);}
                (None,None)=>{}
            }
        }
        (out,horror)
    }
}
fn start(mut commands: Commands, mut sounds: ResMut<Assets<Sound>>) {
    let sound = Sound::default();
    // A film takes the sound itself, as fast as its pictures come.
    if !talk::films() {
        commands.spawn((
            AudioPlayer(sounds.add(sound.clone())),
            Name::new("Outdoor soundscape"),
        ));
    }
    commands.insert_resource(sound);
}

#[allow(clippy::too_many_arguments)]
fn listen(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    day: Res<daylight::Day>,
    weather: Res<weather::Weather>,
    control: Res<direct::Control>,
    session: Res<SimulationSession>,
    view: Res<viewpoint::View>,
    player: Res<market::Player>,
    rig: Res<CameraRig>,
    roots: Query<(&ResidentVisual, &Transform, &figure::Pose)>,
    sound: Res<Sound>,
    mut volume: ResMut<Volume>,
    talk: Option<Res<talk::Talk>>,
    (blade, mut heard, din): (
        Option<Res<talk::blade::Blade>>,
        Local<Heard>,
        Option<Res<build::war::Din>>,
    ),
) {
    if keys.just_pressed(KeyCode::KeyN) {
        volume.muted = !volume.muted;
    }
    let change =
        keys.just_pressed(KeyCode::Equal) as i16 - keys.just_pressed(KeyCode::Minus) as i16;
    if change != 0 {
        volume.percent = (volume.percent as i16 + 10 * change).clamp(0, 100) as u8;
        volume.muted = false;
    }
    let id = direct::actor(player.index);
    let actor = roots.iter().find(|(r, _, _)| r.0 == id);
    let landmark = view.landmark();
    let pos = landmark
        .or_else(|| actor.map(|(_, t, _)| t.translation))
        .unwrap_or(rig.target);
    let mut levels = environment(&control, pos.xz(), *day, time.elapsed_secs_wrapped());
    levels[RAIN] = weather.rain();
    levels[THUNDER] = weather.thunder;
    let (happens, horror) = heard.now(blade.as_deref(), pos, &roots);
    levels[DREAD] = horror;
    if let Some(d) = din {
        (levels[FIRE], levels[CROWD]) = (d.fire, d.crowd);
        levels[BIRDS] *= 1. - 0.9 * d.crowd.max(d.fire);
    }
    levels[WIND] *= weather.wind_scale() * (1. + 0.51 * weather.cloud()+weather::vortex(weather.storm,pos.xz()).length()*0.045);
    levels[BIRDS] *= 1. - 0.91 * weather.rain().max(weather.snow());
    levels[INSECTS] *= 1. - weather.rain().max(weather.snow());
    let playing = !volume.muted && !view.portrait() && !session.0.is_paused();
    // Only the scenery is hushed during dialogue. A muted stream still
    // advances so captions and lips stay in step on unmute.
    let gain = if volume.muted { 0. } else { volume.percent as f32 / 100. };
    sound.0.speech_gain.store(gain.to_bits(), Relaxed);
    // A conversation holds time still: the world falls nearly silent.
    let hush = 1. - 0.72 * talk.map_or(0., |t| t.depth);
    levels[MASTER] = if playing {
        volume.percent as f32 / 100. * hush
    } else {
        0.
    };
    for (channel, value) in sound.0.targets.iter().zip(levels) {
        channel.store(value.to_bits(), Relaxed);
    }
    if playing && happens != 0 {
        sound.0.happens.fetch_or(happens, Relaxed);
    }
    if playing && landmark.is_none() && !keys.just_pressed(KeyCode::F9) {
        if let Some(p) = actor.and_then(|(_, _, pose)| pose.landing) {
            // Who runs comes down harder.
            let hard = actor.is_some_and(|(_, _, pose)| pose.hurries());
            sound.0.contact.store(foot(&control, p) as u32 | u32::from(hard) << 8, Relaxed);
        }
    }
}

pub(super) struct Stream {
    bus: Arc<Bus>,
    voice: talk::voice::Reader,
    room: talk::voice::Room,
    mixer: Mixer,
    /// The rest of the present moment, last sample first.
    ready: [f32; 4],
    left: usize,
    /// The scenery is made at half the rate of the voices.
    scene: [f32; 2],
    block: u8,
}
impl Decodable for Sound {
    type DecoderItem = f32;
    type Decoder = Stream;
    fn decoder(&self) -> Stream {
        Stream {
            bus: self.0.clone(),
            voice: Default::default(),
            room: Default::default(),
            mixer: Mixer::new(),
            ready: [0.; 4],
            left: 0,
            scene: [0.; 2],
            block: 0,
        }
    }
}
impl Iterator for Stream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.left > 0 {
            self.left -= 1;
            return Some(self.ready[self.left]);
        }
        if self.block == 0 {
            let levels = std::array::from_fn(|i| f32::from_bits(self.bus.targets[i].load(Relaxed)));
            let fauna_calls = std::array::from_fn(|i| self.bus.fauna[i].swap(0, Relaxed));
            let timber_sfx = std::array::from_fn(|i| self.bus.timber[i].swap(0, Relaxed));
            self.mixer.set(
                levels,
                self.bus.contact.swap(0, Relaxed),
                self.bus.happens.swap(0, Relaxed),
                fauna_calls,
                timber_sfx,
                (
                    std::array::from_fn(|i| self.bus.horses[i].swap(0, Relaxed)),
                    std::array::from_fn(|i| f32::from_bits(self.bus.wheels[i].load(Relaxed))),
                ),
            );
        }
        self.block = self.block.wrapping_add(1);
        let [l, r] = self.mixer.frame();
        let [a, b] = self.voice.pair(&self.bus.speech, &self.bus.speech_gain);
        let ([la, ra], [lb, rb]) = (self.room.hear(a), self.room.hear(b));
        let [pl, pr] = self.scene;
        self.scene = [l, r];
        let first = (0.5 * (pl + l) + la).clamp(-1., 1.);
        self.ready = [r + rb, l + lb, 0.5 * (pr + r) + ra, 0.].map(|x| x.clamp(-1., 1.));
        self.left = 3;
        Some(first)
    }
}
impl Source for Stream {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        2 * RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meadow_and_falls_have_distinct_sounds() {
        let mut c = direct::Control {
            preview_zone: Some(Plains),
            ..Default::default()
        };
        let noon = daylight::Day::sample(60, 120, 0.);
        let day = environment(&c, Vec2::ZERO, noon, 1.);
        let night = environment(&c, Vec2::ZERO, default(), 1.);
        assert!(day[BIRDS] > night[BIRDS] && night[INSECTS] > day[INSECTS]);
        let fz = terrain::land().fall_z();
        let fall = Vec2::new(terrain::land().river(fz), fz);
        assert!(environment(&c, fall, noon, 1.)[ROAR] > day[ROAR]);
        assert_eq!(foot(&c, Vec3::ZERO), Foot::Stone);
        let p = Vec3::new(-10., 0., 3.);
        c.preview_zone = Some(Polar);
        assert_eq!(foot(&c, p), Foot::Snow);
        c.paving.0.insert((-10, 3));
        assert_eq!(foot(&c, p), Foot::Stone);
    }
}
