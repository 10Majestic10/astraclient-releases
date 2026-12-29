//! Snapshot of the ring buffer → a normal MP4 file (H.264 video, AAC audio) that every player
//! opens. Written to `<name>.mp4.part` first and renamed at the end, so a half-written clip
//! (game closed, disk full) never shows up as a clip.

use std::io::{BufWriter, Write};
use std::path::Path;

use crate::audio::{CHANNELS, RATE};
use crate::buffer::Snapshot;

const VIDEO_TIMESCALE: u32 = 90_000;

pub struct Mp4Info {
    pub duration_ms: u64,
    pub frames: usize,
}

/// One continuous PCM track for the video's time span: chunks are placed by their timestamp,
/// gaps (the game was silent) stay silent.
pub fn pcm_for(snap: &Snapshot) -> Vec<i16> {
    let (Some(first), Some(last)) = (snap.video.first(), snap.video.last()) else {
        return Vec::new();
    };
    let start = first.pts;
    let frames = ((last.pts - start).max(0) as i128 * i128::from(RATE) / 10_000_000) as usize
        + RATE as usize / 30;
    let ch = usize::from(CHANNELS);
    let mut out = vec![0i16; frames * ch];
    for a in &snap.audio {
        let offset = (a.pts - start) as i128 * i128::from(RATE) / 10_000_000;
        for (i, s) in a.pcm.chunks_exact(ch).enumerate() {
            let at = offset + i as i128;
            if at >= 0 && (at as usize) < frames {
                out[at as usize * ch..at as usize * ch + ch].copy_from_slice(s);
            }
        }
    }
    out
}

/// Writes the clip. `aac`: raw AAC-LC frames for the audio track (`None`: video only).
pub fn write_mp4(
    path: &Path,
    snap: &Snapshot,
    width: u32,
    height: u32,
    fps: u32,
    aac: Option<&[Vec<u8>]>,
) -> std::io::Result<Mp4Info> {
    let io = |e: mp4::Error| std::io::Error::other(e.to_string());
    let part = path.with_extension("mp4.part");
    let file = std::fs::File::create(&part)?;
    let result = (|| -> std::io::Result<Mp4Info> {
        let config = mp4::Mp4Config {
            major_brand: "isom".parse().map_err(io)?,
            minor_version: 512,
            compatible_brands: ["isom", "iso2", "avc1", "mp41"]
                .iter()
                .map(|b| b.parse())
                .collect::<Result<_, _>>()
                .map_err(io)?,
            timescale: 1000,
        };
        let mut w = mp4::Mp4Writer::write_start(BufWriter::with_capacity(1 << 20, file), &config)
            .map_err(io)?;
        w.add_track(&mp4::TrackConfig {
            track_type: mp4::TrackType::Video,
            timescale: VIDEO_TIMESCALE,
            language: "und".into(),
            media_conf: mp4::MediaConfig::AvcConfig(mp4::AvcConfig {
                width: width as u16,
                height: height as u16,
                seq_param_set: snap.sps.clone(),
                pic_param_set: snap.pps.clone(),
            }),
        })
        .map_err(io)?;
        if aac.is_some() {
            w.add_track(&mp4::TrackConfig {
                track_type: mp4::TrackType::Audio,
                timescale: RATE,
                language: "und".into(),
                media_conf: mp4::MediaConfig::AacConfig(mp4::AacConfig {
                    bitrate: 192_000,
                    profile: mp4::AudioObjectType::AacLowComplexity,
                    freq_index: mp4::SampleFreqIndex::Freq48000,
                    chan_conf: mp4::ChannelConfig::Stereo,
                }),
            })
            .map_err(io)?;
        }
        let start = snap.video.first().map_or(0, |p| p.pts);
        let tick = |pts: i64| {
            ((pts - start).max(0) as u128 * u128::from(VIDEO_TIMESCALE) / 10_000_000) as u64
        };
        let nominal = (VIDEO_TIMESCALE / fps.max(1)).max(1);
        let mut end = 0u64;
        for (i, p) in snap.video.iter().enumerate() {
            let t = tick(p.pts).max(end);
            let next = snap
                .video
                .get(i + 1)
                .map_or(t + u64::from(nominal), |n| tick(n.pts));
            let duration = next.saturating_sub(t).max(1) as u32;
            w.write_sample(
                1,
                &mp4::Mp4Sample {
                    start_time: t,
                    duration,
                    rendering_offset: 0,
                    is_sync: p.key,
                    bytes: bytes::Bytes::copy_from_slice(&p.data),
                },
            )
            .map_err(io)?;
            end = t + u64::from(duration);
        }
        if let Some(frames) = aac {
            for (i, f) in frames.iter().enumerate() {
                w.write_sample(
                    2,
                    &mp4::Mp4Sample {
                        start_time: i as u64 * 1024,
                        duration: 1024,
                        rendering_offset: 0,
                        is_sync: true,
                        bytes: bytes::Bytes::copy_from_slice(f),
                    },
                )
                .map_err(io)?;
            }
        }
        w.write_end().map_err(io)?;
        let mut inner = w.into_writer();
        inner.flush()?;
        inner.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        Ok(Mp4Info {
            duration_ms: end * 1000 / u64::from(VIDEO_TIMESCALE),
            frames: snap.video.len(),
        })
    })();
    match result {
        Ok(info) => {
            std::fs::rename(&part, path)?;
            Ok(info)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

#[cfg(all(test, windows))]
pub(crate) mod tests {
    use super::*;
    use crate::buffer::{AudioChunk, Ring};
    use crate::video::{Encoder, EncoderConfig, startup};
    use windows::Win32::Media::MediaFoundation::*;

    /// Reads a file back with Windows' own media stack (what the Films & TV app uses):
    /// (duration in ms, video frames, audio samples).
    pub(crate) fn probe(path: &Path) -> (u64, usize, usize) {
        // SAFETY: test-only COM calls on objects owned here.
        unsafe {
            startup().unwrap();
            let url = windows::core::HSTRING::from(path.as_os_str());
            let reader = MFCreateSourceReaderFromURL(&url, None).unwrap();
            let pv = reader
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                .unwrap();
            let duration = pv.Anonymous.Anonymous.Anonymous.uhVal / 10_000;
            let (mut video, mut audio) = (0, 0);
            for (stream, count) in [
                (MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, &mut video),
                (MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, &mut audio),
            ] {
                loop {
                    let mut flags = 0u32;
                    let mut sample = None;
                    if reader
                        .ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))
                        .is_err()
                    {
                        break;
                    }
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        break;
                    }
                    if sample.is_some() {
                        *count += 1;
                    }
                }
            }
            (duration, video, audio)
        }
    }

    /// First decoded frame as BGRA (Windows converts it), for colour checks.
    fn first_frame_bgra(path: &Path) -> (u32, u32, Vec<u8>) {
        // SAFETY: test-only COM calls on objects owned here.
        unsafe {
            startup().unwrap();
            let attrs = {
                let mut a = None;
                MFCreateAttributes(&mut a, 1).unwrap();
                let a = a.unwrap();
                a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
                    .unwrap();
                a
            };
            let url = windows::core::HSTRING::from(path.as_os_str());
            let reader = MFCreateSourceReaderFromURL(&url, &attrs).unwrap();
            let t = MFCreateMediaType().unwrap();
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).unwrap();
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            reader.SetCurrentMediaType(stream, None, &t).unwrap();
            let cur = reader.GetCurrentMediaType(stream).unwrap();
            let size = cur.GetUINT64(&MF_MT_FRAME_SIZE).unwrap();
            let (w, h) = ((size >> 32) as u32, size as u32);
            let (mut sample, mut flags) = (None, 0u32);
            reader
                .ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))
                .unwrap();
            let b = sample.unwrap().ConvertToContiguousBuffer().unwrap();
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            b.Lock(&mut p, None, Some(&mut len)).unwrap();
            let data = std::slice::from_raw_parts(p, len as usize).to_vec();
            b.Unlock().unwrap();
            (w, h, data)
        }
    }

    #[test]
    fn colours_survive_capture_format_to_mp4() {
        startup().unwrap();
        // Left half orange, right half blue, as the window would deliver it (BGRA).
        let (sw, sh) = (640u32, 360u32);
        let mut bgra = vec![0u8; (sw * sh * 4) as usize];
        for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let left = (i as u32 % sw) < sw / 2;
            px.copy_from_slice(if left {
                &[0, 140, 255, 255]
            } else {
                &[230, 80, 20, 255]
            });
        }
        let (w, h) = crate::convert::target_size(sw, sh, None);
        let mut nv12 = Vec::new();
        crate::convert::bgra_to_nv12(&bgra, sw, sh, sw as usize * 4, w, h, &mut nv12);
        let mut enc = Encoder::new(
            &EncoderConfig {
                width: w,
                height: h,
                fps: 30,
                bitrate: 4_000_000,
            },
            true,
        )
        .unwrap();
        let mut ring = Ring::new(5, 64 << 20);
        for i in 0..40i64 {
            let mut out = Vec::new();
            enc.encode(&nv12, i * 333_333, 333_333, &mut out).unwrap();
            for p in out {
                ring.push_video(p);
            }
        }
        ring.sps = enc.sps.clone().unwrap();
        ring.pps = enc.pps.clone().unwrap();
        let dir = std::env::temp_dir().join(format!("astra-clips-colour-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("colour.mp4");
        write_mp4(&path, &ring.snapshot(5).unwrap(), w, h, 30, None).unwrap();
        let (fw, fh, frame) = first_frame_bgra(&path);
        let px = |x: u32, y: u32| {
            let o = ((y * fw + x) * 4) as usize;
            (frame[o + 2], frame[o + 1], frame[o]) // r, g, b
        };
        let near = |a: (u8, u8, u8), b: (u8, u8, u8)| {
            a.0.abs_diff(b.0) < 20 && a.1.abs_diff(b.1) < 20 && a.2.abs_diff(b.2) < 20
        };
        let (l, r) = (px(fw / 4, fh / 2), px(fw * 3 / 4, fh / 2));
        assert!(near(l, (255, 140, 0)), "orange came out as {l:?}");
        assert!(near(r, (20, 80, 230)), "blue came out as {r:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ring_snapshot_becomes_a_playable_mp4_with_sound() {
        startup().unwrap();
        let (w, h, fps) = (320u32, 180u32, 30u32);
        let mut enc = Encoder::new(
            &EncoderConfig {
                width: w,
                height: h,
                fps,
                bitrate: 1_000_000,
            },
            true,
        )
        .unwrap();
        let mut ring = Ring::new(3, 64 << 20);
        let mut frame = vec![0u8; (w * h * 3 / 2) as usize];
        let base = 5_000_000_000i64; // the capture clock does not start at zero
        for i in 0..150i64 {
            for (n, v) in frame.iter_mut().enumerate() {
                *v = ((n as i64 + i * 5) % 200 + 16) as u8;
            }
            let pts = base + i * 10_000_000 / i64::from(fps);
            let mut out = Vec::new();
            enc.encode(&frame, pts, 10_000_000 / i64::from(fps), &mut out)
                .unwrap();
            for p in out {
                ring.push_video(p);
            }
            if i % 3 == 0 {
                let pcm: Vec<i16> = (0..RATE as usize / 10)
                    .flat_map(|k| {
                        let v = ((k as f32 * 0.06).sin() * 6000.0) as i16;
                        [v, v]
                    })
                    .collect();
                ring.push_audio(AudioChunk {
                    pts,
                    pcm: pcm.into(),
                });
            }
        }
        ring.sps = enc.sps.clone().unwrap();
        ring.pps = enc.pps.clone().unwrap();
        let snap = ring.snapshot(3).unwrap();
        let pcm = pcm_for(&snap);
        assert!(pcm.iter().any(|&s| s != 0));
        let aac = crate::audio::encode_aac(&pcm).unwrap();
        let dir = std::env::temp_dir().join(format!("astra-clips-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("AstraClip_test.mp4");
        let info = write_mp4(&path, &snap, w, h, fps, Some(&aac)).unwrap();
        assert!(!dir.join("AstraClip_test.mp4.part").exists());
        assert!(
            (2900..=4200).contains(&info.duration_ms),
            "{}",
            info.duration_ms
        );
        let (duration, video, audio) = probe(&path);
        assert!((2900..=4300).contains(&duration), "duration {duration}");
        assert_eq!(video, info.frames, "every frame decodable by Windows");
        assert!(audio > 100, "audio samples {audio}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
