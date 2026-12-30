package app.cit.mobile

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Encrypted secret storage for the app's sensitive values (PIN hash, portal
 * session, saved portal passwords, AI API keys).
 *
 * A random AES-256 master key lives in the Android Keystore (hardware-backed
 * when available and never backed up). Every value is encrypted with
 * AES/GCM/NoPadding using a fresh 12-byte IV and stored as Base64(iv ||
 * ciphertext) in app-private SharedPreferences.
 *
 * Called from Rust through JNI (see cit-mobile/src/secret_store.rs).
 */
object SecretStore {
    private const val PREFS_NAME = "cit_secrets"
    private const val KEY_ALIAS = "cit-student-master-v1"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val GCM_TAG_BITS = 128
    private const val IV_BYTES = 12

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private fun keyStore(): KeyStore =
        KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun masterKey(): SecretKey {
        val ks = keyStore()
        (ks.getKey(KEY_ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    @JvmStatic
    @Synchronized
    fun get(context: Context, key: String): String? {
        val stored = prefs(context).getString(key, null) ?: return null
        return try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            if (raw.size <= IV_BYTES) return null
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(
                Cipher.DECRYPT_MODE,
                masterKey(),
                GCMParameterSpec(GCM_TAG_BITS, raw, 0, IV_BYTES),
            )
            val plain = cipher.doFinal(raw, IV_BYTES, raw.size - IV_BYTES)
            plain.toString(Charsets.UTF_8)
        } catch (_: Exception) {
            // Keystore key invalidated (e.g. restored backup or device reset)
            // or tampered value: treat the secret as absent instead of crashing.
            null
        }
    }

    @JvmStatic
    @Synchronized
    fun set(context: Context, key: String, value: String) {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, masterKey())
        val iv = cipher.iv
        check(iv.size == IV_BYTES) { "unexpected GCM IV size" }
        val encrypted = cipher.doFinal(value.toByteArray(Charsets.UTF_8))
        val blob = ByteArray(IV_BYTES + encrypted.size)
        System.arraycopy(iv, 0, blob, 0, IV_BYTES)
        System.arraycopy(encrypted, 0, blob, IV_BYTES, encrypted.size)
        val encoded = Base64.encodeToString(blob, Base64.NO_WRAP)
        check(prefs(context).edit().putString(key, encoded).commit()) {
            "failed to persist secret"
        }
    }

    @JvmStatic
    @Synchronized
    fun delete(context: Context, key: String) {
        prefs(context).edit().remove(key).commit()
    }
}
