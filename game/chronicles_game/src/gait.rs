//! Analytic two-link IK in the local sagittal plane (+Z forward).
//! Foot elevations are offsets in local metres relative to the root.
use bevy::prelude::*;

pub const HIP: f32 = 0.91;
const KNEE: f32 = 0.48;
const ANKLE: f32 = 0.12;
const FEMUR: f32 = HIP - KNEE;
const CALF: f32 = KNEE - ANKLE;

pub struct Leg {
    pub upper: Transform,
    pub lower: Transform,
    pub shoe: Transform,
}

fn joint(pivot:Vec3, origin:Vec3, axis:Vec3) -> Transform {
    let rotation=Quat::from_rotation_x((-axis.z).atan2(-axis.y));
    Transform::from_translation(origin-rotation*pivot).with_rotation(rotation)
}

fn solve(hip:Vec3, target:Vec3) -> Leg {
    let delta=target-hip;
    let d=delta.length().clamp((FEMUR-CALF).abs()+0.00001,FEMUR+CALF-0.00001);
    let axis=delta.try_normalize().unwrap_or(Vec3::NEG_Y);
    let forward=Vec3::new(0.,axis.z,-axis.y);
    let reach=(FEMUR*FEMUR-CALF*CALF+d*d)/(2.*d);
    let bend=(FEMUR*FEMUR-reach*reach).max(0.).sqrt();
    let knee=hip+axis*reach+forward*bend;
    let ankle=hip+axis*d;
    Leg {
        upper:joint(Vec3::Y*HIP,hip,knee-hip),
        lower:joint(Vec3::Y*KNEE,knee,ankle-knee),
        shoe:Transform::from_translation(ankle-Vec3::Y*ANKLE),
    }
}

pub fn stride(broad:bool) -> f32 { if broad {1.12} else {0.96} }

// The half-cycle boundaries below are contacts, including the wrap at 1.
pub fn heel_strike(before:f32,after:f32)->Option<f32> {
    if after>=1. {Some(1.)} else if before<0.5 && after>=0.5 {Some(-1.)} else {None}
}

#[test]
fn heel_strikes_alternate_only_on_crossing(){
    assert_eq!(heel_strike(0.45,0.5),Some(-1.));
    assert_eq!(heel_strike(0.5,0.5),None);
    assert_eq!(heel_strike(0.5,0.62),None);
    assert_eq!(heel_strike(0.97,1.02),Some(1.));
}

// The first half-cycle cancels the root's forward travel. A cubic return
// joins it with the same velocity at toe-off and heel strike.
fn step(phase:f32,side:f32,stride:f32) -> Vec3 {
    let u=(phase+if side<0. {0.5} else {0.}).rem_euclid(1.);
    if u<=0.5 { return Vec3::Z*((0.25-u)*stride); }
    let t=(u-0.5)*2.;
    let smooth=t*t*(3.-2.*t);
    let lift=16.*t*t*(1.-t)*(1.-t);
    Vec3::new(0.,0.085*lift,(smooth-0.25-0.5*t)*stride)
}

pub struct Walk {
    pub left:Leg,
    pub right:Leg,
    pub body:Transform,
    pub swing:f32,
}

impl Walk {
    pub fn sample(phase:f32,motion:f32,broad:bool) -> Self {
        Self::on_ground(phase,motion,broad,|_,_|0.)
    }

    pub fn on_ground(phase:f32,motion:f32,broad:bool,height:impl Fn(f32,f32)->f32)->Self {
        let stride=stride(broad);
        let feet=[-1.,1.].map(|s|{
            let mut p=step(phase,s,stride)*motion;
            let x=s*0.092;
            // Estimate a contact plane across the shoe, not just at the heel.
            let dx=(height(x+0.05,p.z)-height(x-0.05,p.z))/0.10;
            let dz=(height(x,p.z+0.18)-height(x,p.z-0.08))/0.26;
            let normal=Vec3::new(-dx,1.,-dz).normalize();
            p.y+=height(x,p.z)+ANKLE*(1./normal.y-1.);
            (p,x,normal)
        });
        let targets=feet.map(|(p,_,_)|p);
        let extent=targets[0].z.abs().max(targets[1].z.abs());
        let length=FEMUR+CALF;
        let drop=length-(length*length-extent*extent).max(0.).sqrt()+0.001
            -targets[0].y.min(targets[1].y);
        let hip=Vec3::Y*(HIP-drop);
        let [left,right]=feet.map(|(p,x,n)| {
            let mut leg=solve(hip,Vec3::Y*ANKLE+p);
            let joint=leg.shoe.transform_point(Vec3::new(x,ANKLE,0.));
            leg.shoe.rotate_around(joint,Quat::from_rotation_arc(Vec3::Y,n));
            leg
        });
        let swing=(targets[1].z-targets[0].z)*1.75;
        let mut body=Transform::from_translation(Vec3::NEG_Y*drop);
        body.rotation=Quat::from_rotation_y(swing*0.058);
        Self {left,right,body,swing}
    }

    pub fn hem_offset(&self) -> f32 {
        let forward=|leg:&Leg| {
            let direction=leg.upper.rotation*Vec3::NEG_Y;
            direction.z/(-direction.y).max(0.5)
        };
        (forward(&self.left).max(forward(&self.right))-0.19).clamp(0.,0.55)*0.34
    }

    pub fn arm(&self,side:f32) -> Transform {
        let mut arm=self.body;
        let shoulder=Vec3::Y*(1.36+self.body.translation.y);
        arm.rotate_around(shoulder,Quat::from_rotation_x(self.swing*side*0.33-0.035));
        arm
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_knees_and_ankles_stay_connected_for_the_entire_stride() {
        for broad in [true,false] {
            for i in 0..=200 {
                let w=Walk::sample(i as f32/200.,1.,broad);
                for leg in [w.left,w.right] {
                    let knee=leg.upper.transform_point(Vec3::Y*KNEE);
                    let ankle=leg.lower.transform_point(Vec3::Y*ANKLE);
                    assert!(knee.distance(leg.lower.transform_point(Vec3::Y*KNEE))<0.00001);
                    assert!(ankle.distance(leg.shoe.transform_point(Vec3::Y*ANKLE))<0.00001);
                    assert!(leg.shoe.translation.y > -0.00001);
                    assert!((knee.distance(ankle)-CALF).abs()<0.00001);
                }
            }
        }
    }

    #[test]
    fn tilted_soles_touch_the_slope_at_both_ends() {
        let slope=|x:f32,z:f32| x*0.17+z*0.29;
        let walk=Walk::on_ground(0.,0.,false,slope);
        for (leg,x) in [(&walk.left,-0.092),(&walk.right,0.092)] {
            for z in [-0.08,0.18] {
                let p=leg.shoe.transform_point(Vec3::new(x,0.,z));
                assert!((p.y-slope(p.x,p.z)).abs()<0.0001);
            }
        }
    }

    #[test]
    fn standing_shoes_meet_independent_heights() {
        let walk=Walk::on_ground(0.,0.,false,|x,_|if x<0. {-0.04} else {0.04});
        assert!((walk.left.shoe.translation.y+0.04).abs()<0.0001);
        assert!((walk.right.shoe.translation.y-0.04).abs()<0.0001);
    }

    #[test]
    fn planted_foot_stays_fixed_and_opposite_foot_clears_the_floor() {
        for broad in [true,false] {
            let stride=stride(broad);
            for i in 0..=50 {
                let phase=i as f32*0.01;
                let walk=Walk::sample(phase,1.,broad);
                let contact=walk.right.shoe.translation+Vec3::Z*(stride*phase);
                assert!(contact.distance(Vec3::Z*(stride*0.25))<0.0001);
            }
            assert!(Walk::sample(0.25,1.,broad).left.shoe.translation.y>0.08);
        }
    }

    #[test]
    fn unreachable_and_coincident_goals_are_finite() {
        for goal in [Vec3::ZERO,Vec3::Y*(-20.)] {
            let leg=solve(Vec3::ZERO,goal);
            assert!(leg.upper.rotation.is_finite() && leg.lower.rotation.is_finite());
            assert!(leg.shoe.transform_point(Vec3::Y*ANKLE).length()<=FEMUR+CALF);
        }
    }
}
