package com.ecosystemku.costumestudio.ui

import com.ecosystemku.costumestudio.model.ArmUnrotateTransform
import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.DrawAnchorSide
import com.ecosystemku.costumestudio.model.DrawOrderAnchor
import com.ecosystemku.costumestudio.model.ItemTransform
import com.ecosystemku.costumestudio.model.MeshPreset
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.PhysicsSwayPreset
import com.ecosystemku.costumestudio.model.TemplateRenderMeta
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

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
    FRONT_CAPE(
        id = 9,
        label = "Jubah Depan",
        shortLabel = "Jubah Depan",
        attachTarget = AttachTarget.BODY_WITH_ARMS,
        argbColor = 0xFFE53935.toInt()
    ),
    BACK_BODY(
        id = 8,
        label = "Jubah Belakang",
        shortLabel = "Jubah Belakang",
        attachTarget = AttachTarget.BODY_WITH_ARMS,
        argbColor = 0xFF5C6BC0.toInt()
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
        attachTarget = AttachTarget.LEG_R,
        argbColor = 0xFF9CCC65.toInt()
    ),
    LEG_L(
        id = 7,
        label = "Kaki Kanan Layar",
        shortLabel = "Kaki Kanan",
        attachTarget = AttachTarget.LEG_L,
        argbColor = 0xFF26C6DA.toInt()
    ),
    SKIP(
        id = 0,
        label = "Abaikan (Tidak Dipasang)",
        shortLabel = "Abaikan",
        attachTarget = AttachTarget.BODY,
        argbColor = 0xFF78909C.toInt()
    );

    val isCapeZone: Boolean
        get() = this == FRONT_CAPE || this == BACK_BODY

    companion object {
        val activeZones: List<CostumeZone> = listOf(
            HEAD,
            UPPER_BODY,
            FRONT_CAPE,
            BACK_BODY,
            ARM_R,
            ARM_L,
            SKIRT,
            LEG_R,
            LEG_L
        )

        val maxId: Int = entries.maxOf { it.id.toInt() }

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

internal data class SilhouetteNormBounds(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float
) {
    val width: Float get() = max(1e-4f, right - left)
    val height: Float get() = max(1e-4f, bottom - top)
    val centerX: Float get() = (left + right) * 0.5f
    val centerY: Float get() = (top + bottom) * 0.5f
}

internal fun computeSilhouetteNormBounds(
    pixels: IntArray,
    width: Int,
    height: Int,
    alphaThreshold: Int = 16
): SilhouetteNormBounds? {
    if (width <= 0 || height <= 0 || pixels.size < width * height) return null
    val ignoreWhiteBg = hasOpaqueWhiteBorder(pixels, width, height)
    var minX = width
    var minY = height
    var maxX = -1
    var maxY = -1
    for (y in 0 until height) {
        val row = y * width
        for (x in 0 until width) {
            val px = pixels[row + x]
            val a = (px ushr 24) and 0xFF
            if (a <= alphaThreshold) continue
            if (ignoreWhiteBg) {
                val r = (px ushr 16) and 0xFF
                val g = (px ushr 8) and 0xFF
                val b = px and 0xFF
                val mn = min(r, min(g, b))
                val mx = max(r, max(g, b))
                if (mn >= 232 && (mx - mn) <= 22) continue
            }
            if (x < minX) minX = x
            if (x > maxX) maxX = x
            if (y < minY) minY = y
            if (y > maxY) maxY = y
        }
    }
    if (maxX < minX || maxY < minY) return null
    val fw = max(1f, width.toFloat())
    val fh = max(1f, height.toFloat())
    val bounds = SilhouetteNormBounds(
        left = minX.toFloat() / fw,
        top = minY.toFloat() / fh,
        right = (maxX + 1).toFloat() / fw,
        bottom = (maxY + 1).toFloat() / fh
    )
    return if (bounds.width >= 0.02f && bounds.height >= 0.02f) bounds else null
}

/**
 * Automatically aligns a costume image's scale and position to match the character guide.
 * - Matches fingertip-to-fingertip width vs full height intelligently so a tall crown/hat
 *   doesn't shrink the body scale.
 * - Anchors horizontally to center and vertically to the bottom edge (feet/soles) for full-body
 *   images, falling back to vertical center for partial crops.
 */
fun computeAutoAlignToGuide(
    costumePixels: IntArray,
    costumeWidth: Int,
    costumeHeight: Int,
    guidePixels: IntArray,
    guideWidth: Int,
    guideHeight: Int,
    imageWidth: Int,
    imageHeight: Int,
    templateWidth: Int,
    templateHeight: Int
): FullCostumeAlignment? {
    val cBounds = computeSilhouetteNormBounds(costumePixels, costumeWidth, costumeHeight) ?: return null
    val gBounds = computeSilhouetteNormBounds(guidePixels, guideWidth, guideHeight) ?: return null

    val imgAspect = max(1, imageWidth).toFloat() / max(1, imageHeight).toFloat()
    val tplAspect = max(1, templateWidth).toFloat() / max(1, templateHeight).toFloat()
    val baseW = (imgAspect / tplAspect).coerceIn(0.1f, 6f)
    val baseH = 1f

    val curW = max(1e-4f, cBounds.width * baseW)
    val curH = max(1e-4f, cBounds.height * baseH)
    val scaleW = gBounds.width / curW
    val scaleH = gBounds.height / curH
    val ratio = max(scaleW, scaleH) / max(1e-4f, min(scaleW, scaleH))
    val isFullBodyMatch = ratio <= 1.25f

    val targetScale = (if (isFullBodyMatch) max(scaleW, scaleH) else min(scaleW, scaleH))
        .coerceIn(0.25f, 3.5f)
    val drawW = baseW * targetScale
    val drawH = baseH * targetScale

    val offsetX = (gBounds.centerX - 0.5f - (cBounds.centerX - 0.5f) * drawW).coerceIn(-0.8f, 0.8f)
    val offsetY = if (isFullBodyMatch) {
        // Anchor the soles/bottom edge so crowns/hats don't push the shoes downward
        (gBounds.bottom - 0.5f - (cBounds.bottom - 0.5f) * drawH).coerceIn(-0.8f, 0.8f)
    } else {
        (gBounds.centerY - 0.5f - (cBounds.centerY - 0.5f) * drawH).coerceIn(-0.8f, 0.8f)
    }

    return FullCostumeAlignment(
        offsetNormX = offsetX,
        offsetNormY = offsetY,
        scale = targetScale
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

    if (overlapCells <= 0 || targetZoneId == CostumeZone.FRONT_CAPE.id) {
        for (i in 0 until total) {
            if (zoneGrid[i] == targetZoneId) weights[i] = 1f
        }
        return weights
    }

    val isBackCapeZone = targetZoneId == CostumeZone.BACK_BODY.id
    val isArmZone = targetZoneId == CostumeZone.ARM_R.id || targetZoneId == CostumeZone.ARM_L.id
    var seamMinY = zoneHeight
    var seamMaxY = -1
    var hasTorsoSeam = false

    val dist = IntArray(total) { -1 }
    val queue = IntArray(total)
    var qHead = 0
    var qTail = 0

    for (i in 0 until total) {
        if (zoneGrid[i] == targetZoneId) {
            dist[i] = 0
            weights[i] = 1f
            queue[qTail++] = i
            if (isArmZone) {
                val x = i % zoneWidth
                val y = i / zoneWidth
                val touchesUpperBody =
                    (x > 0 && zoneGrid[i - 1] == CostumeZone.UPPER_BODY.id) ||
                    (x + 1 < zoneWidth && zoneGrid[i + 1] == CostumeZone.UPPER_BODY.id) ||
                    (y > 0 && zoneGrid[i - zoneWidth] == CostumeZone.UPPER_BODY.id) ||
                    (y + 1 < zoneHeight && zoneGrid[i + zoneWidth] == CostumeZone.UPPER_BODY.id)
                if (touchesUpperBody) {
                    hasTorsoSeam = true
                    if (y < seamMinY) seamMinY = y
                    if (y > seamMaxY) seamMaxY = y
                }
            }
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
            val nZone = zoneGrid[nIdx]
            // BACK_BODY (Jubah Belakang) only tucks behind FRONT_CAPE (Jubah Depan) to close
            // front-to-back cape seams, never spilling into arms, torso, skirt, or legs.
            if (isBackCapeZone && nZone != CostumeZone.FRONT_CAPE.id) return
            // Never expand other zones into SKIP (0) or isolated cape regions (FRONT_CAPE / BACK_BODY).
            if (!isBackCapeZone && (nZone == CostumeZone.SKIP.id || nZone == CostumeZone.BACK_BODY.id || nZone == CostumeZone.FRONT_CAPE.id)) return
            // Keep arm overlap out of skirt, legs, and head so forearm slices do not pull dress edges in front.
            if (isArmZone && (nZone == CostumeZone.SKIRT.id || nZone == CostumeZone.LEG_R.id || nZone == CostumeZone.LEG_L.id || nZone == CostumeZone.HEAD.id)) return
            dist[nIdx] = nextDist
            queue[qTail++] = nIdx
        }

        tryVisit(x - 1, y)
        tryVisit(x + 1, y)
        tryVisit(x, y - 1)
        tryVisit(x, y + 1)
    }

    val fullBand = max(1f, overlapCells * 0.55f)
    val applyShoulderCapRound = isArmZone && hasTorsoSeam && seamMaxY > seamMinY
    val capHeight = if (applyShoulderCapRound) {
        max(3f, (seamMaxY - seamMinY + 1).toFloat() * 0.28f)
    } else {
        0f
    }

    for (i in 0 until total) {
        val d = dist[i]
        if (d > 0) {
            val baseWeight = if (d <= fullBand) {
                1f
            } else {
                val t = (d - fullBand) / max(1f, (overlapCells + 1f) - fullBand)
                (1f - t).coerceIn(0f, 1f)
            }
            if (applyShoulderCapRound && zoneGrid[i] == CostumeZone.UPPER_BODY.id) {
                val y = i / zoneWidth
                if (y < seamMinY + capHeight) {
                    // Taper the top of the arm->torso overlap into a rounded quarter-ellipse
                    // instead of expanding straight up into a boxy 90-degree shoulder corner.
                    val tNorm = ((y - seamMinY).toFloat() / capHeight).coerceIn(0f, 1f)
                    val oneMinus = 1f - tNorm
                    val capFactor = sqrt((1f - oneMinus * oneMinus).coerceIn(0f, 1f))
                    val effectiveFull = max(0f, fullBand * capFactor)
                    val effectiveOuter = max(0.5f, (overlapCells + 1f) * capFactor)
                    val rounded = when {
                        d <= effectiveFull -> 1f
                        d >= effectiveOuter -> 0f
                        else -> {
                            val tt = (d - effectiveFull) / max(0.5f, effectiveOuter - effectiveFull)
                            (1f - tt).coerceIn(0f, 1f)
                        }
                    } * (0.35f + 0.65f * capFactor)
                    weights[i] = min(baseWeight, rounded).coerceIn(0f, 1f)
                } else {
                    weights[i] = baseWeight
                }
            } else {
                weights[i] = baseWeight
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
 * Rigidly maps an A-pose arm item transform back onto the character's rest pose around
 * the exact shoulder deformation solved by Rust, so sleeves align seamlessly with rest-pose
 * arm bones while retaining full shoulder/elbow animation.
 */
fun applyArmUnrotateTransform(
    base: ItemTransform,
    unrotate: ArmUnrotateTransform
): ItemTransform {
    val rad = Math.toRadians(unrotate.rotDeg.toDouble())
    val cosR = cos(rad).toFloat()
    val sinR = sin(rad).toFloat()
    val dx = base.centerX - unrotate.aposeCenterX
    val dy = base.centerY - unrotate.aposeCenterY
    val newCx = unrotate.restCenterX + dx * cosR - dy * sinR
    val newCy = unrotate.restCenterY + dx * sinR + dy * cosR
    return base.copy(
        centerX = newCx,
        centerY = newCy,
        rotationDeg = base.rotationDeg + unrotate.rotDeg
    )
}

/**
 * Maps a sliced PNG rectangle back to the exact Live2D model-space [ItemTransform]
 * so all split pieces join seamlessly at the exact aligned position on the character.
 * When [meta.useAPose] is active and [zone] is [CostumeZone.ARM_R] or [CostumeZone.ARM_L],
 * the sleeve slice is automatically rotated back into rest pose.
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
    normalizedHeightPx: Int,
    zone: CostumeZone? = null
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

    val scaleX = ((partModelW * ppu) / safeNormW).coerceIn(0.05f, 64f)
    val scaleY = ((partModelH * ppu) / safeNormH).coerceIn(0.05f, 64f)

    val base = ItemTransform(
        centerX = partCenterX,
        centerY = partCenterY,
        scaleX = scaleX,
        scaleY = scaleY,
        rotationDeg = 0f
    )

    if (!meta.useAPose || zone == null) return base
    val unrotate = when (zone) {
        CostumeZone.ARM_R -> meta.armRUnrotate
        CostumeZone.ARM_L -> meta.armLUnrotate
        else -> null
    } ?: return base
    return applyArmUnrotateTransform(base, unrotate)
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
        CostumeZone.UPPER_BODY, CostumeZone.FRONT_CAPE -> {
            val pid = findPart("PartUpperBody", "UpperBody", "Body")
            if (pid != null) DrawOrderAnchor(DrawAnchorSide.AFTER, pid, 435f)
            else DrawOrderAnchor(DrawAnchorSide.EXACT, null, 435f)
        }
        CostumeZone.BACK_BODY -> {
            val lowestPart = findLowestBodyOrArmPart(parts)
            if (lowestPart != null) {
                DrawOrderAnchor(
                    DrawAnchorSide.BEFORE,
                    lowestPart.id,
                    (lowestPart.minDrawOrder - 2f).coerceIn(0f, 1000f)
                )
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 180f)
            }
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
        CostumeZone.LEG_R -> {
            val footPid = findPart("PartFootR", "PartLegR", "FootR", "LegR", "PartFoot", "PartLeg", "Foot", "Leg")
            val skirtPid = findPart("PartLowerBody", "PartSkirt", "LowerBody", "Skirt")
            when {
                footPid != null -> DrawOrderAnchor(DrawAnchorSide.AFTER, footPid, 300f)
                skirtPid != null -> DrawOrderAnchor(DrawAnchorSide.BEFORE, skirtPid, 300f)
                else -> DrawOrderAnchor(DrawAnchorSide.EXACT, null, 300f)
            }
        }
        CostumeZone.LEG_L -> {
            val footPid = findPart("PartFootL", "PartLegL", "FootL", "LegL", "PartFoot", "PartLeg", "Foot", "Leg")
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
 * Builds the [CostumeItem] for a split full-costume [zone] slice.
 *
 * Cape zones ([CostumeZone.FRONT_CAPE], [CostumeZone.BACK_BODY]) automatically use:
 * - Top collar/shoulder pivot (`pivotY = 0.08f`, matching the "Atas" chip) with exact
 *   [ItemTransform.centerY] compensation so zero vertical drift occurs.
 * - [MeshPreset.DENSE] for smooth shoulder drape and curved soft-cloth deformation.
 * - [PhysicsSwayPreset.LIGHT] for gentle shoulder-reactive cloth sway out of the box.
 */
fun buildFullCostumeZoneItem(
    zone: CostumeZone,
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
        zone = zone
    )
    val transform = if (zone.isCapeZone) {
        val ppu = if (meta.pixelsPerUnit > 1e-4f) meta.pixelsPerUnit else 1f
        val targetPivY = 0.08f
        val hWorld = max(1, normalizedHeightPx).toFloat() * exact.scaleY / ppu
        exact.copy(
            centerY = exact.centerY + (targetPivY - exact.pivotY) * hWorld,
            pivotY = targetPivY
        )
    } else {
        exact
    }
    return CostumeItem(
        id = itemId,
        name = "Kostum - ${zone.label}",
        sourcePngPath = pngPath,
        transform = transform,
        attachTarget = zone.attachTarget,
        meshPreset = if (zone.isCapeZone) MeshPreset.DENSE else MeshPreset.STANDARD,
        drawOrderAnchor = defaultAnchorForCostumeZone(zone, summary),
        physicsSway = if (zone.isCapeZone) PhysicsSwayPreset.LIGHT else PhysicsSwayPreset.NONE
    )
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

data class AiZonePolygon(
    val zone: CostumeZone,
    val points: List<Pair<Float, Float>>
)

private fun pointInPolygon(px: Float, py: Float, poly: List<Pair<Float, Float>>): Boolean {
    var inside = false
    val n = poly.size
    if (n < 3) return false
    var j = n - 1
    for (i in 0 until n) {
        val xi = poly[i].first
        val yi = poly[i].second
        val xj = poly[j].first
        val yj = poly[j].second
        val intersects = ((yi > py) != (yj > py)) &&
            (px < (xj - xi) * (py - yi) / ((yj - yi) + 1e-9f) + xi)
        if (intersects) inside = !inside
        j = i
    }
    return inside
}

private class IntFloatMinHeap(initialCapacity: Int) {
    private var keys = IntArray(max(16, initialCapacity))
    private var priorities = FloatArray(max(16, initialCapacity))
    var size: Int = 0
        private set

    fun push(key: Int, priority: Float) {
        if (size >= keys.size) {
            keys = keys.copyOf(keys.size * 2)
            priorities = priorities.copyOf(priorities.size * 2)
        }
        var idx = size++
        keys[idx] = key
        priorities[idx] = priority
        while (idx > 0) {
            val parent = (idx - 1) ushr 1
            if (priorities[parent] <= priorities[idx]) break
            val tk = keys[parent]
            val tp = priorities[parent]
            keys[parent] = keys[idx]
            priorities[parent] = priorities[idx]
            keys[idx] = tk
            priorities[idx] = tp
            idx = parent
        }
    }

    fun popKey(): Int {
        val res = keys[0]
        size--
        if (size > 0) {
            keys[0] = keys[size]
            priorities[0] = priorities[size]
            var idx = 0
            while (true) {
                val left = (idx shl 1) + 1
                val right = left + 1
                var smallest = idx
                if (left < size && priorities[left] < priorities[smallest]) smallest = left
                if (right < size && priorities[right] < priorities[smallest]) smallest = right
                if (smallest == idx) break
                val tk = keys[idx]
                val tp = priorities[idx]
                keys[idx] = keys[smallest]
                priorities[idx] = priorities[smallest]
                keys[smallest] = tk
                priorities[smallest] = tp
                idx = smallest
            }
        }
        return res
    }

    fun peekPriority(): Float = priorities[0]
}

/**
 * Hybrid AI + Code refinement:
 * 1. Rasterizes AI-detected garment polygons onto the zone grid (foreground appendages over torso/skirt).
 * 2. Detects connected opaque costume islands so detached parts (headbands, socks/shoes, bows) stay unified.
 * 3. Runs edge-aware Dijkstra watershed along inter-zone boundaries inside connected garments
 *    so boundaries snap sharply onto dark anime outlines and fabric color seams.
 * 4. Fills uncovered islands from [fallbackZoneGrid] and expands background cells via Voronoi BFS.
 */
fun refineAiPolygonsWithCostumeEdges(
    polygons: List<AiZonePolygon>,
    costumePreviewPixels: IntArray,
    previewWidth: Int,
    previewHeight: Int,
    overlay: OverlayNormRect,
    zoneWidth: Int,
    zoneHeight: Int,
    fallbackZoneGrid: ByteArray,
    boundaryBandCells: Int = max(2, min(5, zoneWidth / 56))
): ByteArray {
    val total = zoneWidth * zoneHeight
    if (zoneWidth <= 0 || zoneHeight <= 0 || total <= 0 || polygons.isEmpty()) {
        return fallbackZoneGrid.copyOf()
    }

    // Step 1: Sample costume opacity & RGB at every zone cell
    val opaque = BooleanArray(total)
    val cellR = IntArray(total)
    val cellG = IntArray(total)
    val cellB = IntArray(total)
    val cellLum = FloatArray(total)

    val safeOverlayW = max(1e-4f, overlay.width)
    val safeOverlayH = max(1e-4f, overlay.height)

    for (zy in 0 until zoneHeight) {
        val ty = (zy + 0.5f) / zoneHeight.toFloat()
        val v = (ty - overlay.top) / safeOverlayH
        val py = floor(v * previewHeight.toFloat()).toInt()
        val zRow = zy * zoneWidth
        if (py !in 0 until previewHeight) continue
        val pRow = py * previewWidth
        for (zx in 0 until zoneWidth) {
            val tx = (zx + 0.5f) / zoneWidth.toFloat()
            val u = (tx - overlay.left) / safeOverlayW
            val px = floor(u * previewWidth.toFloat()).toInt()
            if (px !in 0 until previewWidth) continue
            val argb = costumePreviewPixels[pRow + px]
            val a = (argb ushr 24) and 0xFF
            if (a > 14) {
                val idx = zRow + zx
                val r = (argb ushr 16) and 0xFF
                val g = (argb ushr 8) and 0xFF
                val b = argb and 0xFF
                opaque[idx] = true
                cellR[idx] = r
                cellG[idx] = g
                cellB[idx] = b
                cellLum[idx] = 0.299f * r + 0.587f * g + 0.114f * b
            }
        }
    }

    // Compute dark anime outline barrier score for opaque cells
    val darkBarrier = FloatArray(total)
    for (zy in 0 until zoneHeight) {
        val zRow = zy * zoneWidth
        for (zx in 0 until zoneWidth) {
            val idx = zRow + zx
            if (!opaque[idx]) continue
            val lum = cellLum[idx]
            var neighborMaxLum = lum
            if (zx > 0 && opaque[idx - 1]) neighborMaxLum = max(neighborMaxLum, cellLum[idx - 1])
            if (zx + 1 < zoneWidth && opaque[idx + 1]) neighborMaxLum = max(neighborMaxLum, cellLum[idx + 1])
            if (zy > 0 && opaque[idx - zoneWidth]) neighborMaxLum = max(neighborMaxLum, cellLum[idx - zoneWidth])
            if (zy + 1 < zoneHeight && opaque[idx + zoneWidth]) neighborMaxLum = max(neighborMaxLum, cellLum[idx + zoneWidth])
            val darkness = ((115f - lum) / 115f).coerceIn(0f, 1f)
            val localDrop = ((neighborMaxLum - lum) / 90f).coerceIn(0f, 1f)
            darkBarrier[idx] = darkness * (0.4f + 0.6f * localDrop)
        }
    }

    // Step 2: Rasterize AI polygons in priority order (back cape first, skirt/torso next, front cape, then head/sleeves/legs on top, SKIP last)
    fun zonePriority(zone: CostumeZone): Int = when (zone) {
        CostumeZone.BACK_BODY -> 0
        CostumeZone.SKIRT -> 1
        CostumeZone.UPPER_BODY -> 2
        CostumeZone.FRONT_CAPE -> 3
        CostumeZone.HEAD -> 4
        CostumeZone.ARM_R -> 5
        CostumeZone.ARM_L -> 6
        CostumeZone.LEG_R -> 7
        CostumeZone.LEG_L -> 8
        CostumeZone.SKIP -> 9
    }

    val sortedPolys = polygons.sortedBy { zonePriority(it.zone) }
    val rawZone = ByteArray(total)
    val explicitSkip = BooleanArray(total)

    for (poly in sortedPolys) {
        if (poly.points.size < 3) continue
        var minX = 1f
        var minY = 1f
        var maxX = 0f
        var maxY = 0f
        for ((x, y) in poly.points) {
            if (x < minX) minX = x
            if (x > maxX) maxX = x
            if (y < minY) minY = y
            if (y > maxY) maxY = y
        }
        val ix0 = floor(minX * zoneWidth).toInt().coerceIn(0, zoneWidth - 1)
        val ix1 = ceil(maxX * zoneWidth).toInt().coerceIn(0, zoneWidth - 1)
        val iy0 = floor(minY * zoneHeight).toInt().coerceIn(0, zoneHeight - 1)
        val iy1 = ceil(maxY * zoneHeight).toInt().coerceIn(0, zoneHeight - 1)

        for (zy in iy0..iy1) {
            val ty = (zy + 0.5f) / zoneHeight.toFloat()
            val zRow = zy * zoneWidth
            for (zx in ix0..ix1) {
                val tx = (zx + 0.5f) / zoneWidth.toFloat()
                if (pointInPolygon(tx, ty, poly.points)) {
                    val idx = zRow + zx
                    if (poly.zone == CostumeZone.SKIP) {
                        rawZone[idx] = CostumeZone.SKIP.id
                        explicitSkip[idx] = true
                    } else {
                        rawZone[idx] = poly.zone.id
                        explicitSkip[idx] = false
                    }
                }
            }
        }
    }

    // Step 3: Connected-component labeling of opaque costume islands
    val islandId = IntArray(total) { -1 }
    val bfsQueue = IntArray(total)
    var islandCount = 0
    val islandSizes = ArrayList<Int>()

    for (i in 0 until total) {
        if (!opaque[i] || islandId[i] != -1) continue
        val curId = islandCount++
        var qHead = 0
        var qTail = 0
        islandId[i] = curId
        bfsQueue[qTail++] = i
        while (qHead < qTail) {
            val cur = bfsQueue[qHead++]
            val x = cur % zoneWidth
            val y = cur / zoneWidth
            if (x > 0 && opaque[cur - 1] && islandId[cur - 1] == -1) {
                islandId[cur - 1] = curId
                bfsQueue[qTail++] = cur - 1
            }
            if (x + 1 < zoneWidth && opaque[cur + 1] && islandId[cur + 1] == -1) {
                islandId[cur + 1] = curId
                bfsQueue[qTail++] = cur + 1
            }
            if (y > 0 && opaque[cur - zoneWidth] && islandId[cur - zoneWidth] == -1) {
                islandId[cur - zoneWidth] = curId
                bfsQueue[qTail++] = cur - zoneWidth
            }
            if (y + 1 < zoneHeight && opaque[cur + zoneWidth] && islandId[cur + zoneWidth] == -1) {
                islandId[cur + zoneWidth] = curId
                bfsQueue[qTail++] = cur + zoneWidth
            }
        }
        islandSizes.add(qTail)
    }

    // Count AI zone votes and fallback votes per island
    val maxZoneId = CostumeZone.maxId
    val islandAiVotes = Array(islandCount) { IntArray(maxZoneId + 1) }
    val islandFallbackVotes = Array(islandCount) { IntArray(maxZoneId + 1) }
    val islandSkipCount = IntArray(islandCount)
    for (i in 0 until total) {
        val iid = islandId[i]
        if (iid < 0) continue
        if (explicitSkip[i]) {
            islandSkipCount[iid]++
        } else {
            val rz = rawZone[i].toInt()
            if (rz in 1..maxZoneId) islandAiVotes[iid][rz]++
        }
        val fb = if (i < fallbackZoneGrid.size) fallbackZoneGrid[i].toInt() else 0
        if (fb in 1..maxZoneId) islandFallbackVotes[iid][fb]++
    }

    // Decide unified islands (detached headbands, socks, shoes, floating bows) vs multi-zone islands (dress+sleeves)
    val unifiedZoneForIsland = ByteArray(islandCount) { -1 }
    for (iid in 0 until islandCount) {
        val votes = islandAiVotes[iid]
        var totalLabeled = 0
        var bestZone = 0
        var bestVotes = 0
        var activeZoneKinds = 0
        for (z in 1..maxZoneId) {
            if (votes[z] > 0) {
                totalLabeled += votes[z]
                activeZoneKinds++
                if (votes[z] > bestVotes) {
                    bestVotes = votes[z]
                    bestZone = z
                }
            }
        }
        val skipRatio = islandSkipCount[iid].toFloat() / max(1, islandSizes[iid]).toFloat()
        if (skipRatio >= 0.7f) {
            unifiedZoneForIsland[iid] = CostumeZone.SKIP.id
        } else if (totalLabeled == 0) {
            // Uncovered by AI -> use fallback majority for this island
            var fbBest = CostumeZone.UPPER_BODY.id.toInt()
            var fbBestCount = -1
            for (z in 1..maxZoneId) {
                if (islandFallbackVotes[iid][z] > fbBestCount) {
                    fbBestCount = islandFallbackVotes[iid][z]
                    fbBest = z
                }
            }
            unifiedZoneForIsland[iid] = fbBest.toByte()
        } else if (activeZoneKinds == 1 || bestVotes.toFloat() / totalLabeled.toFloat() >= 0.86f) {
            unifiedZoneForIsland[iid] = bestZone.toByte()
        }
    }

    val finalGrid = ByteArray(total)

    // Assign unified islands directly
    for (i in 0 until total) {
        val iid = islandId[i]
        if (iid >= 0) {
            val u = unifiedZoneForIsland[iid]
            if (u >= 0) {
                finalGrid[i] = u
            }
        }
    }

    // Step 4: Edge-aware Dijkstra watershed on multi-zone connected islands!
    // First compute BFS distance from inter-zone boundaries among AI-labeled opaque cells
    val boundaryDist = IntArray(total) { -1 }
    var bHead = 0
    var bTail = 0
    for (i in 0 until total) {
        val iid = islandId[i]
        if (iid < 0 || unifiedZoneForIsland[iid] >= 0) continue
        val z = rawZone[i]
        if (z <= 0) continue
        val x = i % zoneWidth
        val y = i / zoneWidth
        var isBoundary = false
        if (x > 0 && islandId[i - 1] == iid && rawZone[i - 1] > 0 && rawZone[i - 1] != z) isBoundary = true
        if (!isBoundary && x + 1 < zoneWidth && islandId[i + 1] == iid && rawZone[i + 1] > 0 && rawZone[i + 1] != z) isBoundary = true
        if (!isBoundary && y > 0 && islandId[i - zoneWidth] == iid && rawZone[i - zoneWidth] > 0 && rawZone[i - zoneWidth] != z) isBoundary = true
        if (!isBoundary && y + 1 < zoneHeight && islandId[i + zoneWidth] == iid && rawZone[i + zoneWidth] > 0 && rawZone[i + zoneWidth] != z) isBoundary = true
        if (isBoundary) {
            boundaryDist[i] = 0
            bfsQueue[bTail++] = i
        }
    }

    while (bHead < bTail) {
        val cur = bfsQueue[bHead++]
        val curD = boundaryDist[cur]
        if (curD >= boundaryBandCells) continue
        val nextD = curD + 1
        val iid = islandId[cur]
        val x = cur % zoneWidth
        val y = cur / zoneWidth
        fun relax(nIdx: Int) {
            if (islandId[nIdx] == iid && rawZone[nIdx] > 0 && boundaryDist[nIdx] == -1) {
                boundaryDist[nIdx] = nextD
                bfsQueue[bTail++] = nIdx
            }
        }
        if (x > 0) relax(cur - 1)
        if (x + 1 < zoneWidth) relax(cur + 1)
        if (y > 0) relax(cur - zoneWidth)
        if (y + 1 < zoneHeight) relax(cur + zoneWidth)
    }

    // Track per-(island, zone) whether any cell survived erosion; if not, keep its deepest interior cells as seeds
    val seedCountPerIslandZone = Array(islandCount) { IntArray(maxZoneId + 1) }
    val bestFallbackSeedIdx = Array(islandCount) { IntArray(maxZoneId + 1) { -1 } }
    val bestFallbackSeedDist = Array(islandCount) { IntArray(maxZoneId + 1) { -1 } }

    val distCost = FloatArray(total) { Float.POSITIVE_INFINITY }
    val heap = IntFloatMinHeap(max(256, total / 8))

    for (i in 0 until total) {
        val iid = islandId[i]
        if (iid < 0 || unifiedZoneForIsland[iid] >= 0) continue
        if (explicitSkip[i]) {
            finalGrid[i] = CostumeZone.SKIP.id
            continue
        }
        val z = rawZone[i].toInt()
        if (z in 1..maxZoneId) {
            val bd = boundaryDist[i]
            if (bd == -1 || bd >= boundaryBandCells) {
                // Interior locked seed!
                finalGrid[i] = z.toByte()
                distCost[i] = 0f
                heap.push(i, 0f)
                seedCountPerIslandZone[iid][z]++
            } else if (bd > bestFallbackSeedDist[iid][z]) {
                bestFallbackSeedDist[iid][z] = bd
                bestFallbackSeedIdx[iid][z] = i
            }
        }
    }

    // Guarantee thin zones inside a multi-zone island still keep at least their deepest interior seed
    for (iid in 0 until islandCount) {
        if (unifiedZoneForIsland[iid] >= 0) continue
        for (z in 1..maxZoneId) {
            if (seedCountPerIslandZone[iid][z] == 0) {
                val fallbackIdx = bestFallbackSeedIdx[iid][z]
                if (fallbackIdx >= 0) {
                    finalGrid[fallbackIdx] = z.toByte()
                    distCost[fallbackIdx] = 0f
                    heap.push(fallbackIdx, 0f)
                }
            }
        }
    }

    // Run Edge-Aware Dijkstra across uncertain boundary band + uncovered fringes within each island
    while (heap.size > 0) {
        val curCost = heap.peekPriority()
        val cur = heap.popKey()
        if (curCost > distCost[cur] + 1e-4f) continue
        val curZone = finalGrid[cur]
        val iid = islandId[cur]
        val cr = cellR[cur]
        val cg = cellG[cur]
        val cb = cellB[cur]
        val x = cur % zoneWidth
        val y = cur / zoneWidth

        fun tryStep(nIdx: Int) {
            if (islandId[nIdx] != iid || explicitSkip[nIdx]) return
            val dr = kotlin.math.abs(cr - cellR[nIdx])
            val dg = kotlin.math.abs(cg - cellG[nIdx])
            val db = kotlin.math.abs(cb - cellB[nIdx])
            val colorDiff = (dr + dg + db) * (1f / 3f)
            val edgeCost = 1f + colorDiff * 0.14f + darkBarrier[nIdx] * 18f
            val nextCost = curCost + edgeCost
            if (nextCost < distCost[nIdx]) {
                distCost[nIdx] = nextCost
                finalGrid[nIdx] = curZone
                heap.push(nIdx, nextCost)
            }
        }

        if (x > 0) tryStep(cur - 1)
        if (x + 1 < zoneWidth) tryStep(cur + 1)
        if (y > 0) tryStep(cur - zoneWidth)
        if (y + 1 < zoneHeight) tryStep(cur + zoneWidth)
    }

    // Step 5: Expand finalized opaque zones into transparent background cells via multi-source BFS
    val bgVisited = BooleanArray(total)
    var qHead = 0
    var qTail = 0
    for (i in 0 until total) {
        if (opaque[i]) {
            bgVisited[i] = true
            bfsQueue[qTail++] = i
        } else if (explicitSkip[i]) {
            finalGrid[i] = CostumeZone.SKIP.id
            bgVisited[i] = true
        }
    }

    if (qTail == 0) {
        // Fallback if preview had no opaque pixels at all
        for (i in 0 until total) {
            finalGrid[i] = if (rawZone[i] > 0) rawZone[i] else fallbackZoneGrid.getOrElse(i) { 0 }
        }
        return finalGrid
    }

    while (qHead < qTail) {
        val cur = bfsQueue[qHead++]
        val curZone = finalGrid[cur]
        val x = cur % zoneWidth
        val y = cur / zoneWidth

        fun visitBg(nIdx: Int) {
            if (!bgVisited[nIdx]) {
                bgVisited[nIdx] = true
                finalGrid[nIdx] = curZone
                bfsQueue[qTail++] = nIdx
            }
        }

        if (x > 0) visitBg(cur - 1)
        if (x + 1 < zoneWidth) visitBg(cur + 1)
        if (y > 0) visitBg(cur - zoneWidth)
        if (y + 1 < zoneHeight) visitBg(cur + zoneWidth)
    }

    return finalGrid
}

