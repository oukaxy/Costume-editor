package com.ecosystemku.costumestudio.ui

import android.app.Application
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.ecosystemku.costumestudio.ai.AiCostumeVisionClient
import com.ecosystemku.costumestudio.ai.AiProviderConfig
import com.ecosystemku.costumestudio.ai.AiProviderSettings
import com.ecosystemku.costumestudio.ai.AiProviderStore
import com.ecosystemku.costumestudio.ai.buildAiDiagnosticJpegBase64
import com.ecosystemku.costumestudio.core.CostumeCoreBridge
import com.ecosystemku.costumestudio.core.FramePacket
import com.ecosystemku.costumestudio.data.MotionClip
import com.ecosystemku.costumestudio.data.MotionClipLoader
import com.ecosystemku.costumestudio.data.ProjectRepository
import com.ecosystemku.costumestudio.data.RemBuiltInMotions
import com.ecosystemku.costumestudio.gl.CameraState
import com.ecosystemku.costumestudio.gl.Live2DPreviewRenderer
import com.ecosystemku.costumestudio.model.ArtMeshInfo
import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.DrawAnchorSide
import com.ecosystemku.costumestudio.model.DrawOrderAnchor
import com.ecosystemku.costumestudio.model.ExportReport
import com.ecosystemku.costumestudio.model.HeadShapeAdjustments
import com.ecosystemku.costumestudio.model.HeadShapeCapabilities
import com.ecosystemku.costumestudio.model.ItemTransform
import com.ecosystemku.costumestudio.model.MeshPreset
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.PartInfo
import com.ecosystemku.costumestudio.model.PhysicsSwayPreset
import com.ecosystemku.costumestudio.model.PsdLayerInfo
import com.ecosystemku.costumestudio.model.RecolorMode
import com.ecosystemku.costumestudio.model.RecolorPresetKind
import com.ecosystemku.costumestudio.model.RecolorRule
import com.ecosystemku.costumestudio.model.RecolorSuggestions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.util.UUID
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sin

data class CopiedPlacement(
    val sourceName: String,
    val transform: ItemTransform,
    val mirrorX: Boolean,
    val attachTarget: AttachTarget,
    val targetDeformerId: String?
)

data class EditorUiState(
    val projects: List<CostumeProject> = emptyList(),
    val activeProject: CostumeProject? = null,
    val modelSummary: ModelSummary? = null,
    val selectedItemId: String? = null,
    val showGizmo: Boolean = true,
    val isCameraMode: Boolean = false,
    val camera: CameraState = CameraState(),
    val paramValues: Map<String, Float> = emptyMap(),
    val canUndo: Boolean = false,
    val canRedo: Boolean = false,
    val isBusy: Boolean = false,
    val busyMessage: String? = null,
    val errorMessage: String? = null,
    val psdImportPath: String? = null,
    val psdLayers: List<PsdLayerInfo> = emptyList(),
    val pendingPngCrop: PendingPngCrop? = null,
    val pendingReferenceGuide: PendingReferenceGuide? = null,
    val pendingFullCostumeSplit: PendingFullCostumeSplit? = null,
    val pendingHeadSplit: PendingHeadSplit? = null,
    val copiedPlacement: CopiedPlacement? = null,
    val exportReport: ExportReport? = null,
    val validatorModelDir: String? = null,
    val isPreviewPlaying: Boolean = false,
    val availableMotions: List<MotionClip> = emptyList(),
    val activeMotionId: String? = null,
    val aiProviderSettings: AiProviderSettings = AiProviderSettings()
)

class EditorViewModel(application: Application) : AndroidViewModel(application) {

    private val repo = ProjectRepository(File(application.filesDir, "projects"))
    private val aiProviderStore = AiProviderStore(application)
    private val _uiState = MutableStateFlow(
        EditorUiState(
            projects = repo.listProjects(),
            aiProviderSettings = aiProviderStore.load()
        )
    )
    val uiState: StateFlow<EditorUiState> = _uiState.asStateFlow()

    private val undoStack = ArrayDeque<CostumeProject>()
    private val redoStack = ArrayDeque<CostumeProject>()

    @Volatile
    private var sessionHandle: Long = 0L

    @Volatile
    private var currentParams: Map<String, Float> = emptyMap()

    @Volatile
    private var previewPlaying: Boolean = false

    @Volatile
    private var activeMotionClip: MotionClip? = null

    @Volatile
    private var previewTimeSec: Float = 0f

    private val projectVersion = AtomicLong(0L)
    private var applyJob: Job? = null
    private var throttledSyncJob: Job? = null

    @Volatile
    private var pendingSyncProject: CostumeProject? = null

    private var gestureUndoSnapshot: CostumeProject? = null
    private var gestureModified: Boolean = false
    private var preferredGuideAPose: Boolean = false

    @Volatile
    private var baseTextureCount: Int = 0
    private val applyVersion = AtomicLong(0L)
    private var recolorSyncJob: Job? = null
    @Volatile
    private var pendingRecolorProject: CostumeProject? = null
    private var recolorUndoSnapshot: CostumeProject? = null
    private var recolorModified: Boolean = false
    private var headShapeSyncJob: Job? = null
    private val sessionUpdateMutex = Mutex()
    @Volatile
    private var pendingHeadShapeProject: CostumeProject? = null
    private var headShapeUndoSnapshot: CostumeProject? = null
    private var headShapeModified: Boolean = false

    val previewRenderer = Live2DPreviewRenderer { dt ->
        val h = sessionHandle
        if (h == 0L) {
            null
        } else {
            val clip = activeMotionClip
            val params = when {
                clip != null && previewPlaying -> {
                    previewTimeSec += dt
                    val bounds = _uiState.value.modelSummary?.parameters?.associateBy { it.id } ?: emptyMap()
                    val evaluated = clip.evaluateInto(previewTimeSec, currentParams, bounds)
                    currentParams = evaluated
                    evaluated
                }
                previewPlaying -> {
                    previewTimeSec += dt
                    val evaluated = buildIdlePreviewParams(previewTimeSec)
                    currentParams = evaluated
                    evaluated
                }
                else -> currentParams
            }
            CostumeCoreBridge.evaluateFrame(h, params, dt)
        }
    }

    fun refreshProjects() {
        _uiState.update { it.copy(projects = repo.listProjects()) }
    }

    fun dismissError() {
        _uiState.update { it.copy(errorMessage = null) }
    }

    fun dismissExportReport() {
        _uiState.update { it.copy(exportReport = null) }
    }

    fun dismissValidator() {
        _uiState.update { it.copy(validatorModelDir = null) }
    }

    fun createProjectFromZip(name: String, uri: Uri) {
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Membuka paket karakter (ZIP)...") }
            val result = withContext(Dispatchers.IO) {
                getApplication<Application>().contentResolver.openInputStream(uri)?.use { stream ->
                    repo.createProjectFromZip(name, stream)
                } ?: Result.failure(IllegalStateException("File ZIP tidak bisa dibuka"))
            }
            result.fold(
                onSuccess = { project ->
                    _uiState.update {
                        it.copy(
                            projects = repo.listProjects(),
                            isBusy = false,
                            busyMessage = null
                        )
                    }
                    openProject(project)
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal membuka file ZIP"
                        )
                    }
                }
            )
        }
    }

    fun duplicateProject(project: CostumeProject) {
        viewModelScope.launch(Dispatchers.IO) {
            repo.duplicateProject(project.id, "${project.name} (Salinan)")
            refreshProjects()
        }
    }

    fun deleteProject(project: CostumeProject) {
        viewModelScope.launch(Dispatchers.IO) {
            repo.deleteProject(project.id)
            refreshProjects()
        }
    }

    fun openProject(project: CostumeProject) {
        applyVersion.incrementAndGet()
        applyJob?.cancel()
        throttledSyncJob?.cancel()
        recolorSyncJob?.cancel()
        headShapeSyncJob?.cancel()
        pendingSyncProject = null
        pendingRecolorProject = null
        pendingHeadShapeProject = null
        gestureUndoSnapshot = null
        gestureModified = false
        recolorUndoSnapshot = null
        recolorModified = false
        headShapeUndoSnapshot = null
        headShapeModified = false
        baseTextureCount = 0
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Memuat karakter...") }
            undoStack.clear()
            redoStack.clear()

            val loaded = withContext(Dispatchers.IO) {
                destroySessionLocked()
                val handle = CostumeCoreBridge.createSession(project.baseModelDir)
                if (handle == 0L) {
                    return@withContext Result.failure<Triple<Long, ModelSummary, List<MotionClip>>>(
                        IllegalStateException("Gagal membuka data karakter")
                    )
                }
                val summary = CostumeCoreBridge.getSessionSummary(handle).getOrElse {
                    CostumeCoreBridge.destroySession(handle)
                    return@withContext Result.failure(it)
                }
                CostumeCoreBridge.updateProjectOnSession(handle, project).getOrElse {
                    CostumeCoreBridge.destroySession(handle)
                    return@withContext Result.failure(it)
                }
                val baseTex = CostumeCoreBridge.getBaseTexturePaths(handle)
                val customAtlas = CostumeCoreBridge.getCustomAtlasPages(handle)
                baseTextureCount = baseTex.size
                val builtInMotions = RemBuiltInMotions.loadFromAssets(getApplication<Application>().assets)
                val motions = if (RemBuiltInMotions.matchesModel(builtInMotions, summary.parameters)) {
                    builtInMotions
                } else {
                    MotionClipLoader.loadFromModelDir(File(project.baseModelDir))
                }
                previewRenderer.setBaseTextures(baseTex)
                syncRecoloredBaseTextures(handle, baseTex.size)
                previewRenderer.setCustomAtlasPages(customAtlas)
                Result.success(Triple(handle, summary, motions))
            }

            loaded.fold(
                onSuccess = { (handle, summary, motions) ->
                    sessionHandle = handle
                    val defaults = summary.parameters.associate { it.id to it.default }
                    currentParams = defaults
                    previewPlaying = false
                    activeMotionClip = null
                    previewTimeSec = 0f
                    _uiState.update {
                        it.copy(
                            activeProject = project,
                            modelSummary = summary,
                            selectedItemId = null,
                            isCameraMode = false,
                            paramValues = defaults,
                            camera = CameraState(),
                            canUndo = false,
                            canRedo = false,
                            isBusy = false,
                            busyMessage = null,
                            isPreviewPlaying = false,
                            availableMotions = motions,
                            activeMotionId = null
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal membuka kostum"
                        )
                    }
                }
            )
        }
    }

    fun closeEditor() {
        applyVersion.incrementAndGet()
        applyJob?.cancel()
        throttledSyncJob?.cancel()
        recolorSyncJob?.cancel()
        headShapeSyncJob?.cancel()
        pendingSyncProject = null
        pendingRecolorProject = null
        pendingHeadShapeProject = null
        gestureUndoSnapshot = null
        gestureModified = false
        recolorUndoSnapshot = null
        recolorModified = false
        headShapeUndoSnapshot = null
        headShapeModified = false
        baseTextureCount = 0
        previewRenderer.clearRecoloredBaseTextures()
        undoStack.clear()
        redoStack.clear()
        previewPlaying = false
        activeMotionClip = null
        previewTimeSec = 0f
        val pendingCropPath = _uiState.value.pendingPngCrop?.sourceFilePath
        val pendingGuidePath = _uiState.value.pendingReferenceGuide?.guidePngPath
        val pendingSplit = _uiState.value.pendingFullCostumeSplit
        val pendingHead = _uiState.value.pendingHeadSplit
        viewModelScope.launch(Dispatchers.IO) {
            if (pendingCropPath != null) File(pendingCropPath).delete()
            if (pendingGuidePath != null) File(pendingGuidePath).delete()
            if (pendingSplit != null) {
                File(pendingSplit.sourceFilePath).delete()
                File(pendingSplit.templateMeta.guidePngPath).delete()
                File(pendingSplit.templateMeta.zoneMapPath).delete()
            }
            if (pendingHead != null) {
                File(pendingHead.sourceFilePath).delete()
                File(pendingHead.templateMeta.guidePngPath).delete()
                File(pendingHead.templateMeta.zoneMapPath).delete()
            }
            destroySessionLocked()
        }
        _uiState.update {
            it.copy(
                activeProject = null,
                modelSummary = null,
                selectedItemId = null,
                isCameraMode = false,
                canUndo = false,
                canRedo = false,
                pendingPngCrop = null,
                pendingReferenceGuide = null,
                pendingFullCostumeSplit = null,
                pendingHeadSplit = null,
                isPreviewPlaying = false,
                availableMotions = emptyList(),
                activeMotionId = null,
                projects = repo.listProjects()
            )
        }
    }

    private fun destroySessionLocked() {
        val h = sessionHandle
        sessionHandle = 0L
        if (h != 0L) CostumeCoreBridge.destroySession(h)
    }

    fun setCamera(camera: CameraState) {
        previewRenderer.camera = camera
        _uiState.update { it.copy(camera = camera) }
    }

    fun resetCamera() = setCamera(CameraState())

    fun toggleGizmo() {
        _uiState.update { it.copy(showGizmo = !it.showGizmo) }
    }

    fun toggleCameraMode() {
        _uiState.update { it.copy(isCameraMode = !it.isCameraMode) }
    }

    fun selectItem(itemId: String?) {
        _uiState.update {
            it.copy(
                selectedItemId = itemId,
                isCameraMode = if (itemId != null) false else it.isCameraMode
            )
        }
    }

    fun togglePreviewPlay() {
        if (previewPlaying) {
            previewPlaying = false
            val frozen = currentParams
            _uiState.update {
                it.copy(
                    paramValues = frozen,
                    isPreviewPlaying = false
                )
            }
            return
        }
        val selectedClip = activeMotionClip
        if (selectedClip != null) {
            previewPlaying = true
            _uiState.update { it.copy(isPreviewPlaying = true, activeMotionId = selectedClip.id) }
            return
        }
        previewTimeSec = 0f
        val idleClip = _uiState.value.availableMotions.firstOrNull { it.isIdle }
        if (idleClip != null) {
            activeMotionClip = idleClip
            previewPlaying = true
            _uiState.update { it.copy(isPreviewPlaying = true, activeMotionId = idleClip.id) }
        } else {
            activeMotionClip = null
            previewPlaying = true
            _uiState.update { it.copy(isPreviewPlaying = true, activeMotionId = null) }
        }
    }

    fun playMotionClip(clipId: String) {
        if (activeMotionClip?.id == clipId) {
            if (previewPlaying) {
                previewPlaying = false
                val frozen = currentParams
                _uiState.update {
                    it.copy(
                        paramValues = frozen,
                        isPreviewPlaying = false,
                        activeMotionId = clipId
                    )
                }
            } else {
                previewPlaying = true
                _uiState.update {
                    it.copy(
                        isPreviewPlaying = true,
                        activeMotionId = clipId
                    )
                }
            }
            return
        }
        val clip = _uiState.value.availableMotions.firstOrNull { it.id == clipId } ?: return
        previewTimeSec = 0f
        activeMotionClip = clip
        previewPlaying = true
        _uiState.update { it.copy(isPreviewPlaying = true, activeMotionId = clip.id) }
    }

    private fun buildIdlePreviewParams(t: Float): Map<String, Float> {
        val base = currentParams
        if (base.isEmpty()) return base
        val paramBounds = _uiState.value.modelSummary?.parameters?.associateBy { it.id } ?: emptyMap()
        val out = base.toMutableMap()
        fun setIfPresent(value: Float, vararg ids: String) {
            for (k in base.keys) {
                if (ids.any { it.equals(k, ignoreCase = true) }) {
                    val info = paramBounds[k]
                    out[k] = if (info != null) value.coerceIn(info.min, info.max) else value
                }
            }
        }
        setIfPresent(sin(t * 2.2f) * 0.5f + 0.5f, "PARAM_BREATH", "ParamBreath")
        setIfPresent(sin(t * 1.15f) * 18f, "PARAM_ANGLE_X", "ParamAngleX")
        setIfPresent(sin(t * 0.85f) * 9f, "PARAM_ANGLE_Y", "ParamAngleY")
        setIfPresent(sin(t * 0.7f) * 7f, "PARAM_ANGLE_Z", "ParamAngleZ")
        setIfPresent(sin(t * 0.9f) * 7f, "PARAM_BODY_ANGLE_X", "ParamBodyAngleX")
        setIfPresent(sin(t * 1.1f) * 3.5f, "PARAM_BODY_ANGLE_Y", "ParamBodyAngleY")
        setIfPresent(sin(t * 0.75f) * 4.5f, "PARAM_BODY_ANGLE_Z", "ParamBodyAngleZ")
        setIfPresent(sin(t * 2.2f) * 2.0f, "PARAM_SHOLDER_POSITION", "PARAM_SHOULDER_POSITION")
        setIfPresent(sin(t * 1.2f) * 7.5f, "PARAM_SHOULDER_R_ROTATE", "ParamShoulderR")
        setIfPresent(sin(t * 1.2f + 0.35f) * 7.5f, "PARAM_SHOULDER_L_ROTATE", "ParamShoulderL")
        setIfPresent((sin(t * 1.2f) * 0.5f + 0.5f) * 16f, "PARAM_ARM_R_ROTATE", "ParamArmR", "ParamArmRRotate")
        setIfPresent((sin(t * 1.2f + 0.4f) * 0.5f + 0.5f) * 16f, "PARAM_ARM_L_ROTATE", "ParamArmL", "ParamArmLRotate")
        setIfPresent(sin(t * 1.2f) * 10f, "PARAM_HAND_R_ROTATE", "ParamHandR")
        setIfPresent(sin(t * 1.2f + 0.4f) * 10f, "PARAM_HAND_L_ROTATE", "ParamHandL")
        val blinkPhase = t % 4.2f
        val eyeOpen = if (blinkPhase > 4.02f) 0f else 1f
        setIfPresent(eyeOpen, "PARAM_EYE_R_OPEN", "ParamEyeROpen")
        setIfPresent(eyeOpen, "PARAM_EYE_L_OPEN", "ParamEyeLOpen")
        return out
    }

    fun setParamValue(paramId: String, value: Float) {
        previewPlaying = false
        val next = currentParams.toMutableMap()
        next[paramId] = value
        currentParams = next
        _uiState.update { it.copy(paramValues = next, isPreviewPlaying = false) }
    }

    fun resetPoseNeutral() {
        previewPlaying = false
        activeMotionClip = null
        previewTimeSec = 0f
        val defaults = _uiState.value.modelSummary?.parameters?.associate { it.id to it.default } ?: return
        currentParams = defaults
        _uiState.update { it.copy(paramValues = defaults, isPreviewPlaying = false, activeMotionId = null) }
    }

    fun togglePartHidden(partId: String) {
        mutateProject { proj ->
            val next = proj.hiddenPartIds.toMutableList()
            if (partId in next) next.remove(partId) else next.add(partId)
            proj.copy(hiddenPartIds = next)
        }
    }

    fun toggleMeshHidden(meshId: String) {
        mutateProject { proj ->
            val next = proj.hiddenMeshIds.toMutableList()
            if (meshId in next) next.remove(meshId) else next.add(meshId)
            proj.copy(hiddenMeshIds = next)
        }
    }

    fun toggleQuickHideOldClothes() {
        val summary = _uiState.value.modelSummary ?: return
        val clothingPartIds = summary.parts
            .map { it.id }
            .filter {
                it.contains("UpperBody", ignoreCase = true) ||
                    it.contains("LowerBody", ignoreCase = true) ||
                    it.contains("Cloth", ignoreCase = true) ||
                    it.contains("Dress", ignoreCase = true) ||
                    it.contains("Skirt", ignoreCase = true)
            }
        mutateProject { proj ->
            val allHidden = clothingPartIds.isNotEmpty() && clothingPartIds.all { it in proj.hiddenPartIds }
            val next = proj.hiddenPartIds.toMutableSet()
            if (allHidden) next.removeAll(clothingPartIds.toSet()) else next.addAll(clothingPartIds)
            proj.copy(hiddenPartIds = next.toList())
        }
    }

    fun openPngCropper(
        uri: Uri,
        templateItemId: String? = null,
        replaceExisting: Boolean = false,
        headSwapSlot: HeadSwapSlot? = null,
        headSwapAutoHide: Boolean = true
    ) {
        if (_uiState.value.activeProject == null) return
        val oldPendingPath = _uiState.value.pendingPngCrop?.sourceFilePath
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Membuka gambar...") }
            val res = withContext(Dispatchers.IO) {
                if (oldPendingPath != null) File(oldPendingPath).delete()
                val srcFile = File(
                    getApplication<Application>().cacheDir,
                    "crop_src_${UUID.randomUUID().toString().take(8)}.tmp"
                )
                getApplication<Application>().contentResolver.openInputStream(uri)?.use { input ->
                    srcFile.outputStream().use { out -> input.copyTo(out) }
                } ?: return@withContext Result.failure<PendingPngCrop>(
                    IllegalStateException("Gagal membaca file gambar")
                )

                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(srcFile.absolutePath, bounds)
                val origW = bounds.outWidth
                val origH = bounds.outHeight
                if (origW <= 0 || origH <= 0) {
                    srcFile.delete()
                    return@withContext Result.failure<PendingPngCrop>(
                        IllegalStateException("Format gambar tidak didukung atau rusak")
                    )
                }

                var sample = 1
                while (max(origW / sample, origH / sample) > 1280) {
                    sample *= 2
                }
                val decodeOpts = BitmapFactory.Options().apply {
                    inSampleSize = sample
                    inPreferredConfig = Bitmap.Config.ARGB_8888
                }
                val previewBmp = BitmapFactory.decodeFile(srcFile.absolutePath, decodeOpts)
                if (previewBmp == null) {
                    srcFile.delete()
                    return@withContext Result.failure<PendingPngCrop>(
                        IllegalStateException("Gagal menampilkan pratinjau gambar")
                    )
                }

                val pixels = IntArray(previewBmp.width * previewBmp.height)
                previewBmp.getPixels(pixels, 0, previewBmp.width, 0, 0, previewBmp.width, previewBmp.height)
                val autoTrim = computeAutoTrimNormalizedFromArgb(pixels, previewBmp.width, previewBmp.height)

                Result.success(
                    PendingPngCrop(
                        sourceFilePath = srcFile.absolutePath,
                        previewBitmap = previewBmp,
                        originalWidth = origW,
                        originalHeight = origH,
                        autoTrimRect = autoTrim,
                        templateItemId = templateItemId,
                        replaceExisting = replaceExisting,
                        headSwapSlot = headSwapSlot,
                        headSwapAutoHide = headSwapAutoHide
                    )
                )
            }
            res.fold(
                onSuccess = { pending ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingPngCrop = pending
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal membuka gambar"
                        )
                    }
                }
            )
        }
    }

    fun cancelPngCrop() {
        val pendingPath = _uiState.value.pendingPngCrop?.sourceFilePath
        _uiState.update { it.copy(pendingPngCrop = null) }
        if (pendingPath != null) {
            viewModelScope.launch(Dispatchers.IO) {
                File(pendingPath).delete()
            }
        }
    }

    fun confirmPngCrop(cropRect: NormalizedCropRect) {
        val proj = _uiState.value.activeProject ?: return
        val pending = _uiState.value.pendingPngCrop ?: return
        _uiState.update { it.copy(pendingPngCrop = null, isBusy = true, busyMessage = "Memotong & menyiapkan gambar...") }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                val srcFile = File(pending.sourceFilePath)
                val itemsDir = repo.itemsDir(proj.id)
                val itemId = UUID.randomUUID().toString().take(8)
                val rawTemp = File(itemsDir, "raw_$itemId.png")
                val finalPng = File(itemsDir, "item_$itemId.png")

                try {
                    val inputPathForNative = if (cropRect.isFullImage()) {
                        srcFile.absolutePath
                    } else {
                        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                        BitmapFactory.decodeFile(srcFile.absolutePath, bounds)
                        var sample = 1
                        while (max(bounds.outWidth / sample, bounds.outHeight / sample) > 4096) {
                            sample *= 2
                        }
                        val fullBmp = BitmapFactory.decodeFile(
                            srcFile.absolutePath,
                            BitmapFactory.Options().apply {
                                inSampleSize = sample
                                inPreferredConfig = Bitmap.Config.ARGB_8888
                            }
                        ) ?: return@withContext Result.failure<CostumeItem>(
                            IllegalStateException("Gagal memproses gambar untuk dipotong")
                        )

                        var croppedBmp: Bitmap? = null
                        try {
                            val px = computePixelCropRect(cropRect, fullBmp.width, fullBmp.height)
                            val outBmp = Bitmap.createBitmap(fullBmp, px.left, px.top, px.width, px.height)
                            croppedBmp = outBmp
                            rawTemp.outputStream().use { out ->
                                val ok = outBmp.compress(Bitmap.CompressFormat.PNG, 100, out)
                                if (!ok) error("Gagal menyimpan hasil potongan gambar")
                            }
                        } finally {
                            if (croppedBmp != null && croppedBmp !== fullBmp) {
                                croppedBmp.recycle()
                            }
                            fullBmp.recycle()
                        }
                        rawTemp.absolutePath
                    }

                    val maxItemSide = (proj.maxAtlasSize.coerceIn(512, 2048) - 16).coerceAtLeast(64)
                    val sizeRes = CostumeCoreBridge.normalizePng(
                        inputPathForNative,
                        finalPng.absolutePath,
                        maxItemSide
                    )
                    sizeRes.map { imgSize ->
                        val templateItem = pending.templateItemId?.let { tid ->
                            proj.customItems.find { it.id == tid }
                        }
                        if (templateItem != null) {
                            if (pending.replaceExisting) {
                                templateItem.copy(sourcePngPath = finalPng.absolutePath)
                            } else {
                                duplicateCostumeItemInPlace(templateItem, itemId).copy(
                                    sourcePngPath = finalPng.absolutePath
                                )
                            }
                        } else if (pending.headSwapSlot != null) {
                            buildHeadSwapCostumeItem(
                                slot = pending.headSwapSlot,
                                itemId = itemId,
                                pngPath = finalPng.absolutePath,
                                imageWidthPx = imgSize.width,
                                imageHeightPx = imgSize.height,
                                summary = _uiState.value.modelSummary
                            )
                        } else {
                            val summary = _uiState.value.modelSummary
                            val bodyPart = summary?.parts?.find { p ->
                                p.id.contains("UpperBody", ignoreCase = true) && p.meshCount > 0
                            } ?: summary?.parts?.find { p ->
                                p.id.contains("UpperBody", ignoreCase = true)
                            }
                            val ppu = summary?.canvas?.pixelsPerUnit?.takeIf { it > 0f } ?: 1f
                            val initialTransform = if (bodyPart != null && bodyPart.width > 0f && bodyPart.height > 0f) {
                                computeAutoFitTransform(
                                    part = bodyPart,
                                    imageWidthPx = imgSize.width,
                                    imageHeightPx = imgSize.height,
                                    pixelsPerUnit = ppu
                                )
                            } else {
                                ItemTransform(
                                    centerX = bodyPart?.centerX ?: 0f,
                                    centerY = bodyPart?.centerY ?: -500f,
                                    scaleX = 1.0f,
                                    scaleY = 1.0f
                                )
                            }
                            CostumeItem(
                                id = itemId,
                                name = "Item ${proj.customItems.size + 1}",
                                sourcePngPath = finalPng.absolutePath,
                                transform = initialTransform,
                                attachTarget = AttachTarget.BODY,
                                meshPreset = MeshPreset.STANDARD,
                                drawOrderAnchor = DrawOrderAnchor(
                                    side = DrawAnchorSide.AFTER,
                                    partId = bodyPart?.id ?: "PartUpperBody",
                                    value = 520f
                                )
                            )
                        }
                    }
                } catch (e: Exception) {
                    Result.failure(e)
                } finally {
                    rawTemp.delete()
                    srcFile.delete()
                }
            }

            res.fold(
                onSuccess = { newItem ->
                    val tplId = pending.templateItemId
                    val swapSlot = pending.headSwapSlot
                    val shouldAutoHide = swapSlot != null && pending.headSwapAutoHide
                    val autoHideIds = if (shouldAutoHide && swapSlot != null) {
                        resolveHeadSwapAutoHideMeshIds(swapSlot, _uiState.value.modelSummary)
                    } else {
                        emptyList()
                    }
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            selectedItemId = newItem.id,
                            isCameraMode = false
                        )
                    }
                    mutateProject { curProj ->
                        val nextHidden = if (autoHideIds.isNotEmpty()) {
                            (curProj.hiddenMeshIds + autoHideIds).distinct()
                        } else {
                            curProj.hiddenMeshIds
                        }
                        if (tplId != null && pending.replaceExisting) {
                            curProj.copy(
                                customItems = curProj.customItems.map { item ->
                                    if (item.id == tplId) newItem else item
                                },
                                hiddenMeshIds = nextHidden
                            )
                        } else if (tplId != null) {
                            val list = curProj.customItems.toMutableList()
                            val idx = list.indexOfFirst { it.id == tplId }
                            if (idx >= 0) list.add(idx + 1, newItem) else list.add(newItem)
                            curProj.copy(customItems = list, hiddenMeshIds = nextHidden)
                        } else {
                            curProj.copy(
                                customItems = curProj.customItems + newItem,
                                hiddenMeshIds = nextHidden
                            )
                        }
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal menyiapkan gambar"
                        )
                    }
                }
            )
        }
    }

    fun openPsdPicker(uri: Uri) {
        val proj = _uiState.value.activeProject ?: return
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Membaca isi file PSD...") }
            val res = withContext(Dispatchers.IO) {
                val psdTemp = File(repo.itemsDir(proj.id), "import_source.psd")
                getApplication<Application>().contentResolver.openInputStream(uri)?.use { input ->
                    psdTemp.outputStream().use { out -> input.copyTo(out) }
                } ?: return@withContext Result.failure<Pair<String, List<PsdLayerInfo>>>(
                    IllegalStateException("Gagal membaca file PSD")
                )
                CostumeCoreBridge.listPsdLayers(psdTemp.absolutePath).map { psdTemp.absolutePath to it }
            }
            res.fold(
                onSuccess = { (path, layers) ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            psdImportPath = path,
                            psdLayers = layers
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal membaca file PSD"
                        )
                    }
                }
            )
        }
    }

    fun cancelPsdPicker() {
        _uiState.update { it.copy(psdImportPath = null, psdLayers = emptyList()) }
    }

    fun confirmPsdLayers(selectedIndices: List<Int>) {
        val proj = _uiState.value.activeProject ?: return
        val psdPath = _uiState.value.psdImportPath ?: return
        val summary = _uiState.value.modelSummary ?: return
        cancelPsdPicker()
        if (selectedIndices.isEmpty()) return

        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Mengambil gambar dari file PSD...") }
            val res = withContext(Dispatchers.IO) {
                val maxItemSide = (proj.maxAtlasSize.coerceIn(512, 2048) - 16).coerceAtLeast(64)
                CostumeCoreBridge.extractPsdLayers(
                    psdPath = psdPath,
                    indices = selectedIndices.toIntArray(),
                    outDir = repo.itemsDir(proj.id).absolutePath,
                    maxSide = maxItemSide,
                    canvasWidth = summary.canvas.width,
                    canvasHeight = summary.canvas.height
                )
            }
            res.fold(
                onSuccess = { extracted ->
                    val newItems = extracted.map { layer ->
                        CostumeItem(
                            id = UUID.randomUUID().toString().take(8),
                            name = layer.name,
                            sourcePngPath = layer.pngPath,
                            transform = ItemTransform(
                                centerX = layer.suggestedCenterX,
                                centerY = layer.suggestedCenterY
                            ),
                            attachTarget = AttachTarget.BODY,
                            meshPreset = MeshPreset.STANDARD
                        )
                    }
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            selectedItemId = newItems.lastOrNull()?.id ?: it.selectedItemId
                        )
                    }
                    if (newItems.isNotEmpty()) {
                        mutateProject { it.copy(customItems = it.customItems + newItems) }
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal mengambil gambar dari PSD"
                        )
                    }
                }
            )
        }
    }

    fun beginItemTransformGesture() {
        gestureUndoSnapshot = _uiState.value.activeProject
        gestureModified = false
    }

    fun endItemTransformGesture() {
        val snapshot = gestureUndoSnapshot
        val modified = gestureModified
        gestureUndoSnapshot = null
        gestureModified = false
        val current = _uiState.value.activeProject ?: return
        if (modified && snapshot != null && snapshot != current) {
            undoStack.addLast(snapshot)
            if (undoStack.size > 30) undoStack.removeFirst()
            redoStack.clear()
            applyProjectUpdate(current, debounceMs = 0L)
        } else if (modified) {
            applyProjectUpdate(current, debounceMs = 0L)
        }
    }

    fun transformSelectedItem(dxModel: Float, dyModel: Float, scaleFactor: Float, rotationDeltaDeg: Float) {
        val selectedId = _uiState.value.selectedItemId ?: return
        val current = _uiState.value.activeProject ?: return
        val target = current.customItems.find { it.id == selectedId } ?: return
        if (target.locked) return
        val next = current.copy(
            customItems = current.customItems.map { item ->
                if (item.id != selectedId) item
                else {
                    val t = item.transform
                    item.copy(
                        transform = t.copy(
                            centerX = t.centerX + dxModel,
                            centerY = t.centerY + dyModel,
                            scaleX = (t.scaleX * scaleFactor).coerceIn(0.1f, 8f),
                            scaleY = (t.scaleY * scaleFactor).coerceIn(0.1f, 8f),
                            rotationDeg = (t.rotationDeg + rotationDeltaDeg) % 360f
                        )
                    )
                }
            }
        )
        if (next == current) return
        if (gestureUndoSnapshot != null) gestureModified = true
        scheduleThrottledSync(next)
    }

    fun setItemScaleLive(itemId: String, targetScale: Float) {
        val current = _uiState.value.activeProject ?: return
        val target = current.customItems.find { it.id == itemId } ?: return
        if (target.locked) return
        val safe = targetScale.coerceIn(0.1f, 8f)
        val next = current.copy(
            customItems = current.customItems.map { item ->
                if (item.id != itemId) item
                else {
                    val t = item.transform
                    item.copy(transform = t.copy(scaleX = safe, scaleY = safe))
                }
            }
        )
        if (next == current) return
        if (gestureUndoSnapshot == null) {
            gestureUndoSnapshot = current
        }
        gestureModified = true
        scheduleThrottledSync(next)
    }

    fun setItemOpacityLive(itemId: String, opacity: Float) {
        val current = _uiState.value.activeProject ?: return
        val safe = opacity.coerceIn(0f, 1f)
        val next = current.copy(
            customItems = current.customItems.map { item ->
                if (item.id != itemId) item else item.copy(opacity = safe)
            }
        )
        if (next == current) return
        if (gestureUndoSnapshot == null) {
            gestureUndoSnapshot = current
        }
        gestureModified = true
        scheduleThrottledSync(next)
    }

    fun toggleItemLocked(itemId: String) {
        mutateProject { proj ->
            proj.copy(
                customItems = proj.customItems.map { item ->
                    if (item.id == itemId) item.copy(locked = !item.locked) else item
                }
            )
        }
    }

    fun setItemPivotPreservingPosition(itemId: String, newPivotX: Float, newPivotY: Float) {
        val current = _uiState.value.activeProject ?: return
        val item = current.customItems.find { it.id == itemId } ?: return
        if (item.locked) return
        val px = newPivotX.coerceIn(0f, 1f)
        val py = newPivotY.coerceIn(0f, 1f)
        val t = item.transform
        if (kotlin.math.abs(t.pivotX - px) < 1e-4f && kotlin.math.abs(t.pivotY - py) < 1e-4f) return

        val ppu = _uiState.value.modelSummary?.canvas?.pixelsPerUnit?.takeIf { it > 1e-4f } ?: 1f
        val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(item.sourcePngPath, opts)
        val wWorld = (if (opts.outWidth > 0) opts.outWidth.toFloat() else 280f) * t.scaleX / ppu
        val hWorld = (if (opts.outHeight > 0) opts.outHeight.toFloat() else 280f) * t.scaleY / ppu

        val dxLocal = (px - t.pivotX) * wWorld
        val dyLocal = (py - t.pivotY) * hWorld
        val rad = Math.toRadians(t.rotationDeg.toDouble())
        val cosR = cos(rad).toFloat()
        val sinR = sin(rad).toFloat()
        val newCx = t.centerX + dxLocal * cosR - dyLocal * sinR
        val newCy = t.centerY + dxLocal * sinR + dyLocal * cosR

        updateItem(itemId) { cur ->
            cur.copy(
                transform = cur.transform.copy(
                    centerX = newCx,
                    centerY = newCy,
                    pivotX = px,
                    pivotY = py
                )
            )
        }
    }

    private fun scheduleThrottledSync(project: CostumeProject) {
        projectVersion.incrementAndGet()
        pendingSyncProject = project
        _uiState.update { it.copy(activeProject = project) }
        if (throttledSyncJob?.isActive == true) return
        throttledSyncJob = viewModelScope.launch(Dispatchers.IO) {
            while (isActive) {
                val p = pendingSyncProject ?: break
                pendingSyncProject = null
                val h = sessionHandle
                if (h != 0L) {
                    CostumeCoreBridge.updateProjectOnSession(h, p).onSuccess {
                        previewRenderer.setCustomAtlasPages(CostumeCoreBridge.getCustomAtlasPages(h))
                    }
                }
                if (pendingSyncProject != null) {
                    delay(32L)
                } else {
                    break
                }
            }
        }
    }

    fun updateItem(itemId: String, transform: (CostumeItem) -> CostumeItem) {
        mutateProject { proj ->
            proj.copy(customItems = proj.customItems.map { if (it.id == itemId) transform(it) else it })
        }
    }

    fun moveItemOrder(itemId: String, delta: Int) {
        mutateProject { proj ->
            val list = proj.customItems.toMutableList()
            val idx = list.indexOfFirst { it.id == itemId }
            val nextIdx = (idx + delta).coerceIn(0, list.lastIndex)
            if (idx >= 0 && nextIdx != idx) {
                val moved = list.removeAt(idx)
                list.add(nextIdx, moved)
            }
            proj.copy(customItems = list)
        }
    }

    fun removeItem(itemId: String) {
        val target = _uiState.value.activeProject?.customItems?.find { it.id == itemId } ?: return
        if (target.locked) return
        mutateProject { proj ->
            proj.copy(customItems = proj.customItems.filterNot { it.id == itemId })
        }
        if (_uiState.value.selectedItemId == itemId) {
            _uiState.update { it.copy(selectedItemId = _uiState.value.activeProject?.customItems?.firstOrNull()?.id) }
        }
    }

    fun snapSelectedToCenter() {
        val selectedId = _uiState.value.selectedItemId ?: return
        val selectedItem = _uiState.value.activeProject?.customItems?.find { it.id == selectedId } ?: return
        if (selectedItem.locked) return
        val parts = _uiState.value.modelSummary?.parts.orEmpty()
        val preferredTokens = when (selectedItem.attachTarget) {
            AttachTarget.HEAD -> listOf("PartHead", "Head", "FrontHair")
            AttachTarget.HEAD_WITH_BODY -> listOf("PartHead", "Head", "PartNeck", "Neck", "UpperBody")
            AttachTarget.BROW_R, AttachTarget.BROW_L -> listOf("PartEyebrow", "Eyebrow", "Brow", "PartHead", "Head")
            AttachTarget.NECK -> listOf("PartNeck", "Neck", "UpperBody")
            AttachTarget.ARM_R, AttachTarget.HAND_R -> listOf("PartArmR", "ArmR", "UpperBody")
            AttachTarget.ARM_L, AttachTarget.HAND_L -> listOf("PartArmL", "ArmL", "UpperBody")
            AttachTarget.LEG_R -> listOf("PartFootR", "PartLegR", "FootR", "LegR", "PartFoot", "PartLeg", "Foot", "Leg", "PartLowerBody", "LowerBody")
            AttachTarget.LEG_L -> listOf("PartFootL", "PartLegL", "FootL", "LegL", "PartFoot", "PartLeg", "Foot", "Leg", "PartLowerBody", "LowerBody")
            AttachTarget.LEG -> listOf("PartFoot", "PartLeg", "Foot", "Leg", "PartLowerBody", "LowerBody")
            else -> listOf("PartUpperBody", "UpperBody", "Body")
        }
        val targetPart = preferredTokens.firstNotNullOfOrNull { tok ->
            parts.find { it.id.contains(tok, ignoreCase = true) && it.meshCount > 0 }
        } ?: parts.find { it.id.contains("UpperBody", ignoreCase = true) }
        updateItem(selectedId) {
            it.copy(
                transform = it.transform.copy(
                    centerX = targetPart?.centerX ?: 0f,
                    centerY = targetPart?.centerY ?: -500f
                )
            )
        }
    }

    fun nudgeSelectedItem(dirX: Float, dirY: Float) {
        val selectedId = _uiState.value.selectedItemId ?: return
        val selectedItem = _uiState.value.activeProject?.customItems?.find { it.id == selectedId } ?: return
        if (selectedItem.locked) return
        val canvasHeight = _uiState.value.modelSummary?.canvas?.height?.takeIf { it > 0f }
            ?: previewRenderer.lastCanvasHeight.takeIf { it > 0f }
            ?: 2000f
        val zoom = _uiState.value.camera.zoom.coerceAtLeast(0.5f)
        val step = (canvasHeight * 0.004f / zoom).coerceAtLeast(0.001f)
        mutateProject(recordUndo = true, debounceMs = 60L) { proj ->
            proj.copy(
                customItems = proj.customItems.map { item ->
                    if (item.id != selectedId) item
                    else {
                        val t = item.transform
                        item.copy(
                            transform = t.copy(
                                centerX = t.centerX + dirX * step,
                                centerY = t.centerY + dirY * step
                            )
                        )
                    }
                }
            )
        }
    }

    fun duplicateItemInPlace(itemId: String) {
        val current = _uiState.value.activeProject ?: return
        val source = current.customItems.find { it.id == itemId } ?: return
        val newId = UUID.randomUUID().toString().take(8)
        val duplicated = duplicateCostumeItemInPlace(source, newId)
        mutateProject { proj ->
            val list = proj.customItems.toMutableList()
            val idx = list.indexOfFirst { it.id == itemId }
            if (idx >= 0) {
                list.add(idx + 1, duplicated)
            } else {
                list.add(duplicated)
            }
            proj.copy(customItems = list)
        }
        _uiState.update { it.copy(selectedItemId = duplicated.id, isCameraMode = false) }
    }

    fun pairAccessoryBackLayer(itemId: String) {
        val current = _uiState.value.activeProject ?: return
        val source = current.customItems.find { it.id == itemId } ?: return
        val summary = _uiState.value.modelSummary
        val newBackId = UUID.randomUUID().toString().take(8)
        val (frontItem, backItem) = createAccessoryBackLayerPair(source, summary, newBackId)
        mutateProject { proj ->
            val list = proj.customItems.toMutableList()
            val idx = list.indexOfFirst { it.id == itemId }
            if (idx >= 0) {
                list[idx] = frontItem
                list.add(idx + 1, backItem)
            } else {
                list.add(frontItem)
                list.add(backItem)
            }
            proj.copy(customItems = list)
        }
        _uiState.update { it.copy(selectedItemId = backItem.id, isCameraMode = false) }
    }

    fun copyItemPlacement(itemId: String) {
        val source = _uiState.value.activeProject?.customItems?.find { it.id == itemId } ?: return
        _uiState.update {
            it.copy(
                copiedPlacement = CopiedPlacement(
                    sourceName = source.name,
                    transform = source.transform,
                    mirrorX = source.mirrorX,
                    attachTarget = source.attachTarget,
                    targetDeformerId = source.targetDeformerId
                )
            )
        }
    }

    fun pasteItemPlacement(itemId: String) {
        val target = _uiState.value.activeProject?.customItems?.find { it.id == itemId } ?: return
        if (target.locked) return
        val copied = _uiState.value.copiedPlacement ?: return
        updateItem(itemId) { item ->
            item.copy(
                transform = copied.transform,
                mirrorX = copied.mirrorX,
                attachTarget = copied.attachTarget,
                targetDeformerId = copied.targetDeformerId
            )
        }
    }

    fun fitItemToTargetPart(itemId: String) {
        val item = _uiState.value.activeProject?.customItems?.find { it.id == itemId } ?: return
        if (item.locked) return
        val summary = _uiState.value.modelSummary
        val targetPart = resolveTargetPartForItem(item, summary) ?: return
        val ppu = summary?.canvas?.pixelsPerUnit?.takeIf { it > 0f } ?: 1f

        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(item.sourcePngPath, bounds)
        val fitted = computeAutoFitTransform(
            part = targetPart,
            imageWidthPx = bounds.outWidth,
            imageHeightPx = bounds.outHeight,
            pixelsPerUnit = ppu,
            currentRotationDeg = 0f
        )
        updateItem(itemId) { cur ->
            cur.copy(transform = fitted)
        }
    }

    fun duplicateAndMirrorItem(itemId: String) {
        val current = _uiState.value.activeProject ?: return
        val source = current.customItems.find { it.id == itemId } ?: return
        val newId = UUID.randomUUID().toString().take(8)
        val duplicated = mirrorCostumeItem(
            item = source,
            summary = _uiState.value.modelSummary,
            newId = newId
        )
        mutateProject { proj ->
            val list = proj.customItems.toMutableList()
            val idx = list.indexOfFirst { it.id == itemId }
            if (idx >= 0) {
                list.add(idx + 1, duplicated)
            } else {
                list.add(duplicated)
            }
            proj.copy(customItems = list)
        }
        _uiState.update { it.copy(selectedItemId = duplicated.id, isCameraMode = false) }
    }

    fun resetSelectedTransform() {
        val selectedId = _uiState.value.selectedItemId ?: return
        val target = _uiState.value.activeProject?.customItems?.find { it.id == selectedId } ?: return
        if (target.locked) return
        updateItem(selectedId) {
            it.copy(transform = ItemTransform(), mirrorX = false)
        }
    }

    fun undo() {
        val current = _uiState.value.activeProject ?: return
        val prev = undoStack.removeLastOrNull() ?: return
        redoStack.addLast(current)
        if (redoStack.size > 30) redoStack.removeFirst()
        applyProjectUpdate(prev, keepValidSelection = true)
    }

    fun redo() {
        val current = _uiState.value.activeProject ?: return
        val next = redoStack.removeLastOrNull() ?: return
        undoStack.addLast(current)
        if (undoStack.size > 30) undoStack.removeFirst()
        applyProjectUpdate(next, keepValidSelection = true)
    }

    private fun mutateProject(
        recordUndo: Boolean = true,
        debounceMs: Long = 0L,
        transform: (CostumeProject) -> CostumeProject
    ) {
        val current = _uiState.value.activeProject ?: return
        val next = transform(current)
        if (next == current) return
        if (recordUndo) {
            undoStack.addLast(current)
            if (undoStack.size > 30) undoStack.removeFirst()
            redoStack.clear()
        }
        applyProjectUpdate(next, debounceMs)
    }

    private fun applyProjectUpdate(
        project: CostumeProject,
        debounceMs: Long = 0L,
        keepValidSelection: Boolean = false
    ) {
        val version = projectVersion.incrementAndGet()
        applyVersion.incrementAndGet()
        pendingSyncProject = null
        pendingRecolorProject = null
        pendingHeadShapeProject = null
        recolorUndoSnapshot = null
        recolorModified = false
        headShapeUndoSnapshot = null
        headShapeModified = false
        throttledSyncJob?.cancel()
        recolorSyncJob?.cancel()
        headShapeSyncJob?.cancel()
        _uiState.update { state ->
            val validSelected = if (keepValidSelection && state.selectedItemId != null) {
                if (project.customItems.any { it.id == state.selectedItemId }) state.selectedItemId else null
            } else {
                state.selectedItemId
            }
            state.copy(
                activeProject = project,
                selectedItemId = validSelected,
                canUndo = undoStack.isNotEmpty(),
                canRedo = redoStack.isNotEmpty()
            )
        }
        applyJob?.cancel()
        applyJob = viewModelScope.launch(Dispatchers.IO) {
            if (debounceMs > 0L) delay(debounceMs)
            if (!isActive || version != projectVersion.get()) return@launch
            val saved = repo.saveProject(project)
            if (!isActive || version != projectVersion.get()) return@launch
            val h = sessionHandle
            if (h != 0L) {
                sessionUpdateMutex.withLock {
                    if (!isActive || version != projectVersion.get()) return@withLock
                    CostumeCoreBridge.updateProjectOnSession(h, saved, previewMaxSide = 0).onSuccess {
                        if (isActive && version == projectVersion.get()) {
                            syncRecoloredBaseTextures(h, baseTextureCount)
                            previewRenderer.setCustomAtlasPages(CostumeCoreBridge.getCustomAtlasPages(h))
                        }
                    }.onFailure { err ->
                        if (isActive && version == projectVersion.get()) {
                            _uiState.update { it.copy(errorMessage = err.message) }
                        }
                    }
                }
            }
            if (isActive && version == projectVersion.get()) {
                _uiState.update { it.copy(activeProject = saved) }
            }
        }
    }

    private fun syncRecoloredBaseTextures(handle: Long, count: Int) {
        if (count <= 0) return
        val frames = buildMap<Int, com.ecosystemku.costumestudio.core.RecolorTextureFrame?> {
            for (slot in 0 until count) {
                put(slot, CostumeCoreBridge.getRecoloredBaseTextureRgba(handle, slot))
            }
        }
        previewRenderer.setRecoloredBaseTextures(frames)
    }

    private fun querySampledParentHsl(ruleId: String?): com.ecosystemku.costumestudio.core.DominantHsl? {
        if (ruleId == null) return null
        val h = sessionHandle
        if (h == 0L) return null
        return CostumeCoreBridge.getLastRuleDominantHsl(h, ruleId)
    }

    fun upsertRecolorPreset(kind: RecolorPresetKind) {
        val suggestions = _uiState.value.modelSummary?.recolorSuggestions ?: RecolorSuggestions()
        mutateProject { proj ->
            val existing = proj.recolorRules.find { it.presetKind == kind }
            if (existing != null) {
                proj.copy(recolorRules = proj.recolorRules.map {
                    if (it.id == existing.id) it.copy(enabled = true) else it
                })
            } else {
                proj.copy(recolorRules = proj.recolorRules + buildPresetRecolorRule(kind, suggestions))
            }
        }
    }

    fun addCustomRecolorRule() {
        val suggestions = _uiState.value.modelSummary?.recolorSuggestions ?: RecolorSuggestions()
        val id = "custom_${UUID.randomUUID().toString().take(6)}"
        mutateProject { proj ->
            val idx = proj.recolorRules.count { it.presetKind == RecolorPresetKind.CUSTOM } + 1
            val rule = buildPresetRecolorRule(
                kind = RecolorPresetKind.CUSTOM,
                suggestions = suggestions,
                idOverride = id,
                labelOverride = "Kustom $idx"
            )
            proj.copy(recolorRules = proj.recolorRules + rule)
        }
    }

    fun toggleRecolorRuleEnabled(ruleId: String) {
        val sampledParent = querySampledParentHsl(ruleId)
        mutateProject { proj ->
            val target = proj.recolorRules.find { it.id == ruleId } ?: return@mutateProject proj
            val nextEnabled = !target.enabled
            val toggled = proj.recolorRules.map {
                if (it.id == ruleId) it.copy(enabled = nextEnabled) else it
            }
            val cleaned = if (!nextEnabled) {
                unlinkDependentRules(toggled, ruleId, sampledParent)
            } else {
                toggled
            }
            proj.copy(recolorRules = cleaned)
        }
    }

    fun resetRecolorRule(ruleId: String) {
        val suggestions = _uiState.value.modelSummary?.recolorSuggestions ?: RecolorSuggestions()
        mutateProject { proj ->
            val updated = proj.recolorRules.map { rule ->
                if (rule.id != ruleId) {
                    rule
                } else {
                    val defaults = buildPresetRecolorRule(rule.presetKind, suggestions, rule.id, rule.label)
                    defaults.copy(
                        targetPartIds = rule.targetPartIds,
                        targetMeshIds = rule.targetMeshIds,
                        excludedMeshIds = rule.excludedMeshIds,
                        sideFilter = rule.sideFilter,
                        enabled = rule.enabled,
                        linkedToRuleId = null
                    )
                }
            }
            proj.copy(recolorRules = updated)
        }
    }

    fun removeRecolorRule(ruleId: String) {
        val sampledParent = querySampledParentHsl(ruleId)
        mutateProject { proj ->
            val cleaned = unlinkDependentRules(proj.recolorRules, ruleId, sampledParent)
                .filterNot { it.id == ruleId }
            proj.copy(recolorRules = cleaned)
        }
    }

    fun updateRecolorRuleImmediate(ruleId: String, transform: (RecolorRule) -> RecolorRule) {
        mutateProject { proj ->
            proj.copy(recolorRules = proj.recolorRules.map {
                if (it.id == ruleId) transform(it) else it
            })
        }
    }

    fun updateRecolorRuleLive(ruleId: String, transform: (RecolorRule) -> RecolorRule) {
        val current = _uiState.value.activeProject ?: return
        val next = current.copy(recolorRules = current.recolorRules.map {
            if (it.id == ruleId) transform(it) else it
        })
        if (next == current) return
        if (recolorUndoSnapshot == null) {
            recolorUndoSnapshot = current
            recolorModified = false
        }
        recolorModified = true
        projectVersion.incrementAndGet()
        pendingRecolorProject = next
        _uiState.update { it.copy(activeProject = next) }
        if (recolorSyncJob?.isActive == true) return
        recolorSyncJob = viewModelScope.launch(Dispatchers.IO) {
            delay(90L)
            while (isActive) {
                val p = pendingRecolorProject ?: break
                pendingRecolorProject = null
                val h = sessionHandle
                val runApplyVersion = applyVersion.get()
                if (h != 0L) {
                    CostumeCoreBridge.updateProjectOnSession(h, p, previewMaxSide = 1024).onSuccess {
                        if (isActive && runApplyVersion == applyVersion.get()) {
                            syncRecoloredBaseTextures(h, baseTextureCount)
                        }
                    }
                }
                if (pendingRecolorProject != null) {
                    delay(90L)
                } else {
                    break
                }
            }
        }
    }

    fun commitRecolorGesture() {
        val snapshot = recolorUndoSnapshot
        val modified = recolorModified
        recolorUndoSnapshot = null
        recolorModified = false
        val current = _uiState.value.activeProject ?: return
        if (modified && snapshot != null && snapshot != current) {
            undoStack.addLast(snapshot)
            if (undoStack.size > 30) undoStack.removeFirst()
            redoStack.clear()
        }
        applyProjectUpdate(current, debounceMs = 0L)
    }

    fun toggleSplitEyesHeterochromia() {
        val suggestions = _uiState.value.modelSummary?.recolorSuggestions ?: RecolorSuggestions()
        mutateProject { proj ->
            proj.copy(recolorRules = toggleSplitEyesRules(proj.recolorRules, suggestions))
        }
    }

    fun toggleBrowsFollowHair(enabled: Boolean) {
        val currentProj = _uiState.value.activeProject ?: return
        val hairId = currentProj.recolorRules.find { it.presetKind == RecolorPresetKind.HAIR && it.enabled }?.id
        val sampledParent = if (!enabled) {
            val linkedId = currentProj.recolorRules.find { it.presetKind == RecolorPresetKind.BROWS }?.linkedToRuleId
            querySampledParentHsl(linkedId)
        } else {
            null
        }
        mutateProject { proj ->
            if (enabled) {
                proj.copy(recolorRules = proj.recolorRules.map { rule ->
                    if (rule.presetKind == RecolorPresetKind.BROWS) {
                        rule.copy(linkedToRuleId = hairId)
                    } else {
                        rule
                    }
                })
            } else {
                val linkedParentId = proj.recolorRules
                    .find { it.presetKind == RecolorPresetKind.BROWS }
                    ?.linkedToRuleId
                if (linkedParentId != null) {
                    proj.copy(recolorRules = unlinkDependentRules(proj.recolorRules, linkedParentId, sampledParent))
                } else {
                    proj
                }
            }
        }
    }

    fun updateHeadShapeImmediate(transform: (HeadShapeAdjustments) -> HeadShapeAdjustments) {
        mutateProject { proj ->
            val nextAdj = transform(proj.headShape ?: HeadShapeAdjustments())
            val nextOrNull = if (nextAdj == HeadShapeAdjustments()) null else nextAdj
            proj.copy(headShape = nextOrNull)
        }
    }

    fun updateHeadShapeLive(transform: (HeadShapeAdjustments) -> HeadShapeAdjustments) {
        val current = _uiState.value.activeProject ?: return
        val nextAdj = transform(current.headShape ?: HeadShapeAdjustments())
        val next = current.copy(headShape = if (nextAdj == HeadShapeAdjustments()) null else nextAdj)
        if (next == current) return
        if (headShapeUndoSnapshot == null) {
            headShapeUndoSnapshot = current
            headShapeModified = false
        }
        headShapeModified = true
        projectVersion.incrementAndGet()
        pendingHeadShapeProject = next
        _uiState.update { it.copy(activeProject = next) }
        if (headShapeSyncJob?.isActive == true) return
        headShapeSyncJob = viewModelScope.launch(Dispatchers.IO) {
            delay(90L)
            while (isActive) {
                val p = pendingHeadShapeProject ?: break
                pendingHeadShapeProject = null
                val h = sessionHandle
                val runApplyVersion = applyVersion.get()
                if (h != 0L) {
                    sessionUpdateMutex.withLock {
                        if (!isActive || runApplyVersion != applyVersion.get()) return@withLock
                        CostumeCoreBridge.updateProjectOnSession(h, p, previewMaxSide = 0).onSuccess {
                            if (isActive && runApplyVersion == applyVersion.get()) {
                                syncRecoloredBaseTextures(h, baseTextureCount)
                                previewRenderer.setCustomAtlasPages(CostumeCoreBridge.getCustomAtlasPages(h))
                            }
                        }
                    }
                }
                if (pendingHeadShapeProject != null) {
                    delay(90L)
                } else {
                    break
                }
            }
        }
    }

    fun commitHeadShapeGesture() {
        val snapshot = headShapeUndoSnapshot
        val modified = headShapeModified
        headShapeUndoSnapshot = null
        headShapeModified = false
        val current = _uiState.value.activeProject ?: return
        if (modified && snapshot != null && snapshot != current) {
            undoStack.addLast(snapshot)
            if (undoStack.size > 30) undoStack.removeFirst()
            redoStack.clear()
        }
        applyProjectUpdate(current, debounceMs = 0L)
    }

    fun resetHeadShape() {
        mutateProject { proj ->
            proj.copy(headShape = null)
        }
    }

    fun toggleHideOriginalHair(hide: Boolean) {
        val caps = _uiState.value.modelSummary?.headShapeCapabilities ?: return
        if (caps.hairMeshIds.isEmpty()) return
        mutateProject { proj ->
            val nextHidden = if (hide) {
                (proj.hiddenMeshIds + caps.hairMeshIds).distinct()
            } else {
                proj.hiddenMeshIds.filterNot { it in caps.hairMeshIds }
            }
            proj.copy(hiddenMeshIds = nextHidden)
        }
    }

    fun restoreOriginalHeadMeshes() {
        val caps = _uiState.value.modelSummary?.headShapeCapabilities ?: HeadShapeCapabilities()
        val trackedMeshes = (
            caps.hairMeshIds + caps.earRMeshIds + caps.earLMeshIds +
                caps.browRMeshIds + caps.browLMeshIds
            ).toSet()
        mutateProject { proj ->
            val nextMeshes = proj.hiddenMeshIds.filterNot { it in trackedMeshes }
            val nextParts = proj.hiddenPartIds.filterNot(::isHeadSwapPartId)
            proj.copy(hiddenMeshIds = nextMeshes, hiddenPartIds = nextParts)
        }
    }

    fun exportToSafUri(uri: Uri, atlasSize: Int) {
        val proj = _uiState.value.activeProject ?: return
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Menyimpan kostum ke file ZIP...") }
            val res = withContext(Dispatchers.IO) {
                val updated = repo.saveProject(proj.copy(maxAtlasSize = atlasSize))
                val tmpZip = File(getApplication<Application>().cacheDir, "${updated.id}_export.zip")
                CostumeCoreBridge.exportZip(updated.baseModelDir, updated, tmpZip.absolutePath).map { report ->
                    getApplication<Application>().contentResolver.openOutputStream(uri)?.use { out ->
                        tmpZip.inputStream().use { inp -> inp.copyTo(out) }
                    } ?: error("Gagal menyimpan file ke folder tujuan")
                    tmpZip.delete()
                    report
                }
            }
            res.fold(
                onSuccess = { report ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            exportReport = report
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal menyimpan kostum"
                        )
                    }
                }
            )
        }
    }

    fun runCubismWebValidator() {
        val proj = _uiState.value.activeProject ?: return
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Menyiapkan pratinjau hasil akhir...") }
            val res = withContext(Dispatchers.IO) {
                val valDir = File(getApplication<Application>().filesDir, "validator_model")
                valDir.deleteRecursively()
                valDir.mkdirs()
                val tmpZip = File(getApplication<Application>().cacheDir, "${proj.id}_val.zip")
                CostumeCoreBridge.exportZip(proj.baseModelDir, proj, tmpZip.absolutePath).map {
                    tmpZip.inputStream().use { ProjectRepository.extractZipSafely(it, valDir) }
                    tmpZip.delete()
                    valDir.absolutePath
                }
            }
            res.fold(
                onSuccess = { dir ->
                    _uiState.update {
                        it.copy(isBusy = false, busyMessage = null, validatorModelDir = dir)
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Pratinjau gagal dimuat"
                        )
                    }
                }
            )
        }
    }

    fun openReferenceGuide(
        applyHiddenParts: Boolean = false,
        solidWhiteBg: Boolean = true,
        useAPose: Boolean = preferredGuideAPose,
        headOnly: Boolean = false
    ) {
        val proj = _uiState.value.activeProject ?: return
        val handle = sessionHandle
        if (handle == 0L) return
        val effectiveAPose = if (headOnly) false else useAPose
        if (!headOnly) {
            preferredGuideAPose = useAPose
        }
        val oldGuidePath = _uiState.value.pendingReferenceGuide?.guidePngPath

        viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isBusy = true,
                    busyMessage = if (headOnly) {
                        "Menyiapkan panduan close-up kepala..."
                    } else {
                        "Menyiapkan gambar panduan karakter..."
                    }
                )
            }
            val res = withContext(Dispatchers.IO) {
                if (oldGuidePath != null) File(oldGuidePath).delete()
                val uid = UUID.randomUUID().toString().take(8)
                val cache = getApplication<Application>().cacheDir
                val guideFile = File(cache, "ref_guide_$uid.png")
                val zoneFile = File(cache, "ref_zones_$uid.bin")

                val hiddenParts = if (applyHiddenParts) proj.hiddenPartIds else emptyList()
                val hiddenMeshes = if (applyHiddenParts) proj.hiddenMeshIds else emptyList()

                val rendered = CostumeCoreBridge.renderReferenceTemplate(
                    handle = handle,
                    hiddenPartIds = hiddenParts,
                    hiddenMeshIds = hiddenMeshes,
                    outGuidePngPath = guideFile.absolutePath,
                    outZoneMapPath = zoneFile.absolutePath,
                    outWidth = 1664,
                    outHeight = if (headOnly) 1664 else 2496,
                    zoneWidth = 256,
                    zoneHeight = if (headOnly) 256 else 384,
                    solidWhiteBg = solidWhiteBg,
                    useAPose = effectiveAPose,
                    headOnly = headOnly
                )
                zoneFile.delete()

                rendered.mapCatching { meta ->
                    val opts = BitmapFactory.Options().apply {
                        inSampleSize = 2
                        inPreferredConfig = Bitmap.Config.ARGB_8888
                    }
                    val bmp = BitmapFactory.decodeFile(meta.guidePngPath, opts)
                        ?: error("Gagal menampilkan pratinjau panduan")
                    PendingReferenceGuide(
                        guidePngPath = meta.guidePngPath,
                        previewBitmap = bmp,
                        imageWidth = meta.imageWidth,
                        imageHeight = meta.imageHeight,
                        applyHiddenParts = applyHiddenParts,
                        solidWhiteBg = solidWhiteBg,
                        useAPose = meta.useAPose,
                        aPoseSupported = meta.aPoseSupported,
                        headOnly = headOnly
                    )
                }
            }
            res.fold(
                onSuccess = { guide ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingReferenceGuide = guide
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal membuat panduan karakter"
                        )
                    }
                }
            )
        }
    }

    fun saveReferenceGuideToUri(uri: Uri) {
        val guide = _uiState.value.pendingReferenceGuide ?: return
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Menyimpan panduan PNG...") }
            val res = withContext(Dispatchers.IO) {
                runCatching {
                    val src = File(guide.guidePngPath)
                    getApplication<Application>().contentResolver.openOutputStream(uri)?.use { out ->
                        src.inputStream().use { inp -> inp.copyTo(out) }
                    } ?: error("Gagal menulis file ke tujuan")
                }
            }
            res.fold(
                onSuccess = {
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingReferenceGuide = it.pendingReferenceGuide?.copy(
                                savedMessage = "Panduan berhasil disimpan! Ukuran ${guide.imageWidth} × ${guide.imageHeight} px siap dipakai di AI."
                            )
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal menyimpan panduan PNG"
                        )
                    }
                }
            )
        }
    }

    fun dismissReferenceGuide() {
        val oldPath = _uiState.value.pendingReferenceGuide?.guidePngPath
        _uiState.update { it.copy(pendingReferenceGuide = null) }
        if (oldPath != null) {
            viewModelScope.launch(Dispatchers.IO) { File(oldPath).delete() }
        }
    }

    fun openFullCostumeSplitter(uri: Uri) {
        if (_uiState.value.activeProject == null) return
        val handle = sessionHandle
        if (handle == 0L) return
        val oldSplit = _uiState.value.pendingFullCostumeSplit

        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Menganalisis posisi & zona bagian karakter...") }
            val res = withContext(Dispatchers.IO) {
                if (oldSplit != null) {
                    File(oldSplit.sourceFilePath).delete()
                    File(oldSplit.templateMeta.guidePngPath).delete()
                    File(oldSplit.templateMeta.zoneMapPath).delete()
                }
                val uid = UUID.randomUUID().toString().take(8)
                val cache = getApplication<Application>().cacheDir
                val srcFile = File(cache, "full_costume_$uid.png")
                val guideFile = File(cache, "split_guide_$uid.png")
                val zoneFile = File(cache, "split_zones_$uid.bin")

                getApplication<Application>().contentResolver.openInputStream(uri)?.use { inp ->
                    srcFile.outputStream().use { out -> inp.copyTo(out) }
                } ?: return@withContext Result.failure<PendingFullCostumeSplit>(
                    IllegalStateException("Gagal membaca gambar kostum")
                )

                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(srcFile.absolutePath, bounds)
                val origW = bounds.outWidth
                val origH = bounds.outHeight
                if (origW <= 0 || origH <= 0) {
                    srcFile.delete()
                    return@withContext Result.failure<PendingFullCostumeSplit>(
                        IllegalStateException("Format gambar tidak didukung atau rusak")
                    )
                }

                // Render canonical guide & body-part zone map directly from the base model
                val rendered = CostumeCoreBridge.renderReferenceTemplate(
                    handle = handle,
                    hiddenPartIds = emptyList(),
                    hiddenMeshIds = emptyList(),
                    outGuidePngPath = guideFile.absolutePath,
                    outZoneMapPath = zoneFile.absolutePath,
                    outWidth = 1664,
                    outHeight = 2496,
                    zoneWidth = 256,
                    zoneHeight = 384,
                    solidWhiteBg = false,
                    useAPose = preferredGuideAPose
                )

                rendered.mapCatching { meta ->
                    val zoneBytes = File(meta.zoneMapPath).readBytes()
                    if (zoneBytes.size < meta.zoneWidth * meta.zoneHeight) {
                        error("Peta zona karakter tidak valid")
                    }

                    // Decode lightweight preview of imported costume (<= 640px max side for 60fps brush painting)
                    var sample = 1
                    while (max(origW / sample, origH / sample) > 640) {
                        sample *= 2
                    }
                    val costumePreview = BitmapFactory.decodeFile(
                        srcFile.absolutePath,
                        BitmapFactory.Options().apply {
                            inSampleSize = sample
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: error("Gagal membuka pratinjau gambar kostum")

                    val previewPixels = IntArray(costumePreview.width * costumePreview.height)
                    costumePreview.getPixels(
                        previewPixels,
                        0,
                        costumePreview.width,
                        0,
                        0,
                        costumePreview.width,
                        costumePreview.height
                    )

                    val guidePreview = BitmapFactory.decodeFile(
                        meta.guidePngPath,
                        BitmapFactory.Options().apply {
                            inSampleSize = 2
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: error("Gagal membuka pratinjau panduan karakter")

                    PendingFullCostumeSplit(
                        sourceFilePath = srcFile.absolutePath,
                        sourceWidth = origW,
                        sourceHeight = origH,
                        costumePreviewBitmap = costumePreview,
                        costumePreviewPixels = previewPixels,
                        guidePreviewBitmap = guidePreview,
                        templateMeta = meta,
                        initialZoneGrid = zoneBytes
                    )
                }.onFailure {
                    srcFile.delete()
                    guideFile.delete()
                    zoneFile.delete()
                }
            }

            res.fold(
                onSuccess = { pending ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingFullCostumeSplit = pending
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal menyiapkan pemecahan full kostum"
                        )
                    }
                }
            )
        }
    }

    fun switchFullCostumeSplitPose(useAPose: Boolean) {
        val current = _uiState.value.pendingFullCostumeSplit ?: return
        val handle = sessionHandle
        if (handle == 0L || current.templateMeta.useAPose == useAPose) return
        preferredGuideAPose = useAPose

        viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isBusy = true,
                    busyMessage = if (useAPose) "Membuka lengan ke A-Pose..." else "Mengembalikan panduan ke Pose Normal..."
                )
            }
            val res = withContext(Dispatchers.IO) {
                val uid = UUID.randomUUID().toString().take(8)
                val cache = getApplication<Application>().cacheDir
                val guideFile = File(cache, "split_guide_$uid.png")
                val zoneFile = File(cache, "split_zones_$uid.bin")

                val rendered = CostumeCoreBridge.renderReferenceTemplate(
                    handle = handle,
                    hiddenPartIds = emptyList(),
                    hiddenMeshIds = emptyList(),
                    outGuidePngPath = guideFile.absolutePath,
                    outZoneMapPath = zoneFile.absolutePath,
                    outWidth = 1664,
                    outHeight = 2496,
                    zoneWidth = 256,
                    zoneHeight = 384,
                    solidWhiteBg = false,
                    useAPose = useAPose
                )

                rendered.mapCatching { meta ->
                    val zoneBytes = File(meta.zoneMapPath).readBytes()
                    if (zoneBytes.size < meta.zoneWidth * meta.zoneHeight) {
                        error("Peta zona karakter tidak valid")
                    }
                    val guidePreview = BitmapFactory.decodeFile(
                        meta.guidePngPath,
                        BitmapFactory.Options().apply {
                            inSampleSize = 2
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: error("Gagal membuka pratinjau panduan karakter")

                    File(current.templateMeta.guidePngPath).delete()
                    File(current.templateMeta.zoneMapPath).delete()

                    current.copy(
                        guidePreviewBitmap = guidePreview,
                        templateMeta = meta,
                        initialZoneGrid = zoneBytes
                    )
                }.onFailure {
                    guideFile.delete()
                    zoneFile.delete()
                }
            }

            res.fold(
                onSuccess = { updated ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingFullCostumeSplit = updated
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal mengganti pose panduan"
                        )
                    }
                }
            )
        }
    }

    fun cancelFullCostumeSplit() {
        val pending = _uiState.value.pendingFullCostumeSplit
        _uiState.update { it.copy(pendingFullCostumeSplit = null) }
        if (pending != null) {
            viewModelScope.launch(Dispatchers.IO) {
                File(pending.sourceFilePath).delete()
                File(pending.templateMeta.guidePngPath).delete()
                File(pending.templateMeta.zoneMapPath).delete()
            }
        }
    }

    fun confirmFullCostumeSplit(
        alignment: FullCostumeAlignment,
        editedZoneGrid: ByteArray,
        overlapPreset: JointOverlapPreset,
        whiteBgConfig: WhiteBgRemovalConfig = WhiteBgRemovalConfig()
    ) {
        val proj = _uiState.value.activeProject ?: return
        val pending = _uiState.value.pendingFullCostumeSplit ?: return
        val summary = _uiState.value.modelSummary
        _uiState.update {
            it.copy(
                pendingFullCostumeSplit = null,
                isBusy = true,
                busyMessage = if (whiteBgConfig.enabled) {
                    "Membersihkan latar putih & memecah kostum..."
                } else {
                    "Memecah kostum & memasang ke tiap bagian..."
                }
            )
        }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                val srcFile = File(pending.sourceFilePath)
                val itemsDir = repo.itemsDir(proj.id)
                val maxItemSide = (proj.maxAtlasSize.coerceIn(512, 2048) - 16).coerceAtLeast(64)

                try {
                    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeFile(srcFile.absolutePath, bounds)
                    var sample = 1
                    while (max(bounds.outWidth / sample, bounds.outHeight / sample) > 3072) {
                        sample *= 2
                    }
                    val fullBmp = BitmapFactory.decodeFile(
                        srcFile.absolutePath,
                        BitmapFactory.Options().apply {
                            inSampleSize = sample
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: return@withContext Result.failure<List<CostumeItem>>(
                        IllegalStateException("Gagal memproses gambar kostum resolusi penuh")
                    )

                    val srcW = fullBmp.width
                    val srcH = fullBmp.height
                    val rawPixels = IntArray(srcW * srcH)
                    fullBmp.getPixels(rawPixels, 0, srcW, 0, 0, srcW, srcH)
                    fullBmp.recycle()

                    val srcPixels = if (whiteBgConfig.enabled) {
                        removeWhiteBackgroundArgb(rawPixels, srcW, srcH, whiteBgConfig)
                    } else {
                        rawPixels
                    }

                    val meta = pending.templateMeta
                    val overlay = computeOverlayNormRect(
                        imageWidth = srcW,
                        imageHeight = srcH,
                        templateWidth = meta.imageWidth,
                        templateHeight = meta.imageHeight,
                        alignment = alignment
                    )

                    val createdItems = mutableListOf<CostumeItem>()
                    for (zone in CostumeZone.activeZones) {
                        val slice = extractZoneSlice(
                            srcPixels = srcPixels,
                            srcWidth = srcW,
                            srcHeight = srcH,
                            zoneGrid = editedZoneGrid,
                            zoneWidth = meta.zoneWidth,
                            zoneHeight = meta.zoneHeight,
                            overlay = overlay,
                            zone = zone,
                            overlapCells = overlapPreset.gridCells
                        ) ?: continue

                        val itemId = UUID.randomUUID().toString().take(8)
                        val rawTmp = File(itemsDir, "split_raw_$itemId.png")
                        val finalPng = File(itemsDir, "item_$itemId.png")

                        val sliceBmp = Bitmap.createBitmap(
                            slice.argbPixels,
                            slice.widthPx,
                            slice.heightPx,
                            Bitmap.Config.ARGB_8888
                        )
                        try {
                            rawTmp.outputStream().use { out ->
                                val ok = sliceBmp.compress(Bitmap.CompressFormat.PNG, 100, out)
                                if (!ok) error("Gagal menulis potongan ${zone.label}")
                            }
                        } finally {
                            sliceBmp.recycle()
                        }

                        val normRes = CostumeCoreBridge.normalizePng(
                            rawTmp.absolutePath,
                            finalPng.absolutePath,
                            maxItemSide
                        )
                        rawTmp.delete()

                        val normSize = normRes.getOrNull() ?: continue
                        val exactTransform = computeExactZoneItemTransform(
                            meta = meta,
                            overlay = overlay,
                            srcWidth = srcW,
                            srcHeight = srcH,
                            sliceLeftPx = slice.leftPx,
                            sliceTopPx = slice.topPx,
                            sliceWidthPx = slice.widthPx,
                            sliceHeightPx = slice.heightPx,
                            normalizedWidthPx = normSize.width,
                            normalizedHeightPx = normSize.height,
                            zone = zone
                        )
                        createdItems.add(
                            CostumeItem(
                                id = itemId,
                                name = "Kostum - ${zone.label}",
                                sourcePngPath = finalPng.absolutePath,
                                transform = exactTransform,
                                attachTarget = zone.attachTarget,
                                meshPreset = MeshPreset.STANDARD,
                                drawOrderAnchor = defaultAnchorForCostumeZone(zone, summary)
                            )
                        )
                    }

                    if (createdItems.isEmpty()) {
                        Result.failure(IllegalStateException("Tidak ada bagian kostum yang terdeteksi. Pastikan gambar kostum transparan dan tidak semuanya ditandai Abaikan."))
                    } else {
                        Result.success(createdItems)
                    }
                } catch (e: Exception) {
                    Result.failure(e)
                } finally {
                    srcFile.delete()
                    File(pending.templateMeta.guidePngPath).delete()
                    File(pending.templateMeta.zoneMapPath).delete()
                }
            }

            res.fold(
                onSuccess = { newItems ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            selectedItemId = newItems.firstOrNull()?.id ?: it.selectedItemId,
                            isCameraMode = false
                        )
                    }
                    mutateProject { curProj ->
                        curProj.copy(customItems = curProj.customItems + newItems)
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal memecah full kostum"
                        )
                    }
                }
            )
        }
    }

    fun openHeadSplitter(uri: Uri, autoHideOriginal: Boolean = true) {
        if (_uiState.value.activeProject == null) return
        val handle = sessionHandle
        if (handle == 0L) return
        val oldSplit = _uiState.value.pendingHeadSplit

        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, busyMessage = "Menyiapkan panduan close-up kepala...") }
            val res = withContext(Dispatchers.IO) {
                if (oldSplit != null) {
                    File(oldSplit.sourceFilePath).delete()
                    File(oldSplit.templateMeta.guidePngPath).delete()
                    File(oldSplit.templateMeta.zoneMapPath).delete()
                }
                val uid = UUID.randomUUID().toString().take(8)
                val cache = getApplication<Application>().cacheDir
                val srcFile = File(cache, "head_split_$uid.png")
                val guideFile = File(cache, "head_split_guide_$uid.png")
                val zoneFile = File(cache, "head_split_zones_$uid.bin")

                getApplication<Application>().contentResolver.openInputStream(uri)?.use { inp ->
                    srcFile.outputStream().use { out -> inp.copyTo(out) }
                } ?: return@withContext Result.failure<PendingHeadSplit>(
                    IllegalStateException("Gagal membaca gambar kepala")
                )

                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(srcFile.absolutePath, bounds)
                val origW = bounds.outWidth
                val origH = bounds.outHeight
                if (origW <= 0 || origH <= 0) {
                    srcFile.delete()
                    return@withContext Result.failure<PendingHeadSplit>(
                        IllegalStateException("Format gambar tidak didukung atau rusak")
                    )
                }

                val initialHeadOnly = !shouldUseFullBodyHeadGuide(origW, origH)
                val rendered = CostumeCoreBridge.renderReferenceTemplate(
                    handle = handle,
                    hiddenPartIds = emptyList(),
                    hiddenMeshIds = emptyList(),
                    outGuidePngPath = guideFile.absolutePath,
                    outZoneMapPath = zoneFile.absolutePath,
                    outWidth = 1664,
                    outHeight = if (initialHeadOnly) 1664 else 2496,
                    zoneWidth = 256,
                    zoneHeight = if (initialHeadOnly) 256 else 384,
                    solidWhiteBg = false,
                    useAPose = false,
                    headOnly = initialHeadOnly
                )

                rendered.mapCatching { meta ->
                    var sample = 1
                    while (max(origW / sample, origH / sample) > 640) {
                        sample *= 2
                    }
                    val imagePreview = BitmapFactory.decodeFile(
                        srcFile.absolutePath,
                        BitmapFactory.Options().apply {
                            inSampleSize = sample
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: error("Gagal membuka pratinjau gambar kepala")

                    val previewPixels = IntArray(imagePreview.width * imagePreview.height)
                    imagePreview.getPixels(
                        previewPixels,
                        0,
                        imagePreview.width,
                        0,
                        0,
                        imagePreview.width,
                        imagePreview.height
                    )

                    val guidePreview = BitmapFactory.decodeFile(
                        meta.guidePngPath,
                        BitmapFactory.Options().apply {
                            inSampleSize = 2
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: error("Gagal membuka pratinjau panduan kepala")

                    PendingHeadSplit(
                        sourceFilePath = srcFile.absolutePath,
                        sourceWidth = origW,
                        sourceHeight = origH,
                        imagePreviewBitmap = imagePreview,
                        imagePreviewPixels = previewPixels,
                        guidePreviewBitmap = guidePreview,
                        templateMeta = meta,
                        initialZoneGrid = createEmptyHeadZoneGrid(meta.zoneWidth, meta.zoneHeight),
                        autoHideOriginal = autoHideOriginal,
                        headOnly = initialHeadOnly
                    )
                }.onFailure {
                    srcFile.delete()
                    guideFile.delete()
                    zoneFile.delete()
                }
            }

            res.fold(
                onSuccess = { pending ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingHeadSplit = pending
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal menyiapkan pemecahan fokus kepala"
                        )
                    }
                }
            )
        }
    }

    fun switchHeadSplitFrame(headOnly: Boolean) {
        val current = _uiState.value.pendingHeadSplit ?: return
        val handle = sessionHandle
        if (handle == 0L || current.headOnly == headOnly) return

        viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isBusy = true,
                    busyMessage = if (headOnly) {
                        "Beralih ke panduan Fokus Kepala..."
                    } else {
                        "Beralih ke panduan Full Karakter (rambut panjang)..."
                    }
                )
            }
            val res = withContext(Dispatchers.IO) {
                val uid = UUID.randomUUID().toString().take(8)
                val cache = getApplication<Application>().cacheDir
                val guideFile = File(cache, "head_split_guide_$uid.png")
                val zoneFile = File(cache, "head_split_zones_$uid.bin")

                val rendered = CostumeCoreBridge.renderReferenceTemplate(
                    handle = handle,
                    hiddenPartIds = emptyList(),
                    hiddenMeshIds = emptyList(),
                    outGuidePngPath = guideFile.absolutePath,
                    outZoneMapPath = zoneFile.absolutePath,
                    outWidth = 1664,
                    outHeight = if (headOnly) 1664 else 2496,
                    zoneWidth = 256,
                    zoneHeight = if (headOnly) 256 else 384,
                    solidWhiteBg = false,
                    useAPose = false,
                    headOnly = headOnly
                )

                rendered.mapCatching { meta ->
                    val guidePreview = BitmapFactory.decodeFile(
                        meta.guidePngPath,
                        BitmapFactory.Options().apply {
                            inSampleSize = 2
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: error("Gagal membuka pratinjau panduan")

                    File(current.templateMeta.guidePngPath).delete()
                    File(current.templateMeta.zoneMapPath).delete()

                    current.copy(
                        guidePreviewBitmap = guidePreview,
                        templateMeta = meta,
                        initialZoneGrid = createEmptyHeadZoneGrid(meta.zoneWidth, meta.zoneHeight),
                        headOnly = headOnly
                    )
                }.onFailure {
                    guideFile.delete()
                    zoneFile.delete()
                }
            }

            res.fold(
                onSuccess = { updated ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            pendingHeadSplit = updated
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal mengganti panduan kepala"
                        )
                    }
                }
            )
        }
    }

    fun buildDefaultHeadZones(zoneWidth: Int, zoneHeight: Int): ByteArray {
        val pending = _uiState.value.pendingHeadSplit ?: return createEmptyHeadZoneGrid(zoneWidth, zoneHeight)
        return buildDefaultHeadZoneGrid(
            zoneWidth = zoneWidth,
            zoneHeight = zoneHeight,
            meta = pending.templateMeta,
            summary = _uiState.value.modelSummary
        )
    }

    fun cancelHeadSplit() {
        val pending = _uiState.value.pendingHeadSplit
        _uiState.update { it.copy(pendingHeadSplit = null) }
        if (pending != null) {
            viewModelScope.launch(Dispatchers.IO) {
                File(pending.sourceFilePath).delete()
                File(pending.templateMeta.guidePngPath).delete()
                File(pending.templateMeta.zoneMapPath).delete()
            }
        }
    }

    fun confirmHeadSplit(
        alignment: FullCostumeAlignment,
        editedZoneGrid: ByteArray,
        overlapPreset: JointOverlapPreset,
        whiteBgConfig: WhiteBgRemovalConfig = WhiteBgRemovalConfig(),
        autoHideOriginal: Boolean = true
    ) {
        val proj = _uiState.value.activeProject ?: return
        val pending = _uiState.value.pendingHeadSplit ?: return
        val summary = _uiState.value.modelSummary
        _uiState.update {
            it.copy(
                pendingHeadSplit = null,
                isBusy = true,
                busyMessage = if (whiteBgConfig.enabled) {
                    "Membersihkan latar putih & memecah bagian kepala..."
                } else {
                    "Memecah bagian kepala & memasang ke karakter..."
                }
            )
        }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                val srcFile = File(pending.sourceFilePath)
                val itemsDir = repo.itemsDir(proj.id)
                val maxItemSide = (proj.maxAtlasSize.coerceIn(512, 2048) - 16).coerceAtLeast(64)

                try {
                    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeFile(srcFile.absolutePath, bounds)
                    var sample = 1
                    while (max(bounds.outWidth / sample, bounds.outHeight / sample) > 3072) {
                        sample *= 2
                    }
                    val fullBmp = BitmapFactory.decodeFile(
                        srcFile.absolutePath,
                        BitmapFactory.Options().apply {
                            inSampleSize = sample
                            inPreferredConfig = Bitmap.Config.ARGB_8888
                        }
                    ) ?: return@withContext Result.failure<Pair<List<CostumeItem>, List<String>>>(
                        IllegalStateException("Gagal memproses gambar kepala resolusi penuh")
                    )

                    val srcW = fullBmp.width
                    val srcH = fullBmp.height
                    val rawPixels = IntArray(srcW * srcH)
                    fullBmp.getPixels(rawPixels, 0, srcW, 0, 0, srcW, srcH)
                    fullBmp.recycle()

                    val srcPixels = if (whiteBgConfig.enabled) {
                        removeWhiteBackgroundArgb(rawPixels, srcW, srcH, whiteBgConfig)
                    } else {
                        rawPixels
                    }

                    val meta = pending.templateMeta
                    val overlay = computeOverlayNormRect(
                        imageWidth = srcW,
                        imageHeight = srcH,
                        templateWidth = meta.imageWidth,
                        templateHeight = meta.imageHeight,
                        alignment = alignment
                    )

                    val createdItems = mutableListOf<CostumeItem>()
                    val autoHideIds = mutableListOf<String>()
                    for (zone in HeadSplitZone.activeZones) {
                        val slot = zone.headSwapSlot ?: continue
                        val slice = extractHeadZoneSlice(
                            srcPixels = srcPixels,
                            srcWidth = srcW,
                            srcHeight = srcH,
                            zoneGrid = editedZoneGrid,
                            zoneWidth = meta.zoneWidth,
                            zoneHeight = meta.zoneHeight,
                            overlay = overlay,
                            zone = zone,
                            overlapCells = overlapPreset.gridCells
                        ) ?: continue

                        val itemId = UUID.randomUUID().toString().take(8)
                        val rawTmp = File(itemsDir, "head_split_raw_$itemId.png")
                        val finalPng = File(itemsDir, "item_$itemId.png")

                        val sliceBmp = Bitmap.createBitmap(
                            slice.argbPixels,
                            slice.widthPx,
                            slice.heightPx,
                            Bitmap.Config.ARGB_8888
                        )
                        try {
                            rawTmp.outputStream().use { out ->
                                val ok = sliceBmp.compress(Bitmap.CompressFormat.PNG, 100, out)
                                if (!ok) error("Gagal menulis potongan ${zone.label}")
                            }
                        } finally {
                            sliceBmp.recycle()
                        }

                        val normRes = CostumeCoreBridge.normalizePng(
                            rawTmp.absolutePath,
                            finalPng.absolutePath,
                            maxItemSide
                        )
                        rawTmp.delete()

                        val normSize = normRes.getOrNull() ?: continue
                        val item = buildHeadSplitCostumeItem(
                            zone = zone,
                            itemId = itemId,
                            pngPath = finalPng.absolutePath,
                            sliceLeftPx = slice.leftPx,
                            sliceTopPx = slice.topPx,
                            sliceWidthPx = slice.widthPx,
                            sliceHeightPx = slice.heightPx,
                            normalizedWidthPx = normSize.width,
                            normalizedHeightPx = normSize.height,
                            srcWidth = srcW,
                            srcHeight = srcH,
                            overlay = overlay,
                            meta = meta,
                            summary = summary
                        )
                        createdItems.add(item)
                        if (autoHideOriginal) {
                            autoHideIds.addAll(resolveHeadSwapAutoHideMeshIds(slot, summary))
                        }
                    }

                    if (createdItems.isEmpty()) {
                        Result.failure(
                            IllegalStateException("Tidak ada bagian kepala yang terdeteksi. Tandai minimal satu zona (mis. Poni, Samping, Telinga, atau Alis).")
                        )
                    } else {
                        Result.success(createdItems to autoHideIds.distinct())
                    }
                } catch (e: Exception) {
                    Result.failure(e)
                } finally {
                    srcFile.delete()
                    File(pending.templateMeta.guidePngPath).delete()
                    File(pending.templateMeta.zoneMapPath).delete()
                }
            }

            res.fold(
                onSuccess = { (newItems, autoHideIds) ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            selectedItemId = newItems.firstOrNull()?.id ?: it.selectedItemId,
                            isCameraMode = false
                        )
                    }
                    mutateProject { curProj ->
                        val nextHidden = if (autoHideIds.isNotEmpty()) {
                            (curProj.hiddenMeshIds + autoHideIds).distinct()
                        } else {
                            curProj.hiddenMeshIds
                        }
                        curProj.copy(
                            customItems = curProj.customItems + newItems,
                            hiddenMeshIds = nextHidden
                        )
                    }
                },
                onFailure = { err ->
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            busyMessage = null,
                            errorMessage = err.message ?: "Gagal memecah fokus kepala"
                        )
                    }
                }
            )
        }
    }

    fun saveAiProviderSettings(settings: AiProviderSettings) {
        aiProviderStore.save(settings)
        _uiState.update { it.copy(aiProviderSettings = settings) }
    }

    suspend fun testAiProviderConnection(config: AiProviderConfig): Result<String> =
        withContext(Dispatchers.IO) {
            AiCostumeVisionClient.testConnection(config)
        }

    suspend fun runAiZoneDetection(
        pending: PendingFullCostumeSplit,
        alignment: FullCostumeAlignment,
        overrideConfig: AiProviderConfig? = null
    ): Result<Pair<ByteArray, Int>> {
        val config = overrideConfig ?: _uiState.value.aiProviderSettings.activeConfig
        if (!config.isConfigured) {
            return Result.failure(
                IllegalStateException("Pengaturan Provider AI belum lengkap (isi Base URL, API Key, dan Nama Model).")
            )
        }

        val overlay = computeOverlayNormRect(
            imageWidth = pending.sourceWidth,
            imageHeight = pending.sourceHeight,
            templateWidth = pending.templateMeta.imageWidth,
            templateHeight = pending.templateMeta.imageHeight,
            alignment = alignment
        )

        val jpegBase64 = withContext(Dispatchers.Default) {
            buildAiDiagnosticJpegBase64(
                guideBitmap = pending.guidePreviewBitmap,
                costumeBitmap = pending.costumePreviewBitmap,
                overlay = overlay
            )
        }

        val aiRes = withContext(Dispatchers.IO) {
            AiCostumeVisionClient.detectCostumeZones(config, jpegBase64)
        }

        return aiRes.mapCatching { detected ->
            val refined = withContext(Dispatchers.Default) {
                refineAiPolygonsWithCostumeEdges(
                    polygons = detected.polygons,
                    costumePreviewPixels = pending.costumePreviewPixels,
                    previewWidth = pending.costumePreviewBitmap.width,
                    previewHeight = pending.costumePreviewBitmap.height,
                    overlay = overlay,
                    zoneWidth = pending.templateMeta.zoneWidth,
                    zoneHeight = pending.templateMeta.zoneHeight,
                    fallbackZoneGrid = pending.initialZoneGrid
                )
            }
            refined to detected.detectedZonesCount
        }
    }

    override fun onCleared() {
        super.onCleared()
        val h = sessionHandle
        sessionHandle = 0L
        if (h != 0L) CostumeCoreBridge.destroySession(h)
    }
}

internal fun swapSideInId(id: String): String? {
    val patterns: List<Pair<Regex, (MatchResult) -> String>> = listOf(
        Regex("(?i)(_|^)(left)(_|$)") to { m -> "${m.groupValues[1]}${if (m.groupValues[2].first().isUpperCase()) "Right" else "right"}${m.groupValues[3]}" },
        Regex("(?i)(_|^)(right)(_|$)") to { m -> "${m.groupValues[1]}${if (m.groupValues[2].first().isUpperCase()) "Left" else "left"}${m.groupValues[3]}" },
        Regex("(?i)(Arm|Hand|Shoulder|Elbow|Wrist|Sleeve|Leg|Foot|Thigh|Shoe|Sock|Eye|Brow|Ear)(R)(?=$|[^a-z])") to { m -> "${m.groupValues[1]}L" },
        Regex("(?i)(Arm|Hand|Shoulder|Elbow|Wrist|Sleeve|Leg|Foot|Thigh|Shoe|Sock|Eye|Brow|Ear)(L)(?=$|[^a-z])") to { m -> "${m.groupValues[1]}R" },
        Regex("(_)(R)(?=_|$|[0-9])") to { m -> "${m.groupValues[1]}L" },
        Regex("(_)(L)(?=_|$|[0-9])") to { m -> "${m.groupValues[1]}R" }
    )
    for ((regex, replacer) in patterns) {
        if (regex.containsMatchIn(id)) {
            val swapped = regex.replace(id, replacer)
            if (!swapped.equals(id, ignoreCase = true)) {
                return swapped
            }
        }
    }
    return null
}

private fun mirroredItemName(name: String): String {
    val trimmed = name.trim()
    return when {
        trimmed.endsWith("(Kiri)", ignoreCase = true) ->
            trimmed.dropLast(6).trimEnd() + " (Kanan)"
        trimmed.endsWith("(Kanan)", ignoreCase = true) ->
            trimmed.dropLast(7).trimEnd() + " (Kiri)"
        trimmed.endsWith("(Cermin)", ignoreCase = true) ->
            trimmed
        else -> "$trimmed (Cermin)"
    }
}

internal fun mirrorCostumeItem(
    item: CostumeItem,
    summary: ModelSummary?,
    newId: String
): CostumeItem {
    val swappedTarget = when (item.attachTarget) {
        AttachTarget.ARM_R -> AttachTarget.ARM_L
        AttachTarget.ARM_L -> AttachTarget.ARM_R
        AttachTarget.HAND_R -> AttachTarget.HAND_L
        AttachTarget.HAND_L -> AttachTarget.HAND_R
        AttachTarget.LEG_R -> AttachTarget.LEG_L
        AttachTarget.LEG_L -> AttachTarget.LEG_R
        AttachTarget.BROW_R -> AttachTarget.BROW_L
        AttachTarget.BROW_L -> AttachTarget.BROW_R
        else -> item.attachTarget
    }

    var swappedDeformerId = item.targetDeformerId
    if (item.attachTarget == AttachTarget.CUSTOM && !item.targetDeformerId.isNullOrBlank() && summary != null) {
        val deformers = summary.deformers
        val byId = swapSideInId(item.targetDeformerId)?.let { cand ->
            deformers.firstOrNull { it.id.equals(cand, ignoreCase = true) }?.id
        }
        val byParams = if (byId == null) {
            val srcDef = deformers.firstOrNull { it.id == item.targetDeformerId }
            val swappedParams = srcDef?.boundParams
                ?.mapNotNull(::swapSideInId)
                ?.map { it.lowercase() }
                ?.toSet()
                .orEmpty()
            if (swappedParams.isNotEmpty()) {
                deformers.firstOrNull { cand ->
                    cand.id != item.targetDeformerId &&
                        cand.kind == srcDef?.kind &&
                        cand.boundParams.any { it.lowercase() in swappedParams }
                }?.id
            } else {
                null
            }
        } else {
            null
        }
        swappedDeformerId = byId ?: byParams ?: item.targetDeformerId
    }

    val swappedAnchorPart = item.drawOrderAnchor.partId?.let { pid ->
        val cand = swapSideInId(pid)
        if (cand != null && summary != null) {
            summary.parts.firstOrNull { it.id.equals(cand, ignoreCase = true) }?.id
                ?: summary.meshes.firstOrNull { it.id.equals(cand, ignoreCase = true) }?.id
                ?: pid
        } else {
            pid
        }
    }

    val swappedFollowVis = item.followVisibilityId?.let { fid ->
        val cand = swapSideInId(fid)
        if (cand != null && summary != null) {
            summary.meshes.firstOrNull { it.id.equals(cand, ignoreCase = true) }?.id
                ?: summary.parts.firstOrNull { it.id.equals(cand, ignoreCase = true) }?.id
                ?: fid
        } else {
            fid
        }
    }

    val swappedHideMotion = item.hideOnMotionParamIds.map { pid ->
        val cand = swapSideInId(pid)
        if (cand != null && summary != null) {
            summary.parameters.firstOrNull { it.id.equals(cand, ignoreCase = true) }?.id ?: pid
        } else {
            pid
        }
    }

    val t = item.transform
    val mirroredRot = if (t.rotationDeg == 0f) 0f else -t.rotationDeg
    val mirroredX = if (t.centerX == 0f) 0f else -t.centerX
    val mirroredPivotX = (1f - t.pivotX.coerceIn(0f, 1f)).coerceIn(0f, 1f)

    return item.copy(
        id = newId,
        name = mirroredItemName(item.name),
        transform = t.copy(
            centerX = mirroredX,
            rotationDeg = mirroredRot,
            pivotX = mirroredPivotX
        ),
        attachTarget = swappedTarget,
        targetDeformerId = swappedDeformerId,
        drawOrderAnchor = item.drawOrderAnchor.copy(partId = swappedAnchorPart),
        mirrorX = !item.mirrorX,
        followVisibilityId = swappedFollowVis,
        hideOnMotionParamIds = swappedHideMotion
    )
}

internal fun duplicateCostumeItemInPlace(
    item: CostumeItem,
    newId: String
): CostumeItem {
    val cleanBase = item.name.removeSuffix(" (Salinan)").trim().ifEmpty { item.name }
    return item.copy(
        id = newId,
        name = "$cleanBase (Salinan)"
    )
}

internal fun findLowestBodyOrArmPart(parts: List<PartInfo>): PartInfo? {
    val includeTokens = listOf(
        "upperbody", "lowerbody", "body", "skirt", "dress",
        "cloth", "arm", "leg", "foot", "hip", "torso", "waist"
    )
    val excludeTokens = listOf(
        "hair", "head", "face", "eye", "mouth", "brow", "shadow", "effect", "bg"
    )
    return parts
        .filter { part ->
            part.meshCount > 0 && part.minDrawOrder <= part.maxDrawOrder &&
                includeTokens.any { part.id.contains(it, ignoreCase = true) } &&
                excludeTokens.none { part.id.contains(it, ignoreCase = true) }
        }
        .minByOrNull { it.minDrawOrder }
}

internal fun resolveBehindBodyAnchor(
    partIds: List<String>,
    parts: List<PartInfo> = emptyList()
): DrawOrderAnchor {
    val lowestPart = findLowestBodyOrArmPart(parts)
    if (lowestPart != null) {
        return DrawOrderAnchor(
            side = DrawAnchorSide.BEFORE,
            partId = lowestPart.id,
            value = (lowestPart.minDrawOrder - 2f).coerceIn(0f, 1000f)
        )
    }
    val upperBodyId = parts.firstOrNull { it.id.equals("PartUpperBody", ignoreCase = true) }?.id
        ?: parts.firstOrNull { it.id.contains("upperbody", ignoreCase = true) }?.id
        ?: partIds.firstOrNull { it.equals("PartUpperBody", ignoreCase = true) }
        ?: partIds.firstOrNull { it.contains("upperbody", ignoreCase = true) }
    return if (upperBodyId != null) {
        DrawOrderAnchor(DrawAnchorSide.BEFORE, upperBodyId, 320f)
    } else {
        DrawOrderAnchor(DrawAnchorSide.EXACT, null, 320f)
    }
}

internal fun resolveFrontBodyBehindArmsAnchor(
    partIds: List<String>,
    parts: List<PartInfo> = emptyList(),
    meshes: List<ArtMeshInfo> = emptyList()
): DrawOrderAnchor {
    val upperBodyPart = parts.firstOrNull { it.id.equals("PartUpperBody", ignoreCase = true) && it.meshCount > 0 }
        ?: parts.firstOrNull { it.id.contains("upperbody", ignoreCase = true) && it.meshCount > 0 }
    val lowerBodyPart = parts.firstOrNull {
        (it.id.equals("PartLowerBody", ignoreCase = true) || it.id.equals("PartSkirt", ignoreCase = true)) && it.meshCount > 0
    } ?: parts.firstOrNull {
        (it.id.contains("lowerbody", ignoreCase = true) || it.id.contains("skirt", ignoreCase = true)) && it.meshCount > 0
    }
    val armParts = parts.filter { p ->
        p.meshCount > 0 && p.id.lowercase().let { n -> n.contains("arm") || n.contains("hand") }
    }
    val armPartIndices = armParts.map { it.index }.toSet()

    if (upperBodyPart != null) {
        val bodyMax = upperBodyPart.maxDrawOrder
        val combinedBodyMax = maxOf(bodyMax, lowerBodyPart?.maxDrawOrder ?: bodyMax)

        fun findMinArmOrderAbove(threshold: Float): Float? {
            val fromMeshes = if (meshes.isNotEmpty() && armPartIndices.isNotEmpty()) {
                meshes.asSequence()
                    .filter { m -> m.parentPart?.let { it in armPartIndices } == true && m.drawOrder > threshold + 1f }
                    .minOfOrNull { it.drawOrder }
            } else {
                null
            }
            val fromParts = armParts.asSequence()
                .map { it.minDrawOrder }
                .filter { it > threshold + 1f }
                .minOrNull()
            return listOfNotNull(fromMeshes, fromParts).minOrNull()
        }

        val armMinAboveCombined = findMinArmOrderAbove(combinedBodyMax)
        if (armMinAboveCombined != null) {
            val mid = ((combinedBodyMax + armMinAboveCombined) / 2f).roundToInt().toFloat().coerceIn(0f, 1000f)
            return DrawOrderAnchor(DrawAnchorSide.EXACT, null, mid)
        }

        val armMinAboveUpper = findMinArmOrderAbove(bodyMax)
        if (armMinAboveUpper != null) {
            val mid = ((bodyMax + armMinAboveUpper) / 2f).roundToInt().toFloat().coerceIn(0f, 1000f)
            return DrawOrderAnchor(DrawAnchorSide.EXACT, null, mid)
        }

        return DrawOrderAnchor(DrawAnchorSide.AFTER, upperBodyPart.id, (bodyMax + 2f).coerceIn(0f, 1000f))
    }

    val upperBodyId = partIds.firstOrNull { it.equals("PartUpperBody", ignoreCase = true) }
        ?: partIds.firstOrNull { it.contains("upperbody", ignoreCase = true) }
    return if (upperBodyId != null) {
        DrawOrderAnchor(DrawAnchorSide.AFTER, upperBodyId, 435f)
    } else {
        DrawOrderAnchor(DrawAnchorSide.EXACT, null, 445f)
    }
}

internal fun createAccessoryBackLayerPair(
    item: CostumeItem,
    summary: ModelSummary?,
    newBackId: String
): Pair<CostumeItem, CostumeItem> {
    val parts = summary?.parts.orEmpty()
    val meshes = summary?.meshes.orEmpty()
    val partIds = parts.map { it.id }

    val cleanBase = item.name
        .removeSuffix(" (Depan)")
        .removeSuffix(" (Belakang)")
        .removeSuffix(" (Salinan)")
        .trim()
        .ifEmpty { item.name }

    val frontItem = item.copy(
        name = "$cleanBase (Depan)",
        drawOrderAnchor = resolveFrontBodyBehindArmsAnchor(partIds, parts, meshes)
    )
    val backItem = item.copy(
        id = newBackId,
        name = "$cleanBase (Belakang)",
        drawOrderAnchor = resolveBehindBodyAnchor(partIds, parts)
    )
    return frontItem to backItem
}

internal fun resolveTargetPartForItem(
    item: CostumeItem,
    summary: ModelSummary?
): PartInfo? {
    val parts = summary?.parts.orEmpty()
    if (parts.isEmpty()) return null

    if (item.attachTarget == AttachTarget.CUSTOM || item.attachTarget == AttachTarget.ROOT) {
        val anchorId = item.drawOrderAnchor.partId
        if (!anchorId.isNullOrBlank()) {
            parts.find { it.id.equals(anchorId, ignoreCase = true) && it.meshCount > 0 }?.let { return it }
            val meshParentIdx = summary?.meshes?.find { it.id.equals(anchorId, ignoreCase = true) }?.parentPart
            if (meshParentIdx != null) {
                parts.find { it.index == meshParentIdx && it.meshCount > 0 }?.let { return it }
            }
        }
    }

    val preferredTokens = when (item.attachTarget) {
        AttachTarget.HEAD -> listOf("PartHead", "Head", "FrontHair")
        AttachTarget.HEAD_WITH_BODY -> listOf("PartHead", "Head", "PartNeck", "Neck", "UpperBody")
        AttachTarget.BROW_R, AttachTarget.BROW_L -> listOf("PartEyebrow", "Eyebrow", "Brow", "PartHead", "Head")
        AttachTarget.NECK -> listOf("PartNeck", "Neck", "UpperBody")
        AttachTarget.ARM_R, AttachTarget.HAND_R -> listOf("PartArmR", "ArmR", "UpperBody")
        AttachTarget.ARM_L, AttachTarget.HAND_L -> listOf("PartArmL", "ArmL", "UpperBody")
        AttachTarget.LEG_R -> listOf("PartFootR", "PartLegR", "FootR", "LegR", "PartFoot", "PartLeg", "Foot", "Leg", "PartLowerBody", "LowerBody")
        AttachTarget.LEG_L -> listOf("PartFootL", "PartLegL", "FootL", "LegL", "PartFoot", "PartLeg", "Foot", "Leg", "PartLowerBody", "LowerBody")
        AttachTarget.LEG -> listOf("PartFoot", "PartLeg", "Foot", "Leg", "PartLowerBody", "LowerBody")
        else -> listOf("PartUpperBody", "UpperBody", "Body")
    }
    return preferredTokens.firstNotNullOfOrNull { tok ->
        parts.find { it.id.contains(tok, ignoreCase = true) && it.meshCount > 0 }
    } ?: parts.find { it.id.contains("UpperBody", ignoreCase = true) }
        ?: parts.firstOrNull { it.meshCount > 0 }
}

internal fun computeAutoFitTransform(
    part: PartInfo,
    imageWidthPx: Int,
    imageHeightPx: Int,
    pixelsPerUnit: Float,
    currentRotationDeg: Float = 0f
): ItemTransform {
    val safePpu = if (pixelsPerUnit > 0f) pixelsPerUnit else 1f
    val fitScale = if (part.width > 0f && part.height > 0f && imageWidthPx > 0 && imageHeightPx > 0) {
        val baseModelW = imageWidthPx.toFloat() / safePpu
        val baseModelH = imageHeightPx.toFloat() / safePpu
        val scaleW = part.width / baseModelW
        val scaleH = part.height / baseModelH
        minOf(scaleW, scaleH).coerceIn(0.1f, 8f)
    } else {
        1.0f
    }
    return ItemTransform(
        centerX = part.centerX,
        centerY = part.centerY,
        scaleX = fitScale,
        scaleY = fitScale,
        rotationDeg = currentRotationDeg
    )
}

internal fun unlinkDependentRules(
    rules: List<RecolorRule>,
    removedOrDisabledId: String,
    sampledParentHsl: com.ecosystemku.costumestudio.core.DominantHsl? = null
): List<RecolorRule> {
    val parent = rules.find { it.id == removedOrDisabledId }
    return rules.map { rule ->
        if (rule.linkedToRuleId != removedOrDisabledId) {
            rule
        } else {
            when {
                parent != null && parent.mode == RecolorMode.COLORIZE -> rule.copy(
                    linkedToRuleId = null,
                    mode = RecolorMode.COLORIZE,
                    targetHueDeg = parent.targetHueDeg,
                    targetSaturation = parent.targetSaturation
                )
                sampledParentHsl != null -> rule.copy(
                    linkedToRuleId = null,
                    mode = RecolorMode.COLORIZE,
                    targetHueDeg = sampledParentHsl.hueDeg,
                    targetSaturation = sampledParentHsl.saturation
                )
                else -> rule.copy(
                    linkedToRuleId = null,
                    mode = RecolorMode.SHIFT,
                    hueShiftDeg = 0f,
                    saturationScale = 1f
                )
            }
        }
    }
}

internal fun toggleSplitEyesRules(
    rules: List<RecolorRule>,
    suggestions: RecolorSuggestions
): List<RecolorRule> {
    val leftExisting = rules.find { it.presetKind == RecolorPresetKind.EYE_LEFT_SCREEN }
    val rightExisting = rules.find { it.presetKind == RecolorPresetKind.EYE_RIGHT_SCREEN }
    val hasSplit = leftExisting != null || rightExisting != null
    return if (hasSplit) {
        val src = leftExisting ?: rightExisting
        val base = buildPresetRecolorRule(RecolorPresetKind.EYES_BOTH, suggestions)
        val mergedParts = ((leftExisting?.targetPartIds.orEmpty()) + (rightExisting?.targetPartIds.orEmpty())).distinct()
        val mergedMeshes = ((leftExisting?.targetMeshIds.orEmpty()) + (rightExisting?.targetMeshIds.orEmpty())).distinct()
        val mergedExcluded = ((leftExisting?.excludedMeshIds.orEmpty()) + (rightExisting?.excludedMeshIds.orEmpty())).distinct()
        val merged = if (src != null) {
            base.copy(
                enabled = leftExisting?.enabled == true || rightExisting?.enabled == true,
                targetPartIds = mergedParts.ifEmpty { base.targetPartIds },
                targetMeshIds = mergedMeshes.ifEmpty { base.targetMeshIds },
                excludedMeshIds = mergedExcluded,
                sideFilter = null,
                mode = src.mode,
                hueShiftDeg = src.hueShiftDeg,
                targetHueDeg = src.targetHueDeg,
                targetSaturation = src.targetSaturation,
                saturationScale = src.saturationScale,
                lightnessShift = src.lightnessShift,
                minSaturation = src.minSaturation,
                minLightness = src.minLightness,
                maxLightness = src.maxLightness,
                edgeExpandPx = src.edgeExpandPx,
                protectSharedUv = src.protectSharedUv,
                linkedToRuleId = src.linkedToRuleId
            )
        } else {
            base
        }
        val filtered = rules.filterNot {
            it.presetKind == RecolorPresetKind.EYE_LEFT_SCREEN ||
                it.presetKind == RecolorPresetKind.EYE_RIGHT_SCREEN ||
                it.presetKind == RecolorPresetKind.EYES_BOTH
        }
        filtered + merged
    } else {
        val src = rules.find { it.presetKind == RecolorPresetKind.EYES_BOTH }
        val leftBase = buildPresetRecolorRule(RecolorPresetKind.EYE_LEFT_SCREEN, suggestions)
        val rightBase = buildPresetRecolorRule(RecolorPresetKind.EYE_RIGHT_SCREEN, suggestions)
        fun inherit(base: RecolorRule, side: com.ecosystemku.costumestudio.model.ScreenSide): RecolorRule {
            if (src == null) return base
            val useSrcTargets = base.targetPartIds.isEmpty() && base.targetMeshIds.isEmpty() &&
                (src.targetPartIds.isNotEmpty() || src.targetMeshIds.isNotEmpty())
            return base.copy(
                enabled = src.enabled,
                targetPartIds = if (useSrcTargets) src.targetPartIds else base.targetPartIds,
                targetMeshIds = if (useSrcTargets) src.targetMeshIds else base.targetMeshIds,
                excludedMeshIds = src.excludedMeshIds,
                sideFilter = if (useSrcTargets) side else base.sideFilter,
                mode = src.mode,
                hueShiftDeg = src.hueShiftDeg,
                targetHueDeg = src.targetHueDeg,
                targetSaturation = src.targetSaturation,
                saturationScale = src.saturationScale,
                lightnessShift = src.lightnessShift,
                minSaturation = src.minSaturation,
                minLightness = src.minLightness,
                maxLightness = src.maxLightness,
                edgeExpandPx = src.edgeExpandPx,
                protectSharedUv = src.protectSharedUv,
                linkedToRuleId = src.linkedToRuleId
            )
        }
        val filtered = rules.filterNot { it.presetKind == RecolorPresetKind.EYES_BOTH }
        filtered +
            inherit(leftBase, com.ecosystemku.costumestudio.model.ScreenSide.LEFT_SCREEN) +
            inherit(rightBase, com.ecosystemku.costumestudio.model.ScreenSide.RIGHT_SCREEN)
    }
}

internal fun buildPresetRecolorRule(
    kind: RecolorPresetKind,
    suggestions: RecolorSuggestions,
    idOverride: String? = null,
    labelOverride: String? = null
): RecolorRule {
    val defaultId: String
    val defaultLabel: String
    val mode: RecolorMode
    val minSat: Float
    val minLight: Float
    val maxLight: Float
    val suggestion = when (kind) {
        RecolorPresetKind.HAIR -> {
            defaultId = "hair"
            defaultLabel = "Rambut"
            mode = RecolorMode.SHIFT
            minSat = 0.05f
            minLight = 0.08f
            maxLight = 0.94f
            suggestions.hair
        }
        RecolorPresetKind.EYES_BOTH -> {
            defaultId = "eyes_both"
            defaultLabel = "Mata"
            mode = RecolorMode.SHIFT
            minSat = 0.14f
            minLight = 0.06f
            maxLight = 0.92f
            suggestions.eyesBoth
        }
        RecolorPresetKind.EYE_LEFT_SCREEN -> {
            defaultId = "eye_left_screen"
            defaultLabel = "Mata Kiri Layar"
            mode = RecolorMode.SHIFT
            minSat = 0.14f
            minLight = 0.06f
            maxLight = 0.92f
            suggestions.eyeLeftScreen
        }
        RecolorPresetKind.EYE_RIGHT_SCREEN -> {
            defaultId = "eye_right_screen"
            defaultLabel = "Mata Kanan Layar"
            mode = RecolorMode.SHIFT
            minSat = 0.14f
            minLight = 0.06f
            maxLight = 0.92f
            suggestions.eyeRightScreen
        }
        RecolorPresetKind.BROWS -> {
            defaultId = "brows"
            defaultLabel = "Alis"
            mode = RecolorMode.SHIFT
            minSat = 0.0f
            minLight = 0.0f
            maxLight = 0.95f
            suggestions.brows
        }
        RecolorPresetKind.SKIN -> {
            defaultId = "skin"
            defaultLabel = "Kulit"
            mode = RecolorMode.SHIFT
            minSat = 0.04f
            minLight = 0.12f
            maxLight = 0.97f
            suggestions.skin
        }
        RecolorPresetKind.CUSTOM -> {
            defaultId = "custom"
            defaultLabel = "Kustom"
            mode = RecolorMode.SHIFT
            minSat = 0.0f
            minLight = 0.0f
            maxLight = 1.0f
            null
        }
    }
    return RecolorRule(
        id = idOverride ?: defaultId,
        label = labelOverride ?: defaultLabel,
        presetKind = kind,
        enabled = true,
        targetPartIds = suggestion?.partIds.orEmpty(),
        targetMeshIds = suggestion?.meshIds.orEmpty(),
        excludedMeshIds = emptyList(),
        sideFilter = suggestion?.sideFilter,
        mode = mode,
        minSaturation = minSat,
        minLightness = minLight,
        maxLightness = maxLight,
        edgeExpandPx = 1,
        protectSharedUv = true
    )
}

internal fun resolveHeadSwapAutoHideMeshIds(
    slot: HeadSwapSlot,
    summary: ModelSummary?
): List<String> {
    val caps = summary?.headShapeCapabilities ?: return emptyList()
    if (slot == HeadSwapSlot.EAR_LEFT_SCREEN) return caps.earRMeshIds
    if (slot == HeadSwapSlot.EAR_RIGHT_SCREEN) return caps.earLMeshIds
    if (slot == HeadSwapSlot.BROW_LEFT_SCREEN) return caps.browRMeshIds
    if (slot == HeadSwapSlot.BROW_RIGHT_SCREEN) return caps.browLMeshIds

    val tokens = when (slot) {
        HeadSwapSlot.HAIR_BACK -> listOf("back", "belakang")
        HeadSwapSlot.HAIR_SIDE -> listOf("side", "samping")
        HeadSwapSlot.HAIR_BANGS -> listOf("front", "bang", "poni", "ahoge")
        else -> return emptyList()
    }
    val partsByIndex = summary.parts.associateBy { it.index }
    val meshesById = summary.meshes.associateBy { it.id }

    fun matchesHairSlot(meshId: String): Boolean {
        val lowMesh = meshId.lowercase()
        if (tokens.any { lowMesh.contains(it) }) return true
        var cur = meshesById[meshId]?.parentPart
        var hops = 0
        while (cur != null && hops < 32) {
            val part = partsByIndex[cur] ?: break
            val lowPart = part.id.lowercase()
            if (tokens.any { lowPart.contains(it) }) return true
            cur = part.parentPart
            hops += 1
        }
        return false
    }

    return caps.hairMeshIds.filter(::matchesHairSlot)
}

internal fun buildHeadSwapCostumeItem(
    slot: HeadSwapSlot,
    itemId: String,
    pngPath: String,
    imageWidthPx: Int,
    imageHeightPx: Int,
    summary: ModelSummary?
): CostumeItem {
    val parts = summary?.parts.orEmpty()
    val ppu = summary?.canvas?.pixelsPerUnit?.takeIf { it > 0f } ?: 1f

    fun findPart(tokens: List<String>): PartInfo? =
        tokens.firstNotNullOfOrNull { tok ->
            parts.firstOrNull { it.id.contains(tok, ignoreCase = true) && it.meshCount > 0 }
        } ?: tokens.firstNotNullOfOrNull { tok ->
            parts.firstOrNull { it.id.contains(tok, ignoreCase = true) }
        }

    val headPart = findPart(listOf("PartHead", "Head", "PartFace", "Face"))
        ?: parts.firstOrNull { it.meshCount > 0 }
    val browPart = findPart(listOf("PartEyebrow", "Eyebrow", "Brow", "Mayu")) ?: headPart
    val frontHairPart = findPart(listOf("PartFrontHair", "FrontHair"))
    val sideHairPart = findPart(listOf("PartSideHair", "SideHair"))
    val backHairPart = findPart(listOf("PartBackHair", "BackHair"))
    val facePart = findPart(listOf("PartFace", "Face")) ?: headPart

    val anchor: DrawOrderAnchor
    val attachTarget: AttachTarget
    val sway: PhysicsSwayPreset
    val fitPart: PartInfo?
    val pivotX: Float
    val pivotY: Float
    val offsetXFraction: Float
    val scaleFactor: Float

    when (slot) {
        HeadSwapSlot.HAIR_BACK -> {
            val refId = backHairPart?.id ?: headPart?.id ?: findPart(listOf("PartUpperBody", "UpperBody"))?.id
            anchor = if (refId != null) {
                DrawOrderAnchor(DrawAnchorSide.BEFORE, refId, 180f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 180f)
            }
            attachTarget = AttachTarget.HEAD_WITH_BODY
            sway = PhysicsSwayPreset.LIGHT
            fitPart = backHairPart ?: headPart
            pivotX = 0.5f
            pivotY = 0.25f
            offsetXFraction = 0f
            scaleFactor = 1.0f
        }
        HeadSwapSlot.HAIR_SIDE -> {
            val refId = sideHairPart?.id ?: facePart?.id ?: headPart?.id
            anchor = if (refId != null) {
                DrawOrderAnchor(DrawAnchorSide.AFTER, refId, 620f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 620f)
            }
            attachTarget = AttachTarget.HEAD_WITH_BODY
            sway = PhysicsSwayPreset.LIGHT
            fitPart = sideHairPart ?: headPart
            pivotX = 0.5f
            pivotY = 0.25f
            offsetXFraction = 0f
            scaleFactor = 1.0f
        }
        HeadSwapSlot.HAIR_BANGS -> {
            val refId = frontHairPart?.id ?: facePart?.id ?: headPart?.id
            anchor = if (refId != null) {
                DrawOrderAnchor(DrawAnchorSide.AFTER, refId, 660f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 660f)
            }
            attachTarget = AttachTarget.HEAD
            sway = PhysicsSwayPreset.LIGHT
            fitPart = frontHairPart ?: headPart
            pivotX = 0.5f
            pivotY = 0.25f
            offsetXFraction = 0f
            scaleFactor = 1.0f
        }
        HeadSwapSlot.EAR_LEFT_SCREEN -> {
            anchor = when {
                frontHairPart != null -> DrawOrderAnchor(DrawAnchorSide.BEFORE, frontHairPart.id, 540f)
                headPart != null -> DrawOrderAnchor(DrawAnchorSide.AFTER, headPart.id, 540f)
                else -> DrawOrderAnchor(DrawAnchorSide.EXACT, null, 540f)
            }
            attachTarget = AttachTarget.HEAD
            sway = PhysicsSwayPreset.NONE
            fitPart = headPart
            pivotX = 0.9f
            pivotY = 0.7f
            offsetXFraction = -0.42f
            scaleFactor = 0.42f
        }
        HeadSwapSlot.EAR_RIGHT_SCREEN -> {
            anchor = when {
                frontHairPart != null -> DrawOrderAnchor(DrawAnchorSide.BEFORE, frontHairPart.id, 540f)
                headPart != null -> DrawOrderAnchor(DrawAnchorSide.AFTER, headPart.id, 540f)
                else -> DrawOrderAnchor(DrawAnchorSide.EXACT, null, 540f)
            }
            attachTarget = AttachTarget.HEAD
            sway = PhysicsSwayPreset.NONE
            fitPart = headPart
            pivotX = 0.1f
            pivotY = 0.7f
            offsetXFraction = 0.42f
            scaleFactor = 0.42f
        }
        HeadSwapSlot.BROW_LEFT_SCREEN -> {
            val refId = browPart?.id ?: facePart?.id ?: headPart?.id
            anchor = if (refId != null) {
                DrawOrderAnchor(DrawAnchorSide.AFTER, refId, 590f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 590f)
            }
            attachTarget = AttachTarget.BROW_R
            sway = PhysicsSwayPreset.NONE
            fitPart = browPart ?: headPart
            pivotX = 0.5f
            pivotY = 0.5f
            offsetXFraction = -0.24f
            scaleFactor = 0.35f
        }
        HeadSwapSlot.BROW_RIGHT_SCREEN -> {
            val refId = browPart?.id ?: facePart?.id ?: headPart?.id
            anchor = if (refId != null) {
                DrawOrderAnchor(DrawAnchorSide.AFTER, refId, 590f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 590f)
            }
            attachTarget = AttachTarget.BROW_L
            sway = PhysicsSwayPreset.NONE
            fitPart = browPart ?: headPart
            pivotX = 0.5f
            pivotY = 0.5f
            offsetXFraction = 0.24f
            scaleFactor = 0.35f
        }
    }

    val transform = if (fitPart != null && fitPart.width > 0f && fitPart.height > 0f) {
        val fitted = computeAutoFitTransform(
            part = fitPart,
            imageWidthPx = imageWidthPx,
            imageHeightPx = imageHeightPx,
            pixelsPerUnit = ppu
        )
        fitted.copy(
            centerX = fitPart.centerX + fitPart.width * offsetXFraction,
            scaleX = (fitted.scaleX * scaleFactor).coerceIn(0.08f, 8f),
            scaleY = (fitted.scaleY * scaleFactor).coerceIn(0.08f, 8f),
            pivotX = pivotX,
            pivotY = pivotY
        )
    } else {
        ItemTransform(
            centerX = (fitPart?.centerX ?: 0f),
            centerY = (fitPart?.centerY ?: 0f),
            scaleX = 1f,
            scaleY = 1f,
            pivotX = pivotX,
            pivotY = pivotY
        )
    }

    return CostumeItem(
        id = itemId,
        name = slot.displayLabel,
        sourcePngPath = pngPath,
        transform = transform,
        attachTarget = attachTarget,
        meshPreset = MeshPreset.STANDARD,
        drawOrderAnchor = anchor,
        physicsSway = sway
    )
}



