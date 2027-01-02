//! Render interpolated free surfaces, travelling crests and flow streaks.
//! The mesh is independent of terrain batches. No collision or volume writes.
use super::*;
use hydro::{R,index};
use landscape::Batch;
use std::f32::consts::TAU;
pub mod light;
pub mod mirror;
mod wakes;
pub(super) use wakes::{Obstacles,Stone};
const N:usize=6;

/// How much each of four neighbours in a row counts between the middle two.
/// Rounds the metre lattice off, where straight lines would show its steps.
const SMOOTH: [[f32; 4]; N + 1] = {
    let mut out = [[0.; 4]; N + 1];
    let mut k = 0;
    while k <= N {
        let t = k as f32 / N as f32;
        let (t2, t3) = (t * t, t * t * t);
        out[k] = [
            (1. - 9. * t + 15. * t2 - 7. * t3) / 18.,
            (16. - 36. * t2 + 21. * t3) / 18.,
            (1. + 9. * t + 27. * t2 - 21. * t3) / 18.,
            (7. * t3 - 6. * t2) / 18.,
        ];
        k += 1;
    }
    out
};
type Heights=[[f32;N+1];N+1];
type Shallows=std::collections::BTreeMap<(i32,i32),Heights>;

#[derive(Component)]
pub struct Surface;

struct Frame<'a> {
    c: &'a direct::Control,
    alpha: f32,
    time: f32,
    grid: Option<Grid>,
}

// Per-frame memo of the pure lattice samples. Each lattice point is shared by
// up to four cells and queried several times per cell, and outside the
// simulated basin every query evaluates the procedural terrain. Caching
// returns exactly the same values, so the rendered surface is unchanged.
struct Grid {
    x0: i32,
    z0: i32,
    width: i32,
    depth: Vec<f32>,
    bed: Vec<std::sync::OnceLock<f32>>,
    current: Vec<std::sync::OnceLock<Vec2>>,
}

impl Grid {
    fn slot(&self, x: i32, z: i32) -> Option<usize> {
        let (i, j) = (x - self.x0, z - self.z0);
        (i >= 0 && j >= 0 && i < self.width && j < self.width)
            .then(|| (j * self.width + i) as usize)
    }
}

/// How fast something that floats at a place is carried along, in metres a
/// second.
pub(crate) fn stream(c: &direct::Control, at: Vec2) -> Vec2 {
    let v = Frame::new(c, 1., 0.).raw_current(at.x.round() as i32, at.y.round() as i32);
    v.normalize_or_zero() * (v.length() / 42.).min(0.8)
}

impl<'a> Frame<'a> {
    fn new(c: &'a direct::Control, alpha: f32, time: f32) -> Self {
        Frame {
            c,
            alpha,
            time,
            grid: None,
        }
    }

    fn depth(&self, x: i32, z: i32) -> f32 {
        match self
            .grid
            .as_ref()
            .and_then(|g| g.slot(x, z).map(|k| g.depth[k]))
        {
            Some(d) => d,
            None => self.raw_depth(x, z),
        }
    }

    fn bed(&self, x: i32, z: i32) -> f32 {
        match self
            .grid
            .as_ref()
            .and_then(|g| g.slot(x, z).map(|k| &g.bed[k]))
        {
            Some(cell) => *cell.get_or_init(|| self.c.vertex(x, z)),
            None => self.c.vertex(x, z),
        }
    }

    fn current(&self, x: i32, z: i32) -> Vec2 {
        match self
            .grid
            .as_ref()
            .and_then(|g| g.slot(x, z).map(|k| &g.current[k]))
        {
            Some(cell) => *cell.get_or_init(|| self.raw_current(x, z)),
            None => self.raw_current(x, z),
        }
    }

    fn raw_depth(&self, x: i32, z: i32) -> f32 {
        let g=self.c.global(x,z);
        if !planet::home(g.x,g.y) {return self.c.surface(g).site.water;}
        let x=terrain::basin_x(g.x);
        if x.abs().max(z.abs()) > hydro::EXTENT {
            return self.c.water.depth(x, z);
        }
        let d = self.c.water.at(x, z) as f32;
        let old = self
            .c
            .motion
            .before
            .get(index(x, z))
            .map_or(d, |&v| v as f32);
        let mm=old + (d - old) * self.alpha;
        // A thin film is handled by the wet-ground shader. Only standing
        // water gets a free surface and reflections.
        mm * 0.001 * terrain::smooth((mm-6.)/8.)
    }

    fn raw_current(&self, x: i32, z: i32) -> Vec2 {
        let g=self.c.global(x,z);
        if !planet::home(g.x,g.y) {return self.c.surface(g).flow;}
        let x=terrain::basin_x(g.x);
        if terrain::land().ocean(x as f32,z as f32)<0. {return Vec2::new(5.,-14.);}
        if x.abs().max(z.abs())>hydro::EXTENT {return Vec2::ZERO;}
        let [u,v]=self.c.motion.flux.get(index(x,z)).copied().unwrap_or_default();
        let [a,b]=self.c.motion.previous_flux.get(index(x,z)).copied().unwrap_or_default();
        let flux=Vec2::new(a as f32,b as f32).lerp(Vec2::new(u as f32,v as f32),self.alpha);
        // Sub-grid drift fades with the last water in the channel.
        let r = terrain::land();
        if !r.is_classic() {
            let rs = crate::geology::GeoWorld::for_seed(r.0).river_sample(x as f32, z as f32);
            if rs.edge_dist < 0.85 && rs.flow_dir.length_squared() > 0.01 {
                return flux
                    + rs.flow_dir
                        * 23.
                        * terrain::smooth(self.depth(x, z) / 0.32)
                        * (1. - terrain::smooth(flux.length() / 22.));
            }
            return flux;
        }
        let z=z as f32;
        let river=r.river(z);
        if (x as f32-river).abs()<r.width(z)+0.75 && z.abs()>1.5 {
            let tangent=Vec2::new(r.river(z+0.5)-r.river(z-0.5),1.).normalize();
            flux+tangent*23.*terrain::smooth(self.depth(x,z as i32)/0.32)*(1.-terrain::smooth(flux.length()/22.))
        } else {flux}
    }

    fn sample(&self, x: i32, z: i32) -> (Vec3, Vec3, Vec3) {
        let d = self.depth(x, z);
        let bed = self.bed(x, z);
        let p = Vec2::new(x as f32, z as f32);
        let flux = self.current(x, z);
        let speed = (flux.length() / 70.).min(1.);
        let dir = flux.normalize_or_zero();
        let phase = 2.8 * p.dot(dir) - self.time * 4.;
        // Bent by longer waves, or the crests would cross in a lattice.
        let long = (p.x * 0.31 - p.y * 0.47 + self.time * 0.21).sin();
        let slow = (p.x * 0.23 + p.y * 0.19 - self.time * 0.13 + 1.3 * long).sin();
        let a = p.x * 1.12 + p.y * 1.75 - self.time * 1.7 + 2.3 * slow;
        let b = p.x * 2.23 - p.y * 0.94 + self.time * 1.23 + 1.9 * long;
        let wave = (a.sin() + b.sin()) * 0.009 + phase.sin() * 0.028 * speed;
        let h = if d > 0. {
            bed + d + wave.clamp(-d * 0.4, d * 0.4) + 0.002
        } else {
            // Project the wet plane into the bank. A dry corner just below
            // its own bed would pull the water up a whole cell of hillside.
            let g = self.c.global(x,z);
            let shore = if planet::home(g.x,g.y) {
                terrain::land().ocean(g.x as f32,g.y as f32) < 3.
            } else {
                bed < terrain::WATER + 1.35 && !self.c.surface(g).channel
            };
            if shore {
                (terrain::WATER + 0.002).min(bed - 0.006)
            } else {
                // Share a single bank height among all six incident faces.
                // On raised riverbanks a dry vertex following the bed made
                // a row of metre-high triangles out of the water surface.
                let mut sum=0.;
                let mut weight=0.;
                for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1),(-1,1),(1,-1)] {
                    let d=self.depth(x+dx,z+dz);
                    if d>0.0005 {
                        let w=d.min(0.2);
                        sum+=w*(self.bed(x+dx,z+dz)+d);
                        weight+=w;
                    }
                }
                if weight>0. { (sum/weight).min(bed-0.006) } else { bed-0.024 }
            }
        };
        let n = Vec3::new(
            -0.11 * a.cos() - 0.15 * speed * dir.x * phase.cos(),
            1.,
            -0.10 * b.cos() - 0.15 * speed * dir.y * phase.cos(),
        )
        .normalize();
        let shallow = Vec3::new(0.104, 0.251, 0.182);
        let deep = Vec3::new(0.017, 0.107, 0.128);
        let mut c = shallow.lerp(deep, (d * 2.1).min(1.))
            + Vec3::splat(0.016 * (1. + a.cos() * b.sin()) + 0.066 * speed * phase.sin().max(0.));
        if x.abs()<=terrain::HALF && z < -R && (p.y - terrain::land().fall_z()).abs() <= 2. {
            let foam = (0.5 + 0.5 * (a * 3. + phase).sin()) * 0.22 + 0.14;
            c = c.lerp(Vec3::new(0.74, 0.98, 1.), foam);
        }
        if (z>R || (!terrain::land().is_classic() && terrain::land().ocean(x as f32, z as f32) < 8.)) && d<0.31 && planet::home(x,z) {
            c=c.lerp(Vec3::new(0.53,0.69,0.59),0.56*(1.-d/0.31));
        }
        (Vec3::new(p.x,h,p.y),n,c)
    }

    // A ribbon follows the simulated velocity across the actual triangle,
    // with tapered ends and a new travel distance each rendered frame.
    fn streak(&self,batch:&mut Batch,x:i32,z:i32,corners:&[(Vec3,Vec3,Vec3);4]) {
        let v=self.current(x,z);
        if x.abs().max(z.abs())>R && terrain::land().hash(x,z,843)<0.67 {return;}
        if v.length_squared()<1. || self.depth(x,z)<0.01 {return;}
        let dir=v.normalize();
        let side=Vec2::new(-dir.y,dir.x);
        let speed=(v.length()/100.).min(1.);
        let seed=terrain::land().hash(x,z,107);
        let phase=(seed+self.time*0.95).fract();
        let middle=Vec2::splat(0.5)+dir*(phase-0.5)*0.65+side*(seed-0.5)*0.18;
        let pt=|p:Vec2|{
            let [a,b,c,d]=corners.map(|q|q.0);
            let q=if p.x+p.y<=1. {a+(b-a)*p.x+(c-a)*p.y}
                else {d+(c-d)*(1.-p.x)+(b-d)*(1.-p.y)};
            q+Vec3::Y*0.009
        };
        let width=0.016*(phase*TAU*0.5).sin();
        let tip=dir*(0.052+speed*0.08);
        let color=Vec3::new(0.26,0.51,0.46)*(0.61+0.39*speed);
        for p in [middle-tip,middle+side*width,middle+tip,middle-tip,middle+tip,middle-side*width] {
            batch.vertex(pt(p),Vec3::Y,color);
        }
    }

    // Ribbons follow a parabolic arc from the lip to the receiving pool.
    fn cascade(&self,out:&mut Batch){
        let z=terrain::land().fall_z();
        let land=terrain::land();
        let lip_x=land.river(z-1.).round() as i32;
        let pool_x=land.river(z).round() as i32;
        let depth=self.depth(lip_x,z as i32-1);
        if depth<0.04 {return;}
        let upper=self.bed(lip_x,z as i32-1)+depth;
        let lower=self.bed(pool_x,z as i32)+self.depth(pool_x,z as i32);
        let point=|i:i32,t:f32|{
            let f=i as f32/56.;
            let dx=(f-0.5)*land.width(z-1.)*1.75*(depth/0.83).sqrt().min(1.18);
            let streak=land.noise(i as f32,t*6.-self.time*6.,2.8,777);
            let front=1.93+0.16*(f*25.).sin()+0.23*streak;
            let p=Vec3::new(land.river(z-1.+t)+dx*(1.+0.16*t),
                upper+(lower-upper)*t*t+0.046,z-1.+t*front);
            let n=Vec3::new(0.17*(f*42.).sin(),front,2.*(upper-lower)*t).normalize();
            let foam=(0.12+0.48*streak+0.42*t.powi(5)+0.16*(f*36.+t).sin()).clamp(0.,1.);
            let color=Vec3::new(0.034,0.35,0.43).lerp(Vec3::new(0.85,0.99,1.),foam);
            (p,n,color)
        };
        let mut lip:Vec<_>=(0..=56).map(|i|point(i,0.)).collect();
        for k in 1..=18 {
            let mut left=point(0,k as f32/18.);
            for i in 0..56 {
                let right=point(i as i32+1,k as f32/18.);
                for (p,n,c) in [lip[i],left,lip[i+1],left,right,lip[i+1]] {out.vertex(p,n,c);}
                lip[i]=left;
                left=right;
            }
            lip[56]=left;
        }
        for i in 0..190 {
            let seed=land.hash(i,0,892);
            let phase=(self.time*(0.77+seed*0.61)+land.hash(i,0,893)).fract();
            let p=lip[(i%57) as usize].0+Vec3::new((seed-0.5)*phase,
                phase*(1.-phase)*(0.9+seed*1.89),phase*1.3);
            let r=(0.049+0.126*seed)*(1.-phase)+0.018;
            for d in [Vec3::X,Vec3::Z]{
                for pos in [p-d*r,p+Vec3::Y*r,p+d*r]{out.vertex(pos,Vec3::Y,Vec3::new(0.79,0.95,1.));}
            }
        }
    }
    // Refine only the wet/dry strip. Interpolate both surfaces on the
    // terrain diagonal. The displacement fades on fully wet or dry edges,
    // so neighbouring metre cells meet even at a change of resolution.
    fn shallows(&self,out:&mut Batch,corners:[(Vec3,Vec3,Vec3);4],bed:[f32;4],rocks:&[(&Stone,Vec2)])->Heights {
        let (x0,z0)=(corners[0].0.x.round() as i32,corners[0].0.z.round() as i32);
        let around:[[f32;4];4]=std::array::from_fn(|j|std::array::from_fn(|i|
            self.bed(x0+i as i32-1,z0+j as i32-1)));
        let point=|i:usize,j:usize| {
            let u=i as f32/N as f32;
            let v=j as f32/N as f32;
            let weights=if i+j<=N {[1.-u-v,u,v,0.]} else {[0.,1.-v,1.-u,u+v-1.]};
            let (mut p,mut n,mut c)=(Vec3::ZERO,Vec3::ZERO,Vec3::ZERO);
            let (mut floor,mut wet)=(0.,0.);
            for k in 0..4 {
                let w=weights[k];
                p+=corners[k].0*w;
                n+=corners[k].1*w;
                c+=corners[k].2*w;
                floor+=bed[k]*w;
                if corners[k].0.y>bed[k] {wet+=w;}
            }
            let blend=4.*wet*(1.-wet);
            if blend>0.0001 {
                let coarse=terrain::land().noise(p.x,p.z,0.49,529);
                let grain=terrain::land().noise(p.x,p.z,0.17,530);
                let ripple=0.006*(p.x*7.+p.z*11.-self.time*1.9).sin();
                // The ground is drawn in flat metre-wide triangles, and level
                // water would meet them in a saw. Follow the rounded bank.
                let mut round=0.;
                for (row,b) in around.iter().zip(SMOOTH[j]) {
                    round+=b*row.iter().zip(SMOOTH[i]).map(|(h,a)|h*a).sum::<f32>();
                }
                p.y+=blend*(floor-round).clamp(-0.3,0.3);
                p.y+=blend*((coarse-0.5)*0.071+(grain-0.5)*0.039+ripple);
                let depth=(p.y-floor).max(0.);
                // 0.318 is a sediment colour channel, not 1/π.
                #[allow(clippy::approx_constant)]
                let bottom=Vec3::new(0.081,0.118,0.069).lerp(Vec3::new(0.318,0.309,0.163),grain);
                let pool=Vec3::new(0.058,0.196,0.146)*(0.76+0.39*coarse);
                let shallow=bottom.lerp(pool,terrain::smooth(depth*8.));
                // A few broken highlights near the bank, fading away in
                // deeper water. Use continuous world phases across seams.
                let crest=(p.x*8.6+p.z*3.7+3.3*grain-self.time*1.6).sin();
                let gleam=terrain::smooth((crest+grain-1.30)*2.9)
                    *terrain::smooth(depth*36.)*(1.-terrain::smooth(depth*6.));
                c=c.lerp(shallow,blend*0.82)+Vec3::new(0.31,0.36,0.29)*blend*gleam;
            }
            for &(stone,flow) in rocks {
                stone.deflect(&mut p,&mut n,&mut c,flow,self.time,floor);
            }
            (p,n.normalize_or_zero(),c)
        };
        let start = out.begin_patch();
        let mut heights = [[0.; N + 1]; N + 1];
        for (j, row) in heights.iter_mut().enumerate() {
            for (i, height) in row.iter_mut().enumerate() {
                let (p, n, c) = point(i, j);
                *height = p.y;
                out.vertex(p, n, c);
            }
        }
        out.finish_grid(start, N as u32);
        heights
    }

    fn mesh<'s>(&self, center: (i32, i32), stones: impl Iterator<Item = &'s Stone>) -> Mesh {
        // World samples already include bed, velocity and depth. Only the
        // editable watershed needs the extra interpolated frame grid.
        if self.c.water_tiles(center).is_some() {return self.build(center,stones);}
        // Lattice points of the 5x5 chunk window, inclusive of the far edge.
        let side = terrain::SIDE;
        let (x0, z0, width) = ((center.0 - 2) * side, (center.1 - 2) * side, 5 * side + 1);
        let len = (width * width) as usize;
        let depth = (0..len as i32)
            .map(|k| self.raw_depth(x0 + k % width, z0 + k / width))
            .collect();
        let cached = Frame {
            c: self.c,
            alpha: self.alpha,
            time: self.time,
            grid: Some(Grid {
                x0,
                z0,
                width,
                depth,
                bed: std::iter::repeat_with(Default::default).take(len).collect(),
                current: std::iter::repeat_with(Default::default).take(len).collect(),
            }),
        };
        cached.build(center, stones)
    }

    fn build<'s>(&self, center: (i32, i32), stones: impl Iterator<Item = &'s Stone>) -> Mesh {
        let mut batch = Batch::default();
        let mut levels = Shallows::new();
        let mut affected = wakes::Neighborhood::new();
        let mut moving = Vec::new();
        for stone in stones {
            let p=stone.base.xz();
            // One incoming direction per obstacle, including across tile seams.
            let flow=self.current(p.x.round() as i32,p.y.round() as i32);
            if flow.length_squared()<9. {continue;}
            moving.push((stone,flow));
            let r=stone.axes.x.max(stone.axes.z)*4.;
            for z in (p.y-r).floor() as i32..=(p.y+r).floor() as i32 {
                for x in (p.x-r).floor() as i32..=(p.x+r).floor() as i32 {
                    affected.entry((x,z)).or_default().push((stone,flow));
                }
            }
        }
        let side = terrain::SIDE;
        // Chunks are independent: build them on every core, then append in
        // the original order so the vertex stream is identical.
        let wet=self.c.water_tiles(center).unwrap_or(u32::MAX);
        let tiles: Vec<(i32, i32)> = (center.1 - 2..=center.1 + 2)
            .flat_map(|j| (center.0 - 2..=center.0 + 2).map(move |i| (i, j)))
            .enumerate().filter_map(|(i,tile)|(wet&(1<<i)!=0).then_some(tile))
            .collect();
        let parts = landscape::parallel(&tiles, |&(i, j)| {
            let mut batch = Batch::default();
            let mut levels = Shallows::new();
            // Each worker owns a single tile. Adjacent wet cells share a
            // complete wave sample, including its normal and colour.
            const ROW: usize = terrain::SIDE as usize + 1;
            let mut samples = [None; ROW * ROW];
            for z in j * side..(j + 1) * side {
                for x in i * side..(i + 1) * side {
                    let points = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
                    if points.iter().all(|&(a, b)| self.depth(a, b) < 0.0005) {
                        continue;
                    }
                    let corners = points.map(|(a, b)| {
                        let k = (b - j * side) as usize * ROW + (a - i * side) as usize;
                        *samples[k].get_or_insert_with(|| self.sample(a, b))
                    });
                    let rocks = affected.get(&(x, z)).map_or(&[][..], Vec::as_slice);
                    if !rocks.is_empty() || points.iter().any(|&(a, b)| self.depth(a, b) == 0.) {
                        let heights = self.shallows(
                            &mut batch,
                            corners,
                            points.map(|(a, b)| self.bed(a, b)),
                            rocks,
                        );
                        if !moving.is_empty() {
                            levels.insert((x, z), heights);
                        }
                    } else {
                        for k in [0, 2, 1, 1, 2, 3] {
                            let (p, n, c) = corners[k];
                            batch.vertex(p, n, c);
                        }
                        self.streak(&mut batch, x, z, &corners);
                    }
                }
            }
            batch.weld();
            (batch, levels)
        });
        for (part, part_levels) in parts {
            batch.append(part);
            levels.extend(part_levels);
        }
        let fz=terrain::land().fall_z();
        let falls=terrain::chunk(terrain::land().river(fz),fz);
        if (falls.0-center.0).abs().max((falls.1-center.1).abs())<=2 {
            self.cascade(&mut batch);
        }
        // A marked plot retains moisture after the surface drains.
        for z in -R + 1..R {
            for x in -R + 1..R {
                let Some(stored) = self.c.water.field(x, z) else {
                    continue;
                };
                let (i, j) = terrain::chunk(x as f32, z as f32);
                if (i - center.0).abs().max((j - center.1).abs()) > 2 {
                    continue;
                }
                let color = Vec3::new(0.68, 0.39, 0.09)
                    .lerp(Vec3::new(0.16, 0.72, 0.33), stored as f32 / 120.);
                let y = self.bed(x, z) + self.depth(x, z);
                let p = Vec3::new(x as f32, y + 0.2, z as f32);
                for d in [Vec3::X, Vec3::Z] {
                    for q in [
                        p - 0.025 * d - Vec3::Y * 0.2,
                        p + 0.025 * d - Vec3::Y * 0.2,
                        p + Vec3::Y * 0.26,
                        p + Vec3::Y * 0.25,
                        p + Vec3::Y * 0.13,
                        p + 0.22 * d + Vec3::Y * 0.18,
                    ] {
                        batch.vertex(q, Vec3::Y, color);
                    }
                }
            }
        }
        // Each stone's wake is independent; append them in the original order.
        let wakes = landscape::parallel(&moving, |&(stone, flow)| {
            let mut out = Batch::default();
            self.wake(&mut out, stone, flow, &levels, &affected);
            out.weld();
            out
        });
        for wake in wakes {
            batch.append(wake);
        }
        // World coordinates keep ripples continuous as chunks stream.
        // Include height so the map flows down the waterfall face too.
        batch.project_uv(|p|[(p.x+0.03*self.time)/5.,(p.z-0.68*p.y-0.16*self.time)/5.]);
        batch.mesh()
    }
}

pub fn remote_mesh(c:&direct::Control,center:(i32,i32))->Mesh{
    Frame::new(c,0.,0.).mesh(center,std::iter::empty())
}

pub fn sample_vertices(c: &direct::Control, alpha: f32) -> usize {
    let frame = Frame::new(c, alpha, alpha * TICK_SECONDS);
    std::hint::black_box(frame.mesh((0, 0), std::iter::empty())).count_vertices()
}

// Tileable, broken wave crests. One phase field drives colour and normals.
fn waves(p:Vec2)->f32 {
    let x=p.x*TAU;
    let z=p.y*TAU;
    let bend=(3.*x+2.*z).sin()+0.63*(4.*z-x).cos()+0.37*(7.*x-5.*z).sin();
    let swell=(5.*x+11.*z+2.6*bend).sin();
    let ripple=(23.*z-9.*x+3.2*bend+1.4*swell).sin();
    0.47*swell+0.34*ripple+0.19*(41.*z+16.*x+2.*ripple).cos()
}

fn water_material(images:&mut Assets<Image>)->StandardMaterial {
    use bevy::image::{ImageAddressMode,ImageSampler,ImageSamplerDescriptor};
    use bevy::render::render_resource::TextureFormat;
    const N:usize=256;
    let mut albedo=Vec::with_capacity(N*N*4);
    let mut normals=Vec::with_capacity(N*N*4);
    let field:Vec<_>=(0..N*N).map(|i|waves(Vec2::new((i%N) as f32,(i/N) as f32)/N as f32)).collect();
    for j in 0..N {
        for i in 0..N {
            let at=|x:usize,z:usize|field[(z%N)*N+x%N];
            let h=at(i,j);
            let c=(216.+23.*h+28.*terrain::smooth((h-0.51)*3.)) as u8;
            albedo.extend([c,c.saturating_add(6),c.saturating_add(11),255]);
            let dx=at(i+N-1,j)-at(i+1,j);
            let dz=at(i,j+1)-at(i,j+N-1);
            let n=Vec3::new(dx,dz,2.7).normalize();
            normals.extend(n.to_array().map(|v|(127.5+127.5*v) as u8));
            normals.push(255);
        }
    }
    let mut texture=|data,format| {
        let mut image=ground_art::texture(data,format,N,N);
        image.sampler=ImageSampler::Descriptor(ImageSamplerDescriptor{
            address_mode_u:ImageAddressMode::Repeat,address_mode_v:ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        images.add(image)
    };
    StandardMaterial{
        base_color_texture:Some(texture(albedo,TextureFormat::Rgba8UnormSrgb)),
        normal_map_texture:Some(texture(normals,TextureFormat::Rgba8Unorm)),
        perceptual_roughness:0.26,reflectance:0.38,cull_mode:None,
        ior:1.333, thickness:0.31,..default()
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub fn draw(
    mut commands: Commands,
    c: Res<direct::Control>,
    rig: Res<CameraRig>,
    view: Option<Res<viewpoint::View>>,
    (time, editor, talk): (Option<Res<Time>>, Option<Res<studio::Editor>>, Option<Res<talk::Talk>>),
    obstacles: Query<&Obstacles>,
    clock: Res<TickAccumulator>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<light::Water>>,
    mut images: ResMut<Assets<Image>>,
    (reflection, footprint): (Res<mirror::Target>, Option<ResMut<mirror::Footprint>>),
    weather: Res<weather::Weather>,
    surface: Query<&Mesh3d, With<Surface>>,
    mut dry: Local<bool>,
    mut cache_state: Local<(f32, Option<(i32, i32)>)>,
    (spilt,settings): (Option<Res<figure::blood::Spilt>>,Option<Res<settings::Settings>>),
) {
    let c = viewpoint::View::render_land(view.as_deref(), &c);
    let center = terrain::focus(&rig, view.as_deref());
    let empty = c.dry_window(center);
    if !surface.is_empty()
        && (editor.is_some_and(|e| e.open) || talk.is_some_and(|t| t.still()))
    {
        return;
    }
    if empty && *dry && !surface.is_empty() {
        return;
    }
    if !surface.is_empty()
        && cache_state.1 == Some(center)
        && let Some(dt) = time.as_deref().map(Time::delta_secs)
        && dt > 0.0
    {
        cache_state.0 += dt;
        if cache_state.0 < 1.0 / 30.0 {
            return;
        }
        cache_state.0 = 0.0;
    }
    cache_state.1 = Some(center);
    *dry = empty;
    let alpha = (clock.0 / TICK_SECONDS).clamp(0., 1.);
    let interval=c.motion.interval.max(1);
    let frame = Frame::new(
        c,
        ((c.water.clock%interval) as f32+alpha)/interval as f32,
        ((c.water.clock % 65536) as f32 + alpha) * TICK_SECONDS,
    );
    let focus = view
        .as_deref()
        .and_then(viewpoint::View::landmark)
        .unwrap_or(rig.target)
        .xz();
    let stones = obstacles
        .iter()
        .flat_map(|o| &o.0)
        .filter(|s| s.base.xz().distance_squared(focus) < 32. * 32.);
    let mut mesh = if empty {Batch::default().mesh()} else {frame.mesh(center, stones)};
    if let Some(mut footprint)=footprint {footprint.update(&mesh);}
    // Rebuilt every frame, so the main world never needs to keep a copy.
    // Render-world-only meshes are moved into the renderer instead of cloned.
    mesh.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
    // Reuse the last two weather lanes for the origin of the ocean ring.
    let at=daylight::shelf_center(center);
    let rain=if weather.rain()>0.01 {Vec4::new(weather.rain(),weather.time,at.x,at.z)}
        else {Vec4::new(0.,0.,at.x,at.z)};
    let murk=spilt.map(|s|s.rows()).unwrap_or_default();
    let transmission=if settings.is_some_and(|s|s.lod_quality>=settings::LodQuality::High) {0.36} else {0.};
    if let Ok(handle) = surface.single() {
        if materials.iter().any(|(_,m)|m.extension.weather!=rain || m.extension.murk!=murk || m.base.specular_transmission!=transmission) {
            for (_,m) in materials.iter_mut(){
                m.extension.weather=rain;
                m.extension.murk=murk;
                m.base.specular_transmission=transmission;
            }
        }
        meshes.insert(handle.0.id(), mesh);
        // Insert reports Added; flag Modified too so the old GPU allocation is freed.
        let _ = meshes.get_mut(&handle.0);
    } else {
        let mut base=water_material(&mut images);
        base.specular_transmission=transmission;
        let material=light::Water{base,extension:light::Reflection {
            scene:reflection.0.clone(),plane:terrain::WATER,weather:rain,murk,
        }};
        commands.spawn((Surface,Mesh3d(meshes.add(mesh)),MeshMaterial3d(materials.add(material)),
            Transform::default(),bevy::render::view::NoFrustumCulling,Name::new("Water")));
    }
}

#[cfg(test)]
#[test]
fn shallow_cells_share_the_waterline_without_changing_storage() {
    let c = direct::Control::default();
    let stored = c.water.total();
    let frame = Frame::new(&c, 1., 1.8);
    let seam = |x: i32| {
        let mut out = Batch::default();
        let corners = [(x, 0), (x + 1, 0), (x, 1), (x + 1, 1)]
            .map(|(u, v)| (Vec3::new(u as f32, 0., v as f32), Vec3::Y, Vec3::ONE));
        frame.shallows(&mut out, corners, [-0.11, -0.11, 0.16, 0.16], &[]);
        let mesh = out.mesh();
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let mut edge: Vec<_> = points
            .iter()
            .filter(|p| p[0].abs() < 1e-6)
            .copied()
            .collect();
        edge.sort_by(|a, b| a[2].total_cmp(&b[2]));
        edge.dedup_by(|a, b| (a[2] - b[2]).abs() < 1e-6);
        edge
    };
    let a=seam(-1);
    let b=seam(0);
    assert!(a.len()>2 && a.iter().any(|p|p[1].abs()>1e-5));
    assert_eq!(a.len(),b.len());
    for (p,q) in a.into_iter().zip(b) {
        assert!(Vec3::from(p).distance(Vec3::from(q))<1e-5);
    }
    assert_eq!(stored,c.water.total());
}

#[cfg(test)]
#[test]
fn ripple_height_repeats_in_both_directions() {
    for i in 0..41 {
        let p=Vec2::new(i as f32/41.,0.17);
        for step in [Vec2::X,Vec2::Y] {
            assert!((waves(p)-waves(p+step)).abs()<0.0002);
        }
    }
}

#[cfg(test)]
#[test]
fn lattice_cache_reproduces_the_uncached_surface_exactly() {
    let c = direct::Control { direction: GroundPoint { x: 1, z: 0 }, ..Default::default() };
    for center in [(0, 0), (1, 0), (0, -3)] {
        let frame = Frame::new(&c, 0.37, 2.9);
        let cached = frame.mesh(center, std::iter::empty());
        let plain = frame.build(center, std::iter::empty());
        for attr in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
            assert_eq!(
                cached.attribute(attr).unwrap().as_float3(),
                plain.attribute(attr).unwrap().as_float3()
            );
        }
        let colors = |m: &Mesh| match m.attribute(Mesh::ATTRIBUTE_COLOR).unwrap() {
            bevy::render::mesh::VertexAttributeValues::Float32x4(v) => v.clone(),
            _ => unreachable!(),
        };
        assert_eq!(colors(&cached), colors(&plain));
        assert_eq!(
            cached.get_index_buffer_bytes(),
            plain.get_index_buffer_bytes()
        );
    }
}
