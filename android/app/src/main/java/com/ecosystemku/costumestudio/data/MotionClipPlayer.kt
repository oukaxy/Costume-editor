package com.ecosystemku.costumestudio.data

import com.ecosystemku.costumestudio.model.ParamInfo
import com.ecosystemku.costumestudio.ui.friendlyMotionName
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.math.abs

data class MotionCurve(
    val segments: FloatArray,
    val restrictedBezier: Boolean
) {
    fun evaluate(timeSec: Float): Float {
        if (segments.size < 2) return 0f
        if (timeSec <= segments[0]) return segments[1]

        var t0 = segments[0]
        var v0 = segments[1]
        var i = 2

        while (i < segments.size) {
            val segType = segments[i].toInt()
            when (segType) {
                0 -> { // Linear: [0, t1, v1]
                    if (i + 2 >= segments.size) return v0
                    val t1 = segments[i + 1]
                    val v1 = segments[i + 2]
                    if (timeSec <= t1) {
                        val dt = t1 - t0
                        if (dt <= 1e-6f) return v1
                        val u = ((timeSec - t0) / dt).coerceIn(0f, 1f)
                        return v0 + (v1 - v0) * u
                    }
                    t0 = t1
                    v0 = v1
                    i += 3
                }
                1 -> { // Cubic Bezier: [1, c1t, c1v, c2t, c2v, t1, v1]
                    if (i + 6 >= segments.size) return v0
                    val c1t = segments[i + 1]
                    val c1v = segments[i + 2]
                    val c2t = segments[i + 3]
                    val c2v = segments[i + 4]
                    val t1 = segments[i + 5]
                    val v1 = segments[i + 6]
                    if (timeSec <= t1) {
                        val dt = t1 - t0
                        if (dt <= 1e-6f) return v1
                        val u = if (restrictedBezier) {
                            ((timeSec - t0) / dt).coerceIn(0f, 1f)
                        } else {
                            solveBezierT(timeSec, t0, c1t, c2t, t1)
                        }
                        return evalCubic(u, v0, c1v, c2v, v1)
                    }
                    t0 = t1
                    v0 = v1
                    i += 7
                }
                2 -> { // Stepped: [2, t1, v1]
                    if (i + 2 >= segments.size) return v0
                    val t1 = segments[i + 1]
                    val v1 = segments[i + 2]
                    if (timeSec < t1) return v0
                    t0 = t1
                    v0 = v1
                    i += 3
                }
                3 -> { // InverseStepped: [3, t1, v1]
                    if (i + 2 >= segments.size) return v0
                    val t1 = segments[i + 1]
                    val v1 = segments[i + 2]
                    if (timeSec <= t1) return v1
                    t0 = t1
                    v0 = v1
                    i += 3
                }
                else -> return v0
            }
        }
        return v0
    }

    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is MotionCurve) return false
        return restrictedBezier == other.restrictedBezier && segments.contentEquals(other.segments)
    }

    override fun hashCode(): Int = 31 * segments.contentHashCode() + restrictedBezier.hashCode()
}

private fun evalCubic(u: Float, p0: Float, p1: Float, p2: Float, p3: Float): Float {
    val inv = 1f - u
    return inv * inv * inv * p0 +
        3f * inv * inv * u * p1 +
        3f * inv * u * u * p2 +
        u * u * u * p3
}

private fun solveBezierT(targetT: Float, t0: Float, c1t: Float, c2t: Float, t1: Float): Float {
    var lo = 0f
    var hi = 1f
    for (iter in 0 until 12) {
        val mid = (lo + hi) * 0.5f
        val x = evalCubic(mid, t0, c1t, c2t, t1)
        if (abs(x - targetT) < 1e-4f) return mid
        if (x < targetT) lo = mid else hi = mid
    }
    return (lo + hi) * 0.5f
}

data class MotionClip(
    val id: String,
    val label: String,
    val fileName: String,
    val durationSec: Float,
    val loop: Boolean,
    val isIdle: Boolean,
    val isExpressionOnly: Boolean,
    val curves: Map<String, MotionCurve>,
    val staticParams: Map<String, Float> = emptyMap()
) {
    fun evaluateInto(
        timeSec: Float,
        baseParams: Map<String, Float>,
        paramBounds: Map<String, ParamInfo>
    ): Map<String, Float> {
        if (curves.isEmpty() && staticParams.isEmpty()) return baseParams
        val t = if (durationSec > 1e-4f) {
            val wrapped = timeSec % durationSec
            if (wrapped < 0f) wrapped + durationSec else wrapped
        } else {
            0f
        }
        val out = baseParams.toMutableMap()
        for ((paramId, curve) in curves) {
            val raw = curve.evaluate(t)
            val bounds = paramBounds[paramId]
            out[paramId] = if (bounds != null) raw.coerceIn(bounds.min, bounds.max) else raw
        }
        for ((paramId, raw) in staticParams) {
            val bounds = paramBounds[paramId] ?: continue
            out[paramId] = raw.coerceIn(bounds.min, bounds.max)
        }
        return out
    }
}

object MotionClipLoader {

    private val json = Json { ignoreUnknownKeys = true }

    fun loadFromModelDir(baseModelDir: File): List<MotionClip> {
        if (!baseModelDir.isDirectory) return emptyList()
        val model3File = findModel3Json(baseModelDir) ?: return emptyList()
        val rootObj = runCatching {
            json.parseToJsonElement(model3File.readText()).jsonObject
        }.getOrNull() ?: return emptyList()

        val motionsObj = rootObj["FileReferences"]
            ?.jsonObject
            ?.get("Motions")
            ?.jsonObject
            ?: return emptyList()

        val seenFiles = LinkedHashSet<String>()
        val loaded = mutableListOf<MotionClip>()

        for ((_, groupVal) in motionsObj) {
            val entries = runCatching { groupVal.jsonArray }.getOrNull() ?: continue
            for (entry in entries) {
                val rel = runCatching {
                    entry.jsonObject["File"]?.jsonPrimitive?.content
                }.getOrNull()?.takeIf { it.isNotBlank() } ?: continue

                val resolved = resolveMotionFile(baseModelDir, rel) ?: continue
                val key = resolved.canonicalPath
                if (!seenFiles.add(key)) continue

                parseMotionFile(resolved)?.let { loaded.add(it) }
            }
        }

        return loaded.sortedWith(
            compareBy<MotionClip>(
                { !it.isIdle },
                { it.isExpressionOnly },
                { it.fileName.lowercase().startsWith("bound") },
                { it.label.lowercase() }
            )
        )
    }

    fun parseMotionJson(fileName: String, rawJson: String): MotionClip? {
        val root = runCatching { json.parseToJsonElement(rawJson).jsonObject }.getOrNull() ?: return null
        val meta = root["Meta"]?.jsonObject
        val duration = meta?.get("Duration")?.jsonPrimitive?.floatOrNull ?: 0f
        val loop = meta?.get("Loop")?.jsonPrimitive?.booleanOrNull ?: true
        val restricted = meta?.get("AreBeziersRestricted")?.jsonPrimitive?.booleanOrNull ?: true

        val curvesArr = root["Curves"]?.jsonArray ?: return null
        val curveMap = LinkedHashMap<String, MotionCurve>()
        for (item in curvesArr) {
            val obj = runCatching { item.jsonObject }.getOrNull() ?: continue
            val target = obj["Target"]?.jsonPrimitive?.content ?: continue
            if (!target.equals("Parameter", ignoreCase = true)) continue
            val paramId = obj["Id"]?.jsonPrimitive?.content?.takeIf { it.isNotBlank() } ?: continue
            val segArr = obj["Segments"]?.jsonArray ?: continue
            if (segArr.size < 2) continue
            val floats = FloatArray(segArr.size) { idx ->
                segArr[idx].jsonPrimitive.floatOrNull ?: 0f
            }
            curveMap[paramId] = MotionCurve(floats, restricted)
        }
        if (curveMap.isEmpty()) return null

        val lowerName = fileName.lowercase()
        val isIdle = lowerName.contains("wait") || lowerName.contains("idle")
        val isExpr = lowerName.contains("expression") || lowerName.startsWith("20_")

        return MotionClip(
            id = fileName,
            label = friendlyMotionName(fileName),
            fileName = fileName,
            durationSec = duration.coerceAtLeast(0.1f),
            loop = loop,
            isIdle = isIdle,
            isExpressionOnly = isExpr,
            curves = curveMap
        )
    }

    private fun parseMotionFile(file: File): MotionClip? {
        val text = runCatching { file.readText() }.getOrNull() ?: return null
        return parseMotionJson(file.name, text)
    }

    private fun findModel3Json(baseDir: File): File? {
        val primary = File(baseDir, "Character.model3.json")
        if (primary.isFile) return primary
        return baseDir.listFiles()?.firstOrNull { it.isFile && it.name.endsWith(".model3.json", ignoreCase = true) }
    }

    private fun resolveMotionFile(baseDir: File, rel: String): File? {
        val norm = rel.replace('\\', '/')
        if (norm.contains("..")) return null
        val direct = File(baseDir, norm)
        if (direct.isFile) return direct
        val fname = File(norm).name
        val motionsSub = File(baseDir, "motions")
        if (motionsSub.isDirectory) {
            motionsSub.listFiles()?.firstOrNull { it.isFile && it.name.equals(fname, ignoreCase = true) }?.let {
                return it
            }
        }
        return baseDir.walkTopDown()
            .maxDepth(3)
            .firstOrNull { it.isFile && it.name.equals(fname, ignoreCase = true) }
    }
}
