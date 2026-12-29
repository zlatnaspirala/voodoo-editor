//! Native Windows MP4 decoding through Media Foundation's Source Reader.
//! COM and Media Foundation interfaces remain on the worker thread; only owned RGBA
//! frames cross to the editor/render thread.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

static NEXT_VIDEO_SEQUENCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub sequence: u64,
    pub rgba8: Vec<u8>,
}

pub struct VideoPlayback {
    receiver: Receiver<Result<VideoFrame, String>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl VideoPlayback {
    pub fn start(path: PathBuf, looping: bool) -> Result<Self, String> {
        if !path.is_file() {
            return Err(format!("Video file not found: {}", path.display()));
        }
        let (sender, receiver) = mpsc::sync_channel(2);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("voodoo-video-decode".into())
            .spawn(move || decode_worker(path, looping, worker_stop, sender))
            .map_err(|error| format!("Could not create video decoder thread: {error}"))?;
        Ok(Self { receiver, stop, worker: Some(worker) })
    }

    /// Start native Windows webcam capture. An optional device ID accepts a numeric
    /// device index or a case-insensitive friendly-name match; None selects the first camera.
    pub fn start_webcam(device_id: Option<String>) -> Result<Self, String> {
        let (sender, receiver) = mpsc::sync_channel(2);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("voodoo-webcam-capture".into())
            .spawn(move || webcam_worker(device_id, worker_stop, sender))
            .map_err(|error| format!("Could not create webcam capture thread: {error}"))?;
        Ok(Self { receiver, stop, worker: Some(worker) })
    }

    /// Drain queued frames and return only the newest one, keeping GPU uploads bounded.
    pub fn try_latest_frame(&mut self) -> Result<Option<VideoFrame>, String> {
        let mut newest = None;
        loop {
            match self.receiver.try_recv() {
                Ok(Ok(frame)) => newest = Some(frame),
                Ok(Err(error)) => return Err(error),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        Ok(newest)
    }
}

impl Drop for VideoPlayback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn send_error(sender: &SyncSender<Result<VideoFrame, String>>, error: impl ToString) {
    let message = error.to_string();
    let _ = sender.try_send(Err(message));
}

fn decode_worker(
    path: PathBuf,
    looping: bool,
    stop: Arc<AtomicBool>,
    sender: SyncSender<Result<VideoFrame, String>>,
) {
    unsafe {
        if let Err(error) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
            send_error(&sender, format!("COM initialization failed: {error}"));
            return;
        }
        if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            send_error(&sender, format!("Media Foundation startup failed: {error}"));
            CoUninitialize();
            return;
        }

        let result = decode_loop(&path, looping, &stop, &sender);
        if let Err(error) = result {
            send_error(&sender, error);
        }

        let _ = MFShutdown();
        CoUninitialize();
    }
}

fn decode_loop(
    path: &PathBuf,
    looping: bool,
    stop: &AtomicBool,
    sender: &SyncSender<Result<VideoFrame, String>>,
) -> Result<(), String> {
    // SAFETY: this worker has initialized COM and Media Foundation. The UTF-16
    // path is NUL-terminated, and decoded buffer memory is copied only while its
    // Media Foundation buffer remains locked and after its reported length is checked.
    unsafe {
        loop {
            if stop.load(Ordering::Acquire) {
                break;
            }
            let wide_path: Vec<u16> = {
                use std::os::windows::ffi::OsStrExt;
                path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
            };
            // The Source Reader does not enable its video processor by default. Without
            // this flag, common H.264 MP4 streams can reject RGB32 because the decoder's
            // native output is typically a YUV format such as NV12.
            let mut reader_attributes = None;
            MFCreateAttributes(&mut reader_attributes, 1)
                .map_err(|error| format!("Could not create Media Foundation reader attributes: {error}"))?;
            let reader_attributes = reader_attributes
                .ok_or_else(|| "Media Foundation returned no reader attributes".to_string())?;
            reader_attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
                .map_err(|error| format!("Could not enable Media Foundation video processing: {error}"))?;
            let reader = MFCreateSourceReaderFromURL(PCWSTR(wide_path.as_ptr()), &reader_attributes)
                .map_err(|error| format!("Media Foundation could not open '{}': {error}", path.display()))?;
            let output_type = MFCreateMediaType()
                .map_err(|error| format!("Could not create video output type: {error}"))?;
            output_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|error| format!("Could not select video stream: {error}"))?;
            output_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                .map_err(|error| format!("Could not request RGB32 video frames: {error}"))?;
            output_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(|error| format!("Could not set RGB32 interlace mode: {error}"))?;
            reader.SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &output_type)
                .map_err(|error| format!("Could not configure MP4 decoder output as RGB32 (video processing enabled): {error}"))?;
            let current_type = reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
                .map_err(|error| format!("Could not query decoded video dimensions: {error}"))?;
            let packed_size = current_type.GetUINT64(&MF_MT_FRAME_SIZE)
                .map_err(|error| format!("Video stream has no frame-size metadata: {error}"))?;
            let width = (packed_size >> 32) as u32;
            let height = packed_size as u32;
            if width == 0 || height == 0 || width > 8192 || height > 8192 {
                return Err(format!("Unsupported decoded video dimensions: {width}x{height}"));
            }

            let mut first_timestamp = None;
            let playback_clock = Instant::now();
            loop {
                if stop.load(Ordering::Acquire) {
                    return Ok(());
                }
                let mut stream_flags = 0u32;
                let mut timestamp = 0i64;
                let mut sample = None;
                reader.ReadSample(
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                    0,
                    None,
                    Some(&mut stream_flags),
                    Some(&mut timestamp),
                    Some(&mut sample),
                ).map_err(|error| format!("MP4 frame decode failed: {error}"))?;

                if (stream_flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    break;
                }
                let Some(sample) = sample else { continue; };
                let buffer = sample.ConvertToContiguousBuffer()
                    .map_err(|error| format!("Could not access decoded video frame: {error}"))?;
                let mut data_ptr = std::ptr::null_mut();
                let mut current_length = 0u32;
                buffer.Lock(&mut data_ptr, None, Some(&mut current_length))
                    .map_err(|error| format!("Could not lock decoded video frame: {error}"))?;
                let expected = width as usize * height as usize * 4;
                let rgba_result = if data_ptr.is_null() || (current_length as usize) < expected {
                    Err(format!(
                        "Decoded RGB32 frame buffer is too small ({} bytes; expected at least {expected})",
                        current_length
                    ))
                } else {
                    let source = std::slice::from_raw_parts(data_ptr, expected);
                    let mut rgba = Vec::with_capacity(expected);
                    for pixel in source.chunks_exact(4) {
                        // Media Foundation RGB32 is byte-ordered B, G, R, X.
                        rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
                    }
                    Ok(rgba)
                };
                let unlock_result = buffer.Unlock();
                let rgba8 = rgba_result?;
                unlock_result.map_err(|error| format!("Could not unlock decoded video frame: {error}"))?;

                let origin = *first_timestamp.get_or_insert(timestamp);
                let elapsed_100ns = timestamp.saturating_sub(origin).max(0) as u64;
                let target = Duration::from_nanos(elapsed_100ns.saturating_mul(100));
                while playback_clock.elapsed() < target {
                    if stop.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    thread::sleep(Duration::from_millis(2).min(target.saturating_sub(playback_clock.elapsed())));
                }

                let sequence = NEXT_VIDEO_SEQUENCE.fetch_add(1, Ordering::Relaxed).max(1);
                let frame = VideoFrame { width, height, sequence, rgba8 };
                match sender.try_send(Ok(frame)) {
                    Ok(()) | Err(TrySendError::Full(_)) => {}
                    Err(TrySendError::Disconnected(_)) => return Ok(()),
                }
            }
            if !looping {
                break;
            }
        }
        Ok(())
    }
}

fn webcam_worker(
    device_id: Option<String>,
    stop: Arc<AtomicBool>,
    sender: SyncSender<Result<VideoFrame, String>>,
) {
    unsafe {
        if let Err(error) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
            send_error(&sender, format!("COM initialization failed: {error}"));
            return;
        }
        if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            send_error(&sender, format!("Media Foundation startup failed: {error}"));
            CoUninitialize();
            return;
        }
        if let Err(error) = webcam_capture_loop(device_id.as_deref(), &stop, &sender) {
            send_error(&sender, error);
        }
        let _ = MFShutdown();
        CoUninitialize();
    }
}

fn webcam_capture_loop(
    device_id: Option<&str>,
    stop: &AtomicBool,
    sender: &SyncSender<Result<VideoFrame, String>>,
) -> Result<(), String> {
    use windows::core::PWSTR;
    use windows::Win32::System::Com::CoTaskMemFree;

    unsafe {
        let mut device_attributes = None;
        MFCreateAttributes(&mut device_attributes, 1)
            .map_err(|error| format!("Could not create webcam device attributes: {error}"))?;
        let device_attributes = device_attributes
            .ok_or_else(|| "Media Foundation returned no webcam attributes".to_string())?;
        device_attributes.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        ).map_err(|error| format!("Could not select video-capture devices: {error}"))?;

        let mut devices: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut device_count = 0u32;
        MFEnumDeviceSources(&device_attributes, &mut devices, &mut device_count)
            .map_err(|error| format!("Could not enumerate webcam devices: {error}"))?;
        if device_count == 0 || devices.is_null() {
            return Err("No webcam devices are available. Check Windows camera privacy permissions and device connection.".into());
        }

        let requested_index = device_id.and_then(|value| value.trim().parse::<usize>().ok());
        let mut selected_index = requested_index.unwrap_or(0).min(device_count as usize - 1);
        let mut selected_name = String::new();
        for index in 0..device_count as usize {
            let Some(activation) = (*devices.add(index)).as_ref() else { continue; };
            let mut friendly_name = PWSTR::null();
            let mut name_len = 0u32;
            if activation.GetAllocatedString(
                &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME,
                &mut friendly_name,
                &mut name_len,
            ).is_ok() {
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(friendly_name.0, name_len as usize));
                CoTaskMemFree(Some(friendly_name.0 as *const _));
                if index == selected_index {
                    selected_name = name.clone();
                }
                if let Some(requested) = device_id {
                    if requested_index.is_none() && name.eq_ignore_ascii_case(requested.trim()) {
                        selected_index = index;
                        selected_name = name;
                        break;
                    }
                }
            }
        }

        let activation = (*devices.add(selected_index)).as_ref()
            .ok_or_else(|| "Selected webcam device could not be activated.".to_string())?
            .clone();
        for index in 0..device_count as usize {
            (*devices.add(index)).take();
        }
        CoTaskMemFree(Some(devices as *const _));

        let source: IMFMediaSource = activation.ActivateObject()
            .map_err(|error| format!("Could not activate webcam '{}': {error}", selected_name))?;
        let mut reader_attributes = None;
        MFCreateAttributes(&mut reader_attributes, 1)
            .map_err(|error| format!("Could not create webcam reader attributes: {error}"))?;
        let reader_attributes = reader_attributes
            .ok_or_else(|| "Media Foundation returned no webcam reader attributes".to_string())?;
        reader_attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|error| format!("Could not enable webcam RGB conversion: {error}"))?;
        let reader = MFCreateSourceReaderFromMediaSource(&source, &reader_attributes)
            .map_err(|error| format!("Could not create webcam frame reader: {error}"))?;

        let output_type = MFCreateMediaType()
            .map_err(|error| format!("Could not create webcam output type: {error}"))?;
        output_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|error| format!("Could not select webcam video stream: {error}"))?;
        output_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|error| format!("Could not request webcam RGB32 frames: {error}"))?;
        output_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(|error| format!("Could not set webcam interlace mode: {error}"))?;
        reader.SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &output_type)
            .map_err(|error| format!("Could not configure webcam RGB32 output: {error}"))?;
        let current_type = reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
            .map_err(|error| format!("Could not query webcam dimensions: {error}"))?;
        let packed_size = current_type.GetUINT64(&MF_MT_FRAME_SIZE)
            .map_err(|error| format!("Webcam has no frame-size metadata: {error}"))?;
        let width = (packed_size >> 32) as u32;
        let height = packed_size as u32;
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return Err(format!("Unsupported webcam dimensions: {width}x{height}"));
        }

        log::info!("[EditorVideo] Capturing webcam '{}' ({}x{}).", selected_name, width, height);
        while !stop.load(Ordering::Acquire) {
            let mut stream_flags = 0u32;
            let mut sample = None;
            reader.ReadSample(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                0,
                None,
                Some(&mut stream_flags),
                None,
                Some(&mut sample),
            ).map_err(|error| format!("Webcam frame capture failed: {error}"))?;
            if (stream_flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                break;
            }
            let Some(sample) = sample else { continue; };
            let buffer = sample.ConvertToContiguousBuffer()
                .map_err(|error| format!("Could not access webcam frame: {error}"))?;
            let mut data_ptr = std::ptr::null_mut();
            let mut current_length = 0u32;
            buffer.Lock(&mut data_ptr, None, Some(&mut current_length))
                .map_err(|error| format!("Could not lock webcam frame: {error}"))?;
            let expected = width as usize * height as usize * 4;
            let rgba_result = if data_ptr.is_null() || (current_length as usize) < expected {
                Err(format!("Webcam frame buffer is too small ({} bytes; expected {expected})", current_length))
            } else {
                let source_bytes = std::slice::from_raw_parts(data_ptr, expected);
                let mut rgba = Vec::with_capacity(expected);
                for pixel in source_bytes.chunks_exact(4) {
                    rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
                }
                Ok(rgba)
            };
            let unlock_result = buffer.Unlock();
            let rgba8 = rgba_result?;
            unlock_result.map_err(|error| format!("Could not unlock webcam frame: {error}"))?;
            let sequence = NEXT_VIDEO_SEQUENCE.fetch_add(1, Ordering::Relaxed).max(1);
            match sender.try_send(Ok(VideoFrame { width, height, sequence, rgba8 })) {
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => break,
            }
        }
        let _ = source.Shutdown();
        Ok(())
    }
}
