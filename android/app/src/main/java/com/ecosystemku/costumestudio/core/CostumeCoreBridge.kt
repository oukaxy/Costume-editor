package com.ecosystemku.costumestudio.core

import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.ExportReport
import com.ecosystemku.costumestudio.model.ExtractedLayerPng
import com.ecosystemku.costumestudio.model.ImageSize
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.NativeEnvelope
import com.ecosystemku.costumestudio.model.PsdLayerInfo
import com.ecosystemku.costumestudio.model.TemplateRenderMeta
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import java.nio.ByteBuffer
import java.nio.ByteOrder

data class FrameDrawable(
    val meshIndex: Int,
    val textureIndex: Int,
    val flags: Int,
    val opacity: Float,
    val vertexCount: Int,
    val indexCount: Int,
    val maskIndices: IntArray,
    val positionsXy: FloatArray,
    val uvs: FloatArray,
    val indices: ShortArray
)

data class FramePacket(
    val canvasWidth: Float,
    val canvasHeight: Float,
    val pixelsPerUnit: Float,
    val drawables: List<FrameDrawable>,
    val maskGeometries: Map<Int, FrameDrawable>
)

object FramePacketDecoder {
    fun parse(bytes: ByteArray): FramePacket? {
        if (bytes.size < 20) return null
        val buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        val canvasWidth = buf.float
        val canvasHeight = buf.float
        val pixelsPerUnit = buf.float
        val drawablesCount = buf.int
        val masksCount = buf.int

        fun readDrawable(): FrameDrawable {
            val meshIndex = buf.int
            val textureIndex = buf.int
            val flags = buf.int
            val opacity = buf.float
            val vertexCount = buf.int
            val indexCount = buf.int
            val maskCount = buf.int
            val masks = IntArray(maskCount) { buf.int }
            val pos = FloatArray(vertexCount * 2) { buf.float }
            val uvs = FloatArray(vertexCount * 2) { buf.float }
            val indices = ShortArray(indexCount) { buf.short }
            return FrameDrawable(
                meshIndex = meshIndex,
                textureIndex = textureIndex,
                flags = flags,
                opacity = opacity,
                vertexCount = vertexCount,
                indexCount = indexCount,
                maskIndices = masks,
                positionsXy = pos,
                uvs = uvs,
                indices = indices
            )
        }

        val drawables = ArrayList<FrameDrawable>(drawablesCount)
        repeat(drawablesCount) { drawables.add(readDrawable()) }
        val maskMap = HashMap<Int, FrameDrawable>(masksCount)
        repeat(masksCount) {
            val d = readDrawable()
            maskMap[d.meshIndex] = d
        }
        return FramePacket(
            canvasWidth = canvasWidth,
            canvasHeight = canvasHeight,
            pixelsPerUnit = pixelsPerUnit,
            drawables = drawables,
            maskGeometries = maskMap
        )
    }
}

data class RecolorTextureFrame(
    val width: Int,
    val height: Int,
    val rgba: ByteArray
)

object RecolorRgbaDecoder {
    fun parse(bytes: ByteArray): RecolorTextureFrame? {
        if (bytes.size < 8) return null
        val buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        val width = buf.int
        val height = buf.int
        if (width <= 0 || height <= 0) return null
        val expected = width.toLong() * height.toLong() * 4L
        if ((bytes.size - 8).toLong() != expected) return null
        val rgba = ByteArray(expected.toInt())
        buf.get(rgba)
        return RecolorTextureFrame(width = width, height = height, rgba = rgba)
    }
}

data class DominantHsl(
    val hueDeg: Float,
    val saturation: Float,
    val lightness: Float
)

object DominantHslDecoder {
    fun parse(bytes: ByteArray): DominantHsl? {
        if (bytes.size != 12) return null
        val buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        return DominantHsl(buf.float, buf.float, buf.float)
    }
}

object CostumeCoreBridge {
    @Volatile
    private var loaded = false

    private fun ensureLoaded() {
        if (!loaded) {
            synchronized(this) {
                if (!loaded) {
                    System.loadLibrary("costume_core")
                    loaded = true
                }
            }
        }
    }

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private external fun nativeInspectModel(moc3Path: String): String
    private external fun nativeCreateSession(modelDir: String): Long
    private external fun nativeDestroySession(handle: Long)
    private external fun nativeGetSessionSummary(handle: Long): String
    private external fun nativeUpdateProjectOnSession(handle: Long, projectJson: String): String
    private external fun nativeUpdateProjectOnSessionWithPreviewCap(
        handle: Long,
        projectJson: String,
        previewMaxSide: Int
    ): String
    private external fun nativeGetRecoloredBaseTextureRgba(handle: Long, slot: Int): ByteArray?
    private external fun nativeGetLastRuleDominantHsl(handle: Long, ruleId: String): ByteArray?
    private external fun nativeGetBaseTexturePaths(handle: Long): Array<String>?
    private external fun nativeGetCustomAtlasPages(handle: Long): Array<ByteArray>?
    private external fun nativeEvaluateFrame(handle: Long, paramsJson: String, dtSeconds: Float): ByteArray?
    private external fun nativeNormalizePng(srcPath: String, dstPath: String, maxSide: Int): String
    private external fun nativeListPsdLayers(psdPath: String): String
    private external fun nativeExtractPsdLayers(
        psdPath: String,
        indices: IntArray,
        outDir: String,
        maxSide: Int,
        canvasWidth: Float,
        canvasHeight: Float
    ): String
    private external fun nativeExportZip(baseDir: String, projectJson: String, outZipPath: String): String
    private external fun nativeRenderReferenceTemplate(
        handle: Long,
        hiddenPartsJson: String,
        hiddenMeshesJson: String,
        outGuidePngPath: String,
        outZoneMapPath: String,
        outWidth: Int,
        outHeight: Int,
        zoneWidth: Int,
        zoneHeight: Int,
        solidWhiteBg: Boolean,
        useAPose: Boolean
    ): String
    private external fun nativeRenderReferenceTemplateWithHeadOnly(
        handle: Long,
        hiddenPartsJson: String,
        hiddenMeshesJson: String,
        outGuidePngPath: String,
        outZoneMapPath: String,
        outWidth: Int,
        outHeight: Int,
        zoneWidth: Int,
        zoneHeight: Int,
        solidWhiteBg: Boolean,
        useAPose: Boolean,
        headOnly: Boolean
    ): String

    private fun <T> decodeEnvelope(raw: String, serializer: KSerializer<T>): Result<T> {
        return runCatching {
            val env = json.decodeFromString(NativeEnvelope.serializer(serializer), raw)
            if (env.ok && env.data != null) {
                env.data
            } else {
                error(env.error ?: "Unknown native error")
            }
        }
    }

    fun inspectModel(moc3Path: String): Result<ModelSummary> {
        ensureLoaded()
        return decodeEnvelope(nativeInspectModel(moc3Path), ModelSummary.serializer())
    }

    fun createSession(modelDir: String): Long {
        ensureLoaded()
        return nativeCreateSession(modelDir)
    }

    fun destroySession(handle: Long) {
        if (handle != 0L) {
            ensureLoaded()
            nativeDestroySession(handle)
        }
    }

    fun getSessionSummary(handle: Long): Result<ModelSummary> {
        ensureLoaded()
        return decodeEnvelope(nativeGetSessionSummary(handle), ModelSummary.serializer())
    }

    fun updateProjectOnSession(
        handle: Long,
        project: CostumeProject,
        previewMaxSide: Int = 0
    ): Result<Int> {
        ensureLoaded()
        val rawProj = json.encodeToString(CostumeProject.serializer(), project)
        val response = if (previewMaxSide > 0) {
            nativeUpdateProjectOnSessionWithPreviewCap(handle, rawProj, previewMaxSide)
        } else {
            nativeUpdateProjectOnSession(handle, rawProj)
        }
        return decodeEnvelope(response, kotlinx.serialization.serializer<Int>())
    }

    fun getRecoloredBaseTextureRgba(handle: Long, slot: Int): RecolorTextureFrame? {
        ensureLoaded()
        val bytes = nativeGetRecoloredBaseTextureRgba(handle, slot) ?: return null
        return RecolorRgbaDecoder.parse(bytes)
    }

    fun getLastRuleDominantHsl(handle: Long, ruleId: String): DominantHsl? {
        ensureLoaded()
        val bytes = nativeGetLastRuleDominantHsl(handle, ruleId) ?: return null
        return DominantHslDecoder.parse(bytes)
    }

    fun getBaseTexturePaths(handle: Long): List<String> {
        ensureLoaded()
        return nativeGetBaseTexturePaths(handle)?.toList().orEmpty()
    }

    fun getCustomAtlasPages(handle: Long): List<ByteArray> {
        ensureLoaded()
        return nativeGetCustomAtlasPages(handle)?.toList().orEmpty()
    }

    fun normalizePng(srcPath: String, dstPath: String, maxSide: Int = 2048): Result<ImageSize> {
        ensureLoaded()
        return decodeEnvelope(nativeNormalizePng(srcPath, dstPath, maxSide), ImageSize.serializer())
    }

    fun listPsdLayers(psdPath: String): Result<List<PsdLayerInfo>> {
        ensureLoaded()
        return decodeEnvelope(nativeListPsdLayers(psdPath), ListSerializer(PsdLayerInfo.serializer()))
    }

    fun extractPsdLayers(
        psdPath: String,
        indices: IntArray,
        outDir: String,
        maxSide: Int,
        canvasWidth: Float,
        canvasHeight: Float
    ): Result<List<ExtractedLayerPng>> {
        ensureLoaded()
        return decodeEnvelope(
            nativeExtractPsdLayers(psdPath, indices, outDir, maxSide, canvasWidth, canvasHeight),
            ListSerializer(ExtractedLayerPng.serializer())
        )
    }

    fun exportZip(baseDir: String, project: CostumeProject, outZipPath: String): Result<ExportReport> {
        ensureLoaded()
        val rawProj = json.encodeToString(CostumeProject.serializer(), project)
        return decodeEnvelope(nativeExportZip(baseDir, rawProj, outZipPath), ExportReport.serializer())
    }

    fun renderReferenceTemplate(
        handle: Long,
        hiddenPartIds: List<String>,
        hiddenMeshIds: List<String>,
        outGuidePngPath: String,
        outZoneMapPath: String,
        outWidth: Int = 1664,
        outHeight: Int = 2496,
        zoneWidth: Int = 256,
        zoneHeight: Int = 384,
        solidWhiteBg: Boolean = false,
        useAPose: Boolean = false,
        headOnly: Boolean = false
    ): Result<TemplateRenderMeta> {
        if (handle == 0L) return Result.failure(IllegalStateException("Sesi karakter belum aktif"))
        ensureLoaded()
        val partsJson = json.encodeToString(ListSerializer(kotlinx.serialization.serializer<String>()), hiddenPartIds)
        val meshesJson = json.encodeToString(ListSerializer(kotlinx.serialization.serializer<String>()), hiddenMeshIds)
        val raw = if (headOnly) {
            nativeRenderReferenceTemplateWithHeadOnly(
                handle = handle,
                hiddenPartsJson = partsJson,
                hiddenMeshesJson = meshesJson,
                outGuidePngPath = outGuidePngPath,
                outZoneMapPath = outZoneMapPath,
                outWidth = outWidth,
                outHeight = outHeight,
                zoneWidth = zoneWidth,
                zoneHeight = zoneHeight,
                solidWhiteBg = solidWhiteBg,
                useAPose = false,
                headOnly = true
            )
        } else {
            nativeRenderReferenceTemplate(
                handle = handle,
                hiddenPartsJson = partsJson,
                hiddenMeshesJson = meshesJson,
                outGuidePngPath = outGuidePngPath,
                outZoneMapPath = outZoneMapPath,
                outWidth = outWidth,
                outHeight = outHeight,
                zoneWidth = zoneWidth,
                zoneHeight = zoneHeight,
                solidWhiteBg = solidWhiteBg,
                useAPose = useAPose
            )
        }
        return decodeEnvelope(raw, TemplateRenderMeta.serializer())
    }

    fun evaluateFrame(
        handle: Long,
        paramOverrides: Map<String, Float>,
        dtSeconds: Float
    ): FramePacket? {
        if (handle == 0L) return null
        ensureLoaded()
        val paramsJson = json.encodeToString(
            kotlinx.serialization.builtins.MapSerializer(
                kotlinx.serialization.serializer<String>(),
                kotlinx.serialization.serializer<Float>()
            ),
            paramOverrides
        )
        val bytes = nativeEvaluateFrame(handle, paramsJson, dtSeconds) ?: return null
        return FramePacketDecoder.parse(bytes)
    }
}
