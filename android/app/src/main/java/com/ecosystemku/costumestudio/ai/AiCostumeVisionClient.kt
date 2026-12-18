package com.ecosystemku.costumestudio.ai

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import com.ecosystemku.costumestudio.ui.AiZonePolygon
import com.ecosystemku.costumestudio.ui.CostumeZone
import com.ecosystemku.costumestudio.ui.OverlayNormRect
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.net.URLEncoder
import java.util.Base64
import kotlin.math.max
import kotlin.math.min

private val lenientJson = Json {
    ignoreUnknownKeys = true
    isLenient = true
}

data class AiZoneDetectionResult(
    val polygons: List<AiZonePolygon>,
    val detectedZonesCount: Int
)

fun validateAndNormalizeBaseUrl(rawUrl: String): Result<String> {
    val trimmed = rawUrl.trim().trimEnd('/')
    if (trimmed.isEmpty()) {
        return Result.failure(IllegalArgumentException("Base URL belum diisi."))
    }
    val uri = try {
        URI(trimmed)
    } catch (_: Exception) {
        return Result.failure(IllegalArgumentException("Format Base URL tidak valid."))
    }
    val scheme = uri.scheme?.lowercase()
    val host = uri.host?.lowercase().orEmpty()
    if (host.isEmpty()) {
        return Result.failure(IllegalArgumentException("Base URL harus menyertakan alamat domain (contoh: https://...)."))
    }
    val isLocalHost = host == "localhost" ||
        host == "127.0.0.1" ||
        host.startsWith("192.168.") ||
        host.startsWith("10.")
    if (scheme != "https" && !(scheme == "http" && isLocalHost)) {
        return Result.failure(
            IllegalArgumentException("Gunakan alamat https:// (http:// hanya diizinkan untuk server lokal/LAN).")
        )
    }
    return Result.success(trimmed)
}

fun buildGeminiEndpointUrl(baseUrl: String, model: String): String {
    val cleanBase = baseUrl.trim().trimEnd('/')
    val cleanModel = model.trim().removePrefix("models/")
    if (cleanBase.contains(":generateContent", ignoreCase = true)) {
        return cleanBase
    }
    val encodedModel = URLEncoder.encode(cleanModel, "UTF-8").replace("+", "%20")
    val hasVersionSuffix = cleanBase.endsWith("/v1beta", ignoreCase = true) ||
        cleanBase.endsWith("/v1", ignoreCase = true) ||
        cleanBase.endsWith("/v1alpha", ignoreCase = true)
    return if (hasVersionSuffix) {
        "$cleanBase/models/$encodedModel:generateContent"
    } else {
        "$cleanBase/v1beta/models/$encodedModel:generateContent"
    }
}

fun buildOpenAiChatUrl(baseUrl: String): String {
    val cleanBase = baseUrl.trim().trimEnd('/')
    if (cleanBase.endsWith("/chat/completions", ignoreCase = true)) {
        return cleanBase
    }
    val path = try {
        URI(cleanBase).path.orEmpty().trimEnd('/')
    } catch (_: Exception) {
        ""
    }
    return if (path.isEmpty()) {
        "$cleanBase/v1/chat/completions"
    } else {
        "$cleanBase/chat/completions"
    }
}

fun previewResolvedEndpointUrl(config: AiProviderConfig): String {
    val base = config.baseUrl.trim()
    val model = config.model.trim().ifEmpty { config.providerType.defaultModel }
    if (base.isEmpty()) return ""
    return when (config.providerType) {
        AiProviderType.GEMINI -> buildGeminiEndpointUrl(base, model)
        AiProviderType.OPENAI_COMPATIBLE -> buildOpenAiChatUrl(base)
    }
}

fun buildCostumeZonePrompt(): String = """
You are a precision 2D Live2D anime costume segmentation expert.
Look at the image: it shows a full-body costume overlaid on a faint character silhouette inside a normalized 0..1000 coordinate frame (coordinate grid ticks 100..900 are drawn along the top and left edges; x=0 is left edge, x=1000 is right edge, y=0 is top edge, y=1000 is bottom edge).

Task:
Trace tight, accurate polygon outlines around EVERY visible garment/accessory part of the costume and assign each polygon to the exact Live2D body zone below.

Zones (use VIEWER / SCREEN left-right strictly!):
- "HEAD": headbands, hats, ribbons, hairpins, bows, veils, glasses on the head.
- "UPPER_BODY": collar, neck bow, blouse, vest, bodice, corset, jacket torso down to the natural waist seam. Do NOT include sleeves or the flared skirt below the waist.
- "ARM_R": VIEWER'S LEFT side of the image (x < 500) — left-side sleeve, shoulder puff, wrist cuff, lace cuff, glove, armlet. Trace tightly along the shoulder seam, outer sleeve edge, cuff ruffle, and inner sleeve/armpit so it does NOT swallow the flared skirt beside it.
- "ARM_L": VIEWER'S RIGHT side of the image (x > 500) — right-side sleeve, shoulder puff, wrist cuff, lace cuff, glove, armlet. Trace tightly along the shoulder seam, outer sleeve edge, cuff ruffle, and inner sleeve/armpit so it does NOT swallow the flared skirt beside it.
- "SKIRT": skirt, flared dress lower half, peplum, waist bows, shorts, or pants below the waist seam. Include the FULL wide flared left and right edges of the skirt!
- "LEG_R": VIEWER'S LEFT side of the image (x < 500) — left-side sock, stocking, thigh-high, garter, shoe, or boot.
- "LEG_L": VIEWER'S RIGHT side of the image (x > 500) — right-side sock, stocking, thigh-high, garter, shoe, or boot.
- "SKIP": optional, ONLY if there is an unwanted floating text/watermark that should not be attached.

Rules:
1. Use 8 to 24 vertices per polygon along actual garment seams (shoulder seam, armpit, cuff edge, corset waist, wide skirt hem).
2. All coordinates must be integers in [0, 1000] formatted as [x, y].
3. Omit zones that have no garment in the image.
4. Reply with ONLY raw valid JSON matching this exact structure (no markdown, no explanation):
{
  "zones": [
    { "zone": "HEAD", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] },
    { "zone": "UPPER_BODY", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] },
    { "zone": "ARM_R", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] },
    { "zone": "ARM_L", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] },
    { "zone": "SKIRT", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] },
    { "zone": "LEG_R", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] },
    { "zone": "LEG_L", "polygons": [[[x1,y1],[x2,y2],[x3,y3]]] }
  ]
}
""".trimIndent()

fun stripReasoningAndFences(rawText: String): String {
    var s = rawText.trim()
    // Remove <think>...</think> blocks emitted by reasoning models/relays
    s = s.replace(Regex("<think>[\\s\\S]*?</think>", RegexOption.IGNORE_CASE), "").trim()
    // Remove ```json ... ``` markdown fences
    if (s.startsWith("```")) {
        s = s.removePrefix("```json").removePrefix("```JSON").removePrefix("```").trim()
        val endFence = s.lastIndexOf("```")
        if (endFence >= 0) {
            s = s.substring(0, endFence).trim()
        }
    }
    val start = s.indexOf('{')
    val end = s.lastIndexOf('}')
    if (start >= 0 && end > start) {
        s = s.substring(start, end + 1)
    }
    return s
}

private fun parseRawZoneAlias(rawName: String): String =
    rawName.trim().uppercase().replace('-', '_').replace(' ', '_')

private fun classifyZoneWithSideDisambiguation(rawName: String, centroidX: Float): CostumeZone? {
    val key = parseRawZoneAlias(rawName)
    return when (key) {
        "HEAD", "HAT", "HAIR", "HEADBAND", "HEADPIECE", "KEPALA" -> CostumeZone.HEAD
        "UPPER_BODY", "BODY", "TORSO", "TOP", "SHIRT", "BODICE", "CORSET", "CHEST", "BADAN" ->
            CostumeZone.UPPER_BODY
        "SKIRT", "LOWER_BODY", "WAIST", "HIPS", "DRESS_LOWER", "ROK" -> CostumeZone.SKIRT
        "SKIP", "IGNORE", "NONE", "ABAIKAN" -> CostumeZone.SKIP
        "ARM_R", "ARM_L", "LEFT_ARM", "RIGHT_ARM", "SLEEVE_L", "SLEEVE_R",
        "LEFT_SLEEVE", "RIGHT_SLEEVE", "ARM_LEFT", "ARM_RIGHT", "LENGAN_KIRI", "LENGAN_KANAN" -> {
            // Auto-disambiguate viewer-left vs character-left using actual polygon centroid X!
            // Viewer-left (x < 0.5) is always ARM_R (Lengan Kiri Layar), viewer-right is ARM_L.
            if (centroidX < 0.5f) CostumeZone.ARM_R else CostumeZone.ARM_L
        }
        "LEG_R", "LEG_L", "LEFT_LEG", "RIGHT_LEG", "LEG_LEFT", "LEG_RIGHT",
        "FOOT_L", "FOOT_R", "SHOE_L", "SHOE_R", "SOCK_L", "SOCK_R",
        "LEFT_SHOE", "RIGHT_SHOE", "KAKI_KIRI", "KAKI_KANAN" -> {
            if (centroidX < 0.5f) CostumeZone.LEG_R else CostumeZone.LEG_L
        }
        else -> null
    }
}

private fun parsePointPair(el: JsonElement): Pair<Float, Float>? {
    return when (el) {
        is JsonArray -> {
            if (el.size < 2) return null
            val x = el[0].jsonPrimitive.floatOrNull ?: return null
            val y = el[1].jsonPrimitive.floatOrNull ?: return null
            x to y
        }
        is JsonObject -> {
            val x = (el["x"] ?: el["X"])?.jsonPrimitive?.floatOrNull ?: return null
            val y = (el["y"] ?: el["Y"])?.jsonPrimitive?.floatOrNull ?: return null
            x to y
        }
        else -> null
    }
}

private fun extractPolygonsFromZoneObj(obj: JsonObject): List<List<Pair<Float, Float>>> {
    val result = mutableListOf<List<Pair<Float, Float>>>()
    val polysEl = obj["polygons"]
    if (polysEl is JsonArray) {
        for (polyEl in polysEl) {
            if (polyEl is JsonArray) {
                val pts = polyEl.mapNotNull(::parsePointPair)
                if (pts.size >= 3) result.add(pts)
            }
        }
    }
    val singlePolyEl = obj["polygon"] ?: obj["points"]
    if (singlePolyEl is JsonArray) {
        val pts = singlePolyEl.mapNotNull(::parsePointPair)
        if (pts.size >= 3) result.add(pts)
    }
    val boxEl = obj["box"] ?: obj["bbox"] ?: obj["box_2d"]
    if (result.isEmpty() && boxEl is JsonArray && boxEl.size >= 4) {
        val a = boxEl[0].jsonPrimitive.floatOrNull
        val b = boxEl[1].jsonPrimitive.floatOrNull
        val c = boxEl[2].jsonPrimitive.floatOrNull
        val d = boxEl[3].jsonPrimitive.floatOrNull
        if (a != null && b != null && c != null && d != null) {
            // Standard [xMin, yMin, xMax, yMax]
            val x0 = min(a, c)
            val x1 = max(a, c)
            val y0 = min(b, d)
            val y1 = max(b, d)
            result.add(listOf(x0 to y0, x1 to y0, x1 to y1, x0 to y1))
        }
    }
    return result
}

fun parseAiZoneDetectionJson(rawResponseText: String): Result<AiZoneDetectionResult> {
    val jsonText = stripReasoningAndFences(rawResponseText)
    if (jsonText.isEmpty()) {
        return Result.failure(IllegalStateException("AI tidak mengembalikan data JSON yang valid."))
    }

    val root = try {
        lenientJson.parseToJsonElement(jsonText).jsonObject
    } catch (e: Exception) {
        return Result.failure(IllegalStateException("Format respons AI tidak dapat dibaca sebagai JSON: ${e.message}"))
    }

    val rawEntries = mutableListOf<Pair<String, List<Pair<Float, Float>>>>()

    val zonesArr = root["zones"] as? JsonArray
    if (zonesArr != null) {
        for (item in zonesArr) {
            val obj = item as? JsonObject ?: continue
            val name = (obj["zone"] ?: obj["part"] ?: obj["label"] ?: obj["name"])
                ?.jsonPrimitive?.contentOrNull ?: continue
            for (poly in extractPolygonsFromZoneObj(obj)) {
                rawEntries.add(name to poly)
            }
        }
    } else {
        // Tolerate flat map format: { "HEAD": [[[x,y],...]], "SKIRT": [...] }
        for ((key, value) in root) {
            when (value) {
                is JsonArray -> {
                    val first = value.firstOrNull()
                    if (first is JsonArray && first.firstOrNull() is JsonArray) {
                        for (polyEl in value) {
                            val pts = (polyEl as? JsonArray)?.mapNotNull(::parsePointPair).orEmpty()
                            if (pts.size >= 3) rawEntries.add(key to pts)
                        }
                    } else {
                        val pts = value.mapNotNull(::parsePointPair)
                        if (pts.size >= 3) rawEntries.add(key to pts)
                    }
                }
                is JsonObject -> {
                    for (poly in extractPolygonsFromZoneObj(value)) {
                        rawEntries.add(key to poly)
                    }
                }
                else -> Unit
            }
        }
    }

    if (rawEntries.isEmpty()) {
        return Result.failure(IllegalStateException("AI tidak menemukan area bagian kostum di gambar ini."))
    }

    // Auto-detect whether AI returned 0..1000 scale (expected) or 0..1 normalized floats
    var maxCoord = 0f
    for ((_, pts) in rawEntries) {
        for ((x, y) in pts) {
            if (x > maxCoord) maxCoord = x
            if (y > maxCoord) maxCoord = y
        }
    }
    val divisor = if (maxCoord <= 1.05f) 1f else 1000f

    val parsedPolygons = mutableListOf<AiZonePolygon>()
    val seenActiveZones = mutableSetOf<CostumeZone>()

    for ((rawName, pts) in rawEntries.take(64)) {
        val normPts = pts.take(128).map { (x, y) ->
            (x / divisor).coerceIn(0f, 1f) to (y / divisor).coerceIn(0f, 1f)
        }
        if (normPts.size < 3) continue
        val centroidX = normPts.map { it.first }.average().toFloat()
        val zone = classifyZoneWithSideDisambiguation(rawName, centroidX) ?: continue
        parsedPolygons.add(AiZonePolygon(zone = zone, points = normPts))
        if (zone != CostumeZone.SKIP) {
            seenActiveZones.add(zone)
        }
    }

    if (parsedPolygons.isEmpty()) {
        return Result.failure(IllegalStateException("Tidak ada zona bagian tubuh yang cocok dari respons AI."))
    }

    return Result.success(
        AiZoneDetectionResult(
            polygons = parsedPolygons,
            detectedZonesCount = seenActiveZones.size
        )
    )
}

/**
 * Renders a crisp 640x960 diagnostic JPEG combining:
 * 1) Neutral light background
 * 2) Subtle character guide silhouette (~18% opacity)
 * 3) Aligned full-costume PNG at 100% opacity
 * 4) Subtle 0..1000 coordinate ruler grid so Vision LLMs output accurate polygon coordinates
 */
fun buildAiDiagnosticJpegBase64(
    guideBitmap: Bitmap,
    costumeBitmap: Bitmap,
    overlay: OverlayNormRect,
    outWidth: Int = 640,
    outHeight: Int = 960
): String {
    val bmp = Bitmap.createBitmap(outWidth, outHeight, Bitmap.Config.ARGB_8888)
    try {
        val canvas = Canvas(bmp)
        canvas.drawColor(Color.rgb(244, 245, 247))

        val guidePaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
            alpha = 48
        }
        canvas.drawBitmap(
            guideBitmap,
            null,
            RectF(0f, 0f, outWidth.toFloat(), outHeight.toFloat()),
            guidePaint
        )

        val costumePaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        val costumeDst = RectF(
            overlay.left * outWidth,
            overlay.top * outHeight,
            overlay.right * outWidth,
            overlay.bottom * outHeight
        )
        canvas.drawBitmap(costumeBitmap, null, costumeDst, costumePaint)

        // Draw subtle 0..1000 coordinate grid + edge labels
        val gridPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.argb(38, 60, 80, 120)
            strokeWidth = 1f
        }
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.argb(175, 45, 65, 105)
            textSize = 12f
        }
        for (tick in 100..900 step 100) {
            val frac = tick / 1000f
            val gx = frac * outWidth
            val gy = frac * outHeight
            canvas.drawLine(gx, 0f, gx, outHeight.toFloat(), gridPaint)
            canvas.drawLine(0f, gy, outWidth.toFloat(), gy, gridPaint)
            canvas.drawText(tick.toString(), gx + 2f, 13f, textPaint)
            canvas.drawText(tick.toString(), 3f, gy - 2f, textPaint)
        }

        val baos = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.JPEG, 92, baos)
        return Base64.getEncoder().encodeToString(baos.toByteArray())
    } finally {
        bmp.recycle()
    }
}

object AiCostumeVisionClient {

    private const val CONNECT_TIMEOUT_MS = 20_000
    private const val READ_TIMEOUT_MS = 90_000

    fun testConnection(config: AiProviderConfig): Result<String> {
        val baseUrl = validateAndNormalizeBaseUrl(config.baseUrl).getOrElse { return Result.failure(it) }
        val apiKey = config.apiKey.trim()
        val model = config.model.trim()
        if (apiKey.isEmpty()) return Result.failure(IllegalArgumentException("API Key belum diisi."))
        if (model.isEmpty()) return Result.failure(IllegalArgumentException("Nama model belum diisi."))

        return when (config.providerType) {
            AiProviderType.GEMINI -> {
                val url = buildGeminiEndpointUrl(baseUrl, model)
                val body = buildJsonObject {
                    put("contents", buildJsonArray {
                        add(buildJsonObject {
                            put("role", "user")
                            put("parts", buildJsonArray {
                                add(buildJsonObject { put("text", "Reply with OK.") })
                            })
                        })
                    })
                    put("generationConfig", buildJsonObject {
                        put("maxOutputTokens", 16)
                        put("temperature", 0.0)
                    })
                }.toString()
                postJson(
                    url = url,
                    headers = mapOf("x-goog-api-key" to apiKey),
                    body = body
                ).mapCatching { raw ->
                    val txt = extractGeminiText(raw).trim()
                    "Koneksi Gemini berhasil! Respons: ${txt.take(40).ifEmpty { "OK" }}"
                }
            }

            AiProviderType.OPENAI_COMPATIBLE -> {
                val url = buildOpenAiChatUrl(baseUrl)
                val body = buildJsonObject {
                    put("model", model)
                    put("max_tokens", 16)
                    put("temperature", 0.0)
                    put("messages", buildJsonArray {
                        add(buildJsonObject {
                            put("role", "user")
                            put("content", "Reply with OK.")
                        })
                    })
                }.toString()
                postJson(
                    url = url,
                    headers = mapOf("Authorization" to "Bearer $apiKey"),
                    body = body
                ).mapCatching { raw ->
                    val txt = extractOpenAiText(raw).trim()
                    "Koneksi OpenAI-Compatible berhasil! Respons: ${txt.take(40).ifEmpty { "OK" }}"
                }
            }
        }
    }

    fun detectCostumeZones(
        config: AiProviderConfig,
        diagnosticJpegBase64: String
    ): Result<AiZoneDetectionResult> {
        val baseUrl = validateAndNormalizeBaseUrl(config.baseUrl).getOrElse { return Result.failure(it) }
        val apiKey = config.apiKey.trim()
        val model = config.model.trim()
        if (apiKey.isEmpty()) return Result.failure(IllegalArgumentException("API Key belum diisi."))
        if (model.isEmpty()) return Result.failure(IllegalArgumentException("Nama model belum diisi."))

        val prompt = buildCostumeZonePrompt()

        val rawTextResult = when (config.providerType) {
            AiProviderType.GEMINI -> {
                val url = buildGeminiEndpointUrl(baseUrl, model)
                val body = buildJsonObject {
                    put("contents", buildJsonArray {
                        add(buildJsonObject {
                            put("role", "user")
                            put("parts", buildJsonArray {
                                add(buildJsonObject { put("text", prompt) })
                                add(buildJsonObject {
                                    put("inlineData", buildJsonObject {
                                        put("mimeType", "image/jpeg")
                                        put("data", diagnosticJpegBase64)
                                    })
                                })
                            })
                        })
                    })
                    put("generationConfig", buildJsonObject {
                        put("temperature", 0.1)
                        put("responseMimeType", "application/json")
                    })
                }.toString()
                postJson(
                    url = url,
                    headers = mapOf("x-goog-api-key" to apiKey),
                    body = body
                ).mapCatching(::extractGeminiText)
            }

            AiProviderType.OPENAI_COMPATIBLE -> {
                val url = buildOpenAiChatUrl(baseUrl)
                val body = buildJsonObject {
                    put("model", model)
                    put("temperature", 0.1)
                    put("max_tokens", 4096)
                    put("messages", buildJsonArray {
                        add(buildJsonObject {
                            put("role", "user")
                            put("content", buildJsonArray {
                                add(buildJsonObject {
                                    put("type", "text")
                                    put("text", prompt)
                                })
                                add(buildJsonObject {
                                    put("type", "image_url")
                                    put("image_url", buildJsonObject {
                                        put("url", "data:image/jpeg;base64,$diagnosticJpegBase64")
                                        put("detail", "high")
                                    })
                                })
                            })
                        })
                    })
                }.toString()
                postJson(
                    url = url,
                    headers = mapOf("Authorization" to "Bearer $apiKey"),
                    body = body
                ).mapCatching(::extractOpenAiText)
            }
        }

        return rawTextResult.fold(
            onSuccess = { text -> parseAiZoneDetectionJson(text) },
            onFailure = { err -> Result.failure(err) }
        )
    }

    private fun extractGeminiText(responseBody: String): String {
        val root = lenientJson.parseToJsonElement(responseBody).jsonObject
        val candidates = root["candidates"]?.jsonArray
            ?: error("Respons Gemini tidak memiliki candidates.")
        val first = candidates.firstOrNull()?.jsonObject
            ?: error("Respons Gemini kosong.")
        val parts = first["content"]?.jsonObject?.get("parts")?.jsonArray
            ?: error("Respons Gemini tidak memiliki teks.")
        val sb = StringBuilder()
        for (part in parts) {
            val pObj = part as? JsonObject ?: continue
            // Ignore thought parts if present
            if (pObj["thought"]?.jsonPrimitive?.contentOrNull == "true") continue
            val t = pObj["text"]?.jsonPrimitive?.contentOrNull
            if (!t.isNullOrEmpty()) sb.append(t)
        }
        val out = sb.toString().trim()
        if (out.isEmpty()) error("Respons teks dari Gemini kosong.")
        return out
    }

    private fun extractOpenAiText(responseBody: String): String {
        val root = lenientJson.parseToJsonElement(responseBody).jsonObject
        val choices = root["choices"]?.jsonArray
            ?: error("Respons OpenAI-Compatible tidak memiliki choices.")
        val first = choices.firstOrNull()?.jsonObject
            ?: error("Respons OpenAI-Compatible kosong.")
        val contentEl = first["message"]?.jsonObject?.get("content")
            ?: error("Respons OpenAI-Compatible tidak memiliki content.")
        val out = when (contentEl) {
            is JsonPrimitive -> contentEl.contentOrNull.orEmpty()
            is JsonArray -> contentEl.mapNotNull { item ->
                (item as? JsonObject)?.get("text")?.jsonPrimitive?.contentOrNull
            }.joinToString("\n")
            else -> ""
        }.trim()
        if (out.isEmpty()) error("Respons teks dari provider AI kosong.")
        return out
    }

    private fun postJson(
        url: String,
        headers: Map<String, String>,
        body: String
    ): Result<String> {
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(url).openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                connectTimeout = CONNECT_TIMEOUT_MS
                readTimeout = READ_TIMEOUT_MS
                doInput = true
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
                setRequestProperty("Accept", "application/json")
                headers.forEach { (k, v) -> setRequestProperty(k, v) }
            }

            conn.outputStream.use { out ->
                out.write(body.toByteArray(Charsets.UTF_8))
                out.flush()
            }

            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()

            if (code in 200..299) {
                Result.success(text)
            } else {
                val detail = extractProviderErrorMessage(text)
                Result.failure(
                    IllegalStateException(
                        "Server AI menolak permintaan (HTTP $code)${if (detail.isNotEmpty()) ": $detail" else ""}"
                    )
                )
            }
        } catch (e: Exception) {
            Result.failure(IllegalStateException("Gagal menghubungi provider AI: ${e.message ?: e.javaClass.simpleName}"))
        } finally {
            conn?.disconnect()
        }
    }

    private fun extractProviderErrorMessage(errorBody: String): String {
        if (errorBody.isBlank()) return ""
        return try {
            val root = lenientJson.parseToJsonElement(errorBody).jsonObject
            val errObj = root["error"] as? JsonObject
            val msg = errObj?.get("message")?.jsonPrimitive?.contentOrNull
                ?: root["message"]?.jsonPrimitive?.contentOrNull
                ?: root["detail"]?.jsonPrimitive?.contentOrNull
            (msg ?: errorBody).trim().take(200)
        } catch (_: Exception) {
            errorBody.trim().take(200)
        }
    }
}
