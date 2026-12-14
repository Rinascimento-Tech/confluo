package it.farnararo.confluo.data

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val ENC_PREFIX = "enc:v1:"
private const val GCM_IV_BYTES = 12
private const val GCM_TAG_BITS = 128
private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
private const val KEY_ALIAS = "confluo_session_master_key"

data class DecryptedSecret(
    val value: String,
    val needsMigration: Boolean,
)

interface SecretCipher {
    fun encrypt(plaintext: String): String
    fun decrypt(stored: String): DecryptedSecret
}

class AesGcmSecretCipher(
    private val keyProvider: () -> SecretKey,
) : SecretCipher {

    override fun encrypt(plaintext: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, keyProvider())
        val iv = cipher.iv
        require(iv != null && iv.size == GCM_IV_BYTES) { "Unexpected GCM IV length" }
        val ciphertext = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val combined = ByteArray(iv.size + ciphertext.size)
        System.arraycopy(iv, 0, combined, 0, iv.size)
        System.arraycopy(ciphertext, 0, combined, iv.size, ciphertext.size)
        return ENC_PREFIX + Base64.getEncoder().encodeToString(combined)
    }

    override fun decrypt(stored: String): DecryptedSecret {
        if (!stored.startsWith(ENC_PREFIX)) {
            return DecryptedSecret(value = stored, needsMigration = true)
        }
        val payload = stored.removePrefix(ENC_PREFIX)
        val combined = try {
            Base64.getDecoder().decode(payload)
        } catch (err: IllegalArgumentException) {
            throw GeneralSecurityException("Invalid encrypted secret encoding", err)
        }
        if (combined.size <= GCM_IV_BYTES) {
            throw GeneralSecurityException("Encrypted secret payload is truncated")
        }
        val iv = combined.copyOfRange(0, GCM_IV_BYTES)
        val ciphertext = combined.copyOfRange(GCM_IV_BYTES, combined.size)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, keyProvider(), GCMParameterSpec(GCM_TAG_BITS, iv))
        val plaintext = cipher.doFinal(ciphertext)
        return DecryptedSecret(
            value = String(plaintext, Charsets.UTF_8),
            needsMigration = false,
        )
    }

    companion object {
        fun generatePassphrase(random: SecureRandom = SecureRandom()): String {
            val bytes = ByteArray(32)
            random.nextBytes(bytes)
            return Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
        }
    }
}

class AndroidKeyStoreSecretCipher(
    private val alias: String = KEY_ALIAS,
) : SecretCipher {

    private val delegate = AesGcmSecretCipher(keyProvider = ::getOrCreateSecretKey)

    override fun encrypt(plaintext: String): String = delegate.encrypt(plaintext)

    override fun decrypt(stored: String): DecryptedSecret = delegate.decrypt(stored)

    @Synchronized
    private fun getOrCreateSecretKey(): SecretKey {
        val keyStore = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        val existing = keyStore.getKey(alias, null) as? SecretKey
        if (existing != null) return existing

        val keyGenerator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            alias,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .build()
        keyGenerator.init(spec)
        return keyGenerator.generateKey()
    }
}
