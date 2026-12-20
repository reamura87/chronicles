//! Deterministic cardinal routing. A visit retains its original goal and
//! return address. A detour never edits patrol cursors or save data.
use super::{GroundPoint as Point, SpatialState, VisitPhase, WalkArea};
use std::collections::VecDeque;

impl SpatialState {
    pub fn next_position_in(&self,area:Option<&WalkArea>)->Point {
        let Some(area)=area else { return self.next_position() };
        let (goal,speed)=if let Some(visit)=self.visit {
            (match visit.phase {
                VisitPhase::Seeking=>visit.site.position,
                VisitPhase::Returning=>visit.origin,
            },visit.units_per_tick)
        } else if let Some(route)=&self.route {
            let Some(&goal)=route.waypoints.get(self.cursor) else { return self.position };
            (goal,route.units_per_tick)
        } else { return self.position };
        area.next_leg(self.position,goal,speed).unwrap_or(self.position)
    }
}

impl WalkArea {
    fn clear_segment(&self,a:Point,b:Point)->bool {
        !self.obstacles.iter().any(|r|r.min.x<=a.x.max(b.x) && r.max.x>=a.x.min(b.x)
            && r.min.z<=a.z.max(b.z) && r.max.z>=a.z.min(b.z))
    }

    /// Advance at most one straight leg per tick. Fast path for either
    /// clear Manhattan elbow, otherwise flood the bounded local map.
    pub fn next_leg(&self,start:Point,end:Point,speed:u32)->Option<Point> {
        if !self.bounds.contains(start) || !self.open(end) || speed==0 {return None;}
        if start==end {return Some(end);}
        for corner in [Point{x:end.x,z:start.z},Point{x:start.x,z:end.z}] {
            if self.clear_segment(start,corner) && self.clear_segment(corner,end) {
                let goal=if corner==start {end} else {corner};
                let step=|a:i32,b:i32| {
                    let limit=i64::from(speed);
                    (i64::from(a)+(i64::from(b)-i64::from(a)).clamp(-limit,limit)) as i32
                };
                return Some(Point{x:step(start.x,goal.x),z:step(start.z,goal.z)});
            }
        }
        // Try a small corridor first. Most patrol detours are a few metres
        // long even when the world spans thousands of decimetres.
        for pad in [48,256,4096] {
            let lo=Point{x:start.x.min(end.x).saturating_sub(pad).max(self.bounds.min.x),
                z:start.z.min(end.z).saturating_sub(pad).max(self.bounds.min.z)};
            let hi=Point{x:start.x.max(end.x).saturating_add(pad).min(self.bounds.max.x),
                z:start.z.max(end.z).saturating_add(pad).min(self.bounds.max.z)};
            if let Some(next)=self.flood(start,end,speed,lo,hi){return Some(next);}
            if lo==self.bounds.min && hi==self.bounds.max {break;}
        }
        None
    }

    fn flood(&self,start:Point,end:Point,speed:u32,lo:Point,hi:Point)->Option<Point> {
        let width=usize::try_from(hi.x.abs_diff(lo.x)).ok()?.checked_add(1)?;
        let height=usize::try_from(hi.z.abs_diff(lo.z)).ok()?.checked_add(1)?;
        let size=width.checked_mul(height)?;
        if size>8_388_608 {return None;}
        let index=|x:i32,z:i32| (z-lo.z) as usize*width+(x-lo.x) as usize;
        let mut previous=vec![0_u8;size];
        for r in &self.obstacles {
            let (left,right)=(r.min.x.max(lo.x),r.max.x.min(hi.x));
            if left>right {continue;}
            for z in r.min.z.max(lo.z)..=r.max.z.min(hi.z) {
                previous[index(left,z)..=index(right,z)].fill(255);
            }
        }
        let mut queue=VecDeque::from([start]);
        previous[index(start.x,start.z)]=255;
        let directions=[(1,0),(0,1),(-1,0),(0,-1)];
        while let Some(p)=queue.pop_front() {
            for (i,(dx,dz)) in directions.iter().enumerate() {
                let Some(x)=p.x.checked_add(*dx) else {continue};
                let Some(z)=p.z.checked_add(*dz) else {continue};
                let q=Point{x,z};
                if x<lo.x || x>hi.x || z<lo.z || z>hi.z || previous[index(x,z)]!=0 {continue;}
                previous[index(x,z)]=i as u8+1;
                if q==end {
                    let mut at=end;
                    let mut last=0;
                    let mut run=0;
                    while at!=start {
                        let code=previous[index(at.x,at.z)];
                        run=if last==code {run+1} else {1};
                        last=code;
                        let (x,z)=directions[usize::from(code-1)];
                        at.x-=x;
                        at.z-=z;
                    }
                    let (x,z)=directions[usize::from(last-1)];
                    let n=run.min(speed) as i32;
                    return Some(Point{x:start.x+x*n,z:start.z+z*n});
                }
                queue.push_back(q);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WalkRect;
    #[test]
    fn large_map_expands_the_search_around_a_long_cliff(){
        let p=|x,z|Point{x,z};
        let area=WalkArea{bounds:WalkRect{min:p(-1280,-1280),max:p(1280,1280)},
            obstacles:vec![WalkRect{min:p(0,-70),max:p(2,70)}]};
        let mut at=p(-2,0);
        for _ in 0..20 {
            at=area.next_leg(at,p(5,0),12).unwrap();
            assert!(area.open(at));
            if at==p(5,0){return;}
        }
        panic!("did not clear the cliff");
    }

    #[test]
    fn detours_stop_at_turns_and_never_cross_a_closed_wall() {
        let p=|x,z|Point{x,z};
        let mut area=WalkArea{bounds:WalkRect{min:p(-6,-6),max:p(6,6)},
            obstacles:vec![WalkRect{min:p(-1,-6),max:p(1,3)}]};
        let mut at=p(-4,0);
        for _ in 0..20 {
            let next=area.next_leg(at,p(4,0),3).unwrap();
            assert!(area.clear_segment(at,next));
            assert!(next.distance_squared(at)<=9);
            at=next;
        }
        assert_eq!(at,p(4,0));
        area.obstacles[0].max.z=6;
        assert_eq!(area.next_leg(p(-4,0),at,3),None);
    }
}
