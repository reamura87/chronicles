//! Draw a purchased road from its recorded bends. Use a terrain estimate for legacy maps.
//! No wayfinding command, terrain reveal or pathfinding on the update loop.
use super::*;
use planet::continents::Globe;

pub(super) fn project(to: Point, p: IVec2) -> (f32, f32) {
    let half = IVec2::from_array(to) / 2;
    let span = (to[0].abs().max(to[1].abs() * 2) as f32 * 1.6).max(1.);
    (
        0.5 + planet::wrap(p.x - half.x) as f32 / span,
        0.5 + (p.y - half.y) as f32 * 2. / span,
    )
}

pub(super) fn caption(notes: &Notes, roster: &roster::Roster, to: Point, at: IVec2) -> String {
    let seller = notes
        .routes()
        .find(|&(_, p)| p == to)
        .and_then(|(id, _)| roster.entries.iter().find(|e| &e.id == id))
        .map_or("", |npc| npc.name.as_str());
    let name = super::caravan::name(roster.world_seed, to, chronicles_mind::lang::Lang::Id);
    let origin = if notes
        .bought
        .values()
        .any(|s| s.tracks.iter().any(|p| metres(p.market).to_array() == to))
    {
        "Jejak perjalanan"
    } else {
        "Perkiraan lama"
    };
    let delta = IVec2::new(planet::wrap(to[0] - at.x), to[1] - at.y).as_vec2();
    format!(
        "{name}    |    {:.1} km ke {} dari Anda (garis lurus)    |    {origin} dari {seller}",
        delta.length() / 1000.,
        terrain::Geo::compass_id(delta)
    )
}

// A narrow strip of samples fits inside the chart. Each column is one step
// closer to the destination. Minimize sea crossings, then elevation gain,
// then detour. Water is shown explicitly wherever it cannot be avoided.
const STEPS: usize = 32;
const MID: usize = STEPS / 8;
const LANES: usize = MID * 2 + 1;

#[derive(Clone, Copy, Default)]
struct Sample {
    at: IVec2,
    bed: i32,
    via: usize,
    cost: (usize, i64, usize),
}

fn trace(globe: Globe, to: Point) -> [Sample; STEPS + 1] {
    let delta = IVec2::from_array(to).as_vec2() / STEPS as f32;
    let mut grid = [[Sample::default(); LANES]; STEPS + 1];
    let limit = |i: usize| i.min(STEPS - i).min(MID);
    grid[0][MID].bed = globe.province(0, 0).bed.round() as i32;
    for i in 1..=STEPS {
        for j in MID - limit(i)..=MID + limit(i) {
            let p = (delta * i as f32 + delta.perp() * (j as f32 - MID as f32))
                .round()
                .as_ivec2();
            let at = IVec2::new(
                planet::wrap(p.x),
                p.y.clamp(-planet::POLE / 10, planet::POLE / 10),
            );
            let bed = globe.province(at.x, at.y).bed.floor() as i32;
            let left = (MID - limit(i - 1)).max(j.saturating_sub(1));
            let right = (MID + limit(i - 1)).min(j + 1);
            let (cost, via) = (left..=right)
                .map(|k| {
                    let prev = grid[i - 1][k];
                    let (water, climb, bends) = prev.cost;
                    let rise = (bed.max(0) - prev.bed.max(0)).max(0);
                    (
                        (
                            water + usize::from(bed < 0 || prev.bed < 0),
                            climb + i64::from(rise),
                            bends + k.abs_diff(j),
                        ),
                        k,
                    )
                })
                .min()
                .unwrap();
            grid[i][j] = Sample { at, bed, via, cost };
        }
    }
    let mut path = [Sample::default(); STEPS + 1];
    let mut j = MID;
    for i in (0..=STEPS).rev() {
        path[i] = grid[i][j];
        j = path[i].via;
    }
    path
}

pub(super) fn overland(globe: Globe, to: Point) -> Option<Vec<GroundPoint>> {
    let path = trace(globe, to);
    if path.iter().any(|p| p.bed < 0) {
        return None;
    }
    let mut road = Vec::with_capacity(STEPS);
    for pair in path.windows(2) {
        let a = pair[0].at;
        let b = pair[1].at;
        if (a.x - b.x).abs() > planet::WIDTH / 2 {
            return None;
        }
        for i in 1..4 {
            let p = a + (b - a) * i / 4;
            if globe.province(p.x, p.y).bed < 0. {
                return None;
            }
        }
        road.push(GroundPoint {
            x: b.x * 10,
            z: b.y * 10,
        });
    }
    Some(road)
}

pub(super) fn ink(
    rgba: &mut [u8],
    width: usize,
    to: Point,
    record: Option<&chronicles_sim::caravan::Passage>,
) {
    let pixel = |p| {
        let (x, y) = project(to, p);
        Vec2::new(x * width as f32, y * width as f32 / 2.)
    };
    let mut stamp = |at: Vec2, r: i32, rgb: [u8; 3]| {
        let IVec2 { x, y } = at.round().as_ivec2();
        for j in (y - r).max(0)..=(y + r).min(width as i32 / 2 - 1) {
            for i in (x - r).max(0)..=(x + r).min(width as i32 - 1) {
                if (j - y).abs() + (i - x).abs() <= r {
                    let k = (j as usize * width + i as usize) * 4;
                    rgba[k..k + 3].copy_from_slice(&rgb);
                }
            }
        }
    };
    let mut draw = |a, b, sea| {
        let start = pixel(a);
        let end = pixel(b);
        let colour = if sea { [94, 208, 241] } else { [248, 188, 97] };
        let n = start.distance(end).ceil().max(1.) as usize;
        for i in 0..n {
            if i % 12 < 8 {
                stamp(start.lerp(end, i as f32 / n as f32), 2, colour);
            }
        }
    };
    let (start, end) = if let Some(p) = record.filter(|p| p.road.len() > 1) {
        for w in p.road.windows(2) {
            draw(metres(w[0]), metres(w[1]), false);
        }
        (metres(p.road[0]), metres(*p.road.last().unwrap()))
    } else {
        // Legacy sheets predate the actual journeys.
        let path = trace(Globe::new(terrain::land()), to);
        for pair in path.windows(2) {
            draw(pair[0].at, pair[1].at, pair.iter().any(|s| s.bed < 0));
        }
        (IVec2::ZERO, IVec2::from_array(to))
    };
    stamp(pixel(start), 7, [240, 225, 187]);
    let end = pixel(end);
    stamp(end, 11, [255, 199, 96]);
    stamp(end, 6, [57, 42, 30]);
    stamp(end, 3, [255, 213, 114]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_is_visible_only_on_the_buyers_sheet_and_does_not_clear_fog() {
        let roster = roster::Roster::classic();
        let mut notes = Notes::default();
        assert!(Scale::Region.next(&notes) == Scale::World);
        let destinations = [[-planet::WIDTH / 2 + STEP, 480], [408000, 720000]];
        let sheet = notes
            .bought
            .entry(roster.entries[2].id.clone())
            .or_default();
        sheet.towns.extend(destinations);
        let mut scale = Scale::Region;
        for to in destinations {
            scale = scale.next(&notes);
            assert!(scale == Scale::Route(to));
            let course = trace(Globe::new(terrain::land()), to);
            assert_eq!(course[0].at, IVec2::ZERO);
            assert_eq!(course[STEPS].at.to_array(), to);
            for sample in course {
                assert_eq!(marker_display(project(to, sample.at)), Display::Flex);
            }
            let mask = coverage(&notes, scale, IVec2::ZERO, 128);
            assert!(mask.iter().all(|k| *k == Known::Unknown));
            let image = render(&notes, scale, IVec2::ZERO, None);
            let pixels = image.data.unwrap();
            assert!(pixels.chunks_exact(4).any(|c| c[..3] == [255, 213, 114]));
        }
        assert!(scale.next(&notes) == Scale::World);
        assert_eq!(notes.count(), 0);
    }
}
