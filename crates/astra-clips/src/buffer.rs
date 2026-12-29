//! The replay buffer: encoded video (and raw game audio) of the last few seconds, in RAM.
//! Only compressed H.264 is kept, so 30 s at 1080p is tens of megabytes, not gigabytes.
//! Old data is dropped as new data arrives; the buffer never grows past the clip length
//! (plus up to one keyframe interval, so every clip can start on a keyframe).

use std::collections::VecDeque;
use std::sync::Arc;

/// One encoded frame. `data` is AVCC (4-byte length before each NAL), ready for MP4.
#[derive(Clone, Debug)]
pub struct Packet {
    pub data: Arc<[u8]>,
    /// Presentation time in 100 ns units (the capture clock).
    pub pts: i64,
    pub key: bool,
}

/// Game audio: interleaved 16-bit stereo PCM at [`crate::audio::RATE`], with the time of its
/// first sample (100 ns units, same clock as video).
#[derive(Clone, Debug)]
pub struct AudioChunk {
    pub pts: i64,
    pub pcm: Arc<[i16]>,
}

pub struct Ring {
    /// How much must stay available, in 100 ns units.
    keep: i64,
    /// Hard memory cap (bytes of video + audio); a safety net against unexpected bitrates.
    max_bytes: usize,
    video: VecDeque<Packet>,
    audio: VecDeque<AudioChunk>,
    bytes: usize,
    /// SPS and PPS (without start codes) of the current stream.
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
}

/// Everything a clip needs, taken out of the ring in one go (cheap: shared buffers).
pub struct Snapshot {
    pub video: Vec<Packet>,
    pub audio: Vec<AudioChunk>,
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
}

impl Ring {
    pub fn new(seconds: u32, max_bytes: usize) -> Self {
        Self {
            keep: i64::from(seconds) * 10_000_000,
            max_bytes,
            video: VecDeque::new(),
            audio: VecDeque::new(),
            bytes: 0,
            sps: Vec::new(),
            pps: Vec::new(),
        }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn clear(&mut self) {
        self.video.clear();
        self.audio.clear();
        self.bytes = 0;
        self.sps.clear();
        self.pps.clear();
    }

    pub fn push_video(&mut self, p: Packet) {
        self.bytes += p.data.len();
        self.video.push_back(p);
        self.trim();
    }

    pub fn push_audio(&mut self, a: AudioChunk) {
        self.bytes += a.pcm.len() * 2;
        self.audio.push_back(a);
        self.trim();
    }

    /// Drops what is no longer needed: video before the last keyframe that still covers
    /// `keep`, audio older than the first video kept.
    fn trim(&mut self) {
        // Audio never outgrows the clip length, even while no video arrives (minimised window).
        let audio_end = |a: &AudioChunk| {
            a.pts + (a.pcm.len() as i64 / 2) * 10_000_000 / i64::from(crate::audio::RATE)
        };
        if let Some(newest_audio) = self.audio.back().map(audio_end) {
            let cut = newest_audio - self.keep - 20_000_000;
            while self.audio.front().is_some_and(|a| audio_end(a) < cut) {
                let a = self.audio.pop_front().expect("checked");
                self.bytes -= a.pcm.len() * 2;
            }
        }
        let Some(newest) = self.video.back().map(|p| p.pts) else {
            return;
        };
        let start = newest - self.keep;
        // The newest keyframe at or before `start` (or the oldest packet if none) stays first.
        loop {
            let next_key = self.video.iter().skip(1).position(|p| p.key).map(|i| i + 1);
            let over_cap = self.bytes > self.max_bytes;
            match next_key {
                Some(i) if self.video[i].pts <= start || (over_cap && i < self.video.len() - 1) => {
                    for p in self.video.drain(..i) {
                        self.bytes -= p.data.len();
                    }
                }
                _ => break,
            }
        }
        // A buffer that does not start on a keyframe cannot be decoded: drop the lead-in.
        while self.video.front().is_some_and(|p| !p.key) {
            let p = self.video.pop_front().expect("checked");
            self.bytes -= p.data.len();
        }
        let first = self.video.front().map_or(newest, |p| p.pts);
        while self.audio.front().is_some_and(|a| {
            a.pts + (a.pcm.len() as i64 / 2) * 10_000_000 / i64::from(crate::audio::RATE) < first
        }) {
            let a = self.audio.pop_front().expect("checked");
            self.bytes -= a.pcm.len() * 2;
        }
    }

    /// The last `seconds` (starting on a keyframe at or before that point).
    pub fn snapshot(&self, seconds: u32) -> Option<Snapshot> {
        let newest = self.video.back()?.pts;
        let want = newest - i64::from(seconds) * 10_000_000;
        let start = self
            .video
            .iter()
            .rposition(|p| p.key && p.pts <= want)
            .or_else(|| self.video.iter().position(|p| p.key))?;
        let video: Vec<Packet> = self.video.iter().skip(start).cloned().collect();
        let from = video[0].pts;
        let audio = self
            .audio
            .iter()
            .filter(|a| {
                a.pts + (a.pcm.len() as i64 / 2) * 10_000_000 / i64::from(crate::audio::RATE) > from
            })
            .cloned()
            .collect();
        (!self.sps.is_empty()).then(|| Snapshot {
            video,
            audio,
            sps: self.sps.clone(),
            pps: self.pps.clone(),
        })
    }
}

/// NAL units of an Annex-B stream (start codes removed).
pub fn nal_units(annex_b: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= annex_b.len() {
        if annex_b[i] == 0 && annex_b[i + 1] == 0 && annex_b[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut out = Vec::new();
    for (n, &s) in starts.iter().enumerate() {
        let mut end = starts.get(n + 1).map_or(annex_b.len(), |&next| next - 3);
        while end > s && annex_b[end - 1] == 0 {
            end -= 1; // trailing zero of a 4-byte start code
        }
        if end > s {
            out.push(&annex_b[s..end]);
        }
    }
    if out.is_empty() && !annex_b.is_empty() && starts.is_empty() {
        out.push(annex_b); // already a bare NAL
    }
    out
}

/// Annex-B access unit → (AVCC bytes, is keyframe, SPS, PPS). Parameter sets and access unit
/// delimiters go to the MP4 header instead of the samples.
#[allow(clippy::type_complexity)]
pub fn to_avcc(annex_b: &[u8]) -> (Vec<u8>, bool, Option<Vec<u8>>, Option<Vec<u8>>) {
    let (mut out, mut key, mut sps, mut pps) =
        (Vec::with_capacity(annex_b.len() + 16), false, None, None);
    for nal in nal_units(annex_b) {
        match nal[0] & 0x1f {
            7 => sps = Some(nal.to_vec()),
            8 => pps = Some(nal.to_vec()),
            9 => {}
            t => {
                key |= t == 5;
                out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                out.extend_from_slice(nal);
            }
        }
    }
    (out, key, sps, pps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkt(t: i64, key: bool, size: usize) -> Packet {
        Packet {
            data: vec![0u8; size].into(),
            pts: t * 10_000_000,
            key,
        }
    }

    #[test]
    fn keeps_only_the_clip_length_from_a_keyframe() {
        let mut r = Ring::new(10, usize::MAX);
        r.sps = vec![0x67];
        r.pps = vec![0x68];
        // Keyframe every 2 s, one frame per second, 2 minutes.
        for t in 0..120 {
            r.push_video(pkt(t, t % 2 == 0, 100));
        }
        let s = r.snapshot(10).unwrap();
        assert!(s.video[0].key);
        let span = s.video.last().unwrap().pts - s.video[0].pts;
        assert!(
            (10 * 10_000_000..=12 * 10_000_000).contains(&span),
            "{span}"
        );
        // Memory stays bounded: about 10–12 s of packets, not 120.
        assert!(r.bytes() <= 13 * 100, "{}", r.bytes());
        assert!(r.snapshot(5).unwrap().video.len() < s.video.len());
    }

    #[test]
    fn memory_cap_wins_over_length() {
        let mut r = Ring::new(60, 1_000);
        for t in 0..100 {
            r.push_video(pkt(t, true, 100));
        }
        assert!(r.bytes() <= 1_000);
        assert!(r.video.front().unwrap().key);
    }

    #[test]
    fn nothing_before_the_first_keyframe_or_parameter_sets() {
        let mut r = Ring::new(10, usize::MAX);
        r.push_video(pkt(0, false, 10));
        assert!(r.snapshot(10).is_none());
        r.push_video(pkt(1, true, 10));
        assert!(r.snapshot(10).is_none(), "no SPS/PPS yet");
        r.sps = vec![1];
        r.pps = vec![2];
        assert_eq!(r.snapshot(10).unwrap().video.len(), 1);
    }

    #[test]
    fn annex_b_becomes_avcc() {
        let au = [
            0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 9, 9, 9,
        ];
        let (avcc, key, sps, pps) = to_avcc(&au);
        assert!(key);
        assert_eq!(sps.unwrap(), [0x67, 1, 2]);
        assert_eq!(pps.unwrap(), [0x68, 3]);
        assert_eq!(avcc, [0, 0, 0, 4, 0x65, 9, 9, 9]);
        let (p, key, ..) = to_avcc(&[0, 0, 1, 0x41, 7]);
        assert!(!key);
        assert_eq!(p, [0, 0, 0, 2, 0x41, 7]);
    }

    #[test]
    fn audio_stays_bounded_without_video() {
        let mut r = Ring::new(5, usize::MAX);
        for t in 0..600 {
            r.push_audio(AudioChunk {
                pts: t * 10_000_000,
                pcm: vec![0i16; 2 * crate::audio::RATE as usize].into(),
            });
        }
        assert!(r.audio.len() <= 8, "{}", r.audio.len());
    }

    #[test]
    fn audio_follows_the_video_window() {
        let mut r = Ring::new(2, usize::MAX);
        r.sps = vec![1];
        r.pps = vec![2];
        for t in 0..10 {
            r.push_audio(AudioChunk {
                pts: t * 10_000_000,
                pcm: vec![0i16; 2 * crate::audio::RATE as usize].into(),
            });
            r.push_video(pkt(t, true, 1));
        }
        let s = r.snapshot(2).unwrap();
        assert_eq!(s.video[0].pts, 7 * 10_000_000);
        assert!(s.audio.iter().all(|a| a.pts >= 6 * 10_000_000));
        assert!(r.audio.len() <= 4);
    }
}
