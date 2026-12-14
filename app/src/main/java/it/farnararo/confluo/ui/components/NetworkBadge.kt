package it.farnararo.confluo.ui.components

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import it.farnararo.confluo.model.BridgeNetwork
import it.farnararo.confluo.ui.theme.ConfluoBackground
import it.farnararo.confluo.ui.theme.ConfluoTextPrimary
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal object AvatarBitmapCache {
    private const val MAX_CACHE_KB = 8 * 1024 // 8 MB max for decoded avatar bitmaps
    private const val MAX_ENTRY_KB = 1024 // Avoid letting a single huge bitmap evict the whole cache

    private fun sizeKb(bitmap: ImageBitmap): Int {
        val bytes = bitmap.width.toLong() * bitmap.height.toLong() * 4L
        return ((bytes + 1023L) / 1024L).toInt().coerceAtLeast(1)
    }

    private val cache = object : LruCache<String, ImageBitmap>(MAX_CACHE_KB) {
        override fun sizeOf(key: String, value: ImageBitmap): Int = sizeKb(value)
    }

    fun get(key: String): ImageBitmap? = cache.get(key)

    fun put(key: String, bitmap: ImageBitmap) {
        if (sizeKb(bitmap) <= MAX_ENTRY_KB) {
            cache.put(key, bitmap)
        }
    }

    fun clear() {
        cache.evictAll()
    }
}

private fun decodeDownsampledBitmap(bytes: ByteArray, reqSizePx: Int): ImageBitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null

    var sampleSize = 1
    val target = reqSizePx.coerceAtLeast(1)
    val maxDim = (target * 4).coerceAtLeast(512)
    while (
        (bounds.outWidth / (sampleSize * 2) >= target &&
            bounds.outHeight / (sampleSize * 2) >= target) ||
        maxOf(bounds.outWidth, bounds.outHeight) / sampleSize > maxDim
    ) {
        sampleSize *= 2
    }
    val opts = BitmapFactory.Options().apply { inSampleSize = sampleSize }
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)?.asImageBitmap()
}

@Composable
fun UserAvatar(
    name: String,
    avatarUrl: String?,
    accentColor: Color,
    size: Dp = 48.dp,
    modifier: Modifier = Modifier,
    onLoadAvatar: (suspend (String) -> ByteArray?)? = null,
) {
    val initial = name.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "?"
    val avatarBg = accentColor.copy(alpha = 0.22f)
    val cleanUrl = avatarUrl?.trim()?.takeIf { it.isNotEmpty() }
    val targetPx = with(LocalDensity.current) { size.roundToPx().coerceAtLeast(64) }
    val cacheKey = cleanUrl?.let { "$it:$targetPx" }
    val cachedBitmap = remember(cacheKey) {
        cacheKey?.let { AvatarBitmapCache.get(it) }
    }
    val bitmap by produceState<ImageBitmap?>(initialValue = cachedBitmap, key1 = cleanUrl, key2 = targetPx) {
        if (cleanUrl == null || cacheKey == null) {
            value = null
            return@produceState
        }
        AvatarBitmapCache.get(cacheKey)?.let {
            value = it
            return@produceState
        }
        if (cleanUrl.startsWith("http://") || cleanUrl.startsWith("https://")) {
            value = null
            return@produceState
        }
        val bytes = onLoadAvatar?.invoke(cleanUrl)
        if (bytes == null || bytes.isEmpty()) {
            value = null
            return@produceState
        }
        val decoded = withContext(Dispatchers.Default) {
            decodeDownsampledBitmap(bytes, targetPx)
        }
        if (decoded != null) {
            AvatarBitmapCache.put(cacheKey, decoded)
        }
        value = decoded
    }

    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(avatarBg)
            .border(1.dp, accentColor.copy(alpha = 0.45f), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = initial,
            color = ConfluoTextPrimary,
            fontWeight = FontWeight.SemiBold,
            fontSize = (size.value * 0.4f).sp,
        )
        if (bitmap != null) {
            Image(
                bitmap = bitmap!!,
                contentDescription = name,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else if (cleanUrl != null && (cleanUrl.startsWith("http://") || cleanUrl.startsWith("https://"))) {
            AsyncImage(
                model = cleanUrl,
                contentDescription = name,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

@Composable
fun AvatarWithNetworkBadge(
    name: String,
    network: BridgeNetwork,
    avatarUrl: String? = null,
    size: Dp = 48.dp,
    modifier: Modifier = Modifier,
    onLoadAvatar: (suspend (String) -> ByteArray?)? = null,
) {
    Box(modifier = modifier.size(size)) {
        UserAvatar(
            name = name,
            avatarUrl = avatarUrl,
            accentColor = network.badgeColor,
            size = size,
            onLoadAvatar = onLoadAvatar,
        )

        Box(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .clip(RoundedCornerShape(6.dp))
                .background(network.badgeColor)
                .border(1.5.dp, ConfluoBackground, RoundedCornerShape(6.dp))
                .padding(horizontal = 4.dp, vertical = 1.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = network.shortLabel,
                color = Color.White,
                fontSize = 9.sp,
                fontWeight = FontWeight.Bold,
                lineHeight = 10.sp,
            )
        }
    }
}

@Composable
fun NetworkPill(
    network: BridgeNetwork,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(6.dp))
            .background(network.badgeColor.copy(alpha = 0.18f))
            .border(1.dp, network.badgeColor.copy(alpha = 0.4f), RoundedCornerShape(6.dp))
            .padding(horizontal = 6.dp, vertical = 2.dp),
    ) {
        Text(
            text = network.displayName,
            color = network.badgeColor,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

/**
 * Compact circular logo for a [BridgeNetwork] without text labels.
 * Draws a crisp vector emblem for the main messaging/social networks and falls back
 * to a compact centered abbreviation for other networks.
 */
@Composable
fun NetworkLogo(
    network: BridgeNetwork,
    size: Dp = 20.dp,
    modifier: Modifier = Modifier,
    contentDescription: String? = network.displayName,
) {
    val semanticsModifier = if (contentDescription != null) {
        Modifier.semantics { this.contentDescription = contentDescription }
    } else {
        Modifier
    }
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(network.badgeColor)
            .border(0.75.dp, Color.White.copy(alpha = 0.25f), CircleShape)
            .then(semanticsModifier),
        contentAlignment = Alignment.Center,
    ) {
        if (network.hasVectorLogo()) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawNetworkVectorLogo(network)
            }
        } else {
            val label = when (network) {
                BridgeNetwork.LINKEDIN -> "in"
                else -> network.shortLabel
            }
            val density = LocalDensity.current
            val fontSize = with(density) {
                val factor = if (label.length >= 3) 0.34f else 0.44f
                (size * factor).toSp()
            }
            Text(
                text = label,
                color = Color.White,
                fontSize = fontSize,
                lineHeight = fontSize,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
            )
        }
    }
}

private fun BridgeNetwork.hasVectorLogo(): Boolean = when (this) {
    BridgeNetwork.WHATSAPP,
    BridgeNetwork.TELEGRAM,
    BridgeNetwork.MESSENGER,
    BridgeNetwork.INSTAGRAM,
    BridgeNetwork.SIGNAL,
    BridgeNetwork.GOOGLE_MESSAGES,
    BridgeNetwork.DISCORD,
    BridgeNetwork.SLACK,
    BridgeNetwork.EMAIL,
    -> true
    else -> false
}

private fun DrawScope.drawNetworkVectorLogo(network: BridgeNetwork) {
    val w = size.width
    val h = size.height
    val fg = Color.White
    val bg = network.badgeColor

    when (network) {
        BridgeNetwork.WHATSAPP -> {
            // Speech-bubble outline with tail + stylized phone handset inside.
            val stroke = w * 0.085f
            val r = w * 0.31f
            val cx = w * 0.51f
            val cy = h * 0.49f
            drawCircle(
                color = fg,
                radius = r,
                center = Offset(cx, cy),
                style = Stroke(width = stroke),
            )
            val tail = Path().apply {
                moveTo(cx - r * 0.72f, cy + r * 0.62f)
                lineTo(w * 0.19f, h * 0.82f)
                lineTo(cx - r * 0.25f, cy + r * 0.88f)
                close()
            }
            drawPath(tail, color = fg)
            // Handset curve inside bubble.
            val handset = Path().apply {
                moveTo(w * 0.39f, h * 0.37f)
                quadraticTo(w * 0.38f, h * 0.59f, w * 0.62f, h * 0.62f)
            }
            drawPath(
                path = handset,
                color = fg,
                style = Stroke(width = w * 0.12f, cap = StrokeCap.Round),
            )
        }

        BridgeNetwork.TELEGRAM -> {
            // Classic paper plane pointing top-right.
            val plane = Path().apply {
                moveTo(w * 0.78f, h * 0.24f)
                lineTo(w * 0.18f, h * 0.49f)
                lineTo(w * 0.41f, h * 0.57f)
                lineTo(w * 0.65f, h * 0.75f)
                close()
            }
            drawPath(plane, color = fg)
            // Inner crease to give paper-plane depth.
            drawLine(
                color = bg,
                start = Offset(w * 0.41f, h * 0.57f),
                end = Offset(w * 0.74f, h * 0.28f),
                strokeWidth = w * 0.055f,
                cap = StrokeCap.Round,
            )
        }

        BridgeNetwork.MESSENGER -> {
            // Rounded speech bubble with lightning bolt cutout.
            val cx = w * 0.50f
            val cy = h * 0.48f
            val r = w * 0.33f
            drawCircle(color = fg, radius = r, center = Offset(cx, cy))
            val tail = Path().apply {
                moveTo(cx - r * 0.58f, cy + r * 0.68f)
                lineTo(w * 0.24f, h * 0.84f)
                lineTo(cx - r * 0.10f, cy + r * 0.88f)
                close()
            }
            drawPath(tail, color = fg)
            val bolt = Path().apply {
                moveTo(w * 0.33f, h * 0.56f)
                lineTo(w * 0.47f, h * 0.40f)
                lineTo(w * 0.54f, h * 0.48f)
                lineTo(w * 0.67f, h * 0.38f)
                lineTo(w * 0.53f, h * 0.54f)
                lineTo(w * 0.46f, h * 0.46f)
                close()
            }
            drawPath(bolt, color = bg)
        }

        BridgeNetwork.INSTAGRAM -> {
            // Rounded square camera frame + lens circle + flash dot.
            val stroke = w * 0.085f
            val inset = w * 0.23f
            val boxSize = w - inset * 2f
            drawRoundRect(
                color = fg,
                topLeft = Offset(inset, inset),
                size = Size(boxSize, boxSize),
                cornerRadius = CornerRadius(w * 0.16f, w * 0.16f),
                style = Stroke(width = stroke),
            )
            drawCircle(
                color = fg,
                radius = w * 0.135f,
                center = Offset(w * 0.5f, h * 0.5f),
                style = Stroke(width = stroke),
            )
            drawCircle(
                color = fg,
                radius = w * 0.048f,
                center = Offset(w * 0.64f, h * 0.36f),
            )
        }

        BridgeNetwork.SIGNAL -> {
            // Solid speech bubble inside a dashed outer ring.
            val cx = w * 0.50f
            val cy = h * 0.49f
            drawCircle(
                color = fg,
                radius = w * 0.34f,
                center = Offset(cx, cy),
                style = Stroke(
                    width = w * 0.065f,
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(w * 0.13f, w * 0.09f), 0f),
                ),
            )
            drawCircle(color = fg, radius = w * 0.22f, center = Offset(cx, cy))
            val tail = Path().apply {
                moveTo(cx - w * 0.15f, cy + w * 0.14f)
                lineTo(w * 0.27f, h * 0.72f)
                lineTo(cx - w * 0.02f, cy + w * 0.21f)
                close()
            }
            drawPath(tail, color = fg)
        }

        BridgeNetwork.GOOGLE_MESSAGES -> {
            // Speech bubble with two message lines.
            val left = w * 0.22f
            val top = h * 0.26f
            val bw = w * 0.56f
            val bh = h * 0.42f
            drawRoundRect(
                color = fg,
                topLeft = Offset(left, top),
                size = Size(bw, bh),
                cornerRadius = CornerRadius(w * 0.12f, w * 0.12f),
            )
            val tail = Path().apply {
                moveTo(w * 0.30f, h * 0.66f)
                lineTo(w * 0.25f, h * 0.79f)
                lineTo(w * 0.43f, h * 0.66f)
                close()
            }
            drawPath(tail, color = fg)
            val lineStroke = w * 0.065f
            drawLine(bg, Offset(w * 0.34f, h * 0.41f), Offset(w * 0.66f, h * 0.41f), lineStroke, StrokeCap.Round)
            drawLine(bg, Offset(w * 0.34f, h * 0.53f), Offset(w * 0.56f, h * 0.53f), lineStroke, StrokeCap.Round)
        }

        BridgeNetwork.DISCORD -> {
            // Rounded visor silhouette with two circular eyes.
            drawRoundRect(
                color = fg,
                topLeft = Offset(w * 0.20f, h * 0.30f),
                size = Size(w * 0.60f, h * 0.40f),
                cornerRadius = CornerRadius(w * 0.18f, w * 0.18f),
            )
            drawCircle(bg, radius = w * 0.065f, center = Offset(w * 0.39f, h * 0.50f))
            drawCircle(bg, radius = w * 0.065f, center = Offset(w * 0.61f, h * 0.50f))
        }

        BridgeNetwork.SLACK -> {
            // Compact hash (#) mark.
            val stroke = w * 0.095f
            drawLine(fg, Offset(w * 0.39f, h * 0.24f), Offset(w * 0.35f, h * 0.76f), stroke, StrokeCap.Round)
            drawLine(fg, Offset(w * 0.65f, h * 0.24f), Offset(w * 0.61f, h * 0.76f), stroke, StrokeCap.Round)
            drawLine(fg, Offset(w * 0.24f, h * 0.39f), Offset(w * 0.76f, h * 0.37f), stroke, StrokeCap.Round)
            drawLine(fg, Offset(w * 0.24f, h * 0.63f), Offset(w * 0.76f, h * 0.61f), stroke, StrokeCap.Round)
        }

        BridgeNetwork.EMAIL -> {
            // Envelope outline with flap.
            val stroke = w * 0.08f
            val left = w * 0.21f
            val top = h * 0.30f
            val ew = w * 0.58f
            val eh = h * 0.40f
            drawRoundRect(
                color = fg,
                topLeft = Offset(left, top),
                size = Size(ew, eh),
                cornerRadius = CornerRadius(w * 0.08f, w * 0.08f),
                style = Stroke(width = stroke, join = StrokeJoin.Round),
            )
            val flap = Path().apply {
                moveTo(left + stroke * 0.3f, top + stroke * 0.4f)
                lineTo(w * 0.50f, h * 0.53f)
                lineTo(left + ew - stroke * 0.3f, top + stroke * 0.4f)
            }
            drawPath(
                path = flap,
                color = fg,
                style = Stroke(width = stroke, cap = StrokeCap.Round, join = StrokeJoin.Round),
            )
        }

        else -> Unit
    }
}
