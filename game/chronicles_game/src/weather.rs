//! Fixed-tick fronts drive both watershed and local weather. F11 only
//! overrides the presentation and never writes into a save.
use super::*;
use terrain::{land, smooth};
mod particles;
mod front;
pub use front::{Front, Pattern, pressure, vortex};
pub(crate) use front::pressure_by;

pub struct Atmosphere;
impl Plugin for Atmosphere {
    fn build(&self, app: &mut App) {
        app.init_resource::<Weather>()
            .add_systems(Startup, particles::setup)
            .add_systems(
                Update,
                (
                    update.after(daylight::clock).after(viewpoint::sync),
                    particles::draw.after(update),
                    surfaces.after(update).after(vegetation::stream),
                ),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Kind {
    #[default]
    Clear,
    Cloud,
    Rain,
    Storm,
    Fog,
    Snow,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Cloud => "Overcast",
            Self::Rain => "Rain",
            Self::Storm => "Thunderstorm",
            Self::Fog => "Fog",
            Self::Snow => "Snow",
        }
    }
    pub(super) fn levels(self) -> Vec4 {
        // Cloud opacity, rain, suspended mist, falling snow.
        match self {
            Self::Clear => Vec4::ZERO,
            Self::Cloud => Vec4::new(0.85, 0., 0.14, 0.),
            Self::Rain => Vec4::new(0.77, 0.65, 0.21, 0.),
            Self::Storm => Vec4::new(1., 1., 0.37, 0.),
            Self::Fog => Vec4::new(0.52, 0., 1., 0.),
            Self::Snow => Vec4::new(0.68, 0., 0.35, 1.),
        }
    }
}

#[derive(Resource, Default)]
pub struct Weather {
    latitude:Option<f32>,
    barrier: highlands::wind::Barrier,
    pub storm: Vec4,
    pattern: Pattern,
    forced: bool,
    preview: Option<Kind>,
    kind: Kind,
    levels: Vec4,
    focus: Option<Vec2>,
    pub wet: f32,
    cover: f32,
    pub time: f32,
    pub flash: f32,
    pub thunder: f32,
    storm_age: f32,
    rain_age: f32,
    pub(super) layers: Vec4,
    pub(super) drift: Vec2,
    serial: i32,
    /// Keeps the sky clear during initial morning launch until this tick (0 = off).
    clear_grace_until: u64,
    /// What the sky is about to become, and for how long it has been so.
    coming: (Kind, f32),
}

/// Seconds a change has to hold before the sky follows it.
const HOLDS: f32 = 45.;

impl Weather {
    /// The sky does not turn at every step one takes, nor back and forth.
    fn settles(&mut self, kind: Kind, dt: f32) -> Kind {
        if kind == self.kind {
            self.coming = (kind, 0.);
            return kind;
        }
        if self.coming.0 != kind {
            self.coming = (kind, 0.);
        }
        self.coming.1 += dt;
        if self.coming.1 < HOLDS { self.kind } else { kind }
    }

    pub fn wind_scale(&self) -> f32 { self.barrier.gust() }

    // The reflection pass uses the same quantised gust as the main view.
    pub fn foliage_gust(&self) -> f32 {
        ((self.wind_scale() - 1.) * 32.).round() / 32.
    }

    pub fn air(&self,p:Vec2,t:f32)->Vec2 {
        self.latitude.map_or_else(|| breeze::velocity(p,t), |lat|{
            breeze::advect(p,t,climate::circulation(lat)*self.wind_scale())
        })
    }

    pub(super) fn start_clear(&mut self, until_tick: u64) {
        self.kind = Kind::Clear;
        self.rain_age = 0.;
        self.layers = Vec4::ZERO;
        self.levels = Vec4::ZERO;
        self.wet = 0.;
        self.cover = 0.;
        self.clear_grace_until = until_tick;
    }
    pub(super) fn preview_snow(&mut self) {
        self.preview = Some(Kind::Snow);
        self.clear_grace_until = 0;
    }
    pub(super) fn preview_storm(&mut self) {
        self.preview = Some(if std::env::args().any(|a|a=="--rain-004") {Kind::Rain} else {Kind::Storm});
    }
    pub fn surface_conditions(&self)->Vec4 {
        (Vec4::new(self.wet,self.cover,self.cloud(),self.latitude.unwrap_or(100.))*64.).round()/64.
    }
    pub fn label(&self) -> String {
        format!(
            "{}{}  F11   {}{}  F12",
            self.kind.name(),
            if self.preview.is_some() { " *" } else { "" },
            self.pattern.name(), if self.forced { " !" } else { "" }
        )
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn cloud(&self) -> f32 {
        self.levels.x
    }
    pub fn rain(&self) -> f32 {
        self.levels.y
    }
    pub fn mist(&self) -> f32 {
        self.levels.z
    }
    pub fn snow(&self) -> f32 {
        self.levels.w
    }
    fn next(&mut self, reset: bool) {
        use Kind::*;
        self.preview = if reset {
            None
        } else {
            match self.preview {
                None => Some(Rain),
                Some(Rain) => Some(Storm),
                Some(Storm) => Some(Fog),
                Some(Fog) => Some(Snow),
                Some(Snow) => Some(Cloud),
                Some(Cloud) => Some(Clear),
                Some(Clear) => None,
            }
        };
    }
    fn deposition(&self) -> f32 {
        self.snow() * 0.35
    }
    fn advance(&mut self, kind: Kind, dt: f32, light: f32, instant: bool) {
        if self.kind != kind {
            self.storm_age = 0.;
            self.kind = kind;
        }
        self.time = (self.time + dt) % 4096.;
        // Asked for, it is there in a moment. By itself it takes its time.
        let pace = if self.preview.is_some() || self.forced { 1. } else { 0.1 };
        let blend = if instant {
            1.
        } else {
            1. - (-dt * if pace == 1. { 3.2 } else { 0.06 }).exp()
        };
        // Build the rain deck before starting local particles and wetness.
        // This does not move the simulation's fixed-tick watershed clock.
        let mut target = kind.levels();
        if target.y > 0. {
            if instant { self.rain_age = 4.; }
            self.rain_age = (self.rain_age + dt * pace).min(4.);
            target.y *= smooth((self.rain_age - 1.9) / 1.6);
        } else {
            self.rain_age = 0.;
        }
        self.levels = self.levels.lerp(target, blend);
        let water = matches!(kind, Kind::Rain | Kind::Storm);
        self.layers.z = self.layers.z.lerp(u8::from(water) as f32, blend);
        self.layers.w = self.layers.w.lerp(u8::from(kind == Kind::Storm) as f32, blend);
        let gain = if self.latitude.is_some() {self.wind_scale()}
            else {self.focus.map_or(1.,biome::wind_gain)};
        let drying = (0.036 + 0.082 * light) * gain;
        self.wet =
            (self.wet + dt * (self.rain() * 0.78 - drying * (1. - self.rain()))).clamp(0., 1.);
        self.cover = (self.cover
            + dt * (self.deposition()
                - (1. - self.snow()) * (0.055 + 0.17 * light + 0.52 * self.rain())))
        .clamp(0., 1.);
        self.flash = 0.;
        self.thunder = 0.;
        if kind == Kind::Storm {
            self.storm_age += dt;
            let start = if self.serial == 0 {
                1.45
            } else {
                4.8 + 4.3 * land().hash(self.serial, 0, 765)
            };
            let age = self.storm_age - start;
            if age >= 0. {
                // One soft pulse per strike, followed by a delayed roll. There
                // is none before the clouds are.
                let deck = smooth(self.layers.w * 2.5 - 0.5);
                self.flash = deck * smooth(age / 0.065) * (-age * 6.).exp() * 1.37;
                let echo = (age - 0.51).max(0.);
                self.thunder = deck
                    * smooth(echo * 14.) * (-echo * 1.48).exp() * (0.84 + 0.16 * (echo * 13.).cos());
                if age > 3. {
                    self.serial = self.serial.wrapping_add(1);
                    self.storm_age = 0.;
                }
            }
        } else {
            self.serial = 0;
        }
    }
}

// A moving seeded front is sampled every 30 simulation ticks. The local
// climate supplies the precipitation threshold and freezing point.
pub(crate) fn forecast(
    climate: biome::Climate,
    zone: biome::Zone,
    day: daylight::Day,
    front: f32,
) -> Kind {
    use biome::Zone::*;
    // Retain the former alpine forecast while validating harvest nodes
    // and cave sites against the drainage of an earlier world.
    let old_alpine = zone == Alpine && (planet::original() || planet::validating_old_sites());
    let moisture = match zone {
        Badlands | Desert => 0.045,
        Rainforest | Wetland => climate.moisture.max(0.84),
        Tropical => climate.moisture.max(0.60),
        Polar | Tundra => climate.moisture.max(0.46),
        Alpine if old_alpine => climate.moisture.max(0.46),
        Savanna => climate.moisture.min(0.42),
        _ => climate.moisture,
    };
    let cold = matches!(zone, Polar | Tundra)
        || old_alpine || (zone == Alpine && climate.temp <= 1.)
        || (zone == Taiga && climate.temp < 4. + 3. * (1. - day.light))
        || (climate.temp + day.light * 5. < 2.
            && !matches!(zone, Tropical | Rainforest | Desert | Badlands));
    let wet = 0.015 + 0.53 * moisture;
    if front < wet {
        if cold {
            Kind::Snow
        } else if front < wet * 0.32 && moisture > 0.51 && climate.temp > 10. {
            Kind::Storm
        } else {
            Kind::Rain
        }
    } else if (4.5..8.).contains(&day.hour)
        && moisture > 0.45
        && front < wet + 0.07
        && climate.elevation < 10.
    {
        Kind::Fog
    } else if front < wet + 0.13 + 0.18 * moisture {
        Kind::Cloud
    } else {
        Kind::Clear
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut w: ResMut<Weather>,
    mut control: ResMut<direct::Control>,
    session: Res<SimulationSession>,
    clock: Res<daylight::Day>,
    view: Res<viewpoint::View>,
    rig: Res<CameraRig>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    if view.portrait() {
        return;
    }
    let changed = keys.just_pressed(KeyCode::F11);
    if changed {
        w.clear_grace_until = 0;
        w.next(keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    }
    let p = view.landmark().unwrap_or(rig.target).xz();
    let g = viewpoint::View::render_land(Some(&view), &control)
        .global(p.x.floor() as i32, p.y.floor() as i32);
    if keys.just_pressed(KeyCode::F12) || keys.just_pressed(KeyCode::F9) {
        w.preview = None;
        w.clear_grace_until = 0;
    }
    // The water counts from when the world began, and the day does not.
    let day = u64::from(DAY);
    let lag = (session.0.tick() % day + day - control.water.clock % day) % day;
    if control.water.lag != lag {
        control.water.lag = lag;
    }
    let front=Front::new(&control.water);
    let local=planet::home(g.x,g.y);
    w.latitude=(!local).then(||planet::latitude(g.y));
    w.storm=if local {front.storm}else{Vec4::ZERO};
    w.pattern=front.pattern;
    w.forced=control.water.mode!=Pattern::Auto;
    let kind=w.preview.unwrap_or_else(|| {
        if control.water.mode == Pattern::Auto && session.0.tick() < w.clear_grace_until
            && (local || control.surface(g).site.summit.powder <= 0.) {
            return Kind::Clear;
        }
        if local {
            let climate=biome::climate(p.x,p.y);
            return front.kind(p,climate,control.zone().unwrap_or_else(||climate.zone()));
        }
        let s=planet::site(g.x,g.y);
        let mode=control.water.remote_pattern();
        hydro::world::sky(g.x,g.y,s,front.tick,mode,*clock)
    });
    let reset =
        w.focus.is_none_or(|q| q.distance_squared(p) > 24. * 24.) || keys.just_pressed(KeyCode::F9);
    if reset {
        w.wet = 0.;
        w.cover = 0.;
        w.storm_age = 0.;
        w.serial = 0;
    }
    w.focus = Some(p);
    let dt = if session.0.is_paused() {
        0.
    } else {
        time.delta_secs()
    };
    let instant = reset || (changed && dt == 0.);
    let asked = w.preview.is_some() || w.forced;
    let kind = if instant || asked { kind } else { w.settles(kind, dt) };
    let barrier = if local { highlands::wind::Barrier::default() } else { highlands::wind::Barrier::at(g) };
    w.barrier = barrier;
    let climate = if local {front.ocean.local(p,biome::climate(p.x,p.y))}
        else {barrier.air(planet::site(g.x,g.y).seasonal(g.x,g.y,front.ocean))};
    let zone = control.zone().unwrap_or_else(||climate.zone());
    let moisture = match zone {
        biome::Zone::Desert | biome::Zone::Badlands => 0.09,
        biome::Zone::Rainforest | biome::Zone::Wetland => climate.moisture.max(0.84),
        _ => climate.moisture.clamp(0.,1.),
    };
    let convection = smooth((climate.temp + 6.*clock.light - 5.) / 22.) * moisture.sqrt();
    let k = if instant {1.} else {1.-(-dt*0.4).exp()};
    w.layers.x = w.layers.x.lerp(moisture,k);
    w.layers.y = w.layers.y.lerp(convection,k);
    let wind=w.latitude.map_or_else(||climate::wind_at(p),climate::circulation);
    let speed = 2.1 + 2.7*w.layers.w;
    w.drift += wind * dt * speed * barrier.gust();
    w.advance(kind, dt, clock.light, instant);
    if dt > 0. && w.snow() > 0. && control.cave.is_none() && control.tracks.steps[0] != Vec4::ZERO {
        control.tracks.bury(dt * w.deposition());
    }
}

fn surfaces(w: Res<Weather>, mut materials: ResMut<Assets<breeze::Foliage>>) {
    // Quantize slowly changing surface properties to limit bind group churn.
    let levels=w.surface_conditions();
    let foehn = w.foliage_gust();
    if materials.iter().any(|(_, m)| m.extension.weather != levels || m.extension.storm!=w.storm || m.extension.foehn!=foehn) {
        for (_, m) in materials.iter_mut() {
            m.extension.weather = levels;
            m.extension.storm=w.storm;
            m.extension.foehn=foehn;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_front_yields_different_precipitation_by_region() {
        use biome::Zone::*;
        let day = daylight::Day::sample(60, 120, 0.);
        let region = |zone, temp, front| {
            forecast(
                biome::Climate {
                    temp,
                    moisture: 0.57,
                    elevation: 2.,
                },
                zone,
                day,
                front,
            )
        };
        assert_eq!(region(Polar, -15., 0.12), Kind::Snow);
        assert_eq!(region(Desert, 32., 0.21), Kind::Clear);
        assert_eq!(region(Rainforest, 30., 0.12), Kind::Storm);
        assert_eq!(region(Temperate, 15., 0.21), Kind::Rain);
        assert_eq!(region(Alpine, 5., 0.21), Kind::Rain);
        assert_eq!(region(Alpine, -3., 0.21), Kind::Snow);
    }
    #[test]
    fn preview_cycles_and_resets_without_mutating_the_forecast() {
        let mut w = Weather::default();
        for k in [
            Kind::Rain,
            Kind::Storm,
            Kind::Fog,
            Kind::Snow,
            Kind::Cloud,
            Kind::Clear,
        ] {
            w.next(false);
            assert_eq!(w.preview, Some(k));
        }
        w.next(false);
        assert_eq!(w.preview, None);
        w.next(false);
        w.next(true);
        assert_eq!(w.preview, None);
    }
    #[test]
    fn rain_deck_precedes_drops_and_freezes_on_pause() {
        for kind in [Kind::Rain, Kind::Storm] {
            let mut w=Weather { preview: Some(kind), ..default() };
            w.advance(kind,1.2,1.,false);
            assert!(w.cloud()>0.5 && w.layers.z>0.7);
            assert_eq!(w.rain(),0.);
            w.advance(kind,0.,1.,false);
            assert_eq!(w.rain_age,1.2);
            w.advance(kind,2.5,1.,false);
            assert!(w.rain()>0.5);
        }
    }
    #[test]
    fn the_sky_changes_slowly_and_seldom() {
        // Now this, now that: it stays as it is.
        let mut w = Weather::default();
        for k in 0..600 {
            let kind = if k % 2 == 0 { Kind::Fog } else { Kind::Clear };
            assert_eq!(w.settles(kind, 1.), Kind::Clear);
        }
        // A change that holds is followed, and creeps in.
        let mut then = 0;
        while w.settles(Kind::Fog, 1.) == Kind::Clear {
            then += 1;
        }
        assert!((40..60).contains(&then), "{then}");
        w.advance(Kind::Fog, 1., 1., false);
        assert!(w.mist() < 0.1);
        for _ in 0..60 {
            w.advance(Kind::Fog, 1., 1., false);
        }
        assert!(w.mist() > 0.9);
    }
    #[test]
    fn a_day_has_few_kinds_of_weather_and_no_fog_after_the_morning() {
        for seed in [3256427154205002185, 3256512559615013838, 77, 4217] {
            terrain::elsewhere(Some(seed));
            let day = u64::from(DAY);
            let mut water = hydro::Water::default();
            water.lag = day * 11 / 24;
            let mut was = [None; 2];
            let mut turns = [0; 2];
            let days = 10;
            for tick in (0..day * days).step_by(60) {
                water.clock = tick;
                let f = Front::new(&water);
                let c = biome::climate(0., 0.);
                let (x, z) = (terrain::HALF + 40, 0);
                let s = planet::site(x, z);
                let now = [
                    f.kind(Vec2::ZERO, c, c.zone()),
                    hydro::world::sky(x, z, s, tick, Pattern::Auto, water.day()),
                ];
                let hour = water.day().hour;
                for k in 0..2 {
                    assert!(now[k] != Kind::Fog || (4.5..8.).contains(&hour), "{hour}");
                    turns[k] += i32::from(was[k].is_some_and(|w| w != now[k]));
                    was[k] = Some(now[k]);
                }
            }
            println!("seed {seed}: {turns:?} changes in {days} hours");
            assert!(turns.iter().all(|t| *t <= 6 * days as i32), "{turns:?}");
        }
        terrain::elsewhere(None);
    }
    #[test]
    fn drying_pause_and_thunder_delay() {
        let mut w = Weather::default();
        w.advance(Kind::Storm, 1.55, 1., true);
        assert!(w.wet > 0.9 && w.flash > 0.5 && w.thunder == 0.);
        let t = w.time;
        w.advance(Kind::Storm, 0., 1., false);
        assert_eq!(w.time, t);
        w.advance(Kind::Storm, 0.65, 1., false);
        assert!(w.thunder > 0.4 && w.flash < 0.05);
        w.advance(Kind::Clear, 1., 1., true);
        assert!(w.wet > 0. && w.wet < 1.);
        w.advance(Kind::Clear, 10., 1., true);
        assert_eq!(w.wet, 0.);
    }
    #[test]
    fn start_clear_holds_clear_sky_during_morning_grace() {
        let mut w = Weather {
            wet: 0.8,
            levels: Kind::Rain.levels(),
            ..Weather::default()
        };
        w.start_clear(360);
        assert_eq!(w.kind, Kind::Clear);
        assert_eq!(w.levels, Vec4::ZERO);
        assert_eq!(w.wet, 0.);
        assert_eq!(w.clear_grace_until, 360);
        w.next(false);
        assert_eq!(w.preview, Some(Kind::Rain));
    }
}
