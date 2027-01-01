pub(super) fn call(case: &super::case::Case<'_>, code: u8, mode: u8) -> Result<usize, String> {
    match (code, mode) {
        (1, 0) => Ok(super::a01::decide(case, mode)),
        (14, 4) => Ok(super::b05::decide(case, mode)),
        (15, 0) => Ok(super::c05::decide(case, mode)),
        (19, 3) => Ok(super::a07::decide(case, mode)),
        (20, 3) => Ok(super::b07::decide(case, mode)),
        (21, 0) => Ok(super::c07::decide(case, mode)),
        (22, 0) => Ok(super::a08::decide(case, mode)),
        (23, 0) => Ok(super::b08::decide(case, mode)),
        (26, 0) => Ok(super::b09::decide(case, mode)),
        (27, 0) => Ok(super::c09::decide(case, mode)),
        (29, 0) => Ok(super::b10::decide(case, mode)),
        (41, 4) => Ok(super::b14::decide(case, mode)),
        _ => Err("unexpected r70 step".into()),
    }
}

pub(super) fn call_joint(
    case: &super::case::Case<'_>,
    counts: &[super::joint::Stripe],
    code: u8,
    mode: u8,
) -> Result<usize, String> {
    match (code, mode) {
        (54, 3) => Ok(super::c18::decide(case, counts, mode)),
        (55, 2) => Ok(super::a19::decide(case, counts, mode)),
        (58, 2) => Ok(super::a20::decide(case, counts, mode)),
        (59, 2) => Ok(super::b20::decide(case, counts, mode)),
        (60, 0) => Ok(super::c20::decide(case, counts, mode)),
        (62, 0) => Ok(super::b21::decide(case, counts, mode)),
        (64, 1) => Ok(super::a22::decide(case, counts, mode)),
        (65, 4) => Ok(super::b22::decide(case, counts, mode)),
        (68, 1) => Ok(super::b23::decide(case, counts, mode)),
        _ => Err("unexpected r70 step".into()),
    }
}
