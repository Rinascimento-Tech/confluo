package it.farnararo.confluo.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ImageSendPlanningTest {

    @Test
    fun originalQualityNeverReencodes() {
        listOf("image/jpeg", "image/png", "image/heic", null).forEach { mimeType ->
            assertFalse(shouldReencodeImage(mimeType, PhotoSendQuality.ORIGINAL))
        }
    }

    @Test
    fun gifPassesThroughInEveryPreset() {
        PhotoSendQuality.entries.forEach { quality ->
            assertFalse(shouldReencodeImage("image/gif", quality))
            assertFalse(shouldReencodeImage("IMAGE/GIF", quality))
        }
    }

    @Test
    fun nonGifFormatsAreReencodedInStandardAndHighDefinition() {
        listOf("image/jpeg", "image/png", "image/webp", "image/heic", "image/heif", null).forEach { mimeType ->
            assertTrue(shouldReencodeImage(mimeType, PhotoSendQuality.SD))
            assertTrue(shouldReencodeImage(mimeType, PhotoSendQuality.HD))
        }
    }

    @Test
    fun targetDimensionsKeepSmallerImages() {
        assertEquals(800 to 600, targetImageDimensions(800, 600, 1600))
        assertEquals(1600 to 900, targetImageDimensions(1600, 900, 1600))
        assertEquals(900 to 1600, targetImageDimensions(900, 1600, 1600))
    }

    @Test
    fun targetDimensionsScaleLandscapeByLongEdge() {
        assertEquals(1600 to 1200, targetImageDimensions(4000, 3000, 1600))
    }

    @Test
    fun targetDimensionsScalePortraitByLongEdge() {
        assertEquals(1200 to 1600, targetImageDimensions(3000, 4000, 1600))
    }

    @Test
    fun targetDimensionsRoundToNearest() {
        assertEquals(1600 to 1067, targetImageDimensions(3000, 2000, 1600))
        assertEquals(4096 to 2304, targetImageDimensions(8000, 4500, 4096))
    }

    @Test
    fun targetDimensionsNeverDropBelowOnePixel() {
        assertEquals(1 to 1600, targetImageDimensions(1, 10000, 1600))
    }

    @Test
    fun sampleSizeIsLargestPowerOfTwoKeepingLongEdgeAtOrAboveTarget() {
        assertEquals(2, decodeSampleSize(4000, 1600))
        assertEquals(4, decodeSampleSize(8000, 1600))
        assertEquals(2, decodeSampleSize(12000, 4096))
    }

    @Test
    fun sampleSizeIsOneWhenImageFitsTarget() {
        assertEquals(1, decodeSampleSize(1600, 1600))
        assertEquals(1, decodeSampleSize(1000, 1600))
    }

    @Test
    fun jpegFileNameReplacesLastExtension() {
        assertEquals("IMG_1.jpg", jpegFileName("IMG_1.HEIC"))
        assertEquals("photo.jpg", jpegFileName("photo.jpeg"))
        assertEquals("a.b.jpg", jpegFileName("a.b.png"))
    }

    @Test
    fun jpegFileNameAppendsWhenNoExtension() {
        assertEquals("allegato_1.jpg", jpegFileName("allegato_1"))
    }

    @Test
    fun jpegFileNameTreatsLeadingDotAsNoExtension() {
        assertEquals(".hidden.jpg", jpegFileName(".hidden"))
    }

    @Test
    fun prefersSourceWhenJpegFitsAndReencodedIsNotSmaller() {
        assertTrue(preferSourceOverReencoded("image/jpeg", true, 1000, 1000))
        assertTrue(preferSourceOverReencoded("IMAGE/JPEG", true, 1000, 1500))
    }

    @Test
    fun prefersReencodedWhenSmaller() {
        assertFalse(preferSourceOverReencoded("image/jpeg", true, 1000, 999))
    }

    @Test
    fun prefersReencodedWhenSourceExceedsBounds() {
        assertFalse(preferSourceOverReencoded("image/jpeg", false, 1000, 2000))
    }

    @Test
    fun prefersReencodedWhenSourceIsNotJpeg() {
        assertFalse(preferSourceOverReencoded("image/png", true, 1000, 2000))
        assertFalse(preferSourceOverReencoded(null, true, 1000, 2000))
    }

    @Test
    fun reencodedFileNamePrefixesWhenJpegNameCollidesWithSource() {
        assertEquals("sent_a.jpg", reencodedFileName("a.jpg"))
    }

    @Test
    fun reencodedFileNameReplacesOtherExtensions() {
        assertEquals("a.jpg", reencodedFileName("a.png"))
        assertEquals("a.jpg", reencodedFileName("a.jpeg"))
    }

    @Test
    fun reencodedFileNameAppendsExtensionWhenMissing() {
        assertEquals("a.jpg", reencodedFileName("a"))
    }

    @Test
    fun reencodedFileNameKeepsLeadingDotName() {
        assertEquals(".hidden.jpg", reencodedFileName(".hidden"))
    }

    @Test
    fun sourceFitsBoundsWhenNothingWasSampledOrScaled() {
        assertTrue(sourceFitsBounds(1, 800, 600, 800, 600))
    }

    @Test
    fun sourceDoesNotFitBoundsWhenSampled() {
        assertFalse(sourceFitsBounds(2, 800, 600, 800, 600))
    }

    @Test
    fun sourceDoesNotFitBoundsWhenScaled() {
        assertFalse(sourceFitsBounds(1, 2000, 1000, 1600, 800))
    }
}
