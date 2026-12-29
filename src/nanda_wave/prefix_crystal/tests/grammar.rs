use super::super::{
    format::Reader,
    grammar::{suffix_row, QuantizedRows, LIMIT},
    package::Package,
    Hypothesis,
};

#[test]
fn signed_rows_reject_invalid_bounds_and_invalid_coordinates() {
    fn decode(scale: f32, values: &[u8]) -> Result<[f32; 3], &'static str> {
        let mut bytes = b"LAYTEST1\x0aru-slot-v1".to_vec();
        bytes.extend(scale.to_le_bytes());
        bytes.extend(values);
        super::seal(&mut bytes);
        let mut source = Reader::package(&bytes, b"LAYTEST1")?;
        let rows = QuantizedRows::open(&mut source, 1, 3)?;
        source.finish()?;
        let mut out = [0., 2., 0.];
        rows.add(0, &mut out);
        Ok(out)
    }
    assert_eq!(decode(0.5, &[129, 0, 127]).unwrap(), [-63.5, 2., 63.5]);
    for scale in [0., -1., 1.1, f32::NAN, f32::INFINITY] {
        assert!(decode(scale, &[0; 3]).is_err());
    }
    for bad in [&[0, 128, 0][..], &[0, 0], &[0; 4]] {
        assert!(decode(0.5, bad).is_err());
    }
}

#[test]
fn resolver_preserves_ties_and_never_uses_another_lemma_as_a_negative() {
    let package = Package::embedded().unwrap();
    let role = |lemma: &str, tag: usize, weight: f32| {
        let mut item = Hypothesis::new("начало".into(), lemma.into(), "NOUN", weight);
        item.meta.1 = tag;
        item
    };
    let mut group = vec![
        role("форма", 0, 0.2),
        role("форма", 0, 0.3),
        role("форма", 1, 0.2),
        role("формат", 1, 0.1),
        role("форма", 2, 0.2),
    ];
    group[4].lemma_tie = true;
    let evaluate = |context: &str, group: &[Hypothesis]| {
        let mut delta = [0.; LIMIT];
        package
            .resolver
            .residual(context, &package.relations, group, &mut delta);
        delta
    };
    let delta = evaluate("сейчас нужна", &group);
    assert!(delta.iter().all(|d| d.is_finite()));
    assert_eq!(delta[0], delta[1]);
    assert!(delta[0] != delta[2]);
    assert_eq!(delta[3..], [0.; LIMIT - 3]);
    assert_eq!(evaluate("До границы. СЕЙЧАС нужна", &group), delta);
    assert_eq!(evaluate("сейчас нужна!", &group), [0.; LIMIT]);
    assert_eq!(evaluate("сейчас нужна", &group[0..2]), [0.; LIMIT]);
    group[2].meta.1 = package.relations.tags.len();
    assert_eq!(evaluate("сейчас нужна", &group), [0.; LIMIT]);
}

#[test]
fn dense_suffix_rows_keep_each_short_key_and_long_hash_range() {
    // Includes both empty bands and the single-letter reuse in band two.
    let mut keys = std::collections::BTreeSet::new();
    for depth in 0..=1 {
        assert!(keys.insert(suffix_row(depth, 0)));
        for last in 1..=33 {
            for before in 0..=33 * depth as u32 {
                let row = suffix_row(depth, before * 37 + last);
                assert!(keys.insert(row));
            }
        }
    }
    assert!(keys.into_iter().eq(0..1157));
    for (depth, last_code) in [(2, 37_u32.pow(3)), (3, 37_u32.pow(4)), (4, 37_u32.pow(3))] {
        let start = 1157 + (depth - 2) * 8192;
        for code in 0..last_code {
            let hash = code.wrapping_mul(2_654_435_761) >> 19;
            assert_eq!(suffix_row(depth, code), start + hash as usize);
        }
    }
}
