package com.ecosystemku.costumestudio.ui

import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.DrawAnchorSide
import com.ecosystemku.costumestudio.model.DrawOrderAnchor
import com.ecosystemku.costumestudio.model.ItemTransform
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.TemplateRenderMeta
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

enum class CostumeZone(
    val id: Byte,
    val label: String,
    val shortLabel: String,
    val attachTarget: AttachTarget,
    val argbColor: Int
) {
    HEAD(
        id = 1,
        label = "Kepala",
        shortLabel = "Kepala",
        attachTarget = AttachTarget.HEAD,
        argbColor = 0xFFAB47BC.toInt()
    ),
    UPPER_BODY(
        id = 2,
        label = "Badan Atas",
        shortLabel = "Badan",
        attachTarget = AttachTarget.BODY,
        argbColor = 0xFF42A5F5.toInt()
    ),
    ARM_R(
        id = 3,
        label = "Lengan Kiri Layar",
        shortLabel = "Lgn Kiri",
        attachTarget = AttachTarget.ARM_R,
        argbColor = 0xFFFFA726.toInt()
    ),
    ARM_L(
        id = 4,
        label = "Lengan Kanan Layar",
        shortLabel = "Lgn Kanan",
        attachTarget = AttachTarget.ARM_L,
        argbColor = 0xFF26A69A.toInt()
    ),
    SKIRT(
        id = 5,
        label = "Rok / Pinggul",
        shortLabel = "Rok",
        attachTarget = AttachTarget.BODY,
        argbColor = 0xFFEC407A.toInt()
    ),
    LEG_R(
        id = 6,
        label = "Kaki Kiri Layar",
        shortLabel = "Kaki Kiri",
        attachTarget = AttachTarget.LEG,
        argbColor = 0xFF9CCC65.toInt()
    ),
    LEG_L(
        id = 7,
        label = "Kaki Kanan Layar",
        shortLabel = "Kaki Kanan",
        attachTarget = AttachTarget.LEG,
        argbColor = 0xFF26C6DA.toInt()
    ),
    SKIP(
        id = 0,
        label = "Abaikan (Tidak Dipasang)",
        shortLabel = "Abaikan",
        attachTarget = AttachTarget.BODY,
        argbColor = 0xFF78909C.toInt()
    );

    companion object {
        val activeZones: List<CostumeZone> = listOf(
            HEAD,
            UPPER_BODY,
            ARM_R,
            ARM_L,
            SKIRT,
            LEG_R,
            LEG_L
        )

        fun fromId(id: Byte): CostumeZone = entries.firstOrNull { it.id == id } ?: SKIP
    }
}

enum class JointOverlapPreset(val label: String, val gridCells: Int) {
    NONE("Mati", 0),
    THIN("Tipis", 2),
    MEDIUM("Sedang", 4),
    WIDE("Lebar", 7)
}

data class FullCostumeAlignment(
    val offsetNormX: Float = 0f,
    val offsetNormY: Float = 0f,
    val scale: Float = 1f
)

data class OverlayNormRect(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float
) {
    val width: Float get() = max(1e-4f, right - left)
    val height: Float get() = max(1e-4f, bottom - top)
}

data class ExtractedZonePixels(
    val zone: CostumeZone,
    val leftPx: Int,
    val topPx: Int,
    val widthPx: Int,
    val heightPx: Int,
    val argbPixels: IntArray,
    val opaquePixelCount: Int
)

fun computeOverlayNormRect(
    imageWidth: Int,
    imageHeight: Int,
    templateWidth: Int,
    templateHeight: Int,
    alignment: FullCostumeAlignment
): OverlayNormRect {
    val imgAspect = max(1, imageWidth).toFloat() / max(1, imageHeight).toFloat()
    val tplAspect = max(1, templateWidth).toFloat() / max(1, templateHeight).toFloat()
    val baseH = 1f
    val baseW = (imgAspect / tplAspect).coerceIn(0.1f, 6f)
    val safeScale = alignment.scale.coerceIn(0.2f, 4f)
    val drawW = baseW * safeScale
    val drawH = baseH * safeScale
    val cx = 0.5f + alignment.offsetNormX
    val cy = 0.5f + alignment.offsetNormY
    return OverlayNormRect(
        left = cx - drawW * 0.5f,
        top = cy - drawH * 0.5f,
        right = cx + drawW * 0.5f,
        bottom = cy + drawH * 0.5f
    )
}

fun paintZoneBrushCircle(
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    centerNormX: Float,
    centerNormY: Float,
    radiusNormX: Float,
    targetZoneId: Byte
): Boolean {
    if (zoneWidth <= 0 || zoneHeight <= 0 || zoneGrid.size < zoneWidth * zoneHeight) return false
    val cx = centerNormX * zoneWidth.toFloat()
    val cy = centerNormY * zoneHeight.toFloat()
    val rPx = max(1.5f, radiusNormX * zoneWidth.toFloat())
    val rSq = rPx * rPx

    val minX = floor(cx - rPx).toInt().coerceIn(0, zoneWidth - 1)
    val maxX = ceil(cx + rPx).toInt().coerceIn(0, zoneWidth - 1)
    val minY = floor(cy - rPx).toInt().coerceIn(0, zoneHeight - 1)
    val maxY = ceil(cy + rPx).toInt().coerceIn(0, zoneHeight - 1)

    var changed = false
    for (y in minY..maxY) {
        val dy = (y + 0.5f) - cy
        val dySq = dy * dy
        val row = y * zoneWidth
        for (x in minX..maxX) {
            val dx = (x + 0.5f) - cx
            if (dx * dx + dySq <= rSq) {
                val idx = row + x
                if (zoneGrid[idx] != targetZoneId) {
                    zoneGrid[idx] = targetZoneId
                    changed = true
                }
            }
        }
    }
    return changed
}

fun paintZoneBrushStroke(
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    fromNormX: Float,
    fromNormY: Float,
    toNormX: Float,
    toNormY: Float,
    radiusNormX: Float,
    targetZoneId: Byte
): Boolean {
    val dx = (toNormX - fromNormX) * zoneWidth.toFloat()
    val dy = (toNormY - fromNormY) * zoneHeight.toFloat()
    val dist = kotlin.math.hypot(dx.toDouble(), dy.toDouble()).toFloat()
    val stepPx = max(1f, radiusNormX * zoneWidth.toFloat() * 0.35f)
    val steps = max(1, ceil(dist / stepPx).toInt())
    var changed = false
    for (i in 0..steps) {
        val t = i.toFloat() / steps.toFloat()
        val nx = fromNormX + (toNormX - fromNormX) * t
        val ny = fromNormY + (toNormY - fromNormY) * t
        if (paintZoneBrushCircle(zoneGrid, zoneWidth, zoneHeight, nx, ny, radiusNormX, targetZoneId)) {
            changed = true
        }
    }
    return changed
}

/**
 * Computes a per-cell weight map (0..1) for a single target zone, optionally expanding
 * by [overlapCells] into adjacent *active* zones (never into [CostumeZone.SKIP]) with
 * a soft feathered outer edge to prevent seam gaps when limbs/body bend in Live2D.
 */
fun buildZoneWeightMap(
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    targetZoneId: Byte,
    overlapCells: Int
): FloatArray {
    val total = zoneWidth * zoneHeight
    val weights = FloatArray(total)
    if (zoneWidth <= 0 || zoneHeight <= 0 || zoneGrid.size < total) return weights

    if (overlapCells <= 0) {
        for (i in 0 until total) {
            if (zoneGrid[i] == targetZoneId) weights[i] = 1f
        }
        return weights
    }

    val dist = IntArray(total) { -1 }
    val queue = IntArray(total)
    var qHead = 0
    var qTail = 0

    for (i in 0 until total) {
        if (zoneGrid[i] == targetZoneId) {
            dist[i] = 0
            weights[i] = 1f
            queue[qTail++] = i
        }
    }

    while (qHead < qTail) {
        val cur = queue[qHead++]
        val curDist = dist[cur]
        if (curDist >= overlapCells) continue
        val nextDist = curDist + 1
        val x = cur % zoneWidth
        val y = cur / zoneWidth

        fun tryVisit(nx: Int, ny: Int) {
            if (nx < 0 || ny < 0 || nx >= zoneWidth || ny >= zoneHeight) return
            val nIdx = ny * zoneWidth + nx
            if (dist[nIdx] != -1) return
            // Never expand overlap into SKIP (0) regions explicitly excluded by the user.
            if (zoneGrid[nIdx] == CostumeZone.SKIP.id) return
            dist[nIdx] = nextDist
            queue[qTail++] = nIdx
        }

        tryVisit(x - 1, y)
        tryVisit(x + 1, y)
        tryVisit(x, y - 1)
        tryVisit(x, y + 1)
    }

    val fullBand = max(1f, overlapCells * 0.55f)
    for (i in 0 until total) {
        val d = dist[i]
        if (d > 0) {
            weights[i] = if (d <= fullBand) {
                1f
            } else {
                val t = (d - fullBand) / max(1f, (overlapCells + 1f) - fullBand)
                (1f - t).coerceIn(0f, 1f)
            }
        }
    }
    return weights
}

private fun sampleWeightBilinear(
    weights: FloatArray,
    w: Int,
    h: Int,
    tx: Float,
    ty: Float
): Float {
    val fx = (tx * w.toFloat() - 0.5f).coerceIn(0f, (w - 1).toFloat())
    val fy = (ty * h.toFloat() - 0.5f).coerceIn(0f, (h - 1).toFloat())
    val x0 = floor(fx).toInt().coerceIn(0, w - 1)
    val y0 = floor(fy).toInt().coerceIn(0, h - 1)
    val x1 = min(w - 1, x0 + 1)
    val y1 = min(h - 1, y0 + 1)
    val ux = fx - x0
    val uy = fy - y0

    val v00 = weights[y0 * w + x0]
    val v10 = weights[y0 * w + x1]
    val v01 = weights[y1 * w + x0]
    val v11 = weights[y1 * w + x1]

    val top = v00 + (v10 - v00) * ux
    val bot = v01 + (v11 - v01) * ux
    return top + (bot - top) * uy
}

/**
 * Extracts tightly-cropped ARGB pixels for a single [zone] from a full-costume PNG,
 * preserving exact source coordinates so the resulting mesh aligns seamlessly in model space.
 */
fun extractZoneSlice(
    srcPixels: IntArray,
    srcWidth: Int,
    srcHeight: Int,
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    overlay: OverlayNormRect,
    zone: CostumeZone,
    overlapCells: Int,
    minOpaquePixels: Int = 24
): ExtractedZonePixels? {
    if (srcWidth <= 0 || srcHeight <= 0 || srcPixels.size < srcWidth * srcHeight) return null
    val weights = buildZoneWeightMap(zoneGrid, zoneWidth, zoneHeight, zone.id, overlapCells)

    var minX = srcWidth
    var minY = srcHeight
    var maxX = -1
    var maxY = -1
    var opaqueCount = 0

    // Pass 1: locate tight non-empty bounding box
    for (y in 0 until srcHeight) {
        val v = (y + 0.5f) / srcHeight.toFloat()
        val ty = overlay.top + v * overlay.height
        val rowOff = y * srcWidth
        for (x in 0 until srcWidth) {
            val argb = srcPixels[rowOff + x]
            val srcA = (argb ushr 24) and 0xFF
            if (srcA <= 4) continue
            val u = (x + 0.5f) / srcWidth.toFloat()
            val tx = overlay.left + u * overlay.width
            val wt = sampleWeightBilinear(weights, zoneWidth, zoneHeight, tx, ty)
            val outA = (srcA * wt).roundToInt()
            if (outA > 6) {
                opaqueCount++
                if (x < minX) minX = x
                if (x > maxX) maxX = x
                if (y < minY) minY = y
                if (y > maxY) maxY = y
            }
        }
    }

    if (opaqueCount < minOpaquePixels || maxX < minX || maxY < minY) return null

    // 2px transparent safety margin around tight crop
    val padL = max(0, minX - 2)
    val padT = max(0, minY - 2)
    val padR = min(srcWidth, maxX + 3)
    val padB = min(srcHeight, maxY + 3)
    val sliceW = max(1, padR - padL)
    val sliceH = max(1, padB - padT)
    val out = IntArray(sliceW * sliceH)

    // Pass 2: materialize masked slice pixels
    for (sy in 0 until sliceH) {
        val y = padT + sy
        val v = (y + 0.5f) / srcHeight.toFloat()
        val ty = overlay.top + v * overlay.height
        val srcRow = y * srcWidth
        val dstRow = sy * sliceW
        for (sx in 0 until sliceW) {
            val x = padL + sx
            val argb = srcPixels[srcRow + x]
            val srcA = (argb ushr 24) and 0xFF
            if (srcA <= 4) continue
            val u = (x + 0.5f) / srcWidth.toFloat()
            val tx = overlay.left + u * overlay.width
            val wt = sampleWeightBilinear(weights, zoneWidth, zoneHeight, tx, ty)
            val outA = (srcA * wt).roundToInt().coerceIn(0, 255)
            if (outA > 0) {
                out[dstRow + sx] = (outA shl 24) or (argb and 0x00FFFFFF)
            }
        }
    }

    return ExtractedZonePixels(
        zone = zone,
        leftPx = padL,
        topPx = padT,
        widthPx = sliceW,
        heightPx = sliceH,
        argbPixels = out,
        opaquePixelCount = opaqueCount
    )
}

/**
 * Maps a sliced PNG rectangle back to the exact Live2D model-space [ItemTransform]
 * so all split pieces join seamlessly at the exact aligned position on the character.
 */
fun computeExactZoneItemTransform(
    meta: TemplateRenderMeta,
    overlay: OverlayNormRect,
    srcWidth: Int,
    srcHeight: Int,
    sliceLeftPx: Int,
    sliceTopPx: Int,
    sliceWidthPx: Int,
    sliceHeightPx: Int,
    normalizedWidthPx: Int,
    normalizedHeightPx: Int
): ItemTransform {
    val safeSrcW = max(1, srcWidth).toFloat()
    val safeSrcH = max(1, srcHeight).toFloat()
    val safeNormW = max(1, normalizedWidthPx).toFloat()
    val safeNormH = max(1, normalizedHeightPx).toFloat()
    val ppu = if (meta.pixelsPerUnit > 1e-4f) meta.pixelsPerUnit else 1f

    val frameW = max(1e-3f, meta.frameMaxX - meta.frameMinX)
    val frameH = max(1e-3f, meta.frameMaxY - meta.frameMinY)

    val imgModelW = overlay.width * frameW
    val imgModelH = overlay.height * frameH
    val imgModelLeft = meta.frameMinX + overlay.left * frameW
    val imgModelTop = meta.frameMinY + overlay.top * frameH

    val partModelW = (sliceWidthPx.toFloat() / safeSrcW) * imgModelW
    val partModelH = (sliceHeightPx.toFloat() / safeSrcH) * imgModelH
    val partCenterX = imgModelLeft + ((sliceLeftPx + sliceWidthPx * 0.5f) / safeSrcW) * imgModelW
    val partCenterY = imgModelTop + ((sliceTopPx + sliceHeightPx * 0.5f) / safeSrcH) * imgModelH

    val scaleX = ((partModelW * ppu) / safeNormW).coerceIn(0.05f, 12f)
    val scaleY = ((partModelH * ppu) / safeNormH).coerceIn(0.05f, 12f)

    return ItemTransform(
        centerX = partCenterX,
        centerY = partCenterY,
        scaleX = scaleX,
        scaleY = scaleY,
        rotationDeg = 0f
    )
}

fun defaultAnchorForCostumeZone(zone: CostumeZone, summary: ModelSummary?): DrawOrderAnchor {
    val parts = summary?.parts.orEmpty()
    fun findPart(vararg tokens: String): String? = tokens.firstNotNullOfOrNull { tok ->
        parts.firstOrNull { it.id.equals(tok, ignoreCase = true) && it.meshCount > 0 }?.id
            ?: parts.firstOrNull { it.id.contains(tok, ignoreCase = true) && it.meshCount > 0 }?.id
    }

    return when (zone) {
        CostumeZone.HEAD -> {
            val pid = findPart("PartFrontHair", "PartHead", "FrontHair", "Head")
            if (pid != null) DrawOrderAnchor(DrawAnchorSide.AFTER, pid, 800f)
            else DrawOrderAnchor(DrawAnchorSide.EXACT, null, 800f)
        }
        CostumeZone.UPPER_BODY -> {
            val pid = findPart("PartUpperBody", "UpperBody", "Body")
            if (pid != null) DrawOrderAnchor(DrawAnchorSide.AFTER, pid, 435f)
            else DrawOrderAnchor(DrawAnchorSide.EXACT, null, 435f)
        }
        CostumeZone.ARM_R -> {
            val pid = findPart("PartArmR", "ArmR", "PartUpperBody")
            if (pid != null) DrawOrderAnchor(DrawAnchorSide.AFTER, pid, 520f)
            else DrawOrderAnchor(DrawAnchorSide.EXACT, null, 520f)
        }
        CostumeZone.ARM_L -> {
            val pid = findPart("PartArmL", "ArmL", "PartUpperBody")
            if (pid != null) DrawOrderAnchor(DrawAnchorSide.AFTER, pid, 520f)
            else DrawOrderAnchor(DrawAnchorSide.EXACT, null, 520f)
        }
        CostumeZone.SKIRT -> {
            val pid = findPart("PartLowerBody", "PartSkirt", "LowerBody", "Skirt", "PartUpperBody")
            if (pid != null) DrawOrderAnchor(DrawAnchorSide.AFTER, pid, 460f)
            else DrawOrderAnchor(DrawAnchorSide.EXACT, null, 460f)
        }
        CostumeZone.LEG_R, CostumeZone.LEG_L -> {
            val footPid = findPart("PartFoot", "PartLeg", "Foot", "Leg")
            val skirtPid = findPart("PartLowerBody", "PartSkirt", "LowerBody", "Skirt")
            when {
                footPid != null -> DrawOrderAnchor(DrawAnchorSide.AFTER, footPid, 300f)
                skirtPid != null -> DrawOrderAnchor(DrawAnchorSide.BEFORE, skirtPid, 300f)
                else -> DrawOrderAnchor(DrawAnchorSide.EXACT, null, 300f)
            }
        }
        CostumeZone.SKIP -> DrawOrderAnchor(DrawAnchorSide.AFTER, "PartUpperBody", 435f)
    }
}

/**
 * Generates an ARGB overlay bitmap array showing color-coded zone tints ONLY on
 * opaque pixels of the preview costume bitmap, for crisp real-time visual inspection.
 */
fun buildZonePreviewTintArgb(
    costumePreviewPixels: IntArray,
    previewWidth: Int,
    previewHeight: Int,
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    overlay: OverlayNormRect,
    tintAlpha: Int = 128
): IntArray {
    val total = previewWidth * previewHeight
    val out = IntArray(total)
    if (previewWidth <= 0 || previewHeight <= 0 || costumePreviewPixels.size < total) return out
    val clampedAlpha = tintAlpha.coerceIn(0, 255)

    for (y in 0 until previewHeight) {
        val v = (y + 0.5f) / previewHeight.toFloat()
        val ty = overlay.top + v * overlay.height
        val zy = floor(ty * zoneHeight.toFloat()).toInt().coerceIn(0, zoneHeight - 1)
        val zRow = zy * zoneWidth
        val pRow = y * previewWidth
        for (x in 0 until previewWidth) {
            val px = costumePreviewPixels[pRow + x]
            val srcA = (px ushr 24) and 0xFF
            if (srcA <= 10) continue
            val u = (x + 0.5f) / previewWidth.toFloat()
            val tx = overlay.left + u * overlay.width
            val zx = floor(tx * zoneWidth.toFloat()).toInt().coerceIn(0, zoneWidth - 1)
            val zone = CostumeZone.fromId(zoneGrid[zRow + zx])
            if (zone == CostumeZone.SKIP) {
                // Dim excluded areas in dark translucent gray so it's obvious they won't be imported
                val a = ((srcA * 180) / 255).coerceIn(0, 255)
                out[pRow + x] = (a shl 24) or 0x001E222A
            } else {
                val a = ((srcA * clampedAlpha) / 255).coerceIn(0, 255)
                out[pRow + x] = (a shl 24) or (zone.argbColor and 0x00FFFFFF)
            }
        }
    }
    return out
}
