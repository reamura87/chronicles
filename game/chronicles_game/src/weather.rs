//! Fixed-tick fronts drive both watershed and local weather. F11 only
//! overrides the presentation and never writes into a save.
use super::*;
use terrain::{land, smooth};
mod particles;
mod front;
pub use front::{Front, Pattern, vortex};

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
    serial: i32,
    /// Keeps the sky clear during initial morning launch until this tick (0 = off).
    clear_grace_until: u64,
}
impl Weather {
    pub(super) fn start_clear(&mut self, until_tick: u64) {
        self.kind = Kind::Clear;
        self.levels = Vec4::ZERO;
        self.wet = 0.;
        self.cover = 0.;
        self.clear_grace_until = until_tick;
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
    fn advance(&mut self, kind: Kind, dt: f32, light: f32, instant: bool) {
        if self.kind != kind {
            self.storm_age = 0.;
            self.kind = kind;
        }
        self.time = (self.time + dt) % 4096.;
        let blend = if instant {
            1.
        } else {
            1. - (-dt * if self.preview.is_some() { 3.2 } else { 1.1 }).exp()
        };
        self.levels = self.levels.lerp(kind.levels(), blend);
        let drying = (0.036 + 0.082 * light) * self.focus.map_or(1.,biome::wind_gain);
        self.wet =
            (self.wet + dt * (self.rain() * 0.78 - drying * (1. - self.rain()))).clamp(0., 1.);
        self.cover = (self.cover
            + dt * (self.snow() * 0.35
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
                // One soft pulse per strike, followed by a delayed roll.
                self.flash = smooth(age / 0.065) * (-age * 6.).exp() * 1.37;
                let echo = (age - 0.51).max(0.);
                self.thunder =
                    smooth(echo * 14.) * (-echo * 1.48).exp() * (0.84 + 0.16 * (echo * 13.).cos());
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
    let moisture = match zone {
        Badlands | Desert => 0.045,
        Rainforest | Wetland => climate.moisture.max(0.84),
        Tropical => climate.moisture.max(0.60),
        Polar | Tundra | Alpine => climate.moisture.max(0.46),
        Savanna => climate.moisture.min(0.42),
        _ => climate.moisture,
    };
    let cold = matches!(zone, Polar | Tundra | Alpine)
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
    } else if day.hour < 8.5 && moisture > 0.45 && front < wet + 0.21 && climate.elevation < 10. {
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
    control: Res<direct::Control>,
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
    let g=control.global(p.x.floor() as i32,p.y.floor() as i32);
    if keys.just_pressed(KeyCode::F12) || keys.just_pressed(KeyCode::F9) {
        w.preview = None;
        w.clear_grace_until = 0;
    }
    let front=Front::new(&control.water);
    let local=planet::home(g.x,g.y);
    w.latitude=(!local).then(||planet::latitude(g.y));
    w.storm=if local {front.storm}else{Vec4::ZERO};
    w.pattern=front.pattern;
    w.forced=control.water.mode!=Pattern::Auto;
    let kind=w.preview.unwrap_or_else(|| {
        if control.water.mode == Pattern::Auto && session.0.tick() < w.clear_grace_until {
            return Kind::Clear;
        }
        if local {
            let climate=biome::climate(p.x,p.y);
            return front.kind(p,climate,control.zone().unwrap_or_else(||climate.zone()));
        }
        let s=planet::site(g.x,g.y);
        let mode=if control.water.desert && control.water.mode==Pattern::Auto {Pattern::Drought}else{control.water.mode};
        hydro::world::sky(g.x,g.y,s,front.tick,mode)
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
    w.advance(kind, dt, clock.light, reset || (changed && dt == 0.));
}

fn surfaces(w: Res<Weather>, mut materials: ResMut<Assets<breeze::Foliage>>) {
    // Quantize slowly changing surface properties to limit bind group churn.
    let levels=w.surface_conditions();
    if materials.iter().any(|(_, m)| m.extension.weather != levels || m.extension.storm!=w.storm) {
        for (_, m) in materials.iter_mut() {
            m.extension.weather = levels;
            m.extension.storm=w.storm;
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
