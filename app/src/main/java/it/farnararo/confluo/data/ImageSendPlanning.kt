package it.farnararo.confluo.data

import kotlin.math.max
import kotlin.math.roundToInt

private const val GIF_MIME_TYPE = "image/gif"
private const val JPEG_MIME_TYPE = "image/jpeg"

internal fun shouldReencodeImage(sourceMimeType: String?, quality: PhotoSendQuality): Boolean {
    if (quality == PhotoSendQuality.ORIGINAL) return false
    return !GIF_MIME_TYPE.equals(sourceMimeType, ignoreCase = true)
}

internal fun targetImageDimensions(width: Int, height: Int, maxLongEdgePx: Int): Pair<Int, Int> {
    val longEdge = max(width, height)
    if (longEdge <= maxLongEdgePx) return width to height
    val scale = maxLongEdgePx.toDouble() / longEdge
    return max(1, (width * scale).roundToInt()) to max(1, (height * scale).roundToInt())
}

internal fun decodeSampleSize(longEdgePx: Int, maxLongEdgePx: Int): Int {
    var sampleSize = 1
    while (longEdgePx / (sampleSize * 2) >= maxLongEdgePx) sampleSize *= 2
    return sampleSize
}

internal fun jpegFileName(fileName: String): String {
    val extensionIndex = fileName.lastIndexOf('.')
    val baseName = if (extensionIndex > 0) fileName.substring(0, extensionIndex) else fileName
    return "$baseName.jpg"
}

internal fun reencodedFileName(sourceName: String): String {
    val jpegName = jpegFileName(sourceName)
    return if (jpegName == sourceName) "sent_$jpegName" else jpegName
}

internal fun sourceFitsBounds(
    sampleSize: Int,
    decodedWidth: Int,
    decodedHeight: Int,
    targetWidth: Int,
    targetHeight: Int,
): Boolean = sampleSize == 1 && decodedWidth == targetWidth && decodedHeight == targetHeight

internal fun preferSourceOverReencoded(
    sourceMimeType: String?,
    sourceFitsBounds: Boolean,
    sourceSizeBytes: Long,
    reencodedSizeBytes: Long,
): Boolean =
    JPEG_MIME_TYPE.equals(sourceMimeType, ignoreCase = true) &&
        sourceFitsBounds &&
        reencodedSizeBytes >= sourceSizeBytes
