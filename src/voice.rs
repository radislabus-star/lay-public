//! Explicit voice commands. The IME and the daemon never initialize ASR.

mod live;
mod models;

use std::io::{self, IsTerminal, Read};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, clap::Args)]
pub(super) struct VoiceOptions {
    /// Открыть окно диктовки. Запись включается отдельной кнопкой.
    #[arg(long, exclusive = true)]
    dictate: bool,

    /// Скачать и проверить файлы TinyASR для русского, английского и украинского.
    #[arg(long, exclusive = true)]
    voice_setup: bool,

    /// Проверить файлы TinyASR без загрузки (ready, missing или damaged).
    #[arg(long, exclusive = true)]
    voice_status: bool,

    /// Распознать запись из stdin локально (PCM S16LE, 16 кГц, моно, до 120 с).
    #[arg(long, exclusive = true, value_name = "LANG", value_parser = ["ru", "en", "uk"])]
    voice_stream: Option<String>,

    /// Запустить фоновый процесс диктовки с управлением через stdin.
    #[arg(long, exclusive = true, value_name = "LANG", value_parser = ["ru", "en", "uk"])]
    voice_live: Option<String>,
}

impl VoiceOptions {
    pub(super) fn requested(&self) -> bool {
        self.dictate
            || self.voice_status
            || self.voice_setup
            || self.voice_stream.is_some()
            || self.voice_live.is_some()
    }

    pub(super) fn run(&self) -> Result<(), String> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or("Не удалось определить домашний каталог.");
        if let Some(lang) = self.voice_live.as_deref() {
            return live::run(home.map(|home| model_dir(&home)), lang);
        }
        let home = home?;
        if self.dictate {
            let script = home.join(
                ".local/share/gnome-shell/extensions/lay@radislabus-star.github.io/dictation.js",
            );
            if !script.is_file() {
                return Err("Не найдено окно диктовки. Обновите установку Lay.".into());
            }
            // Keep the command's PID and signal ownership with the window.
            let error = Command::new("gjs").arg("-m").arg(script).exec();
            return Err(format!(
                "Не удалось открыть окно диктовки через GJS ({error})."
            ));
        }

        let dir = model_dir(&home);
        if self.voice_status {
            super::write_output(format_args!("{}\n", models::status(&dir)?));
        } else if self.voice_setup {
            models::setup(&dir)?;
            super::write_text("TinyASR готова. Доступны русский, английский и украинский.\n");
        } else if let Some(lang) = self.voice_stream.as_deref() {
            if io::stdin().is_terminal() {
                return Err("Передайте звук через stdin или откройте lay --dictate.".into());
            }
            let audio = read_audio(io::stdin().lock())?;
            let models = models::load(&dir).map_err(|error| error.to_string())?;
            let words =
                tinyasr::Transcription::new(&models, &audio, &[lang], tinyasr::DEFAULT_BEAM);
            let text = render(words.flatten());
            if !text.is_empty() {
                super::write_output(format_args!("{text}\n"));
            }
        }
        Ok(())
    }
}

fn model_dir(home: &std::path::Path) -> PathBuf {
    home.join(".local/share/lay/tinyasr").join(models::PACK)
}

const MAX_SECONDS: u64 = 120;
const MAX_BYTES: usize = tinyasr::SAMPLE_RATE as usize * MAX_SECONDS as usize * 2;

fn read_audio(input: impl Read) -> Result<Vec<f32>, String> {
    let mut bytes = Vec::new();
    input
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Не удалось прочитать запись ({e})."))?;
    if bytes.len() > MAX_BYTES {
        return Err("Запись длиннее 120 секунд.".into());
    }
    if bytes.is_empty()
        || bytes.len() % 2 != 0
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"))
    {
        return Err("Нужен звук без заголовка в формате PCM S16LE, 16 кГц, моно.".into());
    }
    Ok(pcm_samples(&bytes).collect())
}

fn pcm_samples(bytes: &[u8]) -> impl Iterator<Item = f32> + '_ {
    bytes
        .chunks_exact(2)
        .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32768.0)
}

fn render(words: impl Iterator<Item = tinyasr::Word>) -> String {
    let mut text = String::new();
    for word in words {
        if !word.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}

#[cfg(test)]
mod tests;
