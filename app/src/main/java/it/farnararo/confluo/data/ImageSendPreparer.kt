package it.farnararo.confluo.data

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.util.Log
import java.io.File

private const val LOG_TAG = "ConfluoMatrix"
private const val JPEG_MIME_TYPE = "image/jpeg"
private const val REENCODED_FILE_PREFIX = "sent_"

internal data class PreparedImage(
    val file: File,
    val mimeType: String?,
    val width: Int?,
    val height: Int?,
)

internal fun prepareImageForSend(
    source: File,
    sourceMimeType: String?,
    quality: PhotoSendQuality,
): PreparedImage {
    val untouched = PreparedImage(source, sourceMimeType, null, null)
    if (!shouldReencodeImage(sourceMimeType, quality)) return untouched
    val maxLongEdgePx = quality.maxLongEdgePx ?: return untouched
    val jpegQuality = quality.jpegQuality ?: return untouched
    val output = reencodedOutputFile(source)
    return runCatching { reencodeImage(source, sourceMimeType, output, maxLongEdgePx, jpegQuality) }
        .getOrElse { error ->
            Log.w(LOG_TAG, "Image compression failed, sending original", error)
            output.delete()
            untouched
        }
}

private fun reencodeImage(
    source: File,
    sourceMimeType: String?,
    output: File,
    maxLongEdgePx: Int,
    jpegQuality: Int,
): PreparedImage {
    val decoded = decodeOrientedBitmap(source, maxLongEdgePx)
    val decodedBitmap = decoded.bitmap
    val decodedWidth = decodedBitmap.width
    val decodedHeight = decodedBitmap.height
    val (targetWidth, targetHeight) = targetImageDimensions(decodedWidth, decodedHeight, maxLongEdgePx)
    val flattened = flattenOnWhite(decodedBitmap, targetWidth, targetHeight)
    decodedBitmap.recycle()
    try {
        output.outputStream().use { stream ->
            check(flattened.compress(Bitmap.CompressFormat.JPEG, jpegQuality, stream)) { "JPEG encoding failed" }
        }
    } finally {
        flattened.recycle()
    }
    val sourceFitsBounds = decoded.sampleSize == 1 && targetWidth == decodedWidth && targetHeight == decodedHeight
    if (preferSourceOverReencoded(sourceMimeType, sourceFitsBounds, source.length(), output.length())) {
        output.delete()
        return PreparedImage(source, sourceMimeType, decodedWidth, decodedHeight)
    }
    return PreparedImage(output, JPEG_MIME_TYPE, targetWidth, targetHeight)
}

private fun flattenOnWhite(bitmap: Bitmap, targetWidth: Int, targetHeight: Int): Bitmap {
    val flattened = Bitmap.createBitmap(targetWidth, targetHeight, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(flattened)
    canvas.drawColor(Color.WHITE)
    canvas.drawBitmap(
        bitmap,
        Rect(0, 0, bitmap.width, bitmap.height),
        Rect(0, 0, targetWidth, targetHeight),
        Paint(Paint.FILTER_BITMAP_FLAG),
    )
    return flattened
}

private fun reencodedOutputFile(source: File): File {
    val jpegName = jpegFileName(source.name)
    val outputName = if (jpegName == source.name) REENCODED_FILE_PREFIX + jpegName else jpegName
    return File(source.parentFile, outputName)
}
