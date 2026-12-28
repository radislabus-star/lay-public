use super::super::{package::Package, test_model};

#[test]
fn generation_must_match_size_digest_and_inventory() {
    let binary = include_bytes!("../../../../data/prediction/ru-v1.lay");
    let manifest = include_str!("../../../../data/prediction/ru-v1.json");
    let mut invalid: serde_json::Value = serde_json::from_str(manifest).unwrap();
    // Reject even intact inner packets if the generation or V10 dictionary
    // was accidentally taken from a different build.
    assert!(Package::open(&binary[..binary.len() - 1], manifest).is_err());
    invalid["inventory_sha256"] = "0".repeat(64).into();
    assert_eq!(
        Package::open(binary, &invalid.to_string()).err(),
        Some("different V10 inventory")
    );
    invalid["payload"]["sha256"] = "0".repeat(64).into();
    assert_eq!(
        Package::open(binary, &invalid.to_string()).err(),
        Some("unconfirmed prediction generation")
    );
}

#[test]
fn generation_returns_only_grounded_strict_extensions() {
    let model = test_model();
    for (context, prefix) in [
        ("смотри что мы", "дел"),
        ("мы будем", "дел"),
        ("критическую", "эксперти"),
        ("мы пошли", "гу"),
        ("", "про"),
    ] {
        let reading = model.read(context, prefix).unwrap();
        assert!(!reading.choices.is_empty(), "{context} {prefix}");
        assert!(reading.choices.iter().all(|hypothesis| {
            hypothesis.surface.starts_with(prefix)
                && hypothesis.surface != prefix
                && !hypothesis.lemma.is_empty()
                && !hypothesis.role.is_empty()
                && hypothesis.score.is_finite()
                && hypothesis.score > 0.
        }));
    }
    for prefix in ["", "a", "про-", "пpo", "экперти", "ыыыыыыыыыыыыыыыыы"]
    {
        assert!(
            model.read("", prefix).unwrap().choices.is_empty(),
            "{prefix}"
        );
    }
}

#[test]
fn terminal_and_longer_forms_are_independent() {
    let evidence = test_model().read("новый", "дом").unwrap();
    assert!(evidence.terminal);
    assert!(!evidence.choices.is_empty());
    assert!(evidence.choices.iter().all(|h| h.surface != "дом"));
}
