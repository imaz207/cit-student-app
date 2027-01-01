//! Small JNI helpers shared by the Android secret store and native bridge.
//!
//! Classes are resolved through the application's own class loader
//! (`Context.getClassLoader().loadClass(...)`) rather than `FindClass`, so the
//! calls work from any native thread (Tokio workers, WorkManager threads,
//! lifecycle callbacks) instead of only from threads started by the app.
//!
//! Tauri's `ndk_context` is only initialised when the Activity starts (and
//! panics if read before that). A WorkManager/BootReceiver cold process has no
//! Activity, so the JavaVM pointer and a global reference to the Android
//! context are cached in this module: during plugin setup from `ndk_context`,
//! or from the `Context` passed by Kotlin to `NativeBridge.runBackgroundSync`.

#![cfg(target_os = "android")]

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use cit_core::error::CoreError;
use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::sys::jobject;
use jni::{JNIEnv, JavaVM};

static CACHED_VM: OnceLock<usize> = OnceLock::new();
static CACHED_CONTEXT: OnceLock<Mutex<Option<GlobalRef>>> = OnceLock::new();

fn store_context(
    env: &mut JNIEnv,
    context: &JObject,
    vm_ptr: usize,
) -> Result<(), jni::errors::Error> {
    if vm_ptr != 0 {
        let _ = CACHED_VM.set(vm_ptr);
    }
    let global = env.new_global_ref(context)?;
    let slot = CACHED_CONTEXT.get_or_init(|| Mutex::new(None));
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(global);
    Ok(())
}

/// Caches the JavaVM pointer and a global reference to the Android application
/// context supplied by a Kotlin caller (works in cold background processes).
pub fn cache_context(env: &mut JNIEnv, context: &JObject) -> Result<(), jni::errors::Error> {
    let vm_ptr = env
        .get_java_vm()
        .map(|vm| vm.get_java_vm_pointer() as usize)
        .unwrap_or(0);
    store_context(env, context, vm_ptr)
}

/// Caches the context and JavaVM from Tauri's `ndk_context`. Must only be
/// called from the Activity process (plugin/Android app setup), never from a
/// cold background process where `ndk_context` is not initialised.
pub fn cache_ndk_context() -> Result<(), CoreError> {
    // `ndk_context::android_context()` panics when called before the Activity
    // initialises it; isolate that panic so a plugin/setup call stays safe.
    let android_context =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(ndk_context::android_context))
            .map_err(|_| CoreError::secret("Android context is not ready"))?;
    let vm_ptr = android_context.vm();
    let context_ptr = android_context.context();
    if vm_ptr.is_null() || context_ptr.is_null() {
        return Err(CoreError::secret("Android context is not ready"));
    }
    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }
        .map_err(|e| CoreError::secret(format!("JavaVM unavailable: {e}")))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| CoreError::secret(format!("JNI attach failed: {e}")))?;
    let context = unsafe { JObject::from_raw(context_ptr as jobject) };
    store_context(&mut env, &context, vm_ptr as usize)
        .map_err(|e| CoreError::secret(format!("JNI context cache failed: {e}")))
}

/// Attaches the current thread to the JVM and runs `f` with the cached Android
/// application context.
pub fn with_env<T>(
    f: impl for<'local> FnOnce(&mut JNIEnv<'local>, &JObject<'local>) -> Result<T, jni::errors::Error>,
) -> Result<T, CoreError> {
    let vm_ptr = match CACHED_VM.get().copied() {
        Some(ptr) if ptr != 0 => ptr as *mut c_void,
        _ => return Err(CoreError::secret("Android context is not ready")),
    };
    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }
        .map_err(|e| CoreError::secret(format!("JavaVM unavailable: {e}")))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| CoreError::secret(format!("JNI attach failed: {e}")))?;

    let slot = CACHED_CONTEXT.get_or_init(|| Mutex::new(None));
    let guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    let Some(global) = guard.as_ref() else {
        return Err(CoreError::secret("Android context is not ready"));
    };
    let context = env
        .new_local_ref(global.as_obj())
        .map_err(|e| CoreError::secret(format!("JNI local ref failed: {e}")))?;
    f(&mut env, &context).map_err(|e| CoreError::secret(format!("JNI call failed: {e}")))
}

/// Like [`with_env`] but returns a plain string error for JNI entry points.
pub fn with_env_msg<T>(
    f: impl for<'local> FnOnce(&mut JNIEnv<'local>, &JObject<'local>) -> Result<T, jni::errors::Error>,
) -> Result<T, String> {
    with_env(f).map_err(|e| e.to_string())
}

/// Resolves an app class (dot-separated name) using the app class loader.
pub fn load_class<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject<'local>,
    class_name: &str,
) -> Result<JClass<'local>, jni::errors::Error> {
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let jname = env.new_string(class_name)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&jname)],
        )?
        .l()?;
    Ok(JClass::from(class))
}
