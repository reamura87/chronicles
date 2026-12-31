//! Writes every sound one after the other: `hear OUT.wav`.
use chronicles_horse::voice::*;
fn main() {
    let mut v: Vec<f32> = Vec::new();
    let gap =
        |v: &mut Vec<f32>, s: f32| v.extend(std::iter::repeat_n(0., (s * RATE as f32) as usize));
    for c in Call::ALL {
        for s in 0..2 {
            v.extend(call(c, s));
            gap(&mut v, 0.4);
        }
    }
    for f in Floor::ALL {
        for i in 0..12_u64 {
            v.extend(hoof(f, i));
            gap(&mut v, 0.05);
        }
        gap(&mut v, 0.4);
    }
    for h in [true, false] {
        for _ in 0..2 {
            v.extend(wheels(h));
        }
    }
    let n = v.len() as u32 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    out.extend(v.iter().flat_map(|x| ((x * 32000.) as i16).to_le_bytes()));
    std::fs::write(std::env::args().nth(1).expect("a name"), out).expect("written");
}
