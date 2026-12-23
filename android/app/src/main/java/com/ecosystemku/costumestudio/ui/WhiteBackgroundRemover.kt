package com.ecosystemku.costumestudio.ui

import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sqrt

data class WhiteBgRemovalConfig(
    val enabled: Boolean = false,
    val tolerance: Int = 34,
    val extraSeeds: List<Pair<Float, Float>> = emptyList()
)

data class RgbColor(val r: Int, val g: Int, val b: Int)

/**
 * Detects whether an image has an opaque bright/white border covering a large portion
 * of its outer frame (typical for AI outputs generated on a solid white guide).
 */
fun hasOpaqueWhiteBorder(pixels: IntArray, width: Int, height: Int): Boolean {
    if (width <= 0 || height <= 0 || pixels.size < width * height) return false
    var total = 0
    var whiteOpaque = 0
    val stepX = max(1, width / 40)
    val stepY = max(1, height / 40)

    fun check(idx: Int) {
        val px = pixels[idx]
        val a = (px ushr 24) and 0xFF
        total++
        if (a > 200) {
            val r = (px ushr 16) and 0xFF
            val g = (px ushr 8) and 0xFF
            val b = px and 0xFF
            val mn = min(r, min(g, b))
            val mx = max(r, max(g, b))
            if (mn >= 215 && (mx - mn) <= 32) {
                whiteOpaque++
            }
        }
    }

    for (x in 0 until width step stepX) {
        check(x)
        check((height - 1) * width + x)
    }
    for (y in 0 until height step stepY) {
        check(y * width)
        check(y * width + (width - 1))
    }
    return total > 0 && whiteOpaque.toFloat() / total.toFloat() >= 0.45f
}

/**
 * Estimates the background RGB color by taking the median of bright, low-saturation
 * opaque pixels near the 4 corners and edge midpoints (handles #FEFEFE / JPEG drift).
 */
fun detectCornerBackgroundColor(pixels: IntArray, width: Int, height: Int): RgbColor {
    if (width <= 0 || height <= 0 || pixels.size < width * height) return RgbColor(255, 255, 255)
    val rs = ArrayList<Int>(128)
    val gs = ArrayList<Int>(128)
    val bs = ArrayList<Int>(128)

    fun sample(x: Int, y: Int) {
        val px = pixels[y * width + x]
        val a = (px ushr 24) and 0xFF
        if (a < 200) return
        val r = (px ushr 16) and 0xFF
        val g = (px ushr 8) and 0xFF
        val b = px and 0xFF
        val mn = min(r, min(g, b))
        val mx = max(r, max(g, b))
        val lum = 0.30f * r + 0.59f * g + 0.11f * b
        if (lum >= 180f && (mx - mn) <= 45) {
            rs.add(r)
            gs.add(g)
            bs.add(b)
        }
    }

    val patch = min(10, max(1, min(width, height) / 10))
    for (dy in 0 until patch) {
        for (dx in 0 until patch) {
            sample(dx, dy)
            sample(width - 1 - dx, dy)
            sample(dx, height - 1 - dy)
            sample(width - 1 - dx, height - 1 - dy)
        }
    }
    val midX = width / 2
    val midY = height / 2
    sample(midX, 0)
    sample(midX, height - 1)
    sample(0, midY)
    sample(width - 1, midY)

    if (rs.isEmpty()) return RgbColor(255, 255, 255)
    rs.sort()
    gs.sort()
    bs.sort()
    val mid = rs.size / 2
    return RgbColor(rs[mid], gs[mid], bs[mid])
}

/**
 * Removes solid white/near-white background without altering image dimensions or shifting pixels:
 * 1) 4-connected BFS flood-fill from the outer frame (protects white clothing inside outlines).
 * 2) Optional BFS flood-fill from user-tapped seed points (clears enclosed gaps like armpits/legs).
 * 3) 2-pass anti-halo soft alpha edge + background color decontamination (unmixes white fringe).
 */
fun removeWhiteBackgroundArgb(
    sourcePixels: IntArray,
    width: Int,
    height: Int,
    config: WhiteBgRemovalConfig
): IntArray {
    if (!config.enabled || width <= 0 || height <= 0 || sourcePixels.size < width * height) {
        return sourcePixels.copyOf()
    }

    val total = width * height
    val out = sourcePixels.copyOf()
    val tol = config.tolerance.coerceIn(4, 110).toFloat()
    val bg = detectCornerBackgroundColor(sourcePixels, width, height)
    val bgR = bg.r.toFloat()
    val bgG = bg.g.toFloat()
    val bgB = bg.b.toFloat()

    fun colorDistTo(r: Int, g: Int, b: Int, tr: Float, tg: Float, tb: Float): Float {
        val dr = r - tr
        val dg = g - tg
        val db = b - tb
        return sqrt(0.30f * dr * dr + 0.59f * dg * dg + 0.11f * db * db)
    }

    fun isBgMatch(px: Int, refR: Float, refG: Float, refB: Float, maxDist: Float, maxChroma: Float): Boolean {
        val a = (px ushr 24) and 0xFF
        if (a <= 10) return true
        val r = (px ushr 16) and 0xFF
        val g = (px ushr 8) and 0xFF
        val b = px and 0xFF
        val chroma = max(r, max(g, b)) - min(r, min(g, b))
        if (chroma > maxChroma) return false
        return colorDistTo(r, g, b, refR, refG, refB) <= maxDist
    }

    val visited = BooleanArray(total)
    val removed = BooleanArray(total)
    val queue = IntArray(total)
    var qHead = 0
    var qTail = 0

    fun enqueueIfMatch(idx: Int, refR: Float, refG: Float, refB: Float, maxDist: Float, maxChroma: Float) {
        if (visited[idx]) return
        if (isBgMatch(sourcePixels[idx], refR, refG, refB, maxDist, maxChroma)) {
            visited[idx] = true
            removed[idx] = true
            queue[qTail++] = idx
        }
    }

    val baseChroma = max(18f, tol * 0.85f)

    // Stage 1A: Seed from all 4 outer borders
    for (x in 0 until width) {
        enqueueIfMatch(x, bgR, bgG, bgB, tol, baseChroma)
        enqueueIfMatch((height - 1) * width + x, bgR, bgG, bgB, tol, baseChroma)
    }
    for (y in 1 until height - 1) {
        enqueueIfMatch(y * width, bgR, bgG, bgB, tol, baseChroma)
        enqueueIfMatch(y * width + (width - 1), bgR, bgG, bgB, tol, baseChroma)
    }

    // Standard 4-connected BFS (prevents leaking diagonally across 1px anime lineart)
    while (qHead < qTail) {
        val idx = queue[qHead++]
        val y = idx / width
        val x = idx - y * width
        if (x > 0) enqueueIfMatch(idx - 1, bgR, bgG, bgB, tol, baseChroma)
        if (x + 1 < width) enqueueIfMatch(idx + 1, bgR, bgG, bgB, tol, baseChroma)
        if (y > 0) enqueueIfMatch(idx - width, bgR, bgG, bgB, tol, baseChroma)
        if (y + 1 < height) enqueueIfMatch(idx + width, bgR, bgG, bgB, tol, baseChroma)
    }

    // Stage 1B: Seed enclosed gaps tapped by the user (e.g. armpit / between legs)
    if (config.extraSeeds.isNotEmpty()) {
        val seedTol = max(tol, 36f)
        val seedChroma = max(22f, seedTol * 0.90f)
        for ((nx, ny) in config.extraSeeds) {
            val sx = (nx.coerceIn(0f, 1f) * (width - 1)).roundToInt()
            val sy = (ny.coerceIn(0f, 1f) * (height - 1)).roundToInt()
            val centerPx = sourcePixels[sy * width + sx]
            val ca = (centerPx ushr 24) and 0xFF
            val (refR, refG, refB) = if (ca > 10) {
                val cr = (centerPx ushr 16) and 0xFF
                val cg = (centerPx ushr 8) and 0xFF
                val cb = centerPx and 0xFF
                val lum = 0.30f * cr + 0.59f * cg + 0.11f * cb
                val chroma = max(cr, max(cg, cb)) - min(cr, min(cg, cb))
                // Only use tapped color as reference if it is reasonably bright/neutral;
                // otherwise fall back to corner background color to prevent accidental body deletion.
                if (lum >= 150f && chroma <= 55) {
                    Triple(cr.toFloat(), cg.toFloat(), cb.toFloat())
                } else {
                    Triple(bgR, bgG, bgB)
                }
            } else {
                Triple(bgR, bgG, bgB)
            }

            qHead = 0
            qTail = 0
            val rMinX = max(0, sx - 1)
            val rMaxX = min(width - 1, sx + 1)
            val rMinY = max(0, sy - 1)
            val rMaxY = min(height - 1, sy + 1)
            for (y in rMinY..rMaxY) {
                for (x in rMinX..rMaxX) {
                    enqueueIfMatch(y * width + x, refR, refG, refB, seedTol, seedChroma)
                }
            }
            while (qHead < qTail) {
                val idx = queue[qHead++]
                val y = idx / width
                val x = idx - y * width
                if (x > 0) enqueueIfMatch(idx - 1, refR, refG, refB, seedTol, seedChroma)
                if (x + 1 < width) enqueueIfMatch(idx + 1, refR, refG, refB, seedTol, seedChroma)
                if (y > 0) enqueueIfMatch(idx - width, refR, refG, refB, seedTol, seedChroma)
                if (y + 1 < height) enqueueIfMatch(idx + width, refR, refG, refB, seedTol, seedChroma)
            }
        }
    }

    // Clear all flood-filled background pixels
    for (i in 0 until total) {
        if (removed[i]) out[i] = 0
    }

    // Stage 2: 2-pass anti-halo edge feather + white background color decontamination
    fun dehaloRim(rimMask: BooleanArray, edgeDist: Float, edgeChroma: Float, passStrength: Float): BooleanArray {
        val nextFaded = BooleanArray(total)
        for (y in 0 until height) {
            val row = y * width
            val y0 = max(0, y - 1)
            val y1 = min(height - 1, y + 1)
            for (x in 0 until width) {
                val idx = row + x
                if (removed[idx]) continue
                val px = out[idx]
                val a = (px ushr 24) and 0xFF
                if (a <= 14) continue

                var touchesBg = false
                val x0 = max(0, x - 1)
                val x1 = min(width - 1, x + 1)
                outer@ for (ny in y0..y1) {
                    val nRow = ny * width
                    for (nx in x0..x1) {
                        val nIdx = nRow + nx
                        if (nIdx != idx && rimMask[nIdx]) {
                            touchesBg = true
                            break@outer
                        }
                    }
                }
                if (!touchesBg) continue

                val r = (px ushr 16) and 0xFF
                val g = (px ushr 8) and 0xFF
                val b = px and 0xFF
                val chroma = max(r, max(g, b)) - min(r, min(g, b))
                if (chroma > edgeChroma) continue

                val dist = colorDistTo(r, g, b, bgR, bgG, bgB)
                if (dist >= edgeDist) continue

                // Only feather pixels closer to white than the darkest outline
                val t = (dist / edgeDist).coerceIn(0f, 1f)
                val keepRatio = (t.pow(1.15f) * passStrength + (1f - passStrength)).coerceIn(0f, 1f)
                val newAlpha = (a * keepRatio).roundToInt()
                if (newAlpha <= 16) {
                    out[idx] = 0
                    removed[idx] = true
                    nextFaded[idx] = true
                } else {
                    val af = (newAlpha / 255f).coerceAtLeast(0.12f)
                    val invA = 1f - af
                    val ur = ((r - invA * bgR) / af).roundToInt().coerceIn(0, 255)
                    val ug = ((g - invA * bgG) / af).roundToInt().coerceIn(0, 255)
                    val ub = ((b - invA * bgB) / af).roundToInt().coerceIn(0, 255)
                    out[idx] = (newAlpha shl 24) or (ur shl 16) or (ug shl 8) or ub
                    if (newAlpha < a - 20 || abs(dist) < edgeDist * 0.65f) {
                        nextFaded[idx] = true
                    }
                }
            }
        }
        return nextFaded
    }

    val pass1Dist = (tol * 2.3f + 28f).coerceAtMost(195f)
    val pass1Chroma = (tol * 1.05f + 24f).coerceAtMost(90f)
    val pass1Faded = dehaloRim(removed, pass1Dist, pass1Chroma, 1.0f)

    // Gentle second pass targets only faint residual white fringe adjacent to faded pass-1 rim
    val pass2Dist = (tol * 1.4f + 16f).coerceAtMost(120f)
    val pass2Chroma = (tol * 0.7f + 14f).coerceAtMost(50f)
    dehaloRim(pass1Faded, pass2Dist, pass2Chroma, 0.75f)

    return out
}
