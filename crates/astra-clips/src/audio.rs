//! Game audio: only the sound of the game process (Windows process loopback), never the
//! microphone, Discord or other programs. Kept as raw PCM in the ring buffer (~190 KB/s) and
//! turned into AAC only when a clip is saved.

/// Sample rate of the ring buffer and of clips.
pub const RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;

#[cfg(windows)]
pub use imp::*;

#[cfg(windows)]
mod imp {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;

    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::{BLOB, COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
    use windows::Win32::System::Variant::VT_BLOB;
    use windows::core::{IUnknown, Interface, implement};

    use super::{CHANNELS, RATE};
    use crate::buffer::AudioChunk;

    /// Current time on the capture clock (QPC in 100 ns units, like frame timestamps).
    pub fn now_100ns() -> i64 {
        let (mut count, mut freq) = (0i64, 0i64);
        // SAFETY: plain out-parameters.
        unsafe {
            let _ = windows::Win32::System::Performance::QueryPerformanceCounter(&mut count);
            let _ = windows::Win32::System::Performance::QueryPerformanceFrequency(&mut freq);
        }
        (count as i128 * 10_000_000 / i128::from(freq.max(1))) as i64
    }

    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Activated(HANDLE);

    impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
        fn ActivateCompleted(
            &self,
            _op: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>,
        ) -> windows::core::Result<()> {
            // SAFETY: the event handle lives until the activation is awaited.
            unsafe { SetEvent(self.0) }
        }
    }

    fn format() -> WAVEFORMATEX {
        WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * u32::from(CHANNELS) * 2,
            nBlockAlign: CHANNELS * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        }
    }

    /// Audio client capturing what `pid` and its child processes play.
    fn process_loopback(pid: u32) -> windows::core::Result<IAudioClient> {
        // SAFETY: the activation parameters outlive the (awaited) asynchronous activation.
        unsafe {
            let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
                ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
                Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                    ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                        TargetProcessId: pid,
                        ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                    },
                },
            };
            // ManuallyDrop: PROPVARIANT's Drop would free the blob, which points at `params` on the stack.
            let prop = std::mem::ManuallyDrop::new(PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                        vt: VT_BLOB,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: PROPVARIANT_0_0_0 {
                            blob: BLOB {
                                cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                                pBlobData: (&raw mut params).cast(),
                            },
                        },
                    }),
                },
            });
            let done = CreateEventW(None, false, false, None)?;
            let handler: IActivateAudioInterfaceCompletionHandler = Activated(done).into();
            let op = ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
                &IAudioClient::IID,
                Some(&*prop),
                &handler,
            )?;
            if WaitForSingleObject(done, 5_000) != WAIT_OBJECT_0 {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            let _ = windows::Win32::Foundation::CloseHandle(done);
            let mut hr = windows::core::HRESULT(0);
            let mut unknown: Option<IUnknown> = None;
            op.GetActivateResult(&mut hr, &mut unknown)?;
            hr.ok()?;
            unknown
                .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?
                .cast()
        }
    }

    /// Captures the game's sound until `stop` is set; chunks of about 10 ms go to `out`.
    /// Returns when the process is gone, on error, or on stop.
    pub fn capture(
        pid: u32,
        stop: Arc<AtomicBool>,
        out: Sender<AudioChunk>,
    ) -> windows::core::Result<()> {
        // SAFETY: COM objects are used on this thread only; buffers are copied before release.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let client = process_loopback(pid)?;
            let fmt = format();
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
                2_000_000,
                0,
                &fmt,
                None,
            )?;
            let event = CreateEventW(None, false, false, None)?;
            client.SetEventHandle(event)?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            while !stop.load(Ordering::Relaxed) {
                let _ = WaitForSingleObject(event, 100);
                loop {
                    let mut data = std::ptr::null_mut();
                    let (mut frames, mut flags, mut qpc) = (0u32, 0u32, 0u64);
                    match capture.GetBuffer(
                        &mut data,
                        &mut frames,
                        &mut flags,
                        None,
                        Some(&mut qpc),
                    ) {
                        Ok(()) => {}
                        Err(e) if e.code() == AUDCLNT_S_BUFFER_EMPTY => break,
                        Err(e) => {
                            let _ = client.Stop();
                            return Err(e);
                        }
                    }
                    if frames == 0 {
                        let _ = capture.ReleaseBuffer(0);
                        break;
                    }
                    let n = frames as usize * usize::from(CHANNELS);
                    let pcm: Arc<[i16]> = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        vec![0i16; n].into()
                    } else {
                        std::slice::from_raw_parts(data.cast::<i16>(), n).into()
                    };
                    capture.ReleaseBuffer(frames)?;
                    let pts = if qpc != 0 {
                        qpc as i64
                    } else {
                        now_100ns() - i64::from(frames) * 10_000_000 / i64::from(RATE)
                    };
                    if out.send(AudioChunk { pts, pcm }).is_err() {
                        let _ = client.Stop();
                        return Ok(());
                    }
                }
            }
            let _ = client.Stop();
            let _ = windows::Win32::Foundation::CloseHandle(event);
            Ok(())
        }
    }

    /// PCM (interleaved stereo, [`RATE`]) → raw AAC-LC frames of 1024 samples each.
    pub fn encode_aac(pcm: &[i16]) -> windows::core::Result<Vec<Vec<u8>>> {
        // SAFETY: COM objects owned here; sample buffers are copied in and out.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let input = MFT_REGISTER_TYPE_INFO {
                guidMajorType: MFMediaType_Audio,
                guidSubtype: MFAudioFormat_PCM,
            };
            let output = MFT_REGISTER_TYPE_INFO {
                guidMajorType: MFMediaType_Audio,
                guidSubtype: MFAudioFormat_AAC,
            };
            let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut count = 0u32;
            MFTEnumEx(
                MFT_CATEGORY_AUDIO_ENCODER,
                MFT_ENUM_FLAG_SYNCMFT,
                Some(&input),
                Some(&output),
                &mut list,
                &mut count,
            )?;
            let mut activates = Vec::new();
            for i in 0..count as usize {
                if let Some(a) = std::ptr::read(list.add(i)) {
                    activates.push(a);
                }
            }
            if !list.is_null() {
                windows::Win32::System::Com::CoTaskMemFree(Some(list as *const _));
            }
            let mft: IMFTransform = activates
                .first()
                .ok_or_else(|| windows::core::Error::from(MF_E_TOPO_CODEC_NOT_FOUND))?
                .ActivateObject()?;
            let out_t = MFCreateMediaType()?;
            out_t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            out_t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            out_t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            out_t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
            out_t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, u32::from(CHANNELS))?;
            out_t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?; // 192 kbit/s
            out_t.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?; // raw frames, as MP4 wants them
            let in_t = MFCreateMediaType()?;
            in_t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            in_t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
            in_t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            in_t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
            in_t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, u32::from(CHANNELS))?;
            in_t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, u32::from(CHANNELS) * 2)?;
            in_t.SetUINT32(
                &MF_MT_AUDIO_AVG_BYTES_PER_SECOND,
                RATE * u32::from(CHANNELS) * 2,
            )?;
            mft.SetOutputType(0, &out_t, 0)?;
            mft.SetInputType(0, &in_t, 0)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            let info = mft.GetOutputStreamInfo(0)?;
            let out_size = info.cbSize.max(8192);
            let mut frames = Vec::new();
            let pull = |frames: &mut Vec<Vec<u8>>| -> windows::core::Result<()> {
                loop {
                    let s = MFCreateSample()?;
                    s.AddBuffer(&MFCreateMemoryBuffer(out_size)?)?;
                    let mut buf = [MFT_OUTPUT_DATA_BUFFER {
                        dwStreamID: 0,
                        pSample: std::mem::ManuallyDrop::new(Some(s)),
                        dwStatus: 0,
                        pEvents: std::mem::ManuallyDrop::new(None),
                    }];
                    let mut status = 0;
                    let r = mft.ProcessOutput(0, &mut buf, &mut status);
                    let sample =
                        std::mem::ManuallyDrop::into_inner(std::mem::take(&mut buf[0].pSample));
                    drop(std::mem::ManuallyDrop::into_inner(std::mem::take(
                        &mut buf[0].pEvents,
                    )));
                    match r {
                        Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                        Err(e) => return Err(e),
                        Ok(()) => {}
                    }
                    if let Some(sample) = sample {
                        let b = sample.ConvertToContiguousBuffer()?;
                        let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
                        b.Lock(&mut p, None, Some(&mut len))?;
                        if len > 0 {
                            frames.push(std::slice::from_raw_parts(p, len as usize).to_vec());
                        }
                        b.Unlock()?;
                    }
                }
            };
            // Feed in 100 ms pieces.
            let mut time = 0i64;
            for chunk in pcm.chunks(RATE as usize / 10 * usize::from(CHANNELS)) {
                let bytes = chunk.len() * 2;
                let b = MFCreateMemoryBuffer(bytes as u32)?;
                let mut p = std::ptr::null_mut();
                b.Lock(&mut p, None, None)?;
                std::ptr::copy_nonoverlapping(chunk.as_ptr().cast::<u8>(), p, bytes);
                b.Unlock()?;
                b.SetCurrentLength(bytes as u32)?;
                let s = MFCreateSample()?;
                s.AddBuffer(&b)?;
                let dur =
                    (chunk.len() / usize::from(CHANNELS)) as i64 * 10_000_000 / i64::from(RATE);
                s.SetSampleTime(time)?;
                s.SetSampleDuration(dur)?;
                time += dur;
                mft.ProcessInput(0, &s, 0)?;
                pull(&mut frames)?;
            }
            mft.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
            pull(&mut frames)?;
            Ok(frames)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn one_second_of_tone_becomes_about_47_aac_frames() {
            let pcm: Vec<i16> = (0..RATE as usize)
                .flat_map(|i| {
                    let v = ((i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin()
                        * 8000.0) as i16;
                    [v, v]
                })
                .collect();
            let frames = encode_aac(&pcm).unwrap();
            assert!((44..=50).contains(&frames.len()), "{}", frames.len());
            assert!(frames.iter().all(|f| !f.is_empty() && f.len() < 2000));
        }

        #[test]
        fn loopback_of_a_missing_process_fails_cleanly() {
            let (tx, _rx) = std::sync::mpsc::channel();
            let stop = Arc::new(AtomicBool::new(true));
            // Either refused at activation or returns right away because stop is set.
            let _ = capture(0xFFFF_FFF0, stop, tx);
        }
    }
}
