use super::super::Mark;
use super::*;

fn neutral() -> Speaker {
    Speaker {
        duration: 1.,
        ..Speaker::from_seed(1)
    }
}

#[test]
fn question_rise_is_audible_before_a_final_digraph() {
    let end = |text: &str| {
        let e = line(text);
        let (frames, _) = preview(&e, &neutral());
        let last_vowel = text.rfind('a').unwrap();
        frames
            .iter()
            .rev()
            .find(|f| f.shown <= (last_vowel + 1) as f32)
            .unwrap()
            .pitch
    };
    assert!(end("Kita pulang?") > end("Kita pulang.") + 0.5);
    let chars: Vec<_> = "di sini.".chars().collect();
    assert!(prosody::contour(&chars, 1, 'i').accent < prosody::contour(&chars, 4, 'i').accent);
}

#[test]
fn voiced_closures_have_a_low_murmur_before_the_burst() {
    let power = |c| {
        let e = line(&format!("{c}a"));
        let mut score = Score::new(&e, &neutral(), 34.);
        (0..3)
            .map(|_| {
                score
                    .render(&e, 0)
                    .unwrap()
                    .pcm
                    .iter()
                    .map(|x| x * x)
                    .sum::<f32>()
            })
            .sum::<f32>()
    };
    for (voiced, unvoiced) in [('b', 'p'), ('d', 't'), ('g', 'k')] {
        assert!(power(voiced) > 0.001);
        assert_eq!(power(unvoiced), 0.);
    }
}

#[test]
fn breath_recovers_more_after_a_long_phrase_and_has_quiet_edges() {
    let breath = |text: &str| {
        let e = line(text);
        let mut score = Score::new(&e, &neutral(), 34.);
        let mut levels = Vec::new();
        while score.at < text.len() {
            let pause = score.chars[score.at] == '.';
            let block = score.render(&e, 0).unwrap();
            if pause {
                levels.push(block.pcm.iter().map(|x| x * x).sum::<f32>());
            }
        }
        assert_eq!(levels[0], 0.);
        assert_eq!(levels.last(), Some(&0.));
        levels.iter().sum::<f32>() / levels.len() as f32
    };
    assert!(breath("Kita akan pulang sore nanti. Ayo!") > breath("Pagi. Ayo!"));
}

#[test]
fn tongue_contact_tracks_played_blocks_not_lookahead_or_silence() {
    let mut e = line("la mi.");
    let (mut voice, bus, mut reader) = (Playback::default(), Channel::default(), Reader::default());
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.);
    assert_eq!(voice.current().unwrap().tongue, Tongue::default());
    play(&mut reader, &bus, BLOCK - 1, 1.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.009);
    assert_eq!(voice.current().unwrap().tongue, Tongue::default());
    play(&mut reader, &bus, 1, 1.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.001);
    assert!(voice.current().unwrap().tongue.tip > 0.7);
    let mut low = false;
    let mut high = false;
    for _ in 0..100 {
        play(&mut reader, &bus, BLOCK, 1.);
        voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.01);
        let f = voice.current().unwrap();
        if (1.2..2.).contains(&e.shown) {
            low |= f.open > 0.35 && f.tongue.height < -0.6 && f.tongue.tip < 0.2;
        }
        // The decoder reports the end of each block. At exactly 3 the
        // previous space is finishing, and M starts with the next block.
        if e.shown > 3. && e.shown <= 4. {
            assert_eq!(f.open, 0.);
        }
        if (4.0..5.).contains(&e.shown) {
            high |= f.tongue.front > 0.7 && f.tongue.height > 0.7;
        }
        if e.shown > 5. {
            assert_eq!(f.tongue, Tongue::default());
        }
        if e.done() {
            break;
        }
    }
    assert!(low && high && e.done());
    voice.stop(&bus);
    assert!(voice.current().is_none());
}

#[test]
fn tongue_tap_releases_and_capture_uses_the_same_clock() {
    let e = line("ra");
    let (frames, pcm) = preview(&e, &neutral());
    assert_eq!(pcm.len(), frames.len() * BLOCK * 2);
    assert!(frames[1].tongue.tip > 0.65);
    assert!(frames[3].tongue.tip < 0.15);
    assert_eq!(frames.last().unwrap().shown, 2.);
}

#[test]
fn connected_speech_spans_a_space_but_never_a_performance_pause() {
    for marked in [false, true] {
        let mut e = line("aku ingin");
        if marked {
            e.marks.push((
                4,
                Mark {
                    cue: Cue::Think,
                    strength: 1.,
                    pause: 0.20,
                    voiced: false,
                },
            ));
        }
        let mut score = Score::new(&e, &neutral(), 34.);
        let mut bridge = 0.;
        let mut holds = 0;
        while let Some(p) = score.render(&e, 0) {
            let energy = p.pcm.iter().map(|x| x * x).sum::<f32>();
            if p.frame.held.is_some() {
                holds += 1;
                assert_eq!(energy, 0.);
            } else if p.frame.shown > 3. && p.frame.shown <= 4. {
                bridge += energy;
            }
        }
        if marked {
            assert_eq!((bridge, holds), (0., 20));
        } else {
            assert!(bridge > 0.001 && holds == 0);
        }
    }
}

#[test]
fn coarticulation_observes_digraphs_and_intervening_marks() {
    for (text, phoneme) in [
        ("anya", 'ɲ'),
        ("angin", 'ŋ'),
        ("asyik", 'ʃ'),
        ("akhir", 'x'),
    ] {
        let mut e = line(text);
        let score = Score::new(&e, &neutral(), 34.);
        let first = score.plan(&e).unwrap().gesture.unwrap();
        assert_eq!(first.after, phoneme);
        e.marks.push((
            2,
            Mark {
                cue: Cue::Think,
                strength: 1.,
                pause: 0.2,
                voiced: false,
            },
        ));
        assert_eq!(
            score.plan(&e).unwrap().gesture.unwrap().after,
            text.chars().nth(1).unwrap()
        );
    }
}

#[test]
fn unvoiced_stops_release_between_samples_of_the_caption_clock() {
    for (text, release) in [
        ("pa", true),
        ("ta", true),
        ("ka", true),
        ("p", false),
        ("t", false),
    ] {
        let e = line(text);
        let mut score = Score::new(&e, &neutral(), 34.);
        let g = score.plan(&e).unwrap().gesture.unwrap();
        let mut sound = Vec::new();
        while score.at == 0 {
            sound.extend(score.render(&e, 0).unwrap().pcm);
        }
        if release {
            let at = (g.release * BLOCK as f32) as usize;
            let peak = |s: &[f32]| s.iter().fold(0f32, |v, x| v.max(x.abs()));
            assert!(peak(&sound[at..at + BLOCK / 2]) > 0.035, "{text}");
            assert!(peak(&sound[..at]) < 0.02, "{text}");
        } else {
            assert!(sound.iter().all(|&x| x == 0.));
        }
    }
}

#[test]
fn extreme_delivery_and_tempo_keep_phonation_finite_and_bounded() {
    for (cue, pace) in [(Cue::Tired, 18.), (Cue::Angry, 64.), (Cue::Afraid, 42.)] {
        let mut e = line("Arah angin berubah. Coba cek pintunya, sekarang juga!");
        e.marks.push((
            0,
            Mark {
                cue,
                strength: 1.,
                pause: 0.,
                voiced: true,
            },
        ));
        for seed in [0, 1, u64::MAX, 1 << 63] {
            let mut score = Score::new(&e, &Speaker::from_seed(seed), pace);
            let mut shown = 0.;
            while let Some(p) = score.render(&e, 0) {
                assert!(p.pcm.iter().all(|x| x.is_finite() && x.abs() < 1.));
                assert!(p.frame.shown > shown);
                shown = p.frame.shown;
            }
            assert_eq!(shown, e.letters());
        }
    }
}

#[test]
fn resident_voices_survive_save_load_and_speaker_order() {
    use super::super::{RESIDENTS, begin, direct, folk::Folk, preview_engine};
    const RESIDENT_COUNT: usize = RESIDENTS.len();
    let mut engine = preview_engine(true);
    direct::initialize(&mut engine);
    let folk = Folk::new(&engine);
    let saved = serde_json::to_vec(&folk).unwrap();
    let read = || {
        serde_json::from_slice::<Folk>(&saved)
            .unwrap()
            .restored(RESIDENT_COUNT)
            .unwrap()
    };
    let open = |mut world: Folk, i| {
        begin(&mut world, (i + 1) % RESIDENT_COUNT, i, 0., &[])
            .unwrap()
            .speaker
    };
    let voices: Vec<_> = (0..RESIDENT_COUNT).map(|i| open(folk.clone(), i)).collect();
    for i in (0..RESIDENT_COUNT).rev() {
        let speaker = open(read(), i);
        assert_eq!(voices[i], speaker);
        assert_eq!(speaker, Speaker::from_seed(speaker.seed).aged(speaker.age));
        assert!(voices[..i].iter().all(|other| other.seed != speaker.seed));
    }
}

#[test]
fn same_register_has_independent_timbre_rhythm_and_reproducible_samples() {
    let a = Speaker::new(42, "a", false);
    let b = Speaker::new(42, "b", false);
    assert_ne!(a.seed, Speaker::new(43, "a", false).seed);
    assert_ne!(a.base, b.base);
    assert_ne!(a.tract, b.tract);
    assert_ne!(a.air, b.air);
    assert_ne!(a.duration, b.duration);
    let e = line("Selamat pagi. Apa kabarmu?");
    let render = |s: &Speaker| {
        let mut score = Score::new(&e, s, 34.);
        std::iter::from_fn(|| score.render(&e, 1))
            .flat_map(|p| p.pcm)
            .collect::<Vec<_>>()
    };
    let first = render(&a);
    let second = render(&b);
    assert_eq!(first, render(&Speaker::from_seed(a.seed)));
    assert!(
        first
            .iter()
            .chain(&second)
            .all(|x| x.is_finite() && x.abs() < 1.)
    );
    let difference = first
        .iter()
        .zip(&second)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>()
        / first.len() as f32;
    assert!(difference.sqrt() > 0.02);
}

#[test]
fn indonesian_phones_preserve_the_written_offsets() {
    let phones = |text: &str| {
        let e = line(text);
        let mut score = Score::new(&e, &neutral(), 34.);
        let mut out = String::new();
        while let Some(plan) = score.plan(&e) {
            out.push(plan.c);
            score.at += plan.span;
        }
        assert_eq!(score.at, text.chars().count());
        out
    };
    assert_eq!(
        phones("Selamat, mereka ke desa."),
        "səlamat, məreka kə desa."
    );
    assert_eq!(
        phones("nyanyi sungai sampai baik laut"),
        "ɲaɲi suŋay sampay baɪʔ laʊt"
    );
    assert_eq!(phones("syarat khusus"), "ʃarat xusʊs");
}

#[test]
fn emotion_shapes_breath_and_a_mark_does_not_double_the_inhale() {
    let sample = |cue, hold: f32, at| {
        let mut e = line("Pagi. Ayo!");
        e.marks.push((
            0,
            Mark {
                cue,
                strength: 1.,
                pause: 0.,
                voiced: true,
            },
        ));
        e.marks.push((
            at,
            Mark {
                cue,
                strength: 1.,
                pause: hold,
                voiced: true,
            },
        ));
        let mut score = Score::new(&e, &neutral(), 34.);
        let mut pause = 0;
        let mut held = 0;
        let mut energy = 0.;
        while let Some(p) = score.render(&e, 0) {
            if p.frame.shown > 4. && p.frame.shown <= 6. {
                let power = p.pcm.iter().map(|x| x * x).sum::<f32>();
                if p.frame.held.is_some() {
                    held += 1;
                } else if hold > 0. {
                    assert_eq!(power, 0.);
                }
                energy += power;
                pause += 1;
            }
        }
        assert!(energy > 0.);
        (pause, held, energy)
    };
    let tired = sample(Cue::Tired, 0., 5);
    let angry = sample(Cue::Angry, 0., 5);
    assert!(tired.0 > angry.0 && tired.2 > angry.2);
    for at in [5, 6] {
        assert_eq!(sample(Cue::Tired, 0.35, at).1, 35);
    }
}

fn line(text: &str) -> Entry {
    let mut e = Entry::said(text.into());
    e.npc = true;
    e.shown = 0.;
    e
}

fn play(reader: &mut Reader, bus: &Channel, samples: usize, gain: f32) -> f32 {
    let volume = AtomicU32::new(gain.to_bits());
    (0..samples)
        .map(|_| {
            let x = reader.sample(bus, &volume);
            assert!(x.is_finite() && x.abs() <= 1.);
            x * x
        })
        .sum()
}

#[test]
fn only_consumed_audio_advances_the_face_and_captions() {
    let (mut voice, bus, mut reader) = (Playback::default(), Channel::default(), Reader::default());
    let mut e = line("aai");
    assert!(voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.01));
    assert_eq!(e.shown, 0.);
    assert_eq!(bus.pending.len(), AHEAD);
    assert!(play(&mut reader, &bus, BLOCK - 1, 1.) > 0.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.025);
    assert_eq!(e.shown, 0.);
    play(&mut reader, &bus, 1, 1.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.02);
    assert!((e.shown - 1. / 9.).abs() < 1e-5);
    assert!(voice.current().unwrap().open > 0.);
    // Mute changes only the output gain. The speaker still advances.
    assert_eq!(play(&mut reader, &bus, 5 * BLOCK, 0.), 0.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.02);
    assert!((e.shown - 6. / 9.).abs() < 1e-5);
    assert!(voice.current().unwrap().open > 0.3);
}

#[test]
fn closures_pauses_and_streamed_extensions_hold_their_places() {
    let (mut voice, bus, mut reader) = (Playback::default(), Channel::default(), Reader::default());
    let mut e = line("mbp");
    e.marks.push((
        1,
        Mark {
            cue: Cue::Think,
            strength: 0.5,
            pause: 0.20,
            voiced: false,
        },
    ));
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.);
    let mut holds = 0;
    let mut last = 0.;
    let mut rounded = false;
    for i in 0..120 {
        if i == 12 {
            e.text.push_str("u ngopi.");
        }
        let power = play(&mut reader, &bus, BLOCK, 1.);
        voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.01);
        assert!(e.shown >= last && e.shown <= e.letters());
        last = e.shown;
        let f = voice.current().unwrap();
        if e.shown <= 3. {
            assert_eq!(f.open, 0.);
        }
        if f.held.is_some() {
            holds += 1;
            assert_eq!(e.shown, 1.);
            assert_eq!(power, 0.);
            assert!(f.silent());
        }
        rounded |= f.round > 0.64;
        if e.done() {
            break;
        }
    }
    assert!(e.done() && rounded);
    assert_eq!(holds, 20);
}

#[test]
fn extending_a_vowel_in_flight_does_not_retime_it_or_skip_a_letter() {
    let (mut voice, bus, mut reader) = (Playback::default(), Channel::default(), Reader::default());
    let mut e = line("ba");
    // B, and all but one block of the final A as it was planned.
    let mut plan = Score::new(&e, &neutral(), 34.);
    let blocks = std::iter::from_fn(|| plan.render(&e, 0)).count();
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.);
    play(&mut reader, &bus, 4 * BLOCK, 1.);
    e.text.push_str("ru");
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.04);
    play(&mut reader, &bus, (blocks - 4) * BLOCK, 1.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.1);
    assert_eq!(e.shown, 2.);
    play(&mut reader, &bus, BLOCK, 1.);
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.01);
    assert!(e.shown > 2. && e.shown < 3.);
}

#[test]
fn skip_clears_in_flight_audio_and_a_stalled_device_releases_the_clock() {
    let (mut voice, bus, mut reader) = (Playback::default(), Channel::default(), Reader::default());
    let mut e = line("Selamat pagi.");
    voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.);
    play(&mut reader, &bus, BLOCK * 2 + 20, 1.);
    voice.stop(&bus);
    assert!(voice.current().is_none());
    play(&mut reader, &bus, 2 * BLOCK, 1.);
    assert_eq!(play(&mut reader, &bus, BLOCK, 1.), 0.);
    assert!(bus.played.is_empty() && bus.pending.is_empty());
    let mut next = line("Apa?");
    for _ in 0..5 {
        voice.drive(&bus, 2, &mut next, &neutral(), 34., 0.1);
    }
    assert!(voice.fallback() && voice.current().is_none());
    assert!(bus.pending.is_empty());
    assert!(!voice.drive(&bus, 2, &mut next, &neutral(), 34., 0.01));
    assert!(voice.drive(&bus, 3, &mut next, &neutral(), 34., 0.01));
}

#[test]
fn one_voice_at_a_time_and_far_ones_are_fainter() {
    let loud = |far| {
        let (mut voice, bus, mut reader) = <(Playback, Channel, Reader)>::default();
        voice.aside = far;
        let mut e = line("Selamat pagi.");
        assert!(bus.free());
        assert!(voice.drive(&bus, 1, &mut e, &neutral(), 34., 0.));
        play(&mut reader, &bus, 12 * BLOCK, 1.)
    };
    let [near, by, off] = [None, Some(3.), Some(12.)].map(loud);
    assert!(near > 1.5 * by && by > 4. * off && off > 0., "{near} {by} {off}");

    let (bus, mut reader) = (Channel::default(), Reader::default());
    let (mut one, mut two) = (Playback::default(), Playback::default());
    let (mut a, mut b) = (line("Selamat pagi semua."), line("Hai."));
    one.aside = Some(3.);
    assert!(one.drive(&bus, 1, &mut a, &neutral(), 34., 0.));
    play(&mut reader, &bus, 4 * BLOCK, 1.);
    assert!(!bus.free());
    // The other one takes the word, and the first goes on without a sound.
    assert!(two.drive(&bus, 1, &mut b, &neutral(), 34., 0.));
    assert!(!one.drive(&bus, 1, &mut a, &neutral(), 34., 0.01) && one.current().is_none());
    let ready = bus.pending.len();
    one.stop(&bus);
    assert!(ready > 0 && bus.pending.len() == ready, "it broke off the other");
    two.stop(&bus);
    assert!(bus.free() && bus.pending.is_empty());
}

#[test]
fn intonation_and_emotion_shape_the_same_sound_and_face() {
    let render = |cue, text: &str| {
        let mut e = line(text);
        e.marks.push((
            0,
            Mark {
                cue,
                strength: 1.,
                pause: 0.,
                voiced: true,
            },
        ));
        let mut score = Score::new(&e, &neutral(), 34.);
        let mut peak = 0f32;
        let mut pitch = 0.;
        let mut strongest = Frame::default();
        while let Some(packet) = score.render(&e, 7) {
            peak = packet.pcm.iter().fold(peak, |v, x| v.max(x.abs()));
            let frame = packet.frame;
            pitch += frame.pitch * frame.energy;
            if frame.attack > strongest.attack {
                strongest = frame;
            }
        }
        assert!(peak > 0.05 && peak < 1.);
        (pitch, strongest)
    };
    let (rise, f) = render(Cue::Curious, "Apa?");
    assert!(rise > render(Cue::Curious, "Apa.").0);
    assert!(render(Cue::Smile, "Pagi.").0 > render(Cue::Sad, "Pagi.").0);
    let expression = |cue| {
        let mut e = Expression::default();
        f.accent(&mut e, cue, 1.);
        e
    };
    assert!(expression(Cue::Angry).brow < 0.);
    assert!(expression(Cue::Smile).smile > 0.);
    assert!(expression(Cue::Worried).inner > 0.);
}

#[test]
fn words_in_a_sentence_differ_in_weight_length_and_melody() {
    let text = "kemarin aku duduk lama di tepi sungai dan menunggu kakakmu pulang.";
    let chars: Vec<char> = text.chars().collect();
    // The stressed vowel of each word that carries meaning.
    let at = |word: &str, vowel: usize| text.find(word).unwrap() + vowel;
    let of = |i: usize| prosody::contour(&chars, i, chars[i]);
    let words = [
        of(at("kemarin", 3)),
        of(at("duduk", 1)),
        of(at("lama", 1)),
        of(at("menunggu", 3)),
        of(at("kakakmu", 3)),
    ];
    let spread = |v: &dyn Fn(&prosody::Contour) -> f32| {
        let all = words.iter().map(v);
        all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
    };
    assert!(spread(&|c| c.accent) > 0.08);
    assert!(spread(&|c| c.stretch) > 0.03);
    // The point of the sentence comes at its end, and small words hurry by.
    let point = of(at("pulang", 1));
    assert!(words.iter().all(|w| w.accent < point.accent));
    let small = of(at(" di ", 2));
    assert!(small.accent < 0.1 && small.stretch < 0.9);
    // The voice stays up before the sentence goes on, then starts afresh.
    let (held, falls) = (of(at("sungai", 5)), of(at("pulang", 3)));
    assert!(held.end > held.base && falls.end < falls.base);
    assert!(of(at("menunggu", 1)).base > of(at("tepi", 1)).base);
    // A word alone is said as it is.
    let alone: Vec<char> = "pagi.".chars().collect();
    assert_eq!(prosody::contour(&alone, 1, 'a').stretch, 1.);
}

#[test]
fn everyone_has_a_voice_of_their_own_and_women_sound_unlike_men() {
    let people = |low| -> Vec<Speaker> {
        (0..200)
            .map(|i| Speaker::new(42, &format!("npc-{i}"), low))
            .collect()
    };
    let (men, women) = (people(true), people(false));
    let size = |s: &Speaker| s.tract.iter().sum::<f32>() / 3.;
    let most = |v: &[Speaker], f: &dyn Fn(&Speaker) -> f32| v.iter().map(f).fold(0., f32::max);
    let least = |v: &[Speaker], f: &dyn Fn(&Speaker) -> f32| v.iter().map(f).fold(9e9, f32::min);
    // No man reaches the pitch or the bright, small mouth of any woman.
    assert!(most(&men, &|s| s.base) * 1.12 < least(&women, &|s| s.base));
    assert!(most(&men, &size) < least(&women, &size));
    for group in [&men, &women] {
        for (i, a) in group.iter().enumerate() {
            for b in &group[..i] {
                let apart = [
                    (a.base / b.base).ln() / 0.1,
                    (a.tract[0] - b.tract[0]) / 0.05,
                    (a.tract[1] - b.tract[1]) / 0.05,
                    (a.tract[2] - b.tract[2]) / 0.05,
                    (a.closure - b.closure) / 0.1,
                    (a.brightness - b.brightness) / 0.1,
                    (a.air - b.air) / 0.2,
                    (a.nasal - b.nasal) / 0.1,
                    (a.duration - b.duration) / 0.06,
                ];
                assert!(apart.iter().map(|x| x * x).sum::<f32>().sqrt() > 0.4);
            }
        }
    }
}

#[test]
fn a_small_mouth_raises_the_resonances_by_any_amount() {
    // The strongest resonance of a held vowel, for mouths between the sizes.
    let peak = |size: f32| {
        let mut tract = tract::Tract::new([size; 3], 0.);
        tract.move_to(articulation::Gesture::new('a', ' ', 9, false), 0., 0.);
        let sound: Vec<f32> = (0..2048)
            .map(|n| tract.tick(if n == 0 { 1. } else { 0. }, 1.))
            .collect();
        let power = |hz: i32| {
            let w = std::f32::consts::TAU * hz as f32 / RATE as f32;
            let (re, im) = sound.iter().enumerate().fold((0., 0.), |(re, im), (n, x)| {
                let (sin, cos) = (w * n as f32).sin_cos();
                (re + x * cos, im + x * sin)
            });
            re * re + im * im
        };
        (550..1050)
            .step_by(5)
            .max_by(|&a, &b| power(a).total_cmp(&power(b)))
            .unwrap() as f32
    };
    let plain = peak(1.);
    for size in [0.9, 0.95, 1.05, 1.13, 1.2] {
        assert!((peak(size) / plain - size).abs() < 0.03, "{size}");
    }
}

/// Something to listen to: `cargo test -p chronicles_game -- --ignored
/// voices_to_listen_to` writes them under `target/voice-preview`.
#[test]
#[ignore = "writes sound files"]
fn voices_to_listen_to() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/voice-preview");
    std::fs::create_dir_all(dir).unwrap();
    let said = [
        (
            "tenang",
            Cue::Calm,
            "Kemarin aku duduk lama di tepi sungai, dan menunggu kakakmu pulang.",
        ),
        (
            "senang",
            Cue::Smile,
            "Wah, kamu datang juga! Aku sudah masak banyak untuk kita.",
        ),
        (
            "sedih",
            Cue::Sad,
            "Aku tidak tahu harus bilang apa. Rumah ini terasa sepi sekali.",
        ),
        (
            "marah",
            Cue::Angry,
            "Kenapa kamu berbohong kepadaku? Aku percaya sama kamu!",
        ),
    ];
    for i in 0..6 {
        let low = i % 2 == 1;
        let who = if low { "laki" } else { "perempuan" };
        let voice = Speaker::new(42, &format!("npc-{i}"), low);
        for (name, cue, text) in said {
            let mut e = line(text);
            e.marks.push((
                0,
                Mark {
                    cue,
                    strength: 0.8,
                    pause: 0.,
                    voiced: true,
                },
            ));
            let (_, dry) = preview(&e, &voice);
            // As it is heard in the game, with the air around the speaker.
            let mut room = Room::default();
            let tail = std::iter::repeat_n([0; 2], RATE / 5);
            let pcm: Vec<u8> = dry
                .chunks_exact(2)
                .map(|s| [s[0], s[1]])
                .chain(tail)
                .flat_map(|s| room.hear(f32::from(i16::from_le_bytes(s)) / 32_768.))
                .flat_map(|x| ((x * 32767.) as i16).to_le_bytes())
                .collect();
            let (size, rate) = (pcm.len() as u32, RATE as u32);
            let mut wav = Vec::new();
            wav.extend(b"RIFF");
            wav.extend((36 + size).to_le_bytes());
            wav.extend(b"WAVEfmt ");
            wav.extend(16_u32.to_le_bytes());
            wav.extend([1, 0, 2, 0]);
            wav.extend(rate.to_le_bytes());
            wav.extend((4 * rate).to_le_bytes());
            wav.extend([4, 0, 16, 0]);
            wav.extend(b"data");
            wav.extend(size.to_le_bytes());
            wav.extend(pcm);
            std::fs::write(format!("{dir}/{who}-{}-{name}.wav", i / 2 + 1), wav).unwrap();
        }
    }
}
