package it.farnararo.confluo.data

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.util.UUID

object AttachmentDownloader {
    suspend fun downloadToCache(
        context: Context,
        cacheKey: String,
        filename: String?,
        mimeType: String?,
        loader: suspend () -> ByteArray?,
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatchingUnlessCancelled {
            val cacheDir = File(context.cacheDir, "attachments").apply { mkdirs() }
            val targetFile = File(
                cacheDir,
                AttachmentPolicy.cacheFileName(cacheKey, filename, mimeType),
            )
            if (targetFile.exists() && targetFile.length() > 0L) {
                return@runCatchingUnlessCancelled targetFile
            }
            val bytes = loader()
                ?: throw IOException("Allegato non disponibile sul server")
            if (bytes.isEmpty()) {
                throw IOException("Allegato vuoto")
            }
            val tempFile = File(cacheDir, "${targetFile.name}.${UUID.randomUUID()}.tmp")
            try {
                tempFile.writeBytes(bytes)
                if (!tempFile.renameTo(targetFile)) {
                    tempFile.copyTo(targetFile, overwrite = true)
                    tempFile.delete()
                }
            } catch (e: Throwable) {
                tempFile.delete()
                throw e
            }
            targetFile
        }
    }

    fun openCachedFile(
        context: Context,
        file: File,
        mimeType: String?,
    ): Result<Unit> = runCatching {
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            file,
        )
        val resolvedMime = AttachmentPolicy.resolveMimeType(file.name, mimeType)
        val viewIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, resolvedMime)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val chooser = Intent.createChooser(viewIntent, file.name).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
    }

    suspend fun saveToDownloads(
        context: Context,
        sourceFile: File,
        filename: String?,
        mimeType: String?,
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatchingUnlessCancelled {
            val safeName = AttachmentPolicy.sanitizeFileName(filename, mimeType)
            val resolvedMime = AttachmentPolicy.resolveMimeType(safeName, mimeType)

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val resolver = context.contentResolver
                val values = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, safeName)
                    put(MediaStore.Downloads.MIME_TYPE, resolvedMime)
                    put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                    put(MediaStore.Downloads.IS_PENDING, 1)
                }
                val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                    ?: throw IOException("Impossibile creare il file in Download")
                try {
                    resolver.openOutputStream(uri)?.use { out ->
                        sourceFile.inputStream().use { input ->
                            input.copyTo(out)
                        }
                    } ?: throw IOException("Impossibile aprire il flusso di scrittura")
                    val done = ContentValues().apply {
                        put(MediaStore.Downloads.IS_PENDING, 0)
                    }
                    resolver.update(uri, done, null, null)
                    safeName
                } catch (e: Throwable) {
                    resolver.delete(uri, null, null)
                    throw e
                }
            } else {
                val downloadsDir = context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)
                    ?: File(context.filesDir, "downloads")
                downloadsDir.mkdirs()
                val target = resolveUniqueFile(downloadsDir, safeName)
                sourceFile.copyTo(target, overwrite = false)
                target.name
            }
        }
    }

    private fun resolveUniqueFile(dir: File, filename: String): File {
        var candidate = File(dir, filename)
        if (!candidate.exists()) return candidate
        val dot = filename.lastIndexOf('.')
        val stem = if (dot > 0) filename.substring(0, dot) else filename
        val ext = if (dot > 0) filename.substring(dot) else ""
        var counter = 1
        while (candidate.exists()) {
            candidate = File(dir, "$stem ($counter)$ext")
            counter++
        }
        return candidate
    }
}
