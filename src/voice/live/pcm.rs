use super::super::pcm_samples;
use std::collections::VecDeque;

const FRAMES_PER_SECOND: usize = 50;
pub(super) const FRAME_BYTES: usize = 2 * tinyasr::SAMPLE_RATE as usize / FRAMES_PER_SECOND;
const SAMPLES_PER_FRAME: usize = FRAME_BYTES / 2;
// 20 ms frames, 240 ms before the onset and 640 ms to close a phrase.
const PREROLL_FRAMES: usize = 12;
const PAUSE_FRAMES: usize = 32;
const MIN_VOICED_FRAMES: usize = 3;
const SPEECH_RMS_SQUARED: f32 = 0.008 * 0.008;

#[derive(Default)]
pub(super) struct Phrases {
    preroll: VecDeque<[u8; FRAME_BYTES]>,
    active: Vec<f32>,
    voiced_frames: usize,
    quiet_frames: usize,
}

impl Phrases {
    pub(super) fn push(&mut self, frame: &[u8; FRAME_BYTES]) -> Option<Vec<f32>> {
        let energy: f32 = pcm_samples(frame).map(|sample| sample * sample).sum();
        let voiced = energy >= SPEECH_RMS_SQUARED * SAMPLES_PER_FRAME as f32;
        if self.active.is_empty() {
            if !voiced {
                if self.preroll.len() == PREROLL_FRAMES {
                    self.preroll.pop_front();
                }
                self.preroll.push_back(*frame);
                return None;
            }
            for frame in self.preroll.drain(..) {
                self.active.extend(pcm_samples(&frame));
            }
        }
        self.active.extend(pcm_samples(frame));
        if voiced {
            self.voiced_frames += 1;
            self.quiet_frames = 0;
        } else {
            self.quiet_frames += 1;
        }
        if self.quiet_frames == PAUSE_FRAMES {
            return self.finish();
        }
        None
    }

    pub(super) fn extend_tail(&mut self, bytes: &[u8]) {
        if !self.active.is_empty() {
            self.active.extend(pcm_samples(bytes));
        }
    }

    pub(super) fn finish(&mut self) -> Option<Vec<f32>> {
        let voiced_frames = std::mem::take(&mut self.voiced_frames);
        self.quiet_frames = 0;
        let phrase = std::mem::take(&mut self.active);
        (voiced_frames >= MIN_VOICED_FRAMES).then_some(phrase)
    }
}
