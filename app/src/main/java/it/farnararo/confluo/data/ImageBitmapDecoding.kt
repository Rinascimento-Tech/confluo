package it.farnararo.confluo.data

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.exifinterface.media.ExifInterface
import java.io.File
import kotlin.math.max

internal class DecodedBitmap(val bitmap: Bitmap, val sampleSize: Int)

internal fun decodeOrientedBitmap(source: File, maxLongEdgePx: Int): DecodedBitmap =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        decodeWithImageDecoder(source, maxLongEdgePx)
    } else {
        decodeWithBitmapFactory(source, maxLongEdgePx)
    }

@RequiresApi(Build.VERSION_CODES.P)
private fun decodeWithImageDecoder(source: File, maxLongEdgePx: Int): DecodedBitmap {
    var appliedSampleSize = 1
    val bitmap = ImageDecoder.decodeBitmap(ImageDecoder.createSource(source)) { decoder, info, _ ->
        appliedSampleSize = decodeSampleSize(max(info.size.width, info.size.height), maxLongEdgePx)
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        decoder.setTargetSampleSize(appliedSampleSize)
    }
    return DecodedBitmap(bitmap, appliedSampleSize)
}

private fun decodeWithBitmapFactory(source: File, maxLongEdgePx: Int): DecodedBitmap {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(source.absolutePath, bounds)
    require(bounds.outWidth > 0 && bounds.outHeight > 0) { "Unreadable image bounds" }
    val sampleSize = decodeSampleSize(max(bounds.outWidth, bounds.outHeight), maxLongEdgePx)
    val options = BitmapFactory.Options().apply { inSampleSize = sampleSize }
    val decoded = BitmapFactory.decodeFile(source.absolutePath, options) ?: error("Image decode failed")
    return DecodedBitmap(applyExifOrientation(decoded, readExifOrientation(source)), sampleSize)
}

private fun readExifOrientation(source: File): Int =
    ExifInterface(source.absolutePath)
        .getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)

private fun applyExifOrientation(bitmap: Bitmap, orientation: Int): Bitmap {
    val matrix = Matrix()
    when (orientation) {
        ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
        ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
        ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
        ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.postScale(-1f, 1f)
        ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.postScale(1f, -1f)
        ExifInterface.ORIENTATION_TRANSPOSE -> {
            matrix.postRotate(90f)
            matrix.postScale(-1f, 1f)
        }
        ExifInterface.ORIENTATION_TRANSVERSE -> {
            matrix.postRotate(270f)
            matrix.postScale(-1f, 1f)
        }
        else -> return bitmap
    }
    val oriented = Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
    if (oriented !== bitmap) bitmap.recycle()
    return oriented
}
