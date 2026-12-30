//! Desktop stub for the mobile plugin. All mobile features are gated with
//! `cfg(target_os = "android")` in the app crate.

use std::marker::PhantomData;

use tauri::{plugin::PluginApi, AppHandle, Runtime};

pub struct CitMobile<R: Runtime> {
    // `fn() -> R` keeps the stub `Send + Sync` regardless of `R`.
    _marker: PhantomData<fn() -> R>,
}

pub fn init<R: Runtime, C: serde::de::DeserializeOwned>(
    _app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> Result<CitMobile<R>, Box<dyn std::error::Error>> {
    Ok(CitMobile {
        _marker: PhantomData,
    })
}
