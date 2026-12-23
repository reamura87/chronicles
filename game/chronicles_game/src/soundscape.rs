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

mod synth;
use synth::{Mixer, RATE};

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
            Polar|Alpine|Tundra=>Foot::Snow,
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
        Setts | Crag => Foot::Stone,
        _ if matches!(zone, Tundra | Polar)
            || (matches!(zone, Alpine | Taiga) && c.earth.height(p.x, p.z) > 2.7) =>
        {
            Foot::Snow
        }
        _ if matches!(zone, Desert | Badlands) || terrain::LAND.ocean(p.x, p.z) < 5. => Foot::Sand,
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
const CHANNELS: usize = 9;
type Levels = [f32; CHANNELS];

fn environment(c: &direct::Control, p: Vec2, d: daylight::Day, time: f32) -> Levels {
    let g=c.global(p.x.floor() as i32,p.y.floor() as i32);
    let remote=(!planet::home(g.x,g.y)).then(||c.surface(g).site);
    let zone=remote.map_or_else(||biome::at(c.zone(),p.x,p.y),|s|s.zone());
    let cold = matches!(zone, Polar | Tundra | Alpine);
    let dry = matches!(zone, Desert | Badlands);
    let lush = matches!(zone, Rainforest | Tropical | Wetland);
    let land = *terrain::LAND;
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
    let falls = smooth(1. - p.distance(Vec2::new(land.river(relief::FALL), relief::FALL)) / 21.)*flow(relief::FALL-1.);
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
    ]
}

#[derive(Resource, Default)]
struct Bus {
    targets: [AtomicU32; CHANNELS],
    contact: AtomicU32,
    speech: talk::voice::Channel,
    speech_gain: AtomicU32,
}
#[derive(Resource, Asset, TypePath, Clone, Default)]
pub(super) struct Sound(Arc<Bus>);
impl Sound {
    pub(super) fn speech(&self) -> &talk::voice::Channel {
        &self.0.speech
    }
}
fn start(mut commands: Commands, mut sounds: ResMut<Assets<Sound>>) {
    let sound = Sound::default();
    commands.spawn((
        AudioPlayer(sounds.add(sound.clone())),
        Name::new("Outdoor soundscape"),
    ));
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
    levels[WIND] *= 1. + 0.51 * weather.cloud()+weather::vortex(weather.storm,pos.xz()).length()*0.045;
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
    if playing && landmark.is_none() && !keys.just_pressed(KeyCode::F9) {
        if let Some(p) = actor.and_then(|(_, _, pose)| pose.landing) {
            sound.0.contact.store(foot(&control, p) as u32, Relaxed);
        }
    }
}

pub(super) struct Stream {
    bus: Arc<Bus>,
    voice: talk::voice::Reader,
    mixer: Mixer,
    right: Option<f32>,
    block: u8,
}
impl Decodable for Sound {
    type DecoderItem = f32;
    type Decoder = Stream;
    fn decoder(&self) -> Stream {
        Stream {
            bus: self.0.clone(),
            voice: Default::default(),
            mixer: Mixer::new(),
            right: None,
            block: 0,
        }
    }
}
impl Iterator for Stream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        if self.block == 0 {
            let levels = std::array::from_fn(|i| f32::from_bits(self.bus.targets[i].load(Relaxed)));
            self.mixer.set(levels, self.bus.contact.swap(0, Relaxed));
        }
        self.block = self.block.wrapping_add(1);
        let [l, r] = self.mixer.frame();
        let voice = self.voice.sample(&self.bus.speech, &self.bus.speech_gain);
        self.right = Some((r + voice).clamp(-1., 1.));
        Some((l + voice).clamp(-1., 1.))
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
        RATE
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
        let fall = Vec2::new(terrain::LAND.river(relief::FALL), relief::FALL);
        assert!(environment(&c, fall, noon, 1.)[ROAR] > day[ROAR]);
        assert_eq!(foot(&c, Vec3::ZERO), Foot::Stone);
        let p = Vec3::new(-10., 0., 3.);
        c.preview_zone = Some(Polar);
        assert_eq!(foot(&c, p), Foot::Snow);
        c.paving.0.insert((-10, 3));
        assert_eq!(foot(&c, p), Foot::Stone);
    }
}
