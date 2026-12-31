//! Summit-scale relief in metres, sampled before the drainage network.
//! A vent owns a circular footprint within its cell. The skirt vanishes
//! before the edge, so there is no neighbour search or date-line seam.
use super::*;
use crate::terrain::land;

pub(super) const CELL: i32 = 8192;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Form {
    Strato,
    Shield,
    Caldera,
    Horn,
}

#[derive(Clone, Copy)]
pub(crate) struct Summit {
    pub center: IVec2,
    pub form: Form,
    pub radius: f32,
    pub height: f32,
    pub flow: Vec2,
    pub(super) phase: f32,
}
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Surface {
    pub lift: f32,
    pub basalt: f32,
    pub ice: f32,
    /// Potential footprint of valley ice, including the ablation zone.
    pub basin: f32,
    pub fracture: f32,
    pub trail: f32,
    pub grading: f32,
    pub ash: f32,
    pub lava: f32,
    /// Burnt vegetation on the verge, distinct from naturally bare basalt.
    pub scorch: f32,
    pub melt: f32,
    pub snow_bias: f32,
    /// Settled snow in metres on the walkable watershed mesh.
    pub powder: f32,
}
impl Surface {
    pub fn growth(self) -> f32 {
        (1. - self.ice)
            * (1. - self.basalt)
            * (1. - smooth(self.trail / 0.5))
            * (1. - smooth(self.ash / 0.72))
            * (1. - self.lava)
    }
}
type Entry = Option<(u64, IVec2, Option<Summit>)>;
thread_local! {
    static PEAKS:std::cell::RefCell<[Entry;32]>=const{std::cell::RefCell::new([None;32])};
}

impl Summit {
    /// Resolve a debug viewpoint against the normal generator. Only the
    /// initial location changes. The requested formation is never forced.
    pub fn preview() -> Option<IVec2> {
        use Form::*;
        let mode = super::preview();
        if mode.range {
            return range::locate();
        }
        if mode.trail {
            return Self::locate(Horn, false)
                .and_then(Self::at)
                .and_then(Self::trailhead);
        }
        if mode.thaw {
            return Self::locate(Horn, true);
        }
        if mode.snow || mode.scree || mode.foothill {
            let p = Self::find(Horn, false, true)?;
            let belt = if mode.foothill {
                snow::Belt::Foot
            } else if mode.scree {
                snow::Belt::Scree
            } else {
                snow::Belt::Snow
            };
            return snow::viewpoint(p, belt);
        }
        let (form, ice) = std::env::args()
            .find_map(|arg| match arg.as_str() {
                "--strato-004" => Some((Strato, false)),
                "--shield-004" => Some((Shield, false)),
                "--caldera-004" => Some((Caldera, false)),
                "--glacier-004" => Some((Horn, true)),
                "--peak-004" => Some((Horn, false)),
                _ => None,
            })
            .or_else(|| mode.erupt.then_some((Strato, false)))?;
        let place = Self::locate(form, ice)?;
        if mode.erupt && form != Horn {
            let v = Self::at(place)?;
            activity::preview_vent(v);
            if mode.ash {
                let axis = activity::air(v).normalize_or(v.flow);
                for distance in (450..=1500).step_by(25) {
                    let g = v.center + (axis * distance as f32).round().as_ivec2();
                    if let Some(h) = activity::Hazard::at(g, 0)
                        && h.ash(g) > 0.5
                        && h.heat(g) == 0.
                        && planet::site(g.x, g.y).bed > 0.
                    {
                        return Some(g);
                    }
                }
            }
            if mode.lava
                && let Some((bank, _)) = activity::overlook(v)
            {
                return Some(bank);
            }
        }
        Some(place)
    }

    pub(super) fn locate(form: Form, ice: bool) -> Option<IVec2> {
        Self::find(form, ice, false)
    }
    fn find(form: Form, ice: bool, snow: bool) -> Option<IVec2> {
        // Prefer local mountains. Also sample mid/high latitudes for
        // glacial valleys outside a warm starting province.
        let inland = -Vec2::from(planet::continents::current(land()).coast);
        let mut fallback = None;
        for i in 0..1536 {
            let p = if i < 160 && !ice && !snow {
                (inland * ((i / 11 + 1) * CELL) as f32
                    + inland.perp() * ((i % 11 - 5) * CELL) as f32)
                    .as_ivec2()
            } else {
                let x = ((land().hash(i, 0, 9914) - 0.5) * planet::WIDTH as f32) as i32;
                let lat = if snow {
                    29. + 25. * land().hash(i, 0, 9915)
                } else if ice {
                    43. + 20. * land().hash(i, 0, 9915)
                } else {
                    42. * land().hash(i, 0, 9915)
                };
                IVec2::new(
                    x,
                    planet::parallel_of(land(), if i % 2 == 0 { lat } else { -lat }),
                )
            };
            let Some(peak) = Self::at(p) else {
                continue;
            };
            if peak.form != form {
                continue;
            }
            let d = if ice {
                0.55
            } else if snow {
                -0.19
            } else {
                0.66
            };
            let axis = peak.flow * d + peak.flow.perp() * (0.041 * (d * 9. + peak.phase).sin());
            let place = peak.center + (axis * peak.radius).round().as_ivec2();
            let site = planet::site(place.x, place.y);
            if (ice && site.summit.ice < 0.62) || (snow && site.snow() < 0.65) {
                continue;
            }
            let s = crate::hydro::world::Epoch::default().at(place.x, place.y);
            if s.channel
                || s.site.water > 0.
                || s.site.ocean
                || s.site.summit.lift < 20.
                || (snow && (s.site.snow() < 0.65 || s.site.summit.ice > 0.1))
                || (!ice && !snow && s.site.snow() > 0.1)
            {
                continue;
            }
            if let Some(v) = crate::cave::at(place)
                && v.mouth_clear(crate::GroundPoint {
                    x: place.x * 10,
                    z: place.y * 10,
                })
            {
                continue;
            }
            fallback.get_or_insert(place);
            // Compare the very same tongue in winter and summer. Avoid
            // choosing a permanently frozen plateau for the thaw survey.
            if ice {
                let mut summer = site;
                ice::update(&mut summer, place, peak, ice::summer(place.y));
                if summer.summit.melt < 0.28 || summer.summit.ice > site.summit.ice - 0.16 {
                    continue;
                }
            }
            if snow {
                let foot = peak.center + (peak.flow * peak.radius * 0.84).as_ivec2();
                let valley = planet::site(foot.x, foot.y);
                if valley.climate.temp < 5. || valley.climate.moisture < 0.34 || valley.ocean {
                    continue;
                }
            }
            return Some(place);
        }
        fallback
    }

    fn new(cell: IVec2) -> Option<Self> {
        use Form::*;
        let random = |salt| land().hash(cell.x, cell.y, salt);
        let center = cell * CELL
            + IVec2::new(
                3400 + (1392. * random(9941)) as i32,
                3400 + (1392. * random(9942)) as i32,
            );
        if center.y.abs() > planet::POLE / 10 - CELL {
            return None;
        }
        let region = planet::continents::current(land()).sample(center.x, center.y);
        if region.bed < 86. {
            return None;
        }
        let arc = region.islands.clamp(0., 1.);
        let belt = region.fold.clamp(0., 1.);
        // Thickened crust favours sharpened peaks. Arc vents favour
        // composite volcanoes. Intraplate vents usually spread farther.
        let activity = 0.11 + 0.65 * arc + 0.47 * belt;
        let roll = random(9943);
        let form = if roll < activity {
            let eruption = random(9944);
            if eruption < 0.17 {
                Caldera
            } else if eruption < 0.46 + 0.47 * arc + 0.15 * belt {
                Strato
            } else {
                Shield
            }
        } else if random(9945) < 0.16 + 0.65 * belt || region.bed > 1100. {
            Horn
        } else {
            return None;
        };
        let (radius, height) = match form {
            Strato => (2280., 1580.),
            Shield => (3150., 610.),
            Caldera => (2450., 1180.),
            Horn => (1960., 2060.),
        };
        Some(Self {
            center,
            form,
            radius: radius * (0.83 + 0.17 * random(9946)),
            height: height * (0.77 + 0.36 * random(9947)),
            flow: Vec2::from_angle(std::f32::consts::TAU * random(9948)),
            phase: random(9949) * std::f32::consts::TAU,
        })
    }

    pub fn at(g: IVec2) -> Option<Self> {
        let cell = IVec2::new(planet::wrap(g.x).div_euclid(CELL), g.y.div_euclid(CELL));
        PEAKS.with_borrow_mut(|peaks| {
            let slot = &mut peaks[(cell.x + cell.y * 11).rem_euclid(32) as usize];
            if let Some((s, k, peak)) = *slot
                && s == land().0
                && k == cell
            {
                return peak;
            }
            let peak = Self::new(cell);
            *slot = Some((land().0, cell, peak));
            peak
        })
    }

    fn profile(self, r: f32) -> f32 {
        let flank = (1. - r).max(0.);
        match self.form {
            Form::Strato => flank.powf(1.37) - 0.23 * (1. - smooth(r / 0.092)),
            Form::Shield => (1. - smooth(r)) * 0.94 - 0.065 * (1. - smooth(r / 0.073)),
            Form::Caldera => {
                0.86 * (1. - smooth((r - 0.24) / 0.76)) - 0.49 * (1. - smooth((r - 0.12) / 0.15))
            }
            Form::Horn => flank.powf(1.64),
        }
    }
    pub fn sample(self, g: IVec2, bed: f32, climate: crate::biome::Climate) -> Surface {
        let q = (g - self.center).as_vec2() / self.radius;
        let r = q.length();
        // The foothills of a folded range extend along the regional
        // strike. Even the largest apron fits within its 8 km cell.
        let folded = self.form == Form::Horn;
        let rim = if folded { 1.62 } else { 1. };
        if r >= rim || bed <= 24. {
            return Surface::default();
        }
        let along = q.dot(self.flow);
        let across = self.flow.perp_dot(q);
        let angle = across.atan2(along);
        let spine = (5. * angle + self.phase + 0.9 * r).sin();
        let ribs = (13. * angle - 1.7 * r + self.phase).cos();
        let flutes = (0.62 * spine + 0.38 * ribs) * r * (1. - r);
        let strength = match self.form {
            Form::Horn => 0.16,
            Form::Shield => 0.046,
            _ => 0.14,
        };
        let radial = (r + strength * flutes).clamp(0., 1.);
        let mut profile = self.profile(radial);
        let mut apron = 0.;
        if folded {
            // A tilted spine with uneven subsidiary summits and saddles.
            // Warp the ridge in world metres to break up radial symmetry.
            let fold = planet::field(g.x + g.y, g.y, 82_711, 9953) - 0.5;
            let seam = planet::field(g.x - g.y, g.y, 194_137, 9954) - 0.5;
            let u = along + fold * 0.16 + seam * 0.065;
            let shoulder = |x: f32, z: f32, height: f32| {
                (height - Vec2::new((u - x) * 1.29, (across - z) * 0.98).length()).max(0.)
            };
            let crest = shoulder(-0.14, 0.32, 0.76).max(shoulder(0.08, -0.44, 0.56));
            let buttress = shoulder(0.39, 0.40, 0.43).max(shoulder(-0.32, -0.54, 0.34));
            let erosion = (0.26 * fold + 0.115 * seam) * smooth(r / 0.09);
            profile = (profile.max(crest).max(buttress) + erosion * (1. - r)).max(0.);
            // Low parallel ridges, broken by transverse ravines. Their
            // irregular ends run out into the surrounding woodland.
            let wave = (u * 12. + across * 3.6 + fold * 3. + self.phase)
                .cos()
                .abs();
            let run =
                (Vec2::new(u * 1.22, across * 0.87).length() + 0.19 * fold + 0.075 * seam).max(0.);
            let tail = smooth((rim - r) / 0.42) * smooth((1.49 - run) / 0.88);
            apron = tail
                * smooth((r - 0.32) / 0.43)
                * (0.048 + 0.077 * (1. - wave).powi(2) + 0.059 * fold + 0.031 * seam);
        }
        // Eroded lower skirt. Interlocking subsidiary ridges and hollows
        // fan out beneath the cone instead of ending in a circular mound.
        let foot = smooth((r - 0.28) / 0.38) * smooth((1. - r) / 0.26);
        let rough = planet::field(g.x - g.y, g.y, 106_759, 9966);
        let spur = planet::field(g.x + g.y, g.y, 52_367, 9967);
        let ribs = (0.5 + 0.5 * (angle * 9. + 3. * spur + 2. * r + self.phase).cos()).powi(2);
        let fans = foot * (0.061 * ribs + 0.048 * (spur - 0.42) + 0.031 * (rough - 0.42));
        let mut lift = self.height
            * ((profile + fans).max(0.) * smooth((1. - r) / 0.16) + apron)
            * smooth((bed - 24.) / 150.);
        // The accumulation zone feeds one curving valley. A lower terminus
        // can survive a little above freezing while connected to the cirque.
        let summit_temp = climate.temp - 0.0058 * self.height;
        let snow = smooth((climate.moisture - 0.18) / 0.38) * smooth((-summit_temp - 1.) / 6.);
        let mut ice = 0.;
        let mut fracture = 0.;
        let mut capacity = 0.;
        if snow > 0. && along > 0.07 && along < 0.88 {
            let width = 0.036 + 0.052 * smooth((0.7 - along) / 0.5);
            let axis = across - 0.041 * (along * 9. + self.phase).sin();
            let basin = 1. - smooth((axis.abs() / width - 0.36) / 0.8);
            let tongue = smooth((along - 0.07) / 0.14) * (1. - smooth((along - 0.49) / 0.39));
            if basin > 0. {
                // The cirque cuts across the radial spurs. A broad U-shaped
                // trough carries ice downslope instead of up each rock rib.
                let cut = self.height
                    * self.profile((along + 0.085).min(1.))
                    * smooth((bed - 24.) / 150.);
                let erosion = (lift - cut).clamp(0., self.radius * 0.042);
                lift -= erosion * basin * snow * tongue;
                let temp = climate.temp - 0.0058 * lift;
                capacity = basin * tongue * snow;
                ice = capacity * (1. - smooth((temp - 0.2) / 3.7));
                fracture = ice::cracks(self, g, 0., ice);
                lift = (lift - ice * (27. + ice::CUT * fracture) + 13. * ice * basin).max(0.);
            }
        }
        Surface {
            lift,
            basin: capacity,
            ice,
            fracture,
            snow_bias: (rough - 0.5) * 2.7 + (spur - 0.5) * 1.8,
            basalt: if self.form == Form::Horn {
                0.
            } else {
                smooth((lift - 14.) / 180.) * (1. - smooth((r - 0.22) / 0.49))
            },
            ..default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_seed_can_visit_each_generated_landform() {
        crate::terrain::elsewhere(Some(4217));
        let winter = Summit::find(Form::Horn, false, true).expect("snow peak");
        assert!(planet::site(winter.x, winter.y).snow() > 0.6);
        let shelf = snow::viewpoint(winter, snow::Belt::Snow).expect("walkable snow");
        let foot = crate::GroundPoint {
            x: shelf.x * 10,
            z: shelf.y * 10,
        };
        let c = crate::direct::Control {
            origin: planet::origin(foot),
            ..default()
        };
        let here = c.local(foot);
        let top = c.surface(shelf).site;
        assert!(top.climate.temp <= 0. && top.summit.powder > 0.);
        assert!(super::super::snow::underfoot(&c, shelf) > 0.);
        assert_eq!(c.own_ground(here.x, here.y), top.bed);
        let talus = snow::viewpoint(winter, snow::Belt::Scree).expect("scree slope");
        assert_eq!(
            Summit::at(talus).unwrap().center,
            Summit::at(shelf).unwrap().center
        );
        let lower = c.surface(talus).site;
        assert!(lower.bed < top.bed && super::super::habitat(&c, talus, lower).scree > 0.3);
        let foot = snow::viewpoint(winter, snow::Belt::Foot).expect("vegetated foothill");
        let valley = c.surface(foot).site;
        assert!(valley.bed < lower.bed && super::super::habitat(&c, foot, valley).grass > 0.3);
        for (form, ice) in [
            (Form::Strato, false),
            (Form::Shield, false),
            (Form::Caldera, false),
            (Form::Horn, false),
            (Form::Horn, true),
        ] {
            let p =
                Summit::locate(form, ice).unwrap_or_else(|| panic!("missing {form:?} ice={ice}"));
            assert_eq!(Summit::at(p).unwrap().form, form);
            assert!(!planet::site(p.x, p.y).ocean);
            if ice {
                assert!(planet::site(p.x, p.y).summit.ice > 0.6);
                let time = crate::hydro::world::Epoch::default();
                for x in (-64..=64).step_by(4) {
                    for z in (-64..=64).step_by(4) {
                        let q = p + IVec2::new(x, z);
                        let cap = planet::site(q.x, q.y).summit.ice;
                        if cap >= 0.2 {
                            let s = time.at(q.x, q.y);
                            assert!(!s.channel && !s.flood && s.site.water == 0.);
                            assert!(!s.site.exposed_soil());
                            assert_eq!(s.site.summit.ice, cap);
                        }
                    }
                }
            } else if form == Form::Strato {
                let v = Summit::at(p).unwrap();
                let wind = crate::climate::circulation(planet::latitude(v.center.y));
                let flank = (wind.normalize() * v.radius * 0.46).round().as_ivec2();
                let moist = wind::Barrier::at(v.center - flank);
                let dry = wind::Barrier::at(v.center + flank);
                assert!(
                    moist.lift > dry.lift && dry.lee > moist.lee,
                    "{moist:?} vs {dry:?}"
                );
                assert_eq!(
                    wind::Barrier::at(v.center + flank + IVec2::X * planet::WIDTH).lee,
                    dry.lee
                );
            }
        }
        crate::terrain::elsewhere(None);
    }
    #[test]
    fn summit_shapes_and_ice_follow_their_geography() {
        use Form::*;
        let peak = |form| Summit {
            center: IVec2::ZERO,
            form,
            radius: 2000.,
            height: 1800.,
            flow: Vec2::X,
            phase: 0.,
        };
        assert!(peak(Strato).profile(0.09) > peak(Strato).profile(0.));
        assert!(peak(Caldera).profile(0.27) > peak(Caldera).profile(0.));
        assert!(peak(Shield).profile(0.5) > peak(Strato).profile(0.5));
        assert!(peak(Horn).profile(0.) > peak(Horn).profile(0.09));
        let cold = crate::biome::Climate {
            temp: -5.,
            moisture: 0.91,
            elevation: 10.,
        };
        let warm = crate::biome::Climate { temp: 24., ..cold };
        for form in [Strato, Shield, Caldera, Horn] {
            let v = peak(form);
            let p = IVec2::new(700, 0);
            assert!(v.sample(p, 1200., cold).ice > 0.75);
            assert_eq!(v.sample(p, 1200., warm).ice, 0.);
            assert_eq!(
                v.sample(
                    p,
                    1200.,
                    crate::biome::Climate {
                        moisture: 0.04,
                        ..cold
                    }
                )
                .ice,
                0.
            );
            assert_eq!(v.sample(-p, 1200., cold).ice, 0.);
            assert_eq!(v.sample(IVec2::new(3240, 0), 1200., cold).lift, 0.);
            if form == Horn {
                assert!(v.sample(IVec2::new(0, 2100), 1200., cold).lift > 0.);
            } else {
                assert_eq!(v.sample(IVec2::new(2000, 0), 1200., cold).lift, 0.);
            }
        }
    }
}
