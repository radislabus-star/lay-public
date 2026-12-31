//! Download only on explicit request. Both online and offline reads use the same
//! byte limits and pinned digests. A response never goes directly to the decoder.
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;

pub(super) const PACK: &str = "en-ru-uk-fd84d0d9";
const SOURCES: [&str; 2] = [
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/fd84d0d9d53869464859e521b7e783ddae89f056/models",
    "https://raw.githubusercontent.com/dkaraush/tinyasr/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models",
];

struct Asset {
    name: &'static str,
    bytes: usize,
    expanded: usize,
    sha256: &'static str,
}

const ASR: Asset = Asset {
    name: "en-ru-uk.tzf.gz",
    bytes: 33_400_935,
    expanded: 38_257_705,
    sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
};
const VAD: Asset = Asset {
    name: "silero_vad.onnx.gz",
    bytes: 1_936_861,
    expanded: 2_204_103,
    sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
};

enum Local {
    Missing,
    Damaged,
    Checked(Vec<u8>),
}

pub(super) enum LoadError {
    Missing(&'static str),
    Damaged(&'static str),
    Unpack(&'static str),
    Access(String),
    Decode,
    MissingLanguage,
}

impl fmt::Display for LoadError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) | Self::Damaged(name) => {
                write!(
                    out,
                    "Выполните lay --voice-setup для восстановления {name}."
                )
            }
            Self::Unpack(name) => write!(out, "Не удалось распаковать {name}."),
            Self::Access(reason) => out.write_str(reason),
            Self::Decode => out.write_str("TinyASR не смогла прочитать языковой пакет."),
            Self::MissingLanguage => out.write_str("В пакете TinyASR отсутствует один из языков."),
        }
    }
}

fn bounded(reader: impl Read, len: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(len + 1);
    reader.take(len as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl Asset {
    fn valid(&self, bytes: &[u8]) -> bool {
        use std::fmt::Write as _;
        if bytes.len() != self.bytes {
            return false;
        }
        let mut digest = String::with_capacity(64);
        for byte in Sha256::digest(bytes) {
            write!(digest, "{byte:02x}").expect("writing to a String");
        }
        digest == self.sha256
    }

    fn local(&self, dir: &Path) -> Result<Local, String> {
        let file = match lay::private_file::open_regular_file_for_read(&dir.join(self.name)) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Local::Missing),
            Err(e) => return Err(format!("Не удалось открыть {} ({e}).", self.name)),
        };
        let meta = file.metadata().map_err(|e| e.to_string())?;
        if meta.len() != self.bytes as u64 {
            return Ok(Local::Damaged);
        }
        let bytes = bounded(file, self.bytes)
            .map_err(|e| format!("Не удалось прочитать {} ({e}).", self.name))?;
        Ok(if self.valid(&bytes) {
            Local::Checked(bytes)
        } else {
            Local::Damaged
        })
    }

    fn read_checked(&self, dir: &Path) -> Result<Vec<u8>, LoadError> {
        match self.local(dir).map_err(LoadError::Access)? {
            Local::Checked(bytes) => Ok(bytes),
            Local::Missing => Err(LoadError::Missing(self.name)),
            Local::Damaged => Err(LoadError::Damaged(self.name)),
        }
    }

    fn unpack(&self, bytes: Vec<u8>) -> Result<Vec<u8>, LoadError> {
        bounded(GzDecoder::new(bytes.as_slice()), self.expanded)
            .ok()
            .filter(|v| v.len() == self.expanded)
            .ok_or(LoadError::Unpack(self.name))
    }

    fn download(&self, agent: &ureq::Agent) -> Result<Vec<u8>, String> {
        let mut reason = "ошибка сети".to_string();
        for base in SOURCES {
            let response = agent
                .get(&format!("{base}/{}", self.name))
                .set("Accept-Encoding", "identity")
                .call();
            let response = match response {
                Ok(r) if r.status() == 200 => r,
                Err(ureq::Error::Status(code, _)) => {
                    reason = format!("HTTP {code}");
                    continue;
                }
                _ => continue,
            };
            if let Ok(bytes) = bounded(response.into_reader(), self.bytes) {
                if self.valid(&bytes) {
                    return Ok(bytes);
                }
                reason = "не совпадает размер или контрольная сумма".into();
            }
        }
        Err(format!(
            "Не удалось загрузить {} из обоих источников ({reason}). Повторите позже.",
            self.name
        ))
    }

    fn publish(&self, dir: &Path, bytes: &[u8]) -> io::Result<()> {
        lay::private_file::write_private_bytes_atomic(&dir.join(self.name), bytes)?;
        File::open(dir)?.sync_all()
    }
}

pub(super) fn status(dir: &Path) -> Result<&'static str, String> {
    let mut result = "ready";
    for asset in [&ASR, &VAD] {
        match asset.local(dir)? {
            Local::Damaged => return Ok("damaged"),
            Local::Missing => result = "missing",
            Local::Checked(_) => (),
        }
    }
    Ok(result)
}

pub(super) fn setup(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Не удалось создать каталог TinyASR ({e})."))?;
    if dir.is_symlink() {
        return Err("Каталог пакета TinyASR не должен быть ссылкой.".into());
    }
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(90))
        .build();
    for asset in [&ASR, &VAD] {
        if !matches!(asset.local(dir)?, Local::Checked(_)) {
            let bytes = asset.download(&agent)?;
            asset
                .publish(dir, &bytes)
                .map_err(|e| format!("Не удалось сохранить {} ({e}).", asset.name))?;
        }
    }
    if status(dir)? != "ready" {
        return Err("Загруженные файлы TinyASR не прошли проверку.".into());
    }
    Ok(())
}

pub(super) struct VerifiedPack {
    asr: Vec<u8>,
    vad: Vec<u8>,
}

impl VerifiedPack {
    pub(super) fn read(dir: &Path) -> Result<Self, LoadError> {
        Ok(Self {
            asr: ASR.read_checked(dir)?,
            vad: VAD.read_checked(dir)?,
        })
    }

    pub(super) fn load(self) -> Result<tinyasr::Models, LoadError> {
        let mut models = tinyasr::Models::load(tinyasr::Files {
            asr: &ASR.unpack(self.asr)?,
            vad: &VAD.unpack(self.vad)?,
        })
        .map_err(|_| LoadError::Decode)?;
        let langs = models.langs();
        if !["ru", "en", "uk"].iter().all(|l| langs.contains(l)) {
            return Err(LoadError::MissingLanguage);
        }
        models.set_threads(std::thread::available_parallelism().map_or(1, |n| n.get().min(4)));
        Ok(models)
    }
}

pub(super) fn load(dir: &Path) -> Result<tinyasr::Models, LoadError> {
    VerifiedPack::read(dir)?.load()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_pinned_content_and_read_at_most_one_extra_byte() {
        let asset = Asset {
            name: "test",
            bytes: 3,
            expanded: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        assert!(asset.valid(b"abc"));
        for invalid in [b"ab".as_slice(), b"abd", b"abcd"] {
            assert!(!asset.valid(invalid));
        }
        let mut too_long = b"abcde".as_slice();
        let data = bounded(&mut too_long, asset.bytes).unwrap();
        assert_eq!(too_long, b"e");
        assert!(!asset.valid(&data));
    }

    #[test]
    fn unpack_uses_owned_verified_bytes_and_checks_the_expanded_size() {
        const COMPRESSED: [u8; 23] = [
            31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 75, 76, 74, 6, 0, 194, 65, 36, 53, 3, 0, 0, 0,
        ];
        let asset = Asset {
            name: "fixture.gz",
            bytes: COMPRESSED.len(),
            expanded: 3,
            sha256: "a2d96298062e688d500a061e895e306f47ee3d421a7a066c4c7dde6d6ca0fbee",
        };
        let dir = std::env::temp_dir().join(format!(
            "lay-verified-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join(asset.name);
        fs::write(&path, COMPRESSED).unwrap();
        let checked = asset
            .read_checked(&dir)
            .unwrap_or_else(|error| panic!("{error}"));
        fs::write(&path, [0; COMPRESSED.len()]).unwrap();
        let replacement = asset.read_checked(&dir);
        fs::remove_dir_all(&dir).unwrap();

        assert!(matches!(replacement, Err(LoadError::Damaged("fixture.gz"))));
        assert!(
            matches!(asset.unpack(checked.clone()), Ok(decoded) if decoded.as_slice() == b"abc")
        );
        let wrong_size = Asset {
            expanded: 2,
            ..asset
        };
        assert!(matches!(
            wrong_size.unpack(checked),
            Err(LoadError::Unpack("fixture.gz"))
        ));
    }
}
