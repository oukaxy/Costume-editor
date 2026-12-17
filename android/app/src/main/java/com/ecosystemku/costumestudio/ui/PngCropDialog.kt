package com.ecosystemku.costumestudio.ui

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.CropFree
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

data class NormalizedCropRect(
    val left: Float = 0f,
    val top: Float = 0f,
    val right: Float = 1f,
    val bottom: Float = 1f
) {
    fun isFullImage(): Boolean =
        left <= 0.001f && top <= 0.001f && right >= 0.999f && bottom >= 0.999f
}

data class PixelCropRect(
    val left: Int,
    val top: Int,
    val width: Int,
    val height: Int
)

data class PendingPngCrop(
    val sourceFilePath: String,
    val previewBitmap: Bitmap,
    val originalWidth: Int,
    val originalHeight: Int,
    val autoTrimRect: NormalizedCropRect?
)

fun computePixelCropRect(
    norm: NormalizedCropRect,
    imageWidth: Int,
    imageHeight: Int
): PixelCropRect {
    val safeW = max(1, imageWidth)
    val safeH = max(1, imageHeight)
    val l = (norm.left.coerceIn(0f, 1f) * safeW).roundToInt().coerceIn(0, safeW - 1)
    val t = (norm.top.coerceIn(0f, 1f) * safeH).roundToInt().coerceIn(0, safeH - 1)
    val r = (norm.right.coerceIn(0f, 1f) * safeW).roundToInt().coerceIn(l + 1, safeW)
    val b = (norm.bottom.coerceIn(0f, 1f) * safeH).roundToInt().coerceIn(t + 1, safeH)
    return PixelCropRect(left = l, top = t, width = r - l, height = b - t)
}

fun computeAutoTrimNormalizedFromArgb(
    pixels: IntArray,
    width: Int,
    height: Int,
    alphaThreshold: Int = 8
): NormalizedCropRect? {
    if (width <= 0 || height <= 0 || pixels.size < width * height) return null
    var minX = width
    var minY = height
    var maxX = -1
    var maxY = -1

    for (y in 0 until height) {
        val rowOff = y * width
        for (x in 0 until width) {
            val alpha = (pixels[rowOff + x] ushr 24) and 0xFF
            if (alpha > alphaThreshold) {
                if (x < minX) minX = x
                if (x > maxX) maxX = x
                if (y < minY) minY = y
                if (y > maxY) maxY = y
            }
        }
    }
    if (maxX < minX || maxY < minY) return null

    // Keep a 2px safety pad so anti-aliased edges are never clipped harshly.
    val padL = max(0, minX - 2)
    val padT = max(0, minY - 2)
    val padR = min(width, maxX + 3)
    val padB = min(height, maxY + 3)
    return NormalizedCropRect(
        left = padL.toFloat() / width.toFloat(),
        top = padT.toFloat() / height.toFloat(),
        right = padR.toFloat() / width.toFloat(),
        bottom = padB.toFloat() / height.toFloat()
    )
}

private enum class CropDragMode {
    NONE,
    TOP_LEFT,
    TOP_RIGHT,
    BOTTOM_LEFT,
    BOTTOM_RIGHT,
    LEFT,
    RIGHT,
    TOP,
    BOTTOM,
    MOVE
}

@Composable
fun PngCropDialog(
    pending: PendingPngCrop,
    onConfirm: (NormalizedCropRect) -> Unit,
    onDismiss: () -> Unit
) {
    val imageBitmap = remember(pending.previewBitmap) { pending.previewBitmap.asImageBitmap() }
    var cropRect by remember(pending.sourceFilePath) {
        mutableStateOf(NormalizedCropRect(0f, 0f, 1f, 1f))
    }
    var canvasSize by remember { mutableStateOf(IntSize(1, 1)) }
    val density = LocalDensity.current
    val cornerHitPx = with(density) { 30.dp.toPx() }
    val edgeHitPx = with(density) { 22.dp.toPx() }

    val imgRect = remember(canvasSize, pending.originalWidth, pending.originalHeight) {
        val cw = max(1f, canvasSize.width.toFloat())
        val ch = max(1f, canvasSize.height.toFloat())
        val pad = 24f
        val availW = max(1f, cw - pad * 2f)
        val availH = max(1f, ch - pad * 2f)
        val iw = max(1f, pending.originalWidth.toFloat())
        val ih = max(1f, pending.originalHeight.toFloat())
        val scale = min(availW / iw, availH / ih)
        val drawW = iw * scale
        val drawH = ih * scale
        val ox = (cw - drawW) * 0.5f
        val oy = (ch - drawH) * 0.5f
        Rect(ox, oy, ox + drawW, oy + drawH)
    }

    val latestCrop by rememberUpdatedState(cropRect)
    val latestImgRect by rememberUpdatedState(imgRect)
    val pixelPreview = remember(cropRect, pending.originalWidth, pending.originalHeight) {
        computePixelCropRect(cropRect, pending.originalWidth, pending.originalHeight)
    }
    val autoTrim = pending.autoTrimRect
    val isTrimApplied = autoTrim != null &&
        abs(cropRect.left - autoTrim.left) < 0.005f &&
        abs(cropRect.top - autoTrim.top) < 0.005f &&
        abs(cropRect.right - autoTrim.right) < 0.005f &&
        abs(cropRect.bottom - autoTrim.bottom) < 0.005f

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            tonalElevation = 6.dp,
            modifier = Modifier
                .fillMaxWidth(0.94f)
                .padding(vertical = 16.dp)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    "Potong Gambar",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    "Geser sudut atau sisi kotak biru untuk memotong gambar sebelum dipasang.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(300.dp)
                        .onSizeChanged { canvasSize = it }
                        .pointerInput(pending.sourceFilePath) {
                            var mode = CropDragMode.NONE
                            detectDragGestures(
                                onDragStart = { pos ->
                                    val ir = latestImgRect
                                    val cr = latestCrop
                                    val cl = ir.left + cr.left * ir.width
                                    val ct = ir.top + cr.top * ir.height
                                    val crx = ir.left + cr.right * ir.width
                                    val cb = ir.top + cr.bottom * ir.height

                                    val dTL = hypot(pos.x - cl, pos.y - ct)
                                    val dTR = hypot(pos.x - crx, pos.y - ct)
                                    val dBL = hypot(pos.x - cl, pos.y - cb)
                                    val dBR = hypot(pos.x - crx, pos.y - cb)
                                    val minCorner = min(min(dTL, dTR), min(dBL, dBR))

                                    mode = when {
                                        minCorner <= cornerHitPx -> when (minCorner) {
                                            dTL -> CropDragMode.TOP_LEFT
                                            dTR -> CropDragMode.TOP_RIGHT
                                            dBL -> CropDragMode.BOTTOM_LEFT
                                            else -> CropDragMode.BOTTOM_RIGHT
                                        }
                                        abs(pos.x - cl) <= edgeHitPx && pos.y in (ct - edgeHitPx)..(cb + edgeHitPx) ->
                                            CropDragMode.LEFT
                                        abs(pos.x - crx) <= edgeHitPx && pos.y in (ct - edgeHitPx)..(cb + edgeHitPx) ->
                                            CropDragMode.RIGHT
                                        abs(pos.y - ct) <= edgeHitPx && pos.x in (cl - edgeHitPx)..(crx + edgeHitPx) ->
                                            CropDragMode.TOP
                                        abs(pos.y - cb) <= edgeHitPx && pos.x in (cl - edgeHitPx)..(crx + edgeHitPx) ->
                                            CropDragMode.BOTTOM
                                        pos.x in cl..crx && pos.y in ct..cb ->
                                            CropDragMode.MOVE
                                        else -> CropDragMode.NONE
                                    }
                                },
                                onDragEnd = { mode = CropDragMode.NONE },
                                onDragCancel = { mode = CropDragMode.NONE },
                                onDrag = { change, dragAmount ->
                                    if (mode == CropDragMode.NONE) return@detectDragGestures
                                    change.consume()
                                    val ir = latestImgRect
                                    if (ir.width <= 1f || ir.height <= 1f) return@detectDragGestures
                                    val dx = dragAmount.x / ir.width
                                    val dy = dragAmount.y / ir.height
                                    val cur = latestCrop
                                    val minSpan = 0.05f

                                    cropRect = when (mode) {
                                        CropDragMode.TOP_LEFT -> cur.copy(
                                            left = (cur.left + dx).coerceIn(0f, cur.right - minSpan),
                                            top = (cur.top + dy).coerceIn(0f, cur.bottom - minSpan)
                                        )
                                        CropDragMode.TOP_RIGHT -> cur.copy(
                                            right = (cur.right + dx).coerceIn(cur.left + minSpan, 1f),
                                            top = (cur.top + dy).coerceIn(0f, cur.bottom - minSpan)
                                        )
                                        CropDragMode.BOTTOM_LEFT -> cur.copy(
                                            left = (cur.left + dx).coerceIn(0f, cur.right - minSpan),
                                            bottom = (cur.bottom + dy).coerceIn(cur.top + minSpan, 1f)
                                        )
                                        CropDragMode.BOTTOM_RIGHT -> cur.copy(
                                            right = (cur.right + dx).coerceIn(cur.left + minSpan, 1f),
                                            bottom = (cur.bottom + dy).coerceIn(cur.top + minSpan, 1f)
                                        )
                                        CropDragMode.LEFT -> cur.copy(
                                            left = (cur.left + dx).coerceIn(0f, cur.right - minSpan)
                                        )
                                        CropDragMode.RIGHT -> cur.copy(
                                            right = (cur.right + dx).coerceIn(cur.left + minSpan, 1f)
                                        )
                                        CropDragMode.TOP -> cur.copy(
                                            top = (cur.top + dy).coerceIn(0f, cur.bottom - minSpan)
                                        )
                                        CropDragMode.BOTTOM -> cur.copy(
                                            bottom = (cur.bottom + dy).coerceIn(cur.top + minSpan, 1f)
                                        )
                                        CropDragMode.MOVE -> {
                                            val w = cur.right - cur.left
                                            val h = cur.bottom - cur.top
                                            val nl = (cur.left + dx).coerceIn(0f, 1f - w)
                                            val nt = (cur.top + dy).coerceIn(0f, 1f - h)
                                            NormalizedCropRect(nl, nt, nl + w, nt + h)
                                        }
                                        CropDragMode.NONE -> cur
                                    }
                                }
                            )
                        }
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawRect(color = Color(0xFF121419))

                        val ir = imgRect
                        if (ir.width > 1f && ir.height > 1f) {
                            // Checkerboard behind transparent PNG
                            val tile = 16f
                            val cols = ((ir.width + tile - 1f) / tile).toInt()
                            val rows = ((ir.height + tile - 1f) / tile).toInt()
                            for (r in 0 until rows) {
                                val y0 = ir.top + r * tile
                                val tileH = min(tile, ir.bottom - y0)
                                if (tileH <= 0f) continue
                                for (c in 0 until cols) {
                                    val x0 = ir.left + c * tile
                                    val tileW = min(tile, ir.right - x0)
                                    if (tileW <= 0f) continue
                                    val light = (r + c) % 2 == 0
                                    drawRect(
                                        color = if (light) Color(0xFF2B2F3A) else Color(0xFF20232C),
                                        topLeft = Offset(x0, y0),
                                        size = Size(tileW, tileH)
                                    )
                                }
                            }

                            drawImage(
                                image = imageBitmap,
                                dstOffset = IntOffset(ir.left.roundToInt(), ir.top.roundToInt()),
                                dstSize = IntSize(
                                    max(1, ir.width.roundToInt()),
                                    max(1, ir.height.roundToInt())
                                )
                            )

                            val cl = ir.left + cropRect.left * ir.width
                            val ct = ir.top + cropRect.top * ir.height
                            val cr = ir.left + cropRect.right * ir.width
                            val cb = ir.top + cropRect.bottom * ir.height
                            val cw = max(1f, cr - cl)
                            val ch = max(1f, cb - ct)

                            // Scrim outside crop rectangle
                            val scrim = Color.Black.copy(alpha = 0.62f)
                            if (ct > ir.top) {
                                drawRect(scrim, Offset(ir.left, ir.top), Size(ir.width, ct - ir.top))
                            }
                            if (cb < ir.bottom) {
                                drawRect(scrim, Offset(ir.left, cb), Size(ir.width, ir.bottom - cb))
                            }
                            if (cl > ir.left) {
                                drawRect(scrim, Offset(ir.left, ct), Size(cl - ir.left, ch))
                            }
                            if (cr < ir.right) {
                                drawRect(scrim, Offset(cr, ct), Size(ir.right - cr, ch))
                            }

                            // Rule-of-thirds subtle guides
                            val guideColor = Color.White.copy(alpha = 0.28f)
                            drawLine(guideColor, Offset(cl + cw / 3f, ct), Offset(cl + cw / 3f, cb), strokeWidth = 1.5f)
                            drawLine(guideColor, Offset(cl + cw * 2f / 3f, ct), Offset(cl + cw * 2f / 3f, cb), strokeWidth = 1.5f)
                            drawLine(guideColor, Offset(cl, ct + ch / 3f), Offset(cr, ct + ch / 3f), strokeWidth = 1.5f)
                            drawLine(guideColor, Offset(cl, ct + ch * 2f / 3f), Offset(cr, ct + ch * 2f / 3f), strokeWidth = 1.5f)

                            // Crop border
                            drawRect(
                                color = Color(0xFF64B5F6),
                                topLeft = Offset(cl, ct),
                                size = Size(cw, ch),
                                style = Stroke(width = 3f)
                            )

                            // Prominent corner handles
                            val corners = listOf(
                                Offset(cl, ct),
                                Offset(cr, ct),
                                Offset(cl, cb),
                                Offset(cr, cb)
                            )
                            for (pt in corners) {
                                drawCircle(color = Color.White, radius = 12f, center = pt)
                                drawCircle(color = Color(0xFF1E88E5), radius = 8f, center = pt)
                            }
                        }
                    }
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    if (autoTrim != null) {
                        FilterChip(
                            selected = isTrimApplied,
                            onClick = { cropRect = autoTrim },
                            leadingIcon = { Icon(Icons.Default.AutoFixHigh, contentDescription = null) },
                            label = { Text("Potong Area Kosong", style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                    FilterChip(
                        selected = cropRect.isFullImage(),
                        onClick = { cropRect = NormalizedCropRect(0f, 0f, 1f, 1f) },
                        leadingIcon = { Icon(Icons.Default.CropFree, contentDescription = null) },
                        label = { Text("Gambar Utuh", style = MaterialTheme.typography.labelSmall) }
                    )
                }

                Text(
                    "Ukuran hasil: ${pixelPreview.width} × ${pixelPreview.height} px",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Row(
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    TextButton(onClick = onDismiss) {
                        Text("Batal")
                    }
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = { onConfirm(cropRect) }) {
                        Text("Pakai Gambar")
                    }
                }
            }
        }
    }
}
