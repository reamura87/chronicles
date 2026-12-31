//! Reads the text by which Crusader Kings III's ruler designer passes a
//! character on, and makes the nearest face of our own from it. Only the
//! numbers are read. Nothing of that game is needed or contained here.
use super::*;

/// The settings a character's text asks for, and whether it is a woman's.
/// `None` for a text without genes.
pub fn read(text: &str) -> Option<(bool, Values)> {
    let genes = Genes(text);
    genes.raw("genes")?;
    let mut all = neutral();
    // One that runs both ways from the middle, and one that has its way in
    // its name and begins at nothing.
    let wide = |name: &str| genes.pair(name).map_or(0., |(_, v)| (v - 127.5) / 127.5);
    let small = |name: &str| {
        genes.pair(name).map_or(0., |(way, v)| {
            v / 255. * if way.contains("_neg") { -1. } else { 1. }
        })
    };
    let bs = |name: &str| small(&format!("gene_bs_{name}"));
    let main = |name: &str| wide(&format!("gene_{name}"));
    let detail = |name: &str| small(&format!("face_detail_{name}"));
    let mut put = |field: usize, v: f32| {
        all[field] = (50. + 50. * v.clamp(-1., 1.)).round() as u8;
    };
    // Eyes.
    put(2, main("eye_height"));
    put(3, main("eye_distance"));
    put(10, bs("eye_size"));
    put(13, -main("eye_shut"));
    put(EYE_TILT, main("eye_angle"));
    put(EYE_DEPTH, main("eye_depth") * 1.5);
    put(INNER_CORNER, 0.5 * bs("eye_corner_depth"));
    put(FOLD, 0.6 * bs("eye_fold_shape"));
    put(LID_HOOD, -0.5 * bs("eye_upper_lid_size"));
    put(UNDER_EYE, 0.5 * detail("eye_lower_lid_def"));
    // Brows.
    put(BROW_HEIGHT, main("forehead_brow_height"));
    let (inner, outer) = (
        bs("forehead_brow_inner_height"),
        bs("forehead_brow_outer_height"),
    );
    put(12, outer - inner);
    put(BROW_RIDGE, bs("forehead_brow_forward"));
    let curve = bs("forehead_brow_curve");
    put(BROW_CURVE, 0.5 * curve);
    put(SMILE_FOLD, detail("nasolabial"));
    let drawn = ["forehead", "brow", "eye"].map(|s| small(&format!("expression_{s}_wrinkles")));
    put(WRINKLES, 0.4 * drawn.iter().sum::<f32>() / 3.);
    all[BROW] = slot(
        if curve < -0.6 {
            0
        } else if curve > 0.3 {
            3
        } else {
            2
        },
        BROWS.len(),
    );
    let thick = genes.pair("gene_eyebrows_shape").map_or(0., |(way, _)| {
        if way.contains("low_thickness") {
            -0.35
        } else if way.contains("high_thickness") {
            0.7
        } else {
            0.1
        }
    });
    let mut put = |field: usize, v: f32| {
        all[field] = (50. + 50. * v.clamp(-1., 1.)).round() as u8;
    };
    put(BROW_WEIGHT, thick);
    // Nose.
    put(0, 0.5 * bs("nose_height"));
    put(1, bs("nose_forward"));
    put(NOSE_LENGTH, bs("nose_length"));
    put(NOSE_SIZE, bs("nose_size"));
    put(TIP_LINE, detail("nose_tip_def"));
    put(NOSE_HUMP, bs("nose_profile"));
    put(NOSE_ROOT, 0.4 * detail("nose_ridge_def"));
    put(BRIDGE, bs("nose_ridge_width"));
    put(TIP_TILT, bs("nose_tip_angle"));
    put(TIP_WIDTH, 0.7 * bs("nose_tip_width"));
    put(TIP_REACH, 0.7 * bs("nose_tip_forward"));
    put(NOSTRIL_WIDTH, bs("nose_nostril_width"));
    put(NOSTRIL_HEIGHT, bs("nose_nostril_height"));
    // Mouth.
    put(14, main("mouth_corner_height"));
    put(MOUTH_REACH, main("mouth_forward"));
    put(MOUTH_HEIGHT, main("mouth_height"));
    put(MOUTH_WIDTH, main("mouth_width"));
    put(
        UPPER_LIP,
        main("mouth_upper_lip_size") + bs("mouth_upper_lip_full"),
    );
    put(
        LOWER_LIP,
        main("mouth_lower_lip_size") + bs("mouth_lower_lip_full"),
    );
    put(CUPID_BOW, bs("mouth_upper_lip_def"));
    put(PHILTRUM, bs("mouth_philtrum_def"));
    // Cheeks, jaw and chin.
    put(CHEEK_HEIGHT, bs("cheek_height"));
    put(CHEEK_WIDTH, bs("cheek_width"));
    put(
        CHEEK_FULL,
        detail("cheek_fat") + 0.3 * bs("cheek_forward").abs(),
    );
    put(11, main("jaw_width"));
    put(JAW_HEIGHT, main("jaw_height"));
    put(JAW_CORNER, bs("jaw_def") + main("jaw_angle"));
    put(JAW_LINE, bs("jaw_def"));
    put(JAW_REACH, main("jaw_forward"));
    put(CHIN_WIDTH, main("chin_width"));
    put(CHIN_LENGTH, -main("chin_height"));
    put(CHIN_REACH, main("chin_forward"));
    put(CHIN_CLEFT, detail("chin_cleft"));
    // The head.
    put(4, main("forehead_angle"));
    put(5, main("head_height"));
    put(FOREHEAD_WIDTH, main("forehead_width"));
    put(HAIRLINE, main("forehead_height"));
    put(TEMPLES, -0.6 * detail("temple_def"));
    put(EAR_SIZE, bs("ear_size"));
    put(EAR_TURN, bs("ear_outward"));
    // The body.
    put(NECK, main("neck_length"));
    put(NECK_WIDTH, main("neck_width"));
    put(9, main("height"));
    if let Some((way, v)) = genes.pair("gene_bs_body_shape") {
        let much = v / 255.;
        if way.contains("pear") {
            put(HIPS, 0.55 * much);
            put(SHOULDERS, -0.2 * much);
        } else if way.contains("hourglass") {
            put(HIPS, 0.4 * much);
            put(WAIST, -0.4 * much);
        } else if way.contains("triangle") {
            put(SHOULDERS, 0.6 * much);
        }
    }
    put(BREAST, 0.5 * wide("gene_bs_bust"));
    // Their colours are places on a picture. These are the ways it goes.
    let place = |name: &str| {
        let v = genes.numbers(name);
        (v.len() >= 2).then(|| (v[0] / 255., v[1] / 255.))
    };
    let mut dye = |of: Dye, mix: [f32; 3]| {
        for (i, v) in mix.into_iter().enumerate() {
            all[of.at() + i] = (100. * v.clamp(0., 1.)).round() as u8;
        }
    };
    if let Some((warm, dark)) = place("skin_color") {
        dye(
            Dye::Skin,
            [0.045 + 0.02 * warm, 0.34 + 0.2 * warm, 0.97 - 0.9 * dark],
        );
    }
    if let Some((red, dark)) = place("hair_color") {
        dye(
            Dye::Hair,
            [0.075 - 0.035 * red, 0.42 + 0.35 * red, 0.42 - 0.50 * dark],
        );
    }
    if let Some((blue, dark)) = place("eye_color") {
        let hue = if blue < 0.45 {
            0.07 + 0.12 * blue
        } else {
            0.24 + 0.38 * blue
        };
        dye(Dye::Eyes, [hue, 0.52 - 0.28 * blue, 0.50 - 0.42 * dark]);
    }
    // Good cloth, dyed with kermes.
    dye(Dye::Clothes, [0.985, 0.74, 0.40]);
    all[OUTFIT] = 0;
    let style = genes.pair("hairstyles").map_or(14, |(name, _)| {
        let name = name.as_str();
        [
            ("wavy", 14),
            ("curly", 28),
            ("braid", 12),
            ("bun", 4),
            ("short", 2),
            ("straight", 11),
        ]
        .into_iter()
        .find_map(|(word, style)| name.contains(word).then_some(style))
        .unwrap_or(3)
    });
    all[6] = cut_slot(style);
    all[15] = 0;
    Some((!text.contains("type=male"), all))
}

struct Genes<'a>(&'a str);

impl<'a> Genes<'a> {
    /// What stands in the braces after a name.
    fn raw(&self, name: &str) -> Option<&'a str> {
        let mut rest = self.0;
        loop {
            let at = rest.find(name)?;
            let whole = !rest[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            rest = &rest[at + name.len()..];
            if whole && let Some(inner) = rest.trim_start().strip_prefix('=') {
                let inner = inner.trim_start().strip_prefix('{')?;
                return Some(&inner[..inner.find('}')?]);
            }
        }
    }

    fn numbers(&self, name: &str) -> Vec<f32> {
        let words = self.raw(name).into_iter().flat_map(str::split_whitespace);
        words
            .filter_map(|w| w.parse().ok())
            .map(|v: f32| v.clamp(0., 255.))
            .collect()
    }

    /// The gene that shows: its kind and how much of it there is. The second
    /// pair is what they only hand on.
    fn pair(&self, name: &str) -> Option<(String, f32)> {
        let mut words = self.raw(name)?.split_whitespace();
        let kind = words.next()?.trim_matches('"').to_string();
        let much: f32 = words.next()?.parse().ok()?;
        much.is_finite().then(|| (kind, much.clamp(0., 255.)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_genes_becomes_a_face_and_nonsense_becomes_none() {
        let text = r#"ruler={ type=female genes={ skin_color={ 74 45 8 83 }
            gene_chin_width={ "chin_width_neg" 0 "chin_width_neg" 125 }
            gene_bs_nose_tip_width={ "nose_tip_width_neg" 255 "nose_tip_width_pos" 129 }
            gene_bs_eye_size={ "eye_size_pos" 255 "x" 0 } } }"#;
        let (woman, all) = read(text).unwrap();
        assert!(woman);
        assert_eq!(all[CHIN_WIDTH], 0);
        assert_eq!(all[TIP_WIDTH], 15);
        assert_eq!(all[10], 100);
        assert_eq!(all[CHEEK_HEIGHT], 50);
        assert!(all.iter().all(|v| *v <= 100));
        for bad in ["", "genes", "genes={", "nothing at all", "a={ 1 2 }"] {
            assert!(read(bad).is_none(), "{bad}");
        }
        assert!(read("genes={ gene_height={ \"a\" NaN } }").is_some());
    }
}
