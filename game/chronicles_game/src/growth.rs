//! Bodies change while their owners live: they grow fat or thin, and old.
//!
//! Sculpting somebody anew takes longer than a frame has. It is done beside
//! the game while the old body still walks about, and the new one takes its
//! place in a single frame.
use super::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

/// One piece of a figure, with what moves by itself on it.
pub(super) struct Piece {
    mesh: Option<Mesh>,
    hair: Option<hair_motion::Hair>,
    wool: Option<Wool>,
}

impl Piece {
    pub fn new(part: Part, p: Profile, mut paint: Paint) -> Self {
        let hair = matches!(part, Part::Locks).then(|| hair_motion::Hair::bind(&mut paint, p));
        let wool = (wear::skirted(p) && matches!(part, Part::Waist)).then(|| Wool::sew(p, &paint));
        Self {
            mesh: Some(paint.finish()),
            hair,
            wool,
        }
    }

    /// The mesh, which can be had once.
    pub fn mesh(&mut self) -> Mesh {
        self.mesh.take().expect("asked for once")
    }

    /// Puts on `entity` whatever goes with the mesh.
    pub fn fit(self, part: Part, p: Profile, entity: &mut EntityCommands) {
        match part {
            Part::Eyes => entity.insert((Lids(0), Built::default())),
            Part::Mouth | Part::Face => entity.insert(Built::default()),
            Part::Hair => entity.insert(hair_motion::Fastened(hair_motion::usual(p))),
            Part::Locks | Part::Wear | Part::Waist => entity,
        };
        if let Some(wool) = self.wool {
            entity.insert(wool);
        } else {
            // Trousers have taken the place of a skirt.
            entity.remove::<Wool>();
        }
        if let Some(hair) = self.hair {
            entity.insert(hair);
        }
    }
}

/// The weight and the years of resident `i` as they are drawn now, or the
/// same as before if nobody would see the difference.
pub(super) fn lived(folk: Option<&folk::Folk>, i: usize, shown: (i8, u8)) -> (i8, u8) {
    let Some(c) = folk.map(|f| f.condition(i)) else {
        return shown;
    };
    if c.years < 18. {
        // Children are seen to grow, and neither fat nor wasted.
        return (0, (c.years.max(0.) as u8).min(17));
    }
    let weight = (100. * c.weight).clamp(-100., 100.);
    let near = (weight - f32::from(shown.0)).abs() < 3.;
    (
        if near { shown.0 } else { weight.round() as i8 },
        // Up to thirty everybody looks grown up and no more.
        (c.years as u8).clamp(profile::PLAIN.1, 100),
    )
}

/// What somebody will look like, ready to be put on.
struct Grown {
    from: Profile,
    to: Profile,
    /// Their joints and where hands lie on them, if the body is another one.
    fit: Option<(
        chronicles_motion::rig::Skeleton,
        chronicles_motion::marks::Marks,
    )>,
    pieces: Vec<(Part, Piece)>,
}

fn grown(from: Profile, to: Profile) -> Grown {
    let mut skin = Part::Face
        .affected(from, to)
        .then(|| Part::Face.geometry(to));
    let fit = skin.as_ref().map(|skin| body_motion::fitted(to, skin));
    let mut worn = None;
    if let Some(skin) = skin.as_mut() {
        if Part::Wear.affected(from, to) {
            worn = Some(clothe(skin, to));
        } else {
            wear::hide(skin, to);
        }
    }
    let pieces = PARTS
        .into_iter()
        .filter(|part| part.affected(from, to))
        .map(|part| {
            let own = match part {
                Part::Face => skin.take(),
                Part::Wear => worn.take(),
                _ => None,
            };
            let paint = own.unwrap_or_else(|| part.geometry(to));
            (part, Piece::new(part, to, paint))
        })
        .collect();
    Grown {
        from,
        to,
        fit,
        pieces,
    }
}

/// The bodies that are being made, for each resident.
#[derive(Default)]
pub(crate) struct Making(Vec<Option<Task<Grown>>>);

/// Lets everybody look the way they live.
pub(crate) fn grow(
    mut commands: Commands,
    folk: Option<Res<folk::Folk>>,
    mut making: Local<Making>,
    mut cast: ResMut<Cast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(Entity, &ResidentVisual, &mut Pose)>,
    pieces: Query<(Entity, &ChildOf, &Part, &Mesh3d)>,
) {
    let Some(folk) = folk.as_deref() else { return };
    let count = roster::len();
    if making.0.len() < count {
        making.0.resize_with(count, || None);
    }
    let mut active_tasks = making.0.iter().filter(|t| t.is_some()).count();
    for (root, resident, mut pose) in &mut roots {
        let Some(i) = roster::index_of(&resident.0) else {
            continue;
        };
        if i >= making.0.len() {
            continue;
        }
        let from = pose.profile;
        let made = match &mut making.0[i] {
            Some(task) => {
                let Some(made) = block_on(poll_once(task)) else {
                    continue;
                };
                making.0[i] = None;
                active_tasks = active_tasks.saturating_sub(1);
                made
            }
            None if pose.study => continue,
            None => {
                let to = from.lived(lived(Some(folk), i, (from.weight, from.years)));
                if to.years != from.years && (from.young() || to.young()) {
                    // Another height and other proportions: made from the start.
                    cast.invalidate();
                    continue;
                }
                if to == from {
                    continue;
                }
                match AsyncComputeTaskPool::try_get().filter(|_| !cfg!(test)) {
                    Some(pool) => {
                        if active_tasks >= 2 {
                            continue;
                        }
                        making.0[i] = Some(pool.spawn(async move { grown(from, to) }));
                        active_tasks += 1;
                        continue;
                    }
                    None => grown(from, to),
                }
            }
        };
        // Edited in the meantime: begin again.
        if made.from != from || pose.study {
            continue;
        }
        if let Some(fit) = made.fit {
            pose.body.fit(fit);
            pose.tears.forget_way();
        }
        pose.profile = made.to;
        cast.profiles.insert(resident.0.clone(), made.to);
        for (part, mut piece) in made.pieces {
            let same = |kind: &Part| std::mem::discriminant(kind) == std::mem::discriminant(&part);
            let old = pieces
                .iter()
                .find(|(_, parent, kind, _)| parent.parent() == root && same(kind));
            let Some((entity, _, _, handle)) = old else {
                continue;
            };
            meshes.insert(handle.0.id(), piece.mesh());
            piece.fit(part, made.to, &mut commands.entity(entity));
        }
    }
}

#[cfg(test)]
#[path = "growth/tests.rs"]
mod tests;
