package com.ecosystemku.costumestudio.model

import kotlinx.serialization.Serializable

@Serializable
enum class AttachTarget {
    HEAD,
    HEAD_WITH_BODY,
    BODY,
    BODY_WITH_ARMS,
    NECK,
    ARM_L,
    ARM_R,
    HAND_L,
    HAND_R,
    LEG,
    LEG_L,
    LEG_R,
    BROW_L,
    BROW_R,
    ROOT,
    CUSTOM
}

@Serializable
enum class MeshPreset {
    LIGHT,
    STANDARD,
    DENSE
}

@Serializable
enum class ItemBlendMode {
    NORMAL,
    ADD,
    MULTIPLY
}

@Serializable
enum class DrawAnchorSide {
    BEFORE,
    AFTER,
    EXACT
}

@Serializable
data class DrawOrderAnchor(
    val side: DrawAnchorSide = DrawAnchorSide.AFTER,
    val partId: String? = "PartUpperBody",
    val value: Float = 520f
)

@Serializable
data class ItemTransform(
    val centerX: Float = 0f,
    val centerY: Float = 0f,
    val scaleX: Float = 1f,
    val scaleY: Float = 1f,
    val rotationDeg: Float = 0f,
    val pivotX: Float = 0.5f,
    val pivotY: Float = 0.5f
)

@Serializable
enum class PhysicsSwayPreset {
    NONE,
    LIGHT,
    MEDIUM,
    STRONG
}

@Serializable
data class CostumeItem(
    val id: String,
    val name: String,
    val sourcePngPath: String,
    val visible: Boolean = true,
    val transform: ItemTransform = ItemTransform(),
    val attachTarget: AttachTarget = AttachTarget.BODY,
    val targetDeformerId: String? = null,
    val meshPreset: MeshPreset = MeshPreset.STANDARD,
    val drawOrderAnchor: DrawOrderAnchor = DrawOrderAnchor(),
    val opacity: Float = 1f,
    val blendMode: ItemBlendMode = ItemBlendMode.NORMAL,
    val mirrorX: Boolean = false,
    val followVisibilityId: String? = null,
    val invertFollowVisibility: Boolean = false,
    val hideOnMotionParamIds: List<String> = emptyList(),
    val hideOnMotionThreshold: Float = 0.18f,
    val locked: Boolean = false,
    val physicsSway: PhysicsSwayPreset = PhysicsSwayPreset.NONE
)

@Serializable
enum class RecolorPresetKind {
    HAIR,
    EYES_BOTH,
    EYE_LEFT_SCREEN,
    EYE_RIGHT_SCREEN,
    BROWS,
    SKIN,
    CUSTOM
}

@Serializable
enum class RecolorMode {
    SHIFT,
    COLORIZE
}

@Serializable
enum class ScreenSide {
    LEFT_SCREEN,
    RIGHT_SCREEN
}

@Serializable
data class RecolorRule(
    val id: String,
    val label: String,
    val presetKind: RecolorPresetKind = RecolorPresetKind.CUSTOM,
    val enabled: Boolean = true,
    val targetPartIds: List<String> = emptyList(),
    val targetMeshIds: List<String> = emptyList(),
    val excludedMeshIds: List<String> = emptyList(),
    val sideFilter: ScreenSide? = null,
    val mode: RecolorMode = RecolorMode.SHIFT,
    val hueShiftDeg: Float = 0f,
    val targetHueDeg: Float = 0f,
    val targetSaturation: Float = 0.5f,
    val saturationScale: Float = 1f,
    val lightnessShift: Float = 0f,
    val minSaturation: Float = 0f,
    val minLightness: Float = 0f,
    val maxLightness: Float = 1f,
    val edgeExpandPx: Int = 1,
    val protectSharedUv: Boolean = true,
    val linkedToRuleId: String? = null
)

@Serializable
data class RecolorTargetSuggestion(
    val partIds: List<String> = emptyList(),
    val meshIds: List<String> = emptyList(),
    val sideFilter: ScreenSide? = null
)

@Serializable
data class RecolorSuggestions(
    val hair: RecolorTargetSuggestion = RecolorTargetSuggestion(),
    val eyesBoth: RecolorTargetSuggestion = RecolorTargetSuggestion(),
    val eyeLeftScreen: RecolorTargetSuggestion = RecolorTargetSuggestion(),
    val eyeRightScreen: RecolorTargetSuggestion = RecolorTargetSuggestion(),
    val brows: RecolorTargetSuggestion = RecolorTargetSuggestion(),
    val skin: RecolorTargetSuggestion = RecolorTargetSuggestion()
)

@Serializable
enum class EarShapePreset {
    NONE,
    ELF_POINTED,
    LONG_ELF,
    ROUND_SMALL
}

@Serializable
data class HeadShapeAdjustments(
    val earPreset: EarShapePreset = EarShapePreset.NONE,
    val earScaleX: Float = 1f,
    val earScaleY: Float = 1f,
    val earTipPull: Float = 0f,
    val earAngleDeg: Float = 0f,
    val browOffsetY: Float = 0f,
    val browAngleDeg: Float = 0f,
    val browThicknessScale: Float = 1f
)

@Serializable
data class HeadShapeCapabilities(
    val earRMeshIds: List<String> = emptyList(),
    val earLMeshIds: List<String> = emptyList(),
    val browRMeshIds: List<String> = emptyList(),
    val browLMeshIds: List<String> = emptyList(),
    val hairMeshIds: List<String> = emptyList(),
    val supportsEarDeform: Boolean = false,
    val supportsBrowOffset: Boolean = false
)

@Serializable
data class CostumeProject(
    val id: String,
    val name: String,
    val baseModelDir: String,
    val hiddenPartIds: List<String> = emptyList(),
    val hiddenMeshIds: List<String> = emptyList(),
    val customItems: List<CostumeItem> = emptyList(),
    val maxAtlasSize: Int = 2048,
    val updatedAtEpochMs: Long = 0L,
    val recolorRules: List<RecolorRule> = emptyList(),
    val headShape: HeadShapeAdjustments? = null
)

@Serializable
data class CanvasSummary(
    val width: Float,
    val height: Float,
    val originX: Float,
    val originY: Float,
    val pixelsPerUnit: Float
)

@Serializable
data class PartInfo(
    val index: Int,
    val id: String,
    val parentPart: Int? = null,
    val visible: Boolean,
    val meshCount: Int,
    val minDrawOrder: Float,
    val maxDrawOrder: Float,
    val centerX: Float = 0f,
    val centerY: Float = 0f,
    val width: Float = 0f,
    val height: Float = 0f,
    val opacityParams: List<String> = emptyList()
)

@Serializable
data class DeformerInfo(
    val index: Int,
    val id: String,
    val kind: String,
    val parentDeformer: Int? = null,
    val boundParams: List<String> = emptyList()
)

@Serializable
data class ParamInfo(
    val index: Int,
    val id: String,
    val min: Float,
    val max: Float,
    val default: Float
)

@Serializable
data class ArtMeshInfo(
    val index: Int,
    val id: String,
    val parentPart: Int? = null,
    val drawOrder: Float = 500f,
    val visible: Boolean = true,
    val opacityParams: List<String> = emptyList()
)

@Serializable
data class ModelSummary(
    val canvas: CanvasSummary,
    val parts: List<PartInfo>,
    val meshes: List<ArtMeshInfo> = emptyList(),
    val deformers: List<DeformerInfo>,
    val parameters: List<ParamInfo>,
    val resolvedAnchors: Map<String, Int?> = emptyMap(),
    val recolorSuggestions: RecolorSuggestions = RecolorSuggestions(),
    val headShapeCapabilities: HeadShapeCapabilities = HeadShapeCapabilities()
)

@Serializable
data class PsdLayerInfo(
    val index: Int,
    val name: String,
    val groups: List<String> = emptyList(),
    val x: Int,
    val y: Int,
    val width: Int,
    val height: Int,
    val docWidth: Int,
    val docHeight: Int,
    val visible: Boolean,
    val opacity: Float
)

@Serializable
data class ExtractedLayerPng(
    val index: Int,
    val name: String,
    val pngPath: String,
    val width: Int,
    val height: Int,
    val suggestedCenterX: Float,
    val suggestedCenterY: Float
)

@Serializable
data class ImageSize(
    val width: Int,
    val height: Int
)

@Serializable
data class ExportReport(
    val moc3Bytes: Int,
    val texturePages: List<String>,
    val copiedMotions: Int,
    val customMeshCount: Int,
    val warnings: List<String> = emptyList()
)

@Serializable
data class ArmUnrotateTransform(
    val aposeCenterX: Float = 0f,
    val aposeCenterY: Float = 0f,
    val restCenterX: Float = 0f,
    val restCenterY: Float = 0f,
    val rotDeg: Float = 0f
)

@Serializable
data class TemplateRenderMeta(
    val imageWidth: Int,
    val imageHeight: Int,
    val zoneWidth: Int,
    val zoneHeight: Int,
    val frameMinX: Float,
    val frameMinY: Float,
    val frameMaxX: Float,
    val frameMaxY: Float,
    val pixelsPerUnit: Float,
    val guidePngPath: String,
    val zoneMapPath: String,
    val useAPose: Boolean = false,
    val aPoseSupported: Boolean = false,
    val armRUnrotate: ArmUnrotateTransform? = null,
    val armLUnrotate: ArmUnrotateTransform? = null
)

@Serializable
data class NativeEnvelope<T>(
    val ok: Boolean,
    val data: T? = null,
    val error: String? = null
)
