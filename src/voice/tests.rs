use super::*;
use clap::Parser;

#[test]
fn commands_do_not_fall_through_to_layout_conversion() {
    for flag in ["--dictate", "--voice-status", "--voice-setup"] {
        let args = crate::Args::try_parse_from(["lay", flag]).unwrap();
        assert!(args.voice.requested());
        for other in ["--clipboard", "--selection", "--hint-status", "text"] {
            assert!(crate::Args::try_parse_from(["lay", flag, other]).is_err());
        }
    }
    for lang in ["ru", "en", "uk"] {
        let args = crate::Args::try_parse_from(["lay", "--voice-stream", lang]).unwrap();
        assert_eq!(args.voice.voice_stream.as_deref(), Some(lang));
        let args = crate::Args::try_parse_from(["lay", "--voice-live", lang]).unwrap();
        assert_eq!(args.voice.voice_live.as_deref(), Some(lang));
        assert!(args.voice.requested());
        for other in [
            "--dictate",
            "--voice-status",
            "--voice-setup",
            "--selection",
            "text",
        ] {
            assert!(crate::Args::try_parse_from(["lay", "--voice-live", lang, other]).is_err());
        }
    }
    for args in [
        vec!["lay", "--voice-stream", "xx"],
        vec!["lay", "--voice-stream", "ru", "--voice-setup"],
        vec!["lay", "--dictate", "--voice-status"],
        vec!["lay", "--voice-stream"],
        vec!["lay", "--voice-live"],
        vec!["lay", "--voice-live", "xx"],
        vec!["lay", "--voice-live", "ru", "--voice-stream", "ru"],
    ] {
        assert!(crate::Args::try_parse_from(args).is_err());
    }
    assert!(!crate::Args::try_parse_from(["lay", "ghbdtn"])
        .unwrap()
        .voice
        .requested());
}

#[test]
fn pcm_is_little_endian_signed_and_bounded() {
    assert_eq!(
        read_audio(&[0x00, 0x80, 0, 0, 0xff, 0x7f][..]).unwrap(),
        [-1.0, 0.0, 32767.0 / 32768.0]
    );
    for bad in [&[][..], &[1], b"RIFF1234WAVE", &[0, 1, 2]] {
        assert!(read_audio(bad).is_err());
    }
    assert!(read_audio(io::repeat(0)).is_err());
    assert_eq!(
        read_audio(io::repeat(0).take(MAX_BYTES as u64))
            .unwrap()
            .len(),
        120 * 16_000
    );
}

#[test]
fn final_words_keep_boundaries_and_joined_punctuation() {
    let words = [("Привет", false), (",", true), ("світ", false), ("!", true)]
        .into_iter()
        .map(|(text, join)| tinyasr::Word {
            text: text.into(),
            join,
            start: 0.0,
            end: 0.1,
        });
    assert_eq!(render(words), "Привет, світ!");
    assert_eq!(render(std::iter::empty()), "");
}
