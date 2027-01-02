//! Running as fast as one can: Shift held while walking.
//!
//! A run gathers speed and loses it again, and it costs wind. Whoever has
//! none left walks until some of it is back. Someone hurt, or with somebody
//! or something in their hands, cannot run.
use super::*;

/// How many times as fast as a walk: a little over five metres a second.
const FAST: f32 = 2.6;
/// Seconds a fresh runner lasts, and seconds until all of the wind is back,
/// walking and standing.
const LASTS: f32 = 14.;
const RESTS: [f32; 2] = [12., 7.];
/// Who ran out of wind needs this much of it to run again.
const ENOUGH: f32 = 0.30;
/// The least share of the usual pace somebody has to be able to go at.
const FIT: f64 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wind {
    /// The keys ask for a run.
    pub asked: bool,
    /// The wind that is left, 0 to 1.
    pub left: f32,
    /// Airway irritation of the current runner, mirrored from their body.
    pub ash: f32,
    pub lava: bool,
    pub cold: chronicles_mind::body::Cold,
    pub hypothermia: f32,
    pub warming: bool,
    pub froze: bool,
    pub fracture: bool,
    pub notice: Option<(&'static str, f32)>,
    pub thick: bool,
    pub fire: bool,
    spent: bool,
    /// How many times as fast as a walk they go by now.
    pace: f32,
}

impl Default for Wind {
    fn default() -> Self {
        Self {
            asked: false,
            left: 1.,
            ash: 0.,
            lava: false,
            cold: default(),
            hypothermia: 0.,
            warming: false,
            froze: false,
            fracture: false,
            notice: None,
            thick: false,
            fire: false,
            spent: false,
            pace: 1.,
        }
    }
}

impl Wind {
    /// Breathing uses the existing sprint and rest times. Fresh air relieves
    /// the irritation gradually even when the person stops moving.
    pub fn breathe(burden: f32, air: f32, dt: f32) -> f32 {
        burden + (air - burden).clamp(-dt / RESTS[1], dt / LASTS)
    }

    pub fn warning(&self) -> Option<&'static str> {
        if self.froze {
            Some("Meninggal karena hipotermia")
        } else if self.cold.collapsed {
            Some(if self.warming {
                "Pingsan. Tubuh mulai menghangat"
            } else {
                "Pingsan karena hipotermia"
            })
        } else if self.lava {
            Some("Terbakar! Segera keluar dari aliran lava")
        } else if self.ash >= ENOUGH {
            Some("Sesak terkena abu vulkanik · Cari udara bersih")
        } else if let Some((notice, _)) = self.notice {
            Some(notice)
        } else if self.fracture && self.asked {
            Some("Tulang kaki masih patah. Kamu belum bisa berlari.")
        } else if self.hypothermia > 0. {
            Some(if self.cold.air == 0. || self.warming {
                "Hipotermia. Tubuh mulai menghangat"
            } else {
                "Hipotermia. Ctrl+8 api unggun   Ctrl+9 jubah"
            })
        } else if self.cold.load >= ENOUGH && self.cold.air > 0. {
            Some(if self.warming {
                "Tubuh mulai menghangat"
            } else {
                "Kedinginan. Ctrl+8 api unggun   Ctrl+9 jubah"
            })
        } else {
            None
        }
    }
    /// Out of wind, until enough of it is back.
    pub fn spent(&self) -> bool {
        self.spent
    }

    /// Goes on by `dt` seconds for somebody who `moves` or stands and whose
    /// usual pace is `able` of that of others. How many times as fast they go.
    pub fn step(&mut self, moves: bool, able: f64, dt: f32) -> f64 {
        if self.left >= ENOUGH {
            self.spent = false;
        }
        let runs = self.asked
            && moves
            && !self.spent
            && able >= FIT
            && self.ash < 1. - ENOUGH
            && !self.fracture
            && self.hypothermia == 0.;
        self.left += if runs {
            -dt / LASTS * (1. + self.ash + self.cold.load)
        } else {
            dt / RESTS[usize::from(!moves)] * (1. - self.ash)
        };
        self.left = self.left.clamp(0., 1. - self.ash);
        if self.left <= 0. {
            self.spent = true;
        }
        if moves && able >= FIT {
            let (goal, rate) = if runs { (FAST, 2.6) } else { (1., 5.) };
            self.pace += (goal - self.pace).clamp(-rate * dt, rate * dt);
        } else {
            self.pace = 1.;
        }
        f64::from(self.pace)
    }
}

/// Whether the player asks for a run. On the way over the map by PageUp, and
/// at work on the ground, Shift means something else.
pub(super) fn asks(keys: &ButtonInput<KeyCode>, control: &direct::Control) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
        && control.fast == 0
        && control.aim.is_none()
        && !control.lies
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 60.;

    fn run(w: &mut Wind, moves: bool, able: f64, seconds: f32) -> f64 {
        let mut pace = 1.;
        for _ in 0..(seconds / DT) as usize {
            pace = w.step(moves, able, DT);
        }
        pace
    }

    #[test]
    fn cold_costs_stamina_and_hypothermia_stops_a_run_until_recovery() {
        let mut warm = Wind {
            asked: true,
            ..default()
        };
        let mut chilly = Wind {
            asked: true,
            ..default()
        };
        chilly.cold.advance(1., 1., ENOUGH);
        run(&mut warm, true, 1., 1.);
        run(&mut chilly, true, 1., 1.);
        assert!(chilly.left < warm.left && chilly.warning().is_some());
        chilly.hypothermia = 1.;
        assert_eq!(run(&mut chilly, true, 1., 1.), 1.);
        chilly.cold.advance(0., 0., 1.);
        chilly.hypothermia = 0.;
        assert!(chilly.warning().is_none());
        assert!(run(&mut chilly, true, 1., 1.) > 1.);
    }

    #[test]
    fn ash_limits_a_run_and_clear_air_restores_breath() {
        let mut wind = Wind {
            asked: true,
            ..default()
        };
        for _ in 0..28 {
            wind.ash = Wind::breathe(wind.ash, 1., 0.5);
            wind.step(true, 1., 0.5);
        }
        assert!(wind.left < 0.001 && wind.warning().is_some());
        assert_eq!(wind.step(true, 1., 0.5), 1.);
        for _ in 0..32 {
            wind.ash = Wind::breathe(wind.ash, 0., 0.5);
            wind.step(false, 1., 0.5);
        }
        assert_eq!(wind.ash, 0.);
        assert_eq!(wind.left, 1.);
        assert!(wind.warning().is_none());
    }

    #[test]
    fn a_run_gathers_speed_costs_wind_and_ends_in_a_walk() {
        let mut w = Wind {
            asked: true,
            ..default()
        };
        assert!(w.step(true, 1., DT) < 1.1);
        assert!((run(&mut w, true, 1., 2.) - f64::from(FAST)).abs() < 1e-3);
        assert_eq!(run(&mut w, true, 1., 13.), 1.);
        assert!(w.spent());
        // The key alone does not help before there is some wind again.
        assert_eq!(run(&mut w, true, 1., 1.), 1.);
        assert!(run(&mut w, true, 1., 4.) > 2.);
        w.asked = false;
        assert_eq!(run(&mut w, true, 1., 1.), 1.);
        run(&mut w, false, 1., 8.);
        assert_eq!(w.left, 1.);
    }

    #[test]
    fn even_a_mending_fracture_prevents_sprinting_until_it_closes() {
        let mut w = Wind {
            asked: true,
            fracture: true,
            ..default()
        };
        assert_eq!(w.step(true, 1., 1.), 1.);
        assert_eq!(w.left, 1.);
        assert!(w.warning().unwrap().contains("patah"));
        w.fracture = false;
        assert!(w.step(true, 1., 1.) > 1.);
    }

    #[test]
    fn who_is_laden_or_hurt_does_not_run() {
        let mut w = Wind {
            asked: true,
            ..default()
        };
        assert_eq!(run(&mut w, true, 0.5, 3.), 1.);
        assert_eq!(w.left, 1.);
    }

    #[test]
    fn a_log_or_a_load_keeps_the_player_at_a_walk() {
        let far = |drags, laden| {
            let mut engine = preview_engine(false);
            let player = direct::initialize(&mut engine);
            let mut c = direct::Control {
                drags,
                laden,
                ..default()
            };
            (c.heading, c.direction) = (Some(Vec2::Y), GroundPoint { x: 0, z: 1 });
            c.wind.asked = true;
            let id = direct::actor(player.index);
            let at = |e: &SimulationEngine| e.world().spatial_state(&id).unwrap().position().z;
            let from = at(&engine);
            for _ in 0..60 {
                c.walk(player.index, &mut engine, DT);
            }
            assert_eq!(c.wind.left < 1., !drags && !laden);
            at(&engine) - from
        };
        let (free, log, load) = (far(false, false), far(true, false), far(false, true));
        assert!(log < load && load < free, "{log} {load} {free}");
    }

    #[test]
    fn a_player_covers_more_ground_in_a_run() {
        let far = |asked| {
            let mut engine = preview_engine(false);
            let player = direct::initialize(&mut engine);
            let mut c = direct::Control::default();
            (c.heading, c.direction) = (Some(Vec2::Y), GroundPoint { x: 0, z: 1 });
            c.wind.asked = asked;
            let at = |e: &SimulationEngine| {
                let id = direct::actor(player.index);
                e.world().spatial_state(&id).unwrap().position().z
            };
            let from = at(&engine);
            for _ in 0..60 {
                c.walk(player.index, &mut engine, DT);
            }
            at(&engine) - from
        };
        let (walks, runs) = (far(false), far(true));
        assert!(runs > walks * 3 / 2, "{walks} {runs}");
    }
}
