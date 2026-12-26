//! Минимальная безопасная обёртка над системной библиотекой `libpulse-simple`.
//! Используется для низкой задержки и точного выбора устройств PipeWire/PulseAudio по имени.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::ptr;

#[repr(C)]
struct PaSimple {
    _private: [u8; 0],
}

#[repr(C)]
struct PaSampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

#[repr(C)]
struct PaBufferAttr {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

const PA_SAMPLE_FLOAT32LE: c_int = 5;
const PA_STREAM_PLAYBACK: c_int = 1;
const PA_STREAM_RECORD: c_int = 2;

#[link(name = "pulse-simple")]
unsafe extern "C" {
    fn pa_simple_new(
        server: *const c_char,
        name: *const c_char,
        dir: c_int,
        dev: *const c_char,
        stream_name: *const c_char,
        ss: *const PaSampleSpec,
        map: *const c_void,
        attr: *const PaBufferAttr,
        error: *mut c_int,
    ) -> *mut PaSimple;

    fn pa_simple_free(s: *mut PaSimple);
    fn pa_simple_read(s: *mut PaSimple, data: *mut c_void, bytes: usize, error: *mut c_int)
        -> c_int;
    fn pa_simple_write(
        s: *mut PaSimple,
        data: *const c_void,
        bytes: usize,
        error: *mut c_int,
    ) -> c_int;
}

#[link(name = "pulse")]
unsafe extern "C" {
    fn pa_strerror(error: c_int) -> *const c_char;
}

fn pulse_error_string(code: c_int) -> String {
    unsafe {
        let ptr = pa_strerror(code);
        if ptr.is_null() {
            return format!("PulseAudio error code {code}");
        }
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

pub struct PulseStream {
    handle: *mut PaSimple,
}

// PaSimple безопасно перемещать между потоками, пока им владеет один поток.
unsafe impl Send for PulseStream {}

impl PulseStream {
    pub fn new_record(
        app_name: &str,
        stream_name: &str,
        device_name: Option<&str>,
        sample_rate: u32,
        channels: u8,
        chunk_frames: usize,
    ) -> Result<Self, String> {
        let frame_bytes = channels as usize * std::mem::size_of::<f32>();
        let frag_bytes = (chunk_frames * frame_bytes) as u32;
        let attr = PaBufferAttr {
            maxlength: frag_bytes * 4,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: frag_bytes,
        };

        Self::open(
            PA_STREAM_RECORD,
            app_name,
            stream_name,
            device_name,
            sample_rate,
            channels,
            &attr,
        )
    }

    pub fn new_playback(
        app_name: &str,
        stream_name: &str,
        device_name: Option<&str>,
        sample_rate: u32,
        channels: u8,
        chunk_frames: usize,
    ) -> Result<Self, String> {
        let frame_bytes = channels as usize * std::mem::size_of::<f32>();
        let chunk_bytes = (chunk_frames * frame_bytes) as u32;
        let target_bytes = chunk_bytes * 4;
        let attr = PaBufferAttr {
            maxlength: target_bytes * 2,
            tlength: target_bytes,
            // prebuf = 0 предотвращает зависание воспроизведения в ожидании полного буфера на PipeWire.
            prebuf: 0,
            minreq: chunk_bytes,
            fragsize: u32::MAX,
        };

        Self::open(
            PA_STREAM_PLAYBACK,
            app_name,
            stream_name,
            device_name,
            sample_rate,
            channels,
            &attr,
        )
    }

    fn open(
        direction: c_int,
        app_name: &str,
        stream_name: &str,
        device_name: Option<&str>,
        sample_rate: u32,
        channels: u8,
        attr: &PaBufferAttr,
    ) -> Result<Self, String> {
        let c_app = CString::new(app_name).map_err(|_| "Некорректное имя приложения")?;
        let c_stream = CString::new(stream_name).map_err(|_| "Некорректное имя потока")?;
        let c_device = match device_name {
            Some(name) if !name.is_empty() => {
                Some(CString::new(name).map_err(|_| "Некорректное имя аудиоустройства")?)
            }
            _ => None,
        };

        let spec = PaSampleSpec {
            format: PA_SAMPLE_FLOAT32LE,
            rate: sample_rate,
            channels,
        };

        let mut error_code: c_int = 0;
        let handle = unsafe {
            pa_simple_new(
                ptr::null(),
                c_app.as_ptr(),
                direction,
                c_device
                    .as_ref()
                    .map_or(ptr::null(), |value| value.as_ptr()),
                c_stream.as_ptr(),
                &spec,
                ptr::null(),
                attr,
                &mut error_code,
            )
        };

        if handle.is_null() {
            return Err(pulse_error_string(error_code));
        }

        Ok(Self { handle })
    }

    pub fn read_f32(&mut self, samples: &mut [f32]) -> Result<(), String> {
        let mut error_code: c_int = 0;
        let byte_len = std::mem::size_of_val(samples);
        let result = unsafe {
            pa_simple_read(
                self.handle,
                samples.as_mut_ptr() as *mut c_void,
                byte_len,
                &mut error_code,
            )
        };

        if result < 0 {
            return Err(pulse_error_string(error_code));
        }
        Ok(())
    }

    pub fn write_f32(&mut self, samples: &[f32]) -> Result<(), String> {
        let mut error_code: c_int = 0;
        let byte_len = std::mem::size_of_val(samples);
        let result = unsafe {
            pa_simple_write(
                self.handle,
                samples.as_ptr() as *const c_void,
                byte_len,
                &mut error_code,
            )
        };

        if result < 0 {
            return Err(pulse_error_string(error_code));
        }
        Ok(())
    }
}

impl Drop for PulseStream {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                pa_simple_free(self.handle);
            }
            self.handle = ptr::null_mut();
        }
    }
}
