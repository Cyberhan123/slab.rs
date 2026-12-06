use core::ffi::{c_char, c_void};
use std::cell::RefCell;
use std::ffi::CStr;
use std::sync::{Arc, Mutex};

use crate::Llama;

thread_local! {
    /// Set on a thread that wants the warning and error lines the native
    /// libraries log on it collected while a call runs.
    static NATIVE_LOG_COLLECTOR: RefCell<Option<Arc<Mutex<Vec<String>>>>> =
        const { RefCell::new(None) };
}

/// Runs `f` and returns what it gives together with the warning and error lines
/// llama.cpp and GGML logged on the calling thread meanwhile. The lines still
/// go to `tracing`. A call that fails only says so through its return value
/// (`llama_model_quantize`), so this is where its reason comes from.
pub(crate) fn collect_native_warnings<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let collected = Arc::new(Mutex::new(Vec::new()));
    NATIVE_LOG_COLLECTOR.with(|slot| *slot.borrow_mut() = Some(Arc::clone(&collected)));
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            let _ = NATIVE_LOG_COLLECTOR.try_with(|slot| *slot.borrow_mut() = None);
        }
    }
    let _clear = Clear;

    let value = f();
    let lines = collected.lock().map(|lines| lines.clone()).unwrap_or_default();
    (value, lines)
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GgmlLogLevel {
    None,
    Debug,
    Info,
    Warn,
    Error,
    Cont,
    Unknown(slab_llama_sys::ggml_log_level),
}

impl From<slab_llama_sys::ggml_log_level> for GgmlLogLevel {
    fn from(level: slab_llama_sys::ggml_log_level) -> Self {
        match level {
            slab_llama_sys::ggml_log_level_GGML_LOG_LEVEL_NONE => Self::None,
            slab_llama_sys::ggml_log_level_GGML_LOG_LEVEL_DEBUG => Self::Debug,
            slab_llama_sys::ggml_log_level_GGML_LOG_LEVEL_INFO => Self::Info,
            slab_llama_sys::ggml_log_level_GGML_LOG_LEVEL_WARN => Self::Warn,
            slab_llama_sys::ggml_log_level_GGML_LOG_LEVEL_ERROR => Self::Error,
            slab_llama_sys::ggml_log_level_GGML_LOG_LEVEL_CONT => Self::Cont,
            other => Self::Unknown(other),
        }
    }
}

impl Llama {
    /// Redirect native llama.cpp and GGML logs into `tracing`.
    ///
    /// Runs for every library load: the callbacks are globals inside the
    /// native libraries, so a library that was unloaded and loaded again
    /// starts with the default one.
    pub fn install_logging_hooks(&self) {
        self.install_llama_logging_hook();
        self.install_ggml_logging_hook();
    }

    fn install_llama_logging_hook(&self) {
        match self.lib.llama_log_set.as_ref() {
            Ok(llama_log_set) => unsafe {
                llama_log_set(Some(llama_logging_trampoline), std::ptr::null_mut());
            },
            Err(error) => {
                tracing::debug!(
                    target: "slab_llama::ffi",
                    error = %error,
                    "llama log callback symbol is unavailable"
                );
            }
        }
    }

    fn install_ggml_logging_hook(&self) {
        match self.lib.ggml_log_set.as_ref() {
            Ok(ggml_log_set) => unsafe {
                ggml_log_set(Some(ggml_logging_trampoline), std::ptr::null_mut());
            },
            Err(error) => {
                tracing::debug!(
                    target: "slab_llama::ffi",
                    error = %error,
                    "llama-local ggml log callback symbol is unavailable"
                );
            }
        }
    }
}

unsafe extern "C" fn llama_logging_trampoline(
    level: slab_llama_sys::ggml_log_level,
    text: *const c_char,
    _: *mut c_void,
) {
    emit_native_log(NativeLogSource::Llama, level, text);
}

unsafe extern "C" fn ggml_logging_trampoline(
    level: slab_llama_sys::ggml_log_level,
    text: *const c_char,
    _: *mut c_void,
) {
    emit_native_log(NativeLogSource::Ggml, level, text);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum NativeLogSource {
    Llama,
    Ggml,
}

macro_rules! emit_ggml_log {
    ($target:literal, $level:expr, $text:expr) => {{
        let text = $text.trim_end();
        match $level {
            GgmlLogLevel::None | GgmlLogLevel::Cont => {
                tracing::trace!(target: $target, "{}", text);
            }
            GgmlLogLevel::Debug => {
                tracing::debug!(target: $target, "{}", text);
            }
            GgmlLogLevel::Info => {
                tracing::info!(target: $target, "{}", text);
            }
            GgmlLogLevel::Warn => {
                tracing::warn!(target: $target, "{}", text);
            }
            GgmlLogLevel::Error => {
                tracing::error!(target: $target, "{}", text);
            }
            GgmlLogLevel::Unknown(native_level) => {
                tracing::warn!(
                    target: $target,
                    native_level,
                    message = %text,
                    "native log callback received unknown log level"
                );
            }
        }
    }};
}

fn emit_native_log(
    source: NativeLogSource,
    level: slab_llama_sys::ggml_log_level,
    text: *const c_char,
) {
    if text.is_null() {
        match source {
            NativeLogSource::Llama => {
                tracing::error!(
                    target: "slab_llama::ffi::llama",
                    "native log callback received null text"
                );
            }
            NativeLogSource::Ggml => {
                tracing::error!(
                    target: "slab_llama::ffi::ggml",
                    "native log callback received null text"
                );
            }
        }
        return;
    }

    let level = GgmlLogLevel::from(level);
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();

    if matches!(level, GgmlLogLevel::Warn | GgmlLogLevel::Error) {
        NATIVE_LOG_COLLECTOR.with(|slot| {
            if let Some(collected) = slot.borrow().as_ref()
                && let Ok(mut lines) = collected.lock()
            {
                lines.push(text.trim_end().to_owned());
            }
        });
    }

    match source {
        NativeLogSource::Llama => emit_ggml_log!("slab_llama::ffi::llama", level, text),
        NativeLogSource::Ggml => emit_ggml_log!("slab_llama::ffi::ggml", level, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emit(level: slab_llama_sys::ggml_log_level, text: &std::ffi::CStr) {
        emit_native_log(NativeLogSource::Llama, level, text.as_ptr());
    }

    #[test]
    fn native_warnings_are_collected_on_the_calling_thread_only() {
        use slab_llama_sys::{
            ggml_log_level_GGML_LOG_LEVEL_ERROR, ggml_log_level_GGML_LOG_LEVEL_INFO,
            ggml_log_level_GGML_LOG_LEVEL_WARN,
        };
        let warning = std::ffi::CString::new("quantize: running out of disk\n").expect("cstring");
        let info = std::ffi::CString::new("loading 290 tensors").expect("cstring");

        let (other_thread, lines) = collect_native_warnings(|| {
            emit(ggml_log_level_GGML_LOG_LEVEL_ERROR, &warning);
            emit(ggml_log_level_GGML_LOG_LEVEL_INFO, &info);
            let warning = warning.clone();
            std::thread::spawn(move || {
                collect_native_warnings(|| emit(ggml_log_level_GGML_LOG_LEVEL_WARN, &warning))
            })
        });

        // Warning and error lines only, and without their line break.
        assert_eq!(lines, ["quantize: running out of disk"]);
        // What another thread logs meanwhile is that thread's, not this call's.
        assert_eq!(other_thread.join().expect("other thread").1, ["quantize: running out of disk"]);
    }
}
