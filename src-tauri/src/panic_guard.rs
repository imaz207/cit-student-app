//! Panic boundary helpers for JNI/FFI entry points.
//!
//! Unwinding must never cross an `extern "system"` JNI boundary; release builds
//! use `panic = "unwind"` so these guards can catch a panic and return a safe
//! fallback instead of aborting the process.

/// Runs `f`, returning `None` if it panics. The panic is already isolated and
/// must not be re-thrown across FFI.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) fn guard_panic<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_panic_returns_some_for_normal_completion() {
        assert_eq!(guard_panic(|| 42), Some(42));
    }

    #[test]
    fn guard_panic_isolates_panics_instead_of_unwinding() {
        let caught = guard_panic(|| -> i32 { panic!("simulated FFI panic") });
        assert_eq!(caught, None);
        // Execution continues normally after a caught panic.
        assert_eq!(guard_panic(|| "ok"), Some("ok"));
    }
}
