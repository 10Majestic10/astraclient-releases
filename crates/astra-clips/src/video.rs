//! H.264 encoding with Windows Media Foundation: the GPU's encoder when there is one (NVENC,
//! AMD, Intel – asynchronous MFTs), otherwise Microsoft's software encoder that ships with
//! Windows. No external tools, no codec downloads. Runs on the encoder thread only.

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_UI4};
use windows::core::Interface;

use crate::buffer::{Packet, to_avcc};

pub struct EncoderConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u32,
}

pub struct Encoder {
    mft: IMFTransform,
    /// Asynchronous (hardware) MFTs say when they want input; synchronous ones always do.
    events: Option<IMFMediaEventGenerator>,
    need_input: u32,
    provides_samples: bool,
    out_size: u32,
    pub hardware: bool,
    pub name: String,
    /// Parameter sets seen so far (needed for the MP4 header).
    pub sps: Option<Vec<u8>>,
    pub pps: Option<Vec<u8>>,
}

pub fn startup() -> windows::core::Result<()> {
    // SAFETY: plain COM/MF initialisation for this thread; called once per encoder thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL)
    }
}

fn u32_variant(v: u32) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_UI4,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 { ulVal: v },
            }),
        },
    }
}

fn pack(a: u32, b: u32) -> u64 {
    (u64::from(a) << 32) | u64::from(b)
}

impl Encoder {
    /// Hardware first, then software. `prefer_hardware: false` skips the GPU (tests, fallback).
    pub fn new(cfg: &EncoderConfig, prefer_hardware: bool) -> windows::core::Result<Self> {
        let mut last = windows::core::Error::from(MF_E_TOPO_CODEC_NOT_FOUND);
        let kinds: &[bool] = if prefer_hardware {
            &[true, false]
        } else {
            &[false]
        };
        for &hw in kinds {
            for activate in enumerate(hw)? {
                match Self::open(&activate, cfg, hw) {
                    Ok(e) => return Ok(e),
                    Err(e) => {
                        tracing::info!("encoder not usable ({}): {e}", friendly_name(&activate));
                        last = e;
                    }
                }
            }
        }
        Err(last)
    }

    fn open(activate: &IMFActivate, cfg: &EncoderConfig, hw: bool) -> windows::core::Result<Self> {
        // SAFETY: COM calls on objects we own; types and attributes are set as the MF docs
        // require (output type before input type for encoders).
        unsafe {
            let mft: IMFTransform = activate.ActivateObject()?;
            let events = if hw {
                let attrs = mft.GetAttributes()?;
                attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                Some(mft.cast::<IMFMediaEventGenerator>()?)
            } else {
                None
            };
            // Some encoders only honour these before the media types are set, others only after:
            // set them both times.
            let tune = || {
                if let Ok(api) = mft.cast::<ICodecAPI>() {
                    // Keyframe every second: clips start at most a second early. No B-frames, so
                    // decode order is presentation order (simple MP4 timing). Best effort: an encoder
                    // that ignores one of these still works.
                    let _ = api.SetValue(&CODECAPI_AVEncMPVGOPSize, &u32_variant(cfg.fps));
                    let _ = api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &u32_variant(0));
                    let _ = api.SetValue(&CODECAPI_AVLowLatencyMode, &u32_variant(1));
                    let _ = api.SetValue(
                        &CODECAPI_AVEncCommonRateControlMode,
                        &u32_variant(eAVEncCommonRateControlMode_UnconstrainedVBR.0 as u32),
                    );
                    let _ =
                        api.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &u32_variant(cfg.bitrate));
                }
            };
            tune();
            let out = MFCreateMediaType()?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, cfg.bitrate)?;
            out.SetUINT64(&MF_MT_FRAME_SIZE, pack(cfg.width, cfg.height))?;
            out.SetUINT64(&MF_MT_FRAME_RATE, pack(cfg.fps, 1))?;
            out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
            out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32)?;
            mft.SetOutputType(0, &out, 0)?;
            let input = MFCreateMediaType()?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            input.SetUINT64(&MF_MT_FRAME_SIZE, pack(cfg.width, cfg.height))?;
            input.SetUINT64(&MF_MT_FRAME_RATE, pack(cfg.fps, 1))?;
            input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
            input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            mft.SetInputType(0, &input, 0)?;
            tune();
            let info = mft.GetOutputStreamInfo(0)?;
            let provides = info.dwFlags
                & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0)
                    as u32
                != 0;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            let name = friendly_name(activate);
            tracing::info!(
                "clips: H.264 encoder {name} ({}), {}x{} @ {} fps, {} kbit/s",
                if hw { "GPU" } else { "CPU" },
                cfg.width,
                cfg.height,
                cfg.fps,
                cfg.bitrate / 1000
            );
            Ok(Self {
                mft,
                events,
                need_input: 0,
                provides_samples: provides,
                out_size: info.cbSize.max(cfg.width * cfg.height * 2),
                hardware: hw,
                name,
                sps: None,
                pps: None,
            })
        }
    }

    /// Encodes one NV12 frame; finished packets are appended to `out` (hardware encoders may
    /// return them a few frames later).
    pub fn encode(
        &mut self,
        nv12: &[u8],
        pts: i64,
        duration: i64,
        out: &mut Vec<Packet>,
    ) -> windows::core::Result<()> {
        // SAFETY: the sample owns a copy of the frame; COM objects live until the end of the call.
        unsafe {
            let buffer = MFCreateMemoryBuffer(nv12.len() as u32)?;
            let mut ptr = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None)?;
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), ptr, nv12.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(nv12.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(pts)?;
            sample.SetSampleDuration(duration)?;
            if self.events.is_some() {
                // Asynchronous: wait (briefly, the GPU is fast) until the encoder asks for input.
                self.pump(false, out)?;
                while self.need_input == 0 {
                    self.pump(true, out)?;
                }
                self.need_input -= 1;
                self.mft.ProcessInput(0, &sample, 0)?;
                self.pump(false, out)?;
            } else {
                self.mft.ProcessInput(0, &sample, 0)?;
                self.drain_output(out)?;
            }
        }
        Ok(())
    }

    /// Handles queued events of an asynchronous encoder; `wait`: block for at least one.
    fn pump(&mut self, wait: bool, out: &mut Vec<Packet>) -> windows::core::Result<()> {
        let Some(events) = self.events.clone() else {
            return Ok(());
        };
        let mut first = wait;
        loop {
            let flags = if first {
                MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0)
            } else {
                MF_EVENT_FLAG_NO_WAIT
            };
            first = false;
            // SAFETY: event objects are only read here.
            let event = match unsafe { events.GetEvent(flags) } {
                Ok(e) => e,
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => return Ok(()),
                Err(e) => return Err(e),
            };
            let kind = unsafe { event.GetType()? };
            let kind = MF_EVENT_TYPE(kind as i32);
            if kind == METransformNeedInput {
                self.need_input += 1;
            } else if kind == METransformHaveOutput {
                self.output_once(out)?;
            }
        }
    }

    fn drain_output(&mut self, out: &mut Vec<Packet>) -> windows::core::Result<()> {
        while self.output_once(out)? {}
        Ok(())
    }

    /// One ProcessOutput call. `false` when the encoder needs more input first.
    fn output_once(&mut self, out: &mut Vec<Packet>) -> windows::core::Result<bool> {
        // SAFETY: output buffer struct follows the MFT contract; the sample is released by
        // ManuallyDrop::into_inner below.
        unsafe {
            let sample = if self.provides_samples {
                None
            } else {
                let s = MFCreateSample()?;
                s.AddBuffer(&MFCreateMemoryBuffer(self.out_size)?)?;
                Some(s)
            };
            let mut buf = [MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: std::mem::ManuallyDrop::new(sample),
                dwStatus: 0,
                pEvents: std::mem::ManuallyDrop::new(None),
            }];
            let mut status = 0;
            let r = self.mft.ProcessOutput(0, &mut buf, &mut status);
            let sample = std::mem::ManuallyDrop::into_inner(std::mem::take(&mut buf[0].pSample));
            drop(std::mem::ManuallyDrop::into_inner(std::mem::take(
                &mut buf[0].pEvents,
            )));
            match r {
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(false),
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    // The encoder renegotiated its output type: take it as offered.
                    let t = self.mft.GetOutputAvailableType(0, 0)?;
                    self.mft.SetOutputType(0, &t, 0)?;
                    return Ok(true);
                }
                Err(e) => return Err(e),
                Ok(()) => {}
            }
            let Some(sample) = sample else {
                return Ok(true);
            };
            let pts = sample.GetSampleTime().unwrap_or(0);
            let contiguous = sample.ConvertToContiguousBuffer()?;
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            contiguous.Lock(&mut ptr, None, Some(&mut len))?;
            let bytes = std::slice::from_raw_parts(ptr, len as usize).to_vec();
            contiguous.Unlock()?;
            let (avcc, key, sps, pps) = to_avcc(&bytes);
            if sps.is_some() {
                self.sps = sps;
            }
            if pps.is_some() {
                self.pps = pps;
            }
            // Software encoder: parameter sets live in the output type, not in the stream.
            if self.sps.is_none()
                && let Ok(t) = self.mft.GetOutputCurrentType(0)
                && let Ok(size) = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER)
            {
                let mut header = vec![0u8; size as usize];
                if t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut header, None)
                    .is_ok()
                {
                    let (_, _, s, p) = to_avcc(&header);
                    self.sps = s;
                    self.pps = p;
                }
            }
            let key = key || sample.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0;
            if !avcc.is_empty() {
                out.push(Packet {
                    data: avcc.into(),
                    pts,
                    key,
                });
            }
            Ok(true)
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // Asynchronous (GPU) encoders run their own threads; they must be shut down explicitly,
        // or they may call back into a released object.
        if self.events.is_some() {
            // SAFETY: last use of the transform.
            unsafe {
                if let Ok(s) = self.mft.cast::<IMFShutdown>() {
                    let _ = s.Shutdown();
                }
            }
        }
    }
}

fn enumerate(hardware: bool) -> windows::core::Result<Vec<IMFActivate>> {
    let input = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: MFVideoFormat_NV12,
    };
    let output = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: MFVideoFormat_H264,
    };
    let flags = if hardware {
        MFT_ENUM_FLAG(MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0)
    } else {
        MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0)
    };
    let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: MFTEnumEx allocates an array of `count` activates with CoTaskMemAlloc; we take
    // ownership of each element and free the array.
    unsafe {
        MFTEnumEx(
            MFT_CATEGORY_VIDEO_ENCODER,
            flags,
            Some(&input),
            Some(&output),
            &mut list,
            &mut count,
        )?;
        let mut out = Vec::new();
        for i in 0..count as usize {
            if let Some(a) = std::ptr::read(list.add(i)) {
                out.push(a);
            }
        }
        if !list.is_null() {
            windows::Win32::System::Com::CoTaskMemFree(Some(list as *const _));
        }
        Ok(out)
    }
}

fn friendly_name(a: &IMFActivate) -> String {
    let mut buf = [0u16; 256];
    let mut len = 0u32;
    // SAFETY: fixed buffer, length reported by the call.
    match unsafe { a.GetString(&MFT_FRIENDLY_NAME_Attribute, &mut buf, Some(&mut len)) } {
        Ok(()) => String::from_utf16_lossy(&buf[..len as usize]),
        Err(_) => "H.264-Encoder".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A moving gradient, encoded on the software and (if present) the GPU encoder.
    #[test]
    fn encodes_frames_into_keyframed_packets() {
        startup().unwrap();
        let (w, h, fps) = (320u32, 180u32, 30u32);
        for hw in [false, true] {
            let cfg = EncoderConfig {
                width: w,
                height: h,
                fps,
                bitrate: 1_000_000,
            };
            let mut enc = match Encoder::new(&cfg, hw) {
                Ok(e) => e,
                Err(e) if hw => {
                    eprintln!("no GPU encoder here: {e}");
                    continue;
                }
                Err(e) => panic!("software encoder: {e}"),
            };
            let mut packets = Vec::new();
            let mut frame = vec![0u8; (w * h * 3 / 2) as usize];
            for i in 0..90i64 {
                for (n, v) in frame.iter_mut().enumerate() {
                    *v = ((n as i64 + i * 3) % 200 + 16) as u8;
                }
                enc.encode(
                    &frame,
                    i * 10_000_000 / i64::from(fps),
                    10_000_000 / i64::from(fps),
                    &mut packets,
                )
                .unwrap();
            }
            eprintln!(
                "{} gpu={} packets={} keys={}",
                enc.name,
                enc.hardware,
                packets.len(),
                packets.iter().filter(|p| p.key).count()
            );
            assert!(
                packets.len() >= 60,
                "{} ({}): {} packets",
                enc.name,
                enc.hardware,
                packets.len()
            );
            assert!(packets[0].key, "stream starts with a keyframe");
            assert!(
                packets.iter().filter(|p| p.key).count() >= 2,
                "keyframe at least every second"
            );
            assert!(
                enc.sps.is_some() && enc.pps.is_some(),
                "parameter sets for the MP4 header"
            );
            assert!(
                packets.windows(2).all(|p| p[0].pts <= p[1].pts),
                "no reordering"
            );
        }
    }
}
