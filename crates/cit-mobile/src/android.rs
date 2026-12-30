//! Android bridge around the Kotlin `app.cit.mobile.CitMobilePlugin`.

use serde::{de::DeserializeOwned, Serialize};
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

const PLUGIN_IDENTIFIER: &str = "app.cit.mobile";
const PLUGIN_CLASS: &str = "CitMobilePlugin";

pub struct CitMobile<R: Runtime> {
    handle: PluginHandle<R>,
}

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<CitMobile<R>, Box<dyn std::error::Error>> {
    let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, PLUGIN_CLASS)?;
    // The Activity process has Tauri's ndk_context ready; cache it so JNI
    // helpers work from any thread and survive after the Activity is gone.
    let _ = crate::jni_util::cache_ndk_context();
    Ok(CitMobile { handle })
}

impl<R: Runtime> CitMobile<R> {
    /// Runs a native plugin command. Must never be called on the Android main
    /// thread: use it from async commands or blocking worker threads.
    pub fn run<T: DeserializeOwned>(
        &self,
        command: &str,
        payload: impl Serialize,
    ) -> Result<T, String> {
        self.handle
            .run_mobile_plugin::<T>(command, payload)
            .map_err(|e| e.to_string())
    }

    /// Async variant for use inside Tauri async commands.
    pub async fn run_async<T: DeserializeOwned>(
        &self,
        command: &str,
        payload: impl Serialize,
    ) -> Result<T, String> {
        self.handle
            .run_mobile_plugin_async::<T>(command, payload)
            .await
            .map_err(|e| e.to_string())
    }
}

/// Direct JNI helpers for Kotlin singletons shared with background workers.
#[cfg(target_os = "android")]
mod native {
    use std::path::PathBuf;

    use cit_core::error::CoreError;
    use jni::objects::{JString, JValue};

    use crate::jni_util::{load_class, with_env, with_env_msg};

    const REMINDER_SCHEDULER: &str = "app.cit.mobile.ReminderScheduler";
    const BACKGROUND_SCHEDULER: &str = "app.cit.mobile.BackgroundSyncScheduler";
    const NOTIFIER: &str = "app.cit.mobile.Notifier";

    /// App-private files directory (same path Tauri uses for the app data).
    pub fn files_dir() -> Result<PathBuf, CoreError> {
        with_env(|env, context| {
            let file = env
                .call_method(context, "getFilesDir", "()Ljava/io/File;", &[])?
                .l()?;
            let jpath = env
                .call_method(&file, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                .l()?;
            let path_str: String = env.get_string(&JString::from(jpath))?.into();
            Ok(PathBuf::from(path_str))
        })
    }

    /// Replaces the scheduled local reminder alarms with `schedule_json`
    /// (an array of `{id, at, channel, title, body}`).
    pub fn reminders_replace(schedule_json: &str) -> Result<(), String> {
        with_env_msg(|env, context| {
            let class = load_class(env, context, REMINDER_SCHEDULER)?;
            let jjson = env.new_string(schedule_json)?;
            env.call_static_method(
                class,
                "replace",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(context), JValue::Object(&jjson)],
            )?;
            Ok(())
        })
    }

    pub fn background_sync_set_enabled(enabled: bool) -> Result<(), String> {
        with_env_msg(|env, context| {
            let class = load_class(env, context, BACKGROUND_SCHEDULER)?;
            env.call_static_method(
                class,
                "setEnabled",
                "(Landroid/content/Context;Z)V",
                &[
                    JValue::Object(context),
                    JValue::Bool(if enabled { 1 } else { 0 }),
                ],
            )?;
            Ok(())
        })
    }

    pub fn background_sync_trigger_now() -> Result<(), String> {
        with_env_msg(|env, context| {
            let class = load_class(env, context, BACKGROUND_SCHEDULER)?;
            env.call_static_method(
                class,
                "triggerNow",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context)],
            )?;
            Ok(())
        })
    }

    pub fn notify_now(id: i32, channel: &str, title: &str, body: &str) -> Result<(), String> {
        with_env_msg(|env, context| {
            let class = load_class(env, context, NOTIFIER)?;
            let jchannel = env.new_string(channel)?;
            let jtitle = env.new_string(title)?;
            let jbody = env.new_string(body)?;
            env.call_static_method(
                class,
                "show",
                "(Landroid/content/Context;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Object(context),
                    JValue::Int(id),
                    JValue::Object(&jchannel),
                    JValue::Object(&jtitle),
                    JValue::Object(&jbody),
                ],
            )?;
            Ok(())
        })
    }
}

#[cfg(target_os = "android")]
pub use native::*;
