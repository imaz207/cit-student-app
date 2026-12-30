//! Local Tauri plugin for CIT Student's Android integration.
//!
//! The plugin is intentionally Rust-first: the Svelte frontend never talks to
//! `plugin:cit-mobile|*` directly. Desktop builds compile a small stub so the
//! same `src-tauri` code can depend on this crate on every platform.

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod jni_util;
pub mod secret_store;

#[cfg(target_os = "android")]
pub use android::{
    background_sync_set_enabled, background_sync_trigger_now, files_dir, notify_now,
    reminders_replace, CitMobile,
};
#[cfg(not(target_os = "android"))]
pub use desktop::CitMobile;
#[cfg(target_os = "android")]
pub use jni_util::{cache_context, cache_ndk_context};

#[cfg(target_os = "android")]
pub use secret_store::AndroidSecretStore;

/// Access the [`CitMobile`] plugin state managed by Tauri.
pub trait CitMobileExt<R: Runtime> {
    fn cit_mobile(&self) -> &CitMobile<R>;
}

impl<R: Runtime, T: Manager<R>> CitMobileExt<R> for T {
    fn cit_mobile(&self) -> &CitMobile<R> {
        self.state::<CitMobile<R>>().inner()
    }
}

/// Registers the native plugin. Must be added before the app `.setup` hook so
/// `app.cit_mobile()` is available there.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("cit-mobile")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let mobile = android::init(app, api)?;
            #[cfg(not(target_os = "android"))]
            let mobile = desktop::init(app, api)?;
            app.manage(mobile);
            Ok(())
        })
        .build()
}
