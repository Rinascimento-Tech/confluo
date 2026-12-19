package it.farnararo.confluo.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PhotoSendQualityTest {

    @Test
    fun standardDefinitionPresetValues() {
        assertEquals("SD", PhotoSendQuality.SD.label)
        assertEquals(1600, PhotoSendQuality.SD.maxLongEdgePx)
        assertEquals(75, PhotoSendQuality.SD.jpegQuality)
    }

    @Test
    fun highDefinitionPresetValues() {
        assertEquals("HD", PhotoSendQuality.HD.label)
        assertEquals(4096, PhotoSendQuality.HD.maxLongEdgePx)
        assertEquals(90, PhotoSendQuality.HD.jpegQuality)
    }

    @Test
    fun originalPresetHasNoProcessingLimits() {
        assertEquals("Originale", PhotoSendQuality.ORIGINAL.label)
        assertNull(PhotoSendQuality.ORIGINAL.maxLongEdgePx)
        assertNull(PhotoSendQuality.ORIGINAL.jpegQuality)
    }

    @Test
    fun parsesEveryStoredPresetName() {
        PhotoSendQuality.entries.forEach { quality ->
            assertEquals(quality, photoSendQualityFromStored(quality.name))
        }
    }

    @Test
    fun missingStoredValueDefaultsToHighDefinition() {
        assertEquals(PhotoSendQuality.HD, photoSendQualityFromStored(null))
    }

    @Test
    fun unknownStoredValueDefaultsToHighDefinition() {
        assertEquals(PhotoSendQuality.HD, photoSendQualityFromStored("garbage"))
        assertEquals(PhotoSendQuality.HD, photoSendQualityFromStored(""))
        assertEquals(PhotoSendQuality.HD, photoSendQualityFromStored("sd"))
    }
}
