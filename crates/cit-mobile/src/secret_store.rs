//! Android secret storage backed by Android Keystore (AES-256-GCM) and
//! private SharedPreferences.
//!
//! The Rust side calls the static Kotlin helpers in `app.cit.mobile.SecretStore`
//! directly through JNI instead of going through Tauri's mobile plugin
//! dispatch: reading whether a PIN exists is needed synchronously during app
//! setup on the main thread, and the plugin bridge dispatches to that same
//! main thread (which would deadlock). SharedPreferences and Keystore calls
//! are safe off the UI thread.

#[cfg(target_os = "android")]
mod android {
    use cit_core::error::CoreError;
    use cit_core::secrets::SecretStore;
    use jni::objects::{JString, JValue};

    use crate::jni_util::{load_class, with_env};

    const SECRET_STORE_CLASS: &str = "app.cit.mobile.SecretStore";

    /// Secret store using the Android Keystore master key. Each value is stored
    /// encrypted with a fresh random IV; the Keystore key never leaves the
    /// device and is not backed up.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct AndroidSecretStore;

    impl SecretStore for AndroidSecretStore {
        fn get(&self, key: &str) -> Result<Option<String>, CoreError> {
            with_env(|env, context| {
                let class = load_class(env, context, SECRET_STORE_CLASS)?;
                let jkey = env.new_string(key)?;
                let result = env.call_static_method(
                    class,
                    "get",
                    "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(context), JValue::Object(&jkey)],
                )?;
                let obj = result.l()?;
                if obj.is_null() {
                    return Ok(None);
                }
                let jstr = JString::from(obj);
                let value: String = env.get_string(&jstr)?.into();
                Ok(Some(value))
            })
        }

        fn set(&self, key: &str, value: &str) -> Result<(), CoreError> {
            with_env(|env, context| {
                let class = load_class(env, context, SECRET_STORE_CLASS)?;
                let jkey = env.new_string(key)?;
                let jvalue = env.new_string(value)?;
                env.call_static_method(
                    class,
                    "set",
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V",
                    &[
                        JValue::Object(context),
                        JValue::Object(&jkey),
                        JValue::Object(&jvalue),
                    ],
                )?;
                Ok(())
            })
        }

        fn delete(&self, key: &str) -> Result<(), CoreError> {
            with_env(|env, context| {
                let class = load_class(env, context, SECRET_STORE_CLASS)?;
                let jkey = env.new_string(key)?;
                env.call_static_method(
                    class,
                    "delete",
                    "(Landroid/content/Context;Ljava/lang/String;)V",
                    &[JValue::Object(context), JValue::Object(&jkey)],
                )?;
                Ok(())
            })
        }
    }
}

#[cfg(target_os = "android")]
pub use android::AndroidSecretStore;
