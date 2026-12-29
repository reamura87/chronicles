//! Speech insert in head space (millimetres). Only the tongue depends on
//! the internal articulation channels. Skin, gaze and hair do not.
use super::*;
use bevy::render::mesh::VertexAttributeValues;
use rig::world;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Tongue {
    /// Retraction to advancement, then depression to elevation, both -1..1.
    pub front: f32,
    pub height: f32,
    /// Independent tip contact at the alveolar ridge, 0..1.
    pub tip: f32,
}

impl Tongue {
    pub(in super::super) fn sampled(self, open: f32, detailed: bool) -> Self {
        if open < 0.035 {
            return Self::default();
        }
        let steps = if detailed { 48. } else { 12. };
        let q = |v: f32| (v.clamp(-1., 1.) * steps).round() / steps;
        Self {
            front: q(self.front),
            height: q(self.height),
            tip: q(self.tip.max(0.)),
        }
    }
}

impl Face {
    pub(super) fn tongue(&self, m: &mut Paint, t: Tongue) {
        // Sweep from the underside around a rounded tip to the root.
        // The centre groove flattens when the tongue makes contact.
        let pink = tone(0xb24c60);
        let edge = tone(0x702335);
        static ROWS: std::sync::LazyLock<[(f32, f32); 15]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| ((i as f32 / 14. - 0.32) * 2.86).sin_cos())
        });
        let first = m.normals.len();
        patch(m, Surface::Skin, 24, 14, |u, v| {
            let lateral = u * 2. - 1.;
            let side = lateral * lateral;
            let (rise, reach) = ROWS[(v * 14.).round() as usize];
            let blade = reach.max(0.).powi(3) * (1. - 0.85 * side);
            let dorsum = ramp((v - 0.25) * 2.) * (1. - side);
            let x = lateral * (10.8 + 4. * ramp(v * 1.7) - 1.15 * t.front * blade);
            let groove = (1. - side * 22.).max(0.).powi(3) * (1. - t.tip);
            let y = -67.8 + 5.35 * rise - 2.6 * side + 3.8 * t.height * dorsum - 0.46 * groove
                + 0.75 * blade;
            // Stay inside the lower arch even with the jaw fully retracted.
            let z = 4.3 + (10.4 + 1.5 * t.front) * reach - 0.027 * x * x;
            let mut p = self.jaw.apply(Vec3::new(x, y, z));
            // Roll the tip towards the fixed palate, independently of
            // mandibular travel. The upper incisors begin at z ~19 mm.
            let lift = t.tip * blade * ramp(v * 4.);
            p.y = blend(p.y, -61.2 - 1.7 * side, lift).min(-57.8);
            p.z = blend(p.z, 16.2 - 0.028 * x * x, lift);
            let light = (0.28 + 0.63 * ramp(v * 3.7)) * (1. - 0.78 * ramp((v - 0.51) * 2.1));
            let tint = pink.lerp(edge, 0.61 * side + 0.12 * groove) * light;
            (world(p), tint)
        });
        inside(m, first);
    }
}

/// The mouth throws no shadow on what is in it, so light from behind the head
/// would shine on its sides. They all face the opening instead.
fn inside(m: &mut Paint, first: usize) {
    for n in &mut m.normals[first..] {
        let own = Vec3::from(*n);
        *n = own
            .lerp(Vec3::new(0., 0.22, 1.), 0.78)
            .normalize_or(Vec3::Z)
            .to_array();
    }
}

/// Reuse one scratch buffer per system. Topology and UVs stay
/// resident. The final patch can move while the teeth remain untouched.
#[derive(Default)]
pub(crate) struct MouthBuffer(Paint);

impl MouthBuffer {
    pub(in super::super) fn update(
        &mut self,
        target: &mut Mesh,
        rig: &Face,
        t: Tongue,
        tongue_only: bool,
    ) {
        let m = &mut self.0;
        m.xyz.clear();
        m.normals.clear();
        m.colors.clear();
        m.uv.clear();
        m.indices.clear();
        if !tongue_only {
            rig.arches(m);
        }
        rig.tongue(m, t);
        shape(m, rig.p);
        let start = target.count_vertices() - m.xyz.len();
        for (key, src) in [
            (Mesh::ATTRIBUTE_POSITION, &m.xyz),
            (Mesh::ATTRIBUTE_NORMAL, &m.normals),
        ] {
            if let Some(VertexAttributeValues::Float32x3(dst)) = target.attribute_mut(key) {
                dst[start..].copy_from_slice(src);
            }
        }
        if let Some(VertexAttributeValues::Float32x4(dst)) =
            target.attribute_mut(Mesh::ATTRIBUTE_TANGENT)
        {
            for (out, n) in dst[start..].iter_mut().zip(&m.normals) {
                *out = Paint::indexed_tangent(*n);
            }
        }
        if let Some(VertexAttributeValues::Float32x4(dst)) =
            target.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            dst[start..].copy_from_slice(&m.colors);
        }
    }
}
