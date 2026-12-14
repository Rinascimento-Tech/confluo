package it.farnararo.confluo.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.GeneralSecurityException
import java.security.SecureRandom
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

class SecretCipherTest {

    private fun generateTestKey(): SecretKey =
        KeyGenerator.getInstance("AES").apply { init(256, SecureRandom()) }.generateKey()

    @Test
    fun encryptAndDecryptRoundTrip() {
        val key = generateTestKey()
        val cipher = AesGcmSecretCipher(keyProvider = { key })

        val encrypted = cipher.encrypt("syt_access_token_example")
        assertTrue(encrypted.startsWith("enc:v1:"))
        assertFalse(encrypted.contains("syt_access_token_example"))

        val decrypted = cipher.decrypt(encrypted)
        assertEquals("syt_access_token_example", decrypted.value)
        assertFalse(decrypted.needsMigration)
    }

    @Test
    fun encryptUsesFreshIvEachCall() {
        val key = generateTestKey()
        val cipher = AesGcmSecretCipher(keyProvider = { key })

        val first = cipher.encrypt("same-secret")
        val second = cipher.encrypt("same-secret")
        assertNotEquals(first, second)
        assertEquals("same-secret", cipher.decrypt(first).value)
        assertEquals("same-secret", cipher.decrypt(second).value)
    }

    @Test
    fun decryptFlagsLegacyPlaintextForMigration() {
        val key = generateTestKey()
        val cipher = AesGcmSecretCipher(keyProvider = { key })

        val result = cipher.decrypt("legacy_plaintext_token")
        assertEquals("legacy_plaintext_token", result.value)
        assertTrue(result.needsMigration)
    }

    @Test(expected = GeneralSecurityException::class)
    fun decryptRejectsWrongKey() {
        val cipher1 = AesGcmSecretCipher(keyProvider = { generateTestKey() })
        val cipher2 = AesGcmSecretCipher(keyProvider = { generateTestKey() })

        val encrypted = cipher1.encrypt("top-secret")
        cipher2.decrypt(encrypted)
    }

    @Test(expected = GeneralSecurityException::class)
    fun decryptRejectsTamperedCiphertext() {
        val key = generateTestKey()
        val cipher = AesGcmSecretCipher(keyProvider = { key })

        val encrypted = cipher.encrypt("top-secret")
        val lastChar = if (encrypted.last() == 'A') 'B' else 'A'
        cipher.decrypt(encrypted.dropLast(1) + lastChar)
    }

    @Test
    fun generatePassphraseProducesHighEntropyDistinctValues() {
        val p1 = AesGcmSecretCipher.generatePassphrase()
        val p2 = AesGcmSecretCipher.generatePassphrase()
        assertTrue(p1.length >= 43)
        assertNotEquals(p1, p2)
    }
}
