//! An explicit save is the only hot refresh. Do not monitor the file or
//! publish LayConfig's input flags while a character is in flight.
use super::SavedAppearance;
use crate::{bridge::LayImeBridge, engine::LayIbusEngine};
use lay::config::LayConfig;
use sha2::{Digest, Sha256};
use std::fs::Metadata;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;

const MAX_PROFILE_BYTES: u64 = 1024 * 1024;

struct Checked {
    revision: Metadata,
    appearance: SavedAppearance,
}

impl Checked {
    // A concurrent preferences window may atomically replace the file
    // between reading the profile and publishing its style.
    fn current(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|now| {
            let saved = &self.revision;
            now.is_file()
                && now.dev() == saved.dev()
                && now.ino() == saved.ino()
                && now.len() == saved.len()
                && now.ctime() == saved.ctime()
                && now.ctime_nsec() == saved.ctime_nsec()
        })
    }
}

fn read_profile(path: &Path, digest: &str) -> Option<Checked> {
    let source = lay::private_file::open_regular_file_for_read(path).ok()?;
    let revision = source.metadata().ok()?;
    if revision.len() > MAX_PROFILE_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    source
        .take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != revision.len() {
        return None;
    }
    let actual: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual != digest {
        return None;
    }
    // Parse in the same schema as FocusIn, without LayConfig::load's
    // global runtime side effects. An invalid custom style is not Reset.
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let explicit = json.as_object()?.contains_key("ime_hint_style");
    // Deserialize the original bytes. Going through Value would silently
    // collapse duplicate known keys rejected by the normal config reader.
    let config: LayConfig = serde_json::from_slice(&bytes).ok()?;
    if explicit && config.ime_hint_style.is_none() {
        return None;
    }
    Some(Checked {
        revision,
        appearance: SavedAppearance(config.hint_appearance()),
    })
}

/// Last verified *display* change in this IME session. Input transactions
/// clone SharedState, but share this one slot. No path, token or text here.
#[derive(Clone, Copy, Debug, Default)]
struct Revision {
    generation: u64,
    appearance: SavedAppearance,
}

#[derive(Debug, Default)]
pub(crate) struct SessionAppearance(Mutex<Revision>);

impl SessionAppearance {
    fn snapshot(&self) -> Revision {
        *self.0.lock().expect("lay ime appearance poisoned")
    }

    fn publish(&self, before: u64, appearance: SavedAppearance) -> bool {
        let mut current = self.0.lock().expect("lay ime appearance poisoned");
        if current.generation != before {
            return false;
        }
        let Some(generation) = before.checked_add(1) else {
            return false;
        };
        *current = Revision {
            generation,
            appearance,
        };
        true
    }

    #[cfg(test)]
    pub(crate) fn set_for_test(&self, config: &LayConfig) {
        let generation = self.snapshot().generation;
        assert!(self.publish(generation, SavedAppearance(config.hint_appearance())));
    }
}

impl LayIbusEngine {
    fn appearance_revision(&self) -> Revision {
        self.shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_appearance
            .snapshot()
    }

    // Fence *before* the normal reload. A save concurrent with the file
    // read must still be observed when the next frame is built.
    pub(crate) fn begin_appearance_reload(&mut self) {
        self.client_context.appearance_generation = self.appearance_revision().generation;
        self.client_context.saved_appearance = None;
    }

    // Called only for a new proposal. Geometry callbacks and rereceipts of
    // a published Firefox offer must keep the original paint and brackets.
    pub(crate) fn capture_hint_appearance(&mut self) {
        let revision = self.appearance_revision();
        if self.client_context.appearance_generation != revision.generation {
            self.client_context.appearance_generation = revision.generation;
            self.client_context.saved_appearance = Some(Box::new(revision.appearance));
        }
    }
}

impl LayImeBridge {
    pub(crate) async fn refresh_hint_appearance(&self, digest: String) -> &'static str {
        if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return "retry";
        }
        let slot = self
            .shared
            .lock()
            .expect("lay ime state poisoned")
            .hint_appearance
            .clone();
        let profile = lay::config::config_path();
        // Keep all filesystem access off the executor and out of both
        // locks. A late reply cannot overwrite a more recent publication.
        let saved = blocking::unblock(move || {
            let checked = read_profile(&profile, &digest)?;
            let previous = slot.snapshot().generation;
            if !checked.current(&profile) || !slot.publish(previous, checked.appearance) {
                return None;
            }
            Some(())
        })
        .await;
        if saved.is_none() {
            "retry"
        } else if self.active_path().is_some() {
            "applied"
        } else {
            "next_focus"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn td402_overlapping_preference_loads_keep_the_newer_revision() {
        let session = SessionAppearance::default();
        let before = session.snapshot();
        let saved: LayConfig =
            serde_json::from_str(r#"{"ime_hint_style":{"mode":"brackets"}}"#).unwrap();
        session.set_for_test(&saved);
        assert!(!session.publish(before.generation, before.appearance));
        assert_eq!(
            session.snapshot().appearance.0.unwrap().render("ет".into()),
            "[ет]"
        );
    }

    #[test]
    fn td402_profile_is_an_exact_bounded_revision_not_a_path_from_the_caller() {
        let root = std::env::temp_dir().join(format!(
            "lay-hint-profile-{}-{}",
            std::process::id(),
            crate::engine::next_input_identity()
        ));
        fs::create_dir(&root).unwrap();
        let file = root.join("config.json");
        let valid = br#"{"ime_hint_style":{"mode":"brackets"}}"#;
        let hash = |bytes: &[u8]| -> String {
            Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        assert!(read_profile(&file, &hash(valid)).is_none());
        assert!(!file.exists());
        assert!(lay::private_file::open_regular_file_for_read(&root).is_err());
        let fifo = root.join("pipe");
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        assert!(lay::private_file::open_regular_file_for_read(&fifo).is_err());
        fs::write(&file, valid).unwrap();
        let checked = read_profile(&file, &hash(valid)).unwrap();
        assert_eq!(checked.appearance.0.unwrap().render("вет".into()), "[вет]");
        assert!(checked.current(&file));
        assert!(read_profile(&file, &hash(b"{}")).is_none());
        let next = root.join("saved");
        fs::write(&next, b"{}").unwrap();
        fs::rename(&next, &file).unwrap();
        assert!(!checked.current(&file));
        assert!(read_profile(&file, &hash(b"{}"))
            .unwrap()
            .appearance
            .0
            .is_none());
        symlink(&file, &next).unwrap();
        assert!(read_profile(&next, &hash(b"{}")).is_none());
        for malformed in [
            b"[".as_slice(),
            b"[]",
            br#"{"ime_hint_style":{"mode":"invalid"}}"#,
            br#"{"ime_bracket_candidates":false,"ime_bracket_candidates":true}"#,
        ] {
            fs::write(&file, malformed).unwrap();
            assert!(read_profile(&file, &hash(malformed)).is_none());
        }
        let mut large = vec![b' '; MAX_PROFILE_BYTES as usize + 1];
        large[..2].copy_from_slice(b"{}");
        fs::write(&file, &large).unwrap();
        assert!(read_profile(&file, &hash(&large)).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
