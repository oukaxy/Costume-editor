package com.ecosystemku.costumestudio.ui

import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.PartInfo
import com.ecosystemku.costumestudio.model.TemplateRenderMeta
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

enum class HeadSplitZone(
    val id: Byte,
    val label: String,
    val shortLabel: String,
    val headSwapSlot: HeadSwapSlot?,
    val argbColor: Int
) {
    HAIR_BACK(
        id = 1,
        label = "Rambut Belakang",
        shortLabel = "Belakang",
        headSwapSlot = HeadSwapSlot.HAIR_BACK,
        argbColor = 0xFF5C6BC0.toInt()
    ),
    HAIR_SIDE(
        id = 2,
        label = "Rambut Samping",
        shortLabel = "Samping",
        headSwapSlot = HeadSwapSlot.HAIR_SIDE,
        argbColor = 0xFF26A69A.toInt()
    ),
    HAIR_BANGS(
        id = 3,
        label = "Poni",
        shortLabel = "Poni",
        headSwapSlot = HeadSwapSlot.HAIR_BANGS,
        argbColor = 0xFFAB47BC.toInt()
    ),
    EAR_LEFT_SCREEN(
        id = 4,
        label = "Telinga Kiri",
        shortLabel = "Tel. Kiri",
        headSwapSlot = HeadSwapSlot.EAR_LEFT_SCREEN,
        argbColor = 0xFFFFA726.toInt()
    ),
    EAR_RIGHT_SCREEN(
        id = 5,
        label = "Telinga Kanan",
        shortLabel = "Tel. Kanan",
        headSwapSlot = HeadSwapSlot.EAR_RIGHT_SCREEN,
        argbColor = 0xFF26C6DA.toInt()
    ),
    BROW_LEFT_SCREEN(
        id = 6,
        label = "Alis Kiri",
        shortLabel = "Alis Kiri",
        headSwapSlot = HeadSwapSlot.BROW_LEFT_SCREEN,
        argbColor = 0xFFEC407A.toInt()
    ),
    BROW_RIGHT_SCREEN(
        id = 7,
        label = "Alis Kanan",
        shortLabel = "Alis Kanan",
        headSwapSlot = HeadSwapSlot.BROW_RIGHT_SCREEN,
        argbColor = 0xFF9CCC65.toInt()
    ),
    SKIP(
        id = 0,
        label = "Abaikan (Tidak Dipasang)",
        shortLabel = "Abaikan",
        headSwapSlot = null,
        argbColor = 0xFF78909C.toInt()
    );

    val isHair: Boolean
        get() = this == HAIR_BACK || this == HAIR_SIDE || this == HAIR_BANGS

    companion object {
        val activeZones: List<HeadSplitZone> = listOf(
            HAIR_BACK,
            HAIR_SIDE,
            HAIR_BANGS,
            EAR_LEFT_SCREEN,
            EAR_RIGHT_SCREEN,
            BROW_LEFT_SCREEN,
            BROW_RIGHT_SCREEN
        )

        val maxId: Int = entries.maxOf { it.id.toInt() }

        fun fromId(id: Byte): HeadSplitZone = entries.firstOrNull { it.id == id } ?: SKIP
    }
}

data class ExtractedHeadZonePixels(
    val zone: HeadSplitZone,
    val leftPx: Int,
    val topPx: Int,
    val widthPx: Int,
    val heightPx: Int,
    val argbPixels: IntArray,
    val opaquePixelCount: Int
)

fun createEmptyHeadZoneGrid(zoneWidth: Int, zoneHeight: Int): ByteArray =
    ByteArray(max(0, zoneWidth) * max(0, zoneHeight))

internal fun shouldUseFullBodyHeadGuide(imageWidth: Int, imageHeight: Int): Boolean =
    imageWidth > 0 && imageHeight > imageWidth * 1.15f

private fun projectPartNormRect(
    part: PartInfo?,
    meta: TemplateRenderMeta
): OverlayNormRect? {
    if (part == null || part.width <= 1e-4f || part.height <= 1e-4f) return null
    val fw = meta.frameMaxX - meta.frameMinX
    val fh = meta.frameMaxY - meta.frameMinY
    if (fw <= 1e-4f || fh <= 1e-4f) return null
    val halfW = part.width * 0.5f
    val halfH = part.height * 0.5f
    val left = ((part.centerX - halfW - meta.frameMinX) / fw).coerceIn(0f, 1f)
    val right = ((part.centerX + halfW - meta.frameMinX) / fw).coerceIn(0f, 1f)
    val top = ((part.centerY - halfH - meta.frameMinY) / fh).coerceIn(0f, 1f)
    val bottom = ((part.centerY + halfH - meta.frameMinY) / fh).coerceIn(0f, 1f)
    if (right - left < 0.03f || bottom - top < 0.03f) return null
    return OverlayNormRect(left, top, right, bottom)
}

/**
 * Generates a rough starting head-zone layout ("Pola Awal") from the model's
 * head/eyebrow bounds inside the close-up template frame while keeping the inner
 * face/eyes oval set to [HeadSplitZone.SKIP] so skin/eyes aren't sliced by accident.
 */
fun buildDefaultHeadZoneGrid(
    zoneWidth: Int,
    zoneHeight: Int,
    meta: TemplateRenderMeta,
    summary: ModelSummary?
): ByteArray {
    val grid = createEmptyHeadZoneGrid(zoneWidth, zoneHeight)
    if (zoneWidth <= 0 || zoneHeight <= 0) return grid

    val parts = summary?.parts.orEmpty()
    fun findPart(tokens: List<String>): PartInfo? =
        tokens.firstNotNullOfOrNull { tok ->
            parts.firstOrNull { it.id.equals(tok, ignoreCase = true) && it.meshCount > 0 }
        } ?: tokens.firstNotNullOfOrNull { tok ->
            parts.firstOrNull { it.id.contains(tok, ignoreCase = true) && it.meshCount > 0 }
        }

    val headRect = projectPartNormRect(
        findPart(listOf("PartHead", "PartFace", "Head", "Face")),
        meta
    ) ?: OverlayNormRect(left = 0.25f, top = 0.24f, right = 0.75f, bottom = 0.78f)

    val browRect = projectPartNormRect(
        findPart(listOf("PartEyebrow", "Eyebrow", "Brow", "Mayu")),
        meta
    )

    val hx0 = headRect.left
    val hx1 = headRect.right
    val hy0 = headRect.top
    val hy1 = headRect.bottom
    val hw = max(0.18f, hx1 - hx0)
    val hh = max(0.18f, hy1 - hy0)
    val cx = (hx0 + hx1) * 0.5f

    // Leave inner face/eyes/mouth oval as SKIP so unmodified face pixels aren't pulled into hair
    val faceCx = cx
    val faceCy = hy0 + hh * 0.62f
    val faceRx = hw * 0.34f
    val faceRy = hh * 0.34f

    val bangsLeft = hx0 - hw * 0.08f
    val bangsRight = hx1 + hw * 0.08f
    val bangsTop = hy0 - hh * 0.20f
    val bangsBottom = hy0 + hh * 0.42f

    val sideOuterMargin = hw * 0.34f
    val sideInnerOverlap = hw * 0.12f
    val sideTop = hy0 + hh * 0.32f
    val sideBottom = hy1 + hh * 0.10f

    val earTop = hy0 + hh * 0.45f
    val earBottom = hy0 + hh * 0.74f
    val earInnerL = hx0 + hw * 0.02f
    val earOuterL = hx0 - hw * 0.26f
    val earInnerR = hx1 - hw * 0.02f
    val earOuterR = hx1 + hw * 0.26f

    val browTop = browRect?.top?.minus(0.02f) ?: (hy0 + hh * 0.35f)
    val browBottom = browRect?.bottom?.plus(0.02f) ?: (hy0 + hh * 0.46f)
    val browLeftMin = browRect?.left?.minus(0.02f) ?: (hx0 + hw * 0.12f)
    val browRightMax = browRect?.right?.plus(0.02f) ?: (hx1 - hw * 0.12f)
    val browMidGap = hw * 0.05f

    for (zy in 0 until zoneHeight) {
        val ny = (zy + 0.5f) / zoneHeight.toFloat()
        val row = zy * zoneWidth
        for (zx in 0 until zoneWidth) {
            val nx = (zx + 0.5f) / zoneWidth.toFloat()
            val idx = row + zx

            // Priority from specific small regions outward
            val inBrowLeft = ny in browTop..browBottom && nx in browLeftMin..(cx - browMidGap)
            val inBrowRight = ny in browTop..browBottom && nx in (cx + browMidGap)..browRightMax
            if (inBrowLeft) {
                grid[idx] = HeadSplitZone.BROW_LEFT_SCREEN.id
                continue
            }
            if (inBrowRight) {
                grid[idx] = HeadSplitZone.BROW_RIGHT_SCREEN.id
                continue
            }

            val inEarLeft = ny in earTop..earBottom && nx in earOuterL..earInnerL
            val inEarRight = ny in earTop..earBottom && nx in earInnerR..earOuterR
            if (inEarLeft) {
                grid[idx] = HeadSplitZone.EAR_LEFT_SCREEN.id
                continue
            }
            if (inEarRight) {
                grid[idx] = HeadSplitZone.EAR_RIGHT_SCREEN.id
                continue
            }

            val inBangs = ny in bangsTop..bangsBottom && nx in bangsLeft..bangsRight
            if (inBangs) {
                grid[idx] = HeadSplitZone.HAIR_BANGS.id
                continue
            }

            val inSideLeft = ny in sideTop..sideBottom && nx in (hx0 - sideOuterMargin)..(hx0 + sideInnerOverlap)
            val inSideRight = ny in sideTop..sideBottom && nx in (hx1 - sideInnerOverlap)..(hx1 + sideOuterMargin)
            if (inSideLeft || inSideRight) {
                grid[idx] = HeadSplitZone.HAIR_SIDE.id
                continue
            }

            val dxFace = (nx - faceCx) / max(1e-4f, faceRx)
            val dyFace = (ny - faceCy) / max(1e-4f, faceRy)
            if (dxFace * dxFace + dyFace * dyFace <= 1f) {
                grid[idx] = HeadSplitZone.SKIP.id
            } else {
                grid[idx] = HeadSplitZone.HAIR_BACK.id
            }
        }
    }
    return grid
}

/**
 * Computes per-cell weight (0..1) for a single [HeadSplitZone].
 * Hair overlap expands ONLY into adjacent hair zones (never into SKIP, ears, or brows)
 * so ear and eyebrow slices stay clean.
 */
fun buildHeadZoneWeightMap(
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    targetZoneId: Byte,
    overlapCells: Int
): FloatArray {
    val total = zoneWidth * zoneHeight
    val weights = FloatArray(total)
    if (zoneWidth <= 0 || zoneHeight <= 0 || zoneGrid.size < total) return weights

    val targetZone = HeadSplitZone.fromId(targetZoneId)
    if (overlapCells <= 0 || !targetZone.isHair) {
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
            if (!HeadSplitZone.fromId(zoneGrid[nIdx]).isHair) return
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

private fun sampleHeadWeightBilinear(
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

fun extractHeadZoneSlice(
    srcPixels: IntArray,
    srcWidth: Int,
    srcHeight: Int,
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    overlay: OverlayNormRect,
    zone: HeadSplitZone,
    overlapCells: Int,
    minOpaquePixels: Int = 12
): ExtractedHeadZonePixels? {
    if (zone == HeadSplitZone.SKIP || srcWidth <= 0 || srcHeight <= 0 || srcPixels.size < srcWidth * srcHeight) {
        return null
    }
    val weights = buildHeadZoneWeightMap(zoneGrid, zoneWidth, zoneHeight, zone.id, overlapCells)

    var minX = srcWidth
    var minY = srcHeight
    var maxX = -1
    var maxY = -1
    var opaqueCount = 0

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
            val wt = sampleHeadWeightBilinear(weights, zoneWidth, zoneHeight, tx, ty)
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

    val padL = max(0, minX - 2)
    val padT = max(0, minY - 2)
    val padR = min(srcWidth, maxX + 3)
    val padB = min(srcHeight, maxY + 3)
    val sliceW = max(1, padR - padL)
    val sliceH = max(1, padB - padT)
    val out = IntArray(sliceW * sliceH)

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
            val wt = sampleHeadWeightBilinear(weights, zoneWidth, zoneHeight, tx, ty)
            val outA = (srcA * wt).roundToInt().coerceIn(0, 255)
            if (outA > 0) {
                out[dstRow + sx] = (outA shl 24) or (argb and 0x00FFFFFF)
            }
        }
    }

    return ExtractedHeadZonePixels(
        zone = zone,
        leftPx = padL,
        topPx = padT,
        widthPx = sliceW,
        heightPx = sliceH,
        argbPixels = out,
        opaquePixelCount = opaqueCount
    )
}

fun buildHeadZonePreviewTintArgb(
    imagePreviewPixels: IntArray,
    previewWidth: Int,
    previewHeight: Int,
    zoneGrid: ByteArray,
    zoneWidth: Int,
    zoneHeight: Int,
    overlay: OverlayNormRect,
    tintAlpha: Int = 132
): IntArray {
    val total = previewWidth * previewHeight
    val out = IntArray(total)
    if (previewWidth <= 0 || previewHeight <= 0 || imagePreviewPixels.size < total) return out
    val clampedAlpha = tintAlpha.coerceIn(0, 255)

    for (y in 0 until previewHeight) {
        val v = (y + 0.5f) / previewHeight.toFloat()
        val ty = overlay.top + v * overlay.height
        val zy = floor(ty * zoneHeight.toFloat()).toInt().coerceIn(0, zoneHeight - 1)
        val zRow = zy * zoneWidth
        val pRow = y * previewWidth
        for (x in 0 until previewWidth) {
            val px = imagePreviewPixels[pRow + x]
            val srcA = (px ushr 24) and 0xFF
            if (srcA <= 10) continue
            val u = (x + 0.5f) / previewWidth.toFloat()
            val tx = overlay.left + u * overlay.width
            val zx = floor(tx * zoneWidth.toFloat()).toInt().coerceIn(0, zoneWidth - 1)
            val zone = HeadSplitZone.fromId(zoneGrid[zRow + zx])
            if (zone == HeadSplitZone.SKIP) {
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

/**
 * Builds a pixel-aligned [CostumeItem] for a sliced head zone, reusing the canonical
 * anchor, attach target, physics sway, and pivot from [buildHeadSwapCostumeItem] while
 * shifting the center so changing the pivot never drifts the rendered pixels.
 */
fun buildHeadSplitCostumeItem(
    zone: HeadSplitZone,
    itemId: String,
    pngPath: String,
    sliceLeftPx: Int,
    sliceTopPx: Int,
    sliceWidthPx: Int,
    sliceHeightPx: Int,
    normalizedWidthPx: Int,
    normalizedHeightPx: Int,
    srcWidth: Int,
    srcHeight: Int,
    overlay: OverlayNormRect,
    meta: TemplateRenderMeta,
    summary: ModelSummary?
): CostumeItem {
    val slot = requireNotNull(zone.headSwapSlot) { "SKIP zone cannot produce a CostumeItem" }
    val exact = computeExactZoneItemTransform(
        meta = meta,
        overlay = overlay,
        srcWidth = srcWidth,
        srcHeight = srcHeight,
        sliceLeftPx = sliceLeftPx,
        sliceTopPx = sliceTopPx,
        sliceWidthPx = sliceWidthPx,
        sliceHeightPx = sliceHeightPx,
        normalizedWidthPx = normalizedWidthPx,
        normalizedHeightPx = normalizedHeightPx,
        zone = null
    )
    val base = buildHeadSwapCostumeItem(
        slot = slot,
        itemId = itemId,
        pngPath = pngPath,
        imageWidthPx = normalizedWidthPx,
        imageHeightPx = normalizedHeightPx,
        summary = summary
    )

    val ppu = if (meta.pixelsPerUnit > 1e-4f) meta.pixelsPerUnit else 1f
    val targetPivX = base.transform.pivotX.coerceIn(0f, 1f)
    val targetPivY = base.transform.pivotY.coerceIn(0f, 1f)
    val wWorld = max(1, normalizedWidthPx).toFloat() * exact.scaleX / ppu
    val hWorld = max(1, normalizedHeightPx).toFloat() * exact.scaleY / ppu
    val alignedTransform = exact.copy(
        centerX = exact.centerX + (targetPivX - exact.pivotX) * wWorld,
        centerY = exact.centerY + (targetPivY - exact.pivotY) * hWorld,
        pivotX = targetPivX,
        pivotY = targetPivY
    )

    return base.copy(transform = alignedTransform)
}
