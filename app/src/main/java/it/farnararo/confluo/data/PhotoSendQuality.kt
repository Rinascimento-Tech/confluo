package it.farnararo.confluo.data

enum class PhotoSendQuality(
    val label: String,
    val maxLongEdgePx: Int?,
    val jpegQuality: Int?,
) {
    SD("SD", 1600, 75),
    HD("HD", 4096, 90),
    ORIGINAL("Originale", null, null),
}

internal fun photoSendQualityFromStored(raw: String?): PhotoSendQuality =
    PhotoSendQuality.entries.firstOrNull { it.name == raw } ?: PhotoSendQuality.HD
