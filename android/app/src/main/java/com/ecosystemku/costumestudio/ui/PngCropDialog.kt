package com.ecosystemku.costumestudio.ui

import android.graphics.Bitmap
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.CropFree
import androidx.compose.material.icons.filled.ZoomIn
import androidx.compose.material.icons.filled.ZoomOutMap
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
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
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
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
    val autoTrimRect: NormalizedCropRect?,
    val templateItemId: String? = null,
    val replaceExisting: Boolean = false,
    val headSwapSlot: HeadSwapSlot? = null,
    val headSwapAutoHide: Boolean = true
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

fun computeAutoZoomViewRect(crop: NormalizedCropRect): NormalizedCropRect {
    val cl = crop.left.coerceIn(0f, 1f)
    val ct = crop.top.coerceIn(0f, 1f)
    val cr = crop.right.coerceIn(cl, 1f)
    val cb = crop.bottom.coerceIn(ct, 1f)
    val cw = max(0.05f, cr - cl)
    val ch = max(0.05f, cb - ct)

    if (cw >= 0.88f && ch >= 0.88f) {
        return NormalizedCropRect(0f, 0f, 1f, 1f)
    }

    // Add ~28% breathing room around the crop box so all 4 corners remain easy to expand outward.
    val padX = max(cw * 0.28f, 0.05f)
    val padY = max(ch * 0.28f, 0.05f)
    val vw = (cw + padX * 2f).coerceIn(0.14f, 1f)
    val vh = (ch + padY * 2f).coerceIn(0.14f, 1f)
    val cx = (cl + cr) * 0.5f
    val cy = (ct + cb) * 0.5f
    val vl = (cx - vw * 0.5f).coerceIn(0f, 1f - vw)
    val vt = (cy - vh * 0.5f).coerceIn(0f, 1f - vh)
    return NormalizedCropRect(vl, vt, vl + vw, vt + vh)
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
    var autoZoomEnabled by remember(pending.sourceFilePath) { mutableStateOf(true) }
    var targetViewRect by remember(pending.sourceFilePath) {
        mutableStateOf(NormalizedCropRect(0f, 0f, 1f, 1f))
    }
    var activeLoupeNorm by remember(pending.sourceFilePath) { mutableStateOf<Offset?>(null) }
    var activeTouchX by remember(pending.sourceFilePath) { mutableFloatStateOf(0f) }

    val animViewLeft by animateFloatAsState(
        targetValue = targetViewRect.left,
        animationSpec = tween(durationMillis = 260),
        label = "cropViewLeft"
    )
    val animViewTop by animateFloatAsState(
        targetValue = targetViewRect.top,
        animationSpec = tween(durationMillis = 260),
        label = "cropViewTop"
    )
    val animViewRight by animateFloatAsState(
        targetValue = targetViewRect.right,
        animationSpec = tween(durationMillis = 260),
        label = "cropViewRight"
    )
    val animViewBottom by animateFloatAsState(
        targetValue = targetViewRect.bottom,
        animationSpec = tween(durationMillis = 260),
        label = "cropViewBottom"
    )

    var canvasSize by remember { mutableStateOf(IntSize(1, 1)) }
    val density = LocalDensity.current
    val cornerHitPx = with(density) { 32.dp.toPx() }
    val edgeHitPx = with(density) { 24.dp.toPx() }
    val loupeRadiusPx = with(density) { 52.dp.toPx() }
    val loupeMarginPx = with(density) { 14.dp.toPx() }

    val imgRect = remember(
        canvasSize,
        pending.originalWidth,
        pending.originalHeight,
        animViewLeft,
        animViewTop,
        animViewRight,
        animViewBottom
    ) {
        val cw = max(1f, canvasSize.width.toFloat())
        val ch = max(1f, canvasSize.height.toFloat())
        val pad = 20f
        val availW = max(1f, cw - pad * 2f)
        val availH = max(1f, ch - pad * 2f)
        val iw = max(1f, pending.originalWidth.toFloat())
        val ih = max(1f, pending.originalHeight.toFloat())

        val vSpanX = max(0.05f, animViewRight - animViewLeft)
        val vSpanY = max(0.05f, animViewBottom - animViewTop)
        val visW = iw * vSpanX
        val visH = ih * vSpanY
        val scale = min(availW / visW, availH / visH)

        val fullDrawW = iw * scale
        val fullDrawH = ih * scale
        val visDrawW = visW * scale
        val visDrawH = visH * scale
        val visOriginX = (cw - visDrawW) * 0.5f
        val visOriginY = (ch - visDrawH) * 0.5f

        val ox = visOriginX - animViewLeft * fullDrawW
        val oy = visOriginY - animViewTop * fullDrawH
        Rect(ox, oy, ox + fullDrawW, oy + fullDrawH)
    }

    val latestCrop by rememberUpdatedState(cropRect)
    val latestImgRect by rememberUpdatedState(imgRect)
    val latestAutoZoom by rememberUpdatedState(autoZoomEnabled)
    val pixelPreview = remember(cropRect, pending.originalWidth, pending.originalHeight) {
        computePixelCropRect(cropRect, pending.originalWidth, pending.originalHeight)
    }
    val autoTrim = pending.autoTrimRect
    val isTrimApplied = autoTrim != null &&
        abs(cropRect.left - autoTrim.left) < 0.005f &&
        abs(cropRect.top - autoTrim.top) < 0.005f &&
        abs(cropRect.right - autoTrim.right) < 0.005f &&
        abs(cropRect.bottom - autoTrim.bottom) < 0.005f
    val isZoomedIn = !targetViewRect.isFullImage()

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            tonalElevation = 6.dp,
            modifier = Modifier
                .fillMaxWidth(0.96f)
                .fillMaxHeight(0.88f)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(
                    "Potong Gambar",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    "Geser sudut/sisi kotak biru. Layar akan otomatis memperbesar area potongan.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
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

                                    activeTouchX = pos.x
                                    activeLoupeNorm = when (mode) {
                                        CropDragMode.TOP_LEFT -> Offset(cr.left, cr.top)
                                        CropDragMode.TOP_RIGHT -> Offset(cr.right, cr.top)
                                        CropDragMode.BOTTOM_LEFT -> Offset(cr.left, cr.bottom)
                                        CropDragMode.BOTTOM_RIGHT -> Offset(cr.right, cr.bottom)
                                        CropDragMode.LEFT -> Offset(cr.left, ((pos.y - ir.top) / max(1f, ir.height)).coerceIn(cr.top, cr.bottom))
                                        CropDragMode.RIGHT -> Offset(cr.right, ((pos.y - ir.top) / max(1f, ir.height)).coerceIn(cr.top, cr.bottom))
                                        CropDragMode.TOP -> Offset(((pos.x - ir.left) / max(1f, ir.width)).coerceIn(cr.left, cr.right), cr.top)
                                        CropDragMode.BOTTOM -> Offset(((pos.x - ir.left) / max(1f, ir.width)).coerceIn(cr.left, cr.right), cr.bottom)
                                        else -> null
                                    }
                                },
                                onDragEnd = {
                                    val endedMode = mode
                                    mode = CropDragMode.NONE
                                    activeLoupeNorm = null
                                    if (endedMode != CropDragMode.NONE && latestAutoZoom) {
                                        targetViewRect = computeAutoZoomViewRect(latestCrop)
                                    }
                                },
                                onDragCancel = {
                                    mode = CropDragMode.NONE
                                    activeLoupeNorm = null
                                },
                                onDrag = { change, dragAmount ->
                                    if (mode == CropDragMode.NONE) return@detectDragGestures
                                    change.consume()
                                    val ir = latestImgRect
                                    if (ir.width <= 1f || ir.height <= 1f) return@detectDragGestures
                                    val dx = dragAmount.x / ir.width
                                    val dy = dragAmount.y / ir.height
                                    val cur = latestCrop
                                    val minSpan = 0.03f

                                    val next = when (mode) {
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
                                    cropRect = next
                                    val pt = change.position
                                    activeTouchX = pt.x
                                    activeLoupeNorm = when (mode) {
                                        CropDragMode.TOP_LEFT -> Offset(next.left, next.top)
                                        CropDragMode.TOP_RIGHT -> Offset(next.right, next.top)
                                        CropDragMode.BOTTOM_LEFT -> Offset(next.left, next.bottom)
                                        CropDragMode.BOTTOM_RIGHT -> Offset(next.right, next.bottom)
                                        CropDragMode.LEFT -> Offset(next.left, ((pt.y - ir.top) / ir.height).coerceIn(next.top, next.bottom))
                                        CropDragMode.RIGHT -> Offset(next.right, ((pt.y - ir.top) / ir.height).coerceIn(next.top, next.bottom))
                                        CropDragMode.TOP -> Offset(((pt.x - ir.left) / ir.width).coerceIn(next.left, next.right), next.top)
                                        CropDragMode.BOTTOM -> Offset(((pt.x - ir.left) / ir.width).coerceIn(next.left, next.right), next.bottom)
                                        else -> null
                                    }
                                }
                            )
                        }
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        clipRect {
                            drawRect(color = Color(0xFF121419))

                            val ir = imgRect
                            if (ir.width > 1f && ir.height > 1f) {
                                // Checkerboard clipped strictly to the visible viewport
                                val visL = max(0f, ir.left)
                                val visT = max(0f, ir.top)
                                val visR = min(size.width, ir.right)
                                val visB = min(size.height, ir.bottom)
                                if (visR > visL && visB > visT) {
                                    val tile = 16f
                                    val startCol = ((visL - ir.left) / tile).toInt()
                                    val endCol = ((visR - ir.left) / tile).toInt()
                                    val startRow = ((visT - ir.top) / tile).toInt()
                                    val endRow = ((visB - ir.top) / tile).toInt()
                                    for (r in startRow..endRow) {
                                        val y0 = max(visT, ir.top + r * tile)
                                        val y1 = min(visB, ir.top + (r + 1) * tile)
                                        if (y1 <= y0) continue
                                        for (c in startCol..endCol) {
                                            val x0 = max(visL, ir.left + c * tile)
                                            val x1 = min(visR, ir.left + (c + 1) * tile)
                                            if (x1 <= x0) continue
                                            val light = (r + c) % 2 == 0
                                            drawRect(
                                                color = if (light) Color(0xFF2B2F3A) else Color(0xFF20232C),
                                                topLeft = Offset(x0, y0),
                                                size = Size(x1 - x0, y1 - y0)
                                            )
                                        }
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

                                // Scrim outside crop rectangle across the entire canvas
                                val scrim = Color.Black.copy(alpha = 0.62f)
                                if (ct > 0f) {
                                    drawRect(scrim, Offset(0f, 0f), Size(size.width, min(size.height, ct)))
                                }
                                if (cb < size.height) {
                                    val topY = max(0f, cb)
                                    drawRect(scrim, Offset(0f, topY), Size(size.width, size.height - topY))
                                }
                                val midTop = max(0f, ct)
                                val midBot = min(size.height, cb)
                                if (midBot > midTop) {
                                    if (cl > 0f) {
                                        drawRect(scrim, Offset(0f, midTop), Size(min(size.width, cl), midBot - midTop))
                                    }
                                    if (cr < size.width) {
                                        val leftX = max(0f, cr)
                                        drawRect(scrim, Offset(leftX, midTop), Size(size.width - leftX, midBot - midTop))
                                    }
                                }

                                // Rule-of-thirds guides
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

                                // Live magnifier loupe while dragging a corner or edge
                                val loupeTarget = activeLoupeNorm
                                if (loupeTarget != null) {
                                    val placeRight = activeTouchX < size.width * 0.5f
                                    val loupeCx = if (placeRight) {
                                        size.width - loupeMarginPx - loupeRadiusPx
                                    } else {
                                        loupeMarginPx + loupeRadiusPx
                                    }
                                    val loupeCy = loupeMarginPx + loupeRadiusPx
                                    val loupeCenter = Offset(loupeCx, loupeCy)

                                    val circlePath = Path().apply {
                                        addOval(
                                            Rect(
                                                loupeCx - loupeRadiusPx,
                                                loupeCy - loupeRadiusPx,
                                                loupeCx + loupeRadiusPx,
                                                loupeCy + loupeRadiusPx
                                            )
                                        )
                                    }
                                    clipPath(circlePath) {
                                        drawRect(
                                            color = Color(0xFF1C2029),
                                            topLeft = Offset(loupeCx - loupeRadiusPx, loupeCy - loupeRadiusPx),
                                            size = Size(loupeRadiusPx * 2f, loupeRadiusPx * 2f)
                                        )
                                        val curZoom = 1f / max(0.05f, min(animViewRight - animViewLeft, animViewBottom - animViewTop))
                                        val loupeZoom = (2.6f / max(1f, curZoom * 0.45f)).coerceIn(1.6f, 2.6f)
                                        val magW = ir.width * loupeZoom
                                        val magH = ir.height * loupeZoom
                                        val magLeft = loupeCx - loupeTarget.x * magW
                                        val magTop = loupeCy - loupeTarget.y * magH

                                        drawImage(
                                            image = imageBitmap,
                                            dstOffset = IntOffset(magLeft.roundToInt(), magTop.roundToInt()),
                                            dstSize = IntSize(max(1, magW.roundToInt()), max(1, magH.roundToInt()))
                                        )

                                        val mCl = magLeft + cropRect.left * magW
                                        val mCt = magTop + cropRect.top * magH
                                        val mCr = magLeft + cropRect.right * magW
                                        val mCb = magTop + cropRect.bottom * magH
                                        drawRect(
                                            color = Color(0xFF64B5F6),
                                            topLeft = Offset(mCl, mCt),
                                            size = Size(max(1f, mCr - mCl), max(1f, mCb - mCt)),
                                            style = Stroke(width = 2.5f)
                                        )

                                        // Subtle crosshair at exact drag coordinate
                                        drawLine(
                                            Color.White.copy(alpha = 0.85f),
                                            Offset(loupeCx - 12f, loupeCy),
                                            Offset(loupeCx + 12f, loupeCy),
                                            strokeWidth = 2f
                                        )
                                        drawLine(
                                            Color.White.copy(alpha = 0.85f),
                                            Offset(loupeCx, loupeCy - 12f),
                                            Offset(loupeCx, loupeCy + 12f),
                                            strokeWidth = 2f
                                        )
                                    }
                                    drawCircle(
                                        color = Color.White,
                                        radius = loupeRadiusPx,
                                        center = loupeCenter,
                                        style = Stroke(width = 3.5f)
                                    )
                                }
                            }
                        }
                    }

                    if (isZoomedIn) {
                        FilledTonalIconButton(
                            onClick = { targetViewRect = NormalizedCropRect(0f, 0f, 1f, 1f) },
                            modifier = Modifier
                                .align(Alignment.BottomEnd)
                                .padding(8.dp)
                        ) {
                            Icon(Icons.Default.ZoomOutMap, contentDescription = "Lihat Gambar Penuh")
                        }
                    }
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    FilterChip(
                        selected = autoZoomEnabled,
                        onClick = {
                            val next = !autoZoomEnabled
                            autoZoomEnabled = next
                            targetViewRect = if (next) {
                                computeAutoZoomViewRect(cropRect)
                            } else {
                                NormalizedCropRect(0f, 0f, 1f, 1f)
                            }
                        },
                        leadingIcon = { Icon(Icons.Default.ZoomIn, contentDescription = null) },
                        label = { Text("Zoom Otomatis", style = MaterialTheme.typography.labelSmall) }
                    )
                    if (autoTrim != null) {
                        FilterChip(
                            selected = isTrimApplied,
                            onClick = {
                                cropRect = autoTrim
                                if (autoZoomEnabled) {
                                    targetViewRect = computeAutoZoomViewRect(autoTrim)
                                }
                            },
                            leadingIcon = { Icon(Icons.Default.AutoFixHigh, contentDescription = null) },
                            label = { Text("Potong Area Kosong", style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                    FilterChip(
                        selected = cropRect.isFullImage(),
                        onClick = {
                            val full = NormalizedCropRect(0f, 0f, 1f, 1f)
                            cropRect = full
                            targetViewRect = full
                        },
                        leadingIcon = { Icon(Icons.Default.CropFree, contentDescription = null) },
                        label = { Text("Gambar Utuh", style = MaterialTheme.typography.labelSmall) }
                    )
                }

                Row(
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        "Hasil: ${pixelPreview.width} × ${pixelPreview.height} px",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        TextButton(onClick = onDismiss) {
                            Text("Batal")
                        }
                        Spacer(Modifier.width(6.dp))
                        Button(onClick = { onConfirm(cropRect) }) {
                            Text("Pakai Gambar")
                        }
                    }
                }
            }
        }
    }
}
