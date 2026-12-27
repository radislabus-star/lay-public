use super::*;

#[test]
fn open_dictionary_keeps_a_word_distinct_from_its_longer_forms() {
    let source = [51; 32];
    let words = ["лес", "леса", "лесам", "леса", "лесу", "лёд"];
    let bytes = PrefixCrystal::compile(words, source).unwrap();
    let graph = PrefixCrystal::open(&bytes, source).unwrap();
    assert_eq!(graph.word_count(), 5);
    for prefix in ["л", "ле", "лес", "леса", "лесу", "лё", "лёд", "лю"] {
        let distinct = words.into_iter().collect::<std::collections::BTreeSet<_>>();
        let count = distinct
            .iter()
            .filter(|w| w.starts_with(prefix) && **w != prefix)
            .count();
        assert_eq!(
            graph.lookup(prefix),
            Some(Support {
                terminal: distinct.contains(prefix),
                extensions: count as u32
            }),
            "{prefix}"
        );
    }
    for bad in ["", "лeс", "я ", "лёД", "с-"] {
        assert!(graph.lookup(bad).is_none());
    }
    assert!(PrefixCrystal::open(&bytes, [99; 32]).is_err());
    let mut broken = bytes;
    broken[0] ^= 1;
    assert!(PrefixCrystal::open(&broken, source).is_err());
}
