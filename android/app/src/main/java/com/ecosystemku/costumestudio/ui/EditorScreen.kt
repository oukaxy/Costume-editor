package com.ecosystemku.costumestudio.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowLeft
import androidx.compose.material.icons.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.OpenWith
import androidx.compose.material.icons.filled.PanTool
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.ZoomIn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ecosystemku.costumestudio.gl.Live2DPreviewRenderer
import com.ecosystemku.costumestudio.gl.Live2DPreviewView
import com.ecosystemku.costumestudio.ui.tabs.ColorTab
import com.ecosystemku.costumestudio.ui.tabs.ItemTab
import com.ecosystemku.costumestudio.ui.tabs.MotionTestTab
import com.ecosystemku.costumestudio.ui.tabs.PartTab

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EditorScreen(
    state: EditorUiState,
    renderer: Live2DPreviewRenderer,
    viewModel: EditorViewModel
) {
    val project = state.activeProject ?: return
    val summary = state.modelSummary
    var selectedTab by remember { mutableIntStateOf(0) }
    var showExportSheet by remember { mutableStateOf(false) }
    var showHeadShapeSheet by rememberSaveable { mutableStateOf(false) }
    var pendingHeadSwapSlotName by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingHeadSwapAutoHide by rememberSaveable { mutableStateOf(true) }
    val headSwapPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent()
    ) { uri: Uri? ->
        val slot = pendingHeadSwapSlotName?.let { name ->
            runCatching { HeadSwapSlot.valueOf(name) }.getOrNull()
        }
        val autoHide = pendingHeadSwapAutoHide
        pendingHeadSwapSlotName = null
        if (uri != null && slot != null) {
            showHeadShapeSheet = false
            viewModel.openPngCropper(
                uri = uri,
                headSwapSlot = slot,
                headSwapAutoHide = autoHide
            )
        }
    }
    var pendingHeadSplitAutoHide by rememberSaveable { mutableStateOf(true) }
    val headSplitPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent()
    ) { uri: Uri? ->
        val autoHide = pendingHeadSplitAutoHide
        if (uri != null) {
            showHeadShapeSheet = false
            viewModel.openHeadSplitter(uri = uri, autoHideOriginal = autoHide)
        }
    }

    val selectedItem = project.customItems.find { it.id == state.selectedItemId }

    Scaffold(
        topBar = {
            TopAppBar(
                navigationIcon = {
                    IconButton(onClick = viewModel::closeEditor) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Kembali")
                    }
                },
                title = {
                    Text(
                        project.name,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.titleMedium
                    )
                },
                actions = {
                    IconButton(onClick = viewModel::undo, enabled = state.canUndo) {
                        Icon(Icons.AutoMirrored.Filled.Undo, contentDescription = "Urungkan")
                    }
                    IconButton(onClick = viewModel::redo, enabled = state.canRedo) {
                        Icon(Icons.AutoMirrored.Filled.Redo, contentDescription = "Ulangi")
                    }
                    IconButton(onClick = viewModel::togglePreviewPlay) {
                        Icon(
                            if (state.isPreviewPlaying) Icons.Default.Stop else Icons.Default.PlayArrow,
                            contentDescription = if (state.isPreviewPlaying) "Hentikan Gerakan" else "Gerakkan Karakter",
                            tint = if (state.isPreviewPlaying) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurface
                            }
                        )
                    }
                    IconButton(onClick = { showExportSheet = true }) {
                        Icon(Icons.Default.Download, contentDescription = "Simpan Hasil (ZIP)")
                    }
                }
            )
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
        ) {
            // Viewport Kanvas (62% tinggi layar)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(0.62f)
            ) {
                Live2DPreviewView(
                    renderer = renderer,
                    camera = state.camera,
                    selectedItem = selectedItem,
                    showGizmo = state.showGizmo,
                    isCameraMode = state.isCameraMode,
                    pixelsPerUnit = summary?.canvas?.pixelsPerUnit ?: 1f,
                    onCameraChange = viewModel::setCamera,
                    onTransformSelectedItem = viewModel::transformSelectedItem,
                    onTransformGestureStart = viewModel::beginItemTransformGesture,
                    onTransformGestureEnd = viewModel::endItemTransformGesture,
                    modifier = Modifier.fillMaxSize()
                )

                // Quick mode toggle badge (Item Move <-> Zoom/Pan Screen without losing selection)
                if (selectedItem != null) {
                    val isLocked = selectedItem.locked
                    val modeBg = when {
                        isLocked -> Color(0xFF5D4037).copy(alpha = 0.88f)
                        state.isCameraMode -> MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.92f)
                        else -> Color.Black.copy(alpha = 0.68f)
                    }
                    val modeFg = when {
                        isLocked -> Color(0xFFFFE0B2)
                        state.isCameraMode -> MaterialTheme.colorScheme.onPrimaryContainer
                        else -> Color.White
                    }
                    Surface(
                        onClick = { if (!isLocked) viewModel.toggleCameraMode() },
                        color = modeBg,
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier
                            .align(Alignment.TopStart)
                            .padding(10.dp)
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
                        ) {
                            Icon(
                                imageVector = if (state.isCameraMode || isLocked) Icons.Default.ZoomIn else Icons.Default.OpenWith,
                                contentDescription = null,
                                tint = modeFg,
                                modifier = Modifier.size(16.dp)
                            )
                            Spacer(Modifier.width(6.dp))
                            Text(
                                text = when {
                                    isLocked -> "Terkunci: ${selectedItem.name} • Geser = Zoom Layar"
                                    state.isCameraMode -> "Zoom Layar • Ketuk: Geser ${selectedItem.name}"
                                    else -> "Geser: ${selectedItem.name} • Ketuk: Zoom Layar"
                                },
                                color = modeFg,
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }

                // Bottom-left 4-direction fine nudge pad when editing an unlocked item
                if (selectedItem != null && !selectedItem.locked && !state.isCameraMode) {
                    Surface(
                        color = Color.Black.copy(alpha = 0.56f),
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier
                            .align(Alignment.BottomStart)
                            .padding(10.dp)
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier.padding(4.dp)
                        ) {
                            IconButton(
                                onClick = { viewModel.nudgeSelectedItem(0f, 1f) },
                                modifier = Modifier.size(34.dp)
                            ) {
                                Icon(
                                    Icons.Default.KeyboardArrowUp,
                                    contentDescription = "Geser Atas Halus",
                                    tint = Color.White
                                )
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(24.dp)
                            ) {
                                IconButton(
                                    onClick = { viewModel.nudgeSelectedItem(-1f, 0f) },
                                    modifier = Modifier.size(34.dp)
                                ) {
                                    Icon(
                                        Icons.Default.KeyboardArrowLeft,
                                        contentDescription = "Geser Kiri Halus",
                                        tint = Color.White
                                    )
                                }
                                IconButton(
                                    onClick = { viewModel.nudgeSelectedItem(1f, 0f) },
                                    modifier = Modifier.size(34.dp)
                                ) {
                                    Icon(
                                        Icons.Default.KeyboardArrowRight,
                                        contentDescription = "Geser Kanan Halus",
                                        tint = Color.White
                                    )
                                }
                            }
                            IconButton(
                                onClick = { viewModel.nudgeSelectedItem(0f, -1f) },
                                modifier = Modifier.size(34.dp)
                            ) {
                                Icon(
                                    Icons.Default.KeyboardArrowDown,
                                    contentDescription = "Geser Bawah Halus",
                                    tint = Color.White
                                )
                            }
                        }
                    }
                }

                // Floating canvas controls
                Column(
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(10.dp)
                ) {
                    if (selectedItem != null) {
                        FilledTonalIconButton(onClick = viewModel::toggleCameraMode) {
                            Icon(
                                if (state.isCameraMode) Icons.Default.PanTool else Icons.Default.ZoomIn,
                                contentDescription = if (state.isCameraMode) {
                                    "Kembali ke Geser Item"
                                } else {
                                    "Ganti ke Zoom/Geser Layar"
                                }
                            )
                        }
                    }
                    FilledTonalIconButton(onClick = viewModel::toggleGizmo) {
                        Icon(Icons.Default.OpenWith, contentDescription = "Tampilkan/Sembunyikan Kotak Pengatur")
                    }
                    FilledTonalIconButton(onClick = viewModel::resetCamera) {
                        Icon(Icons.Default.Refresh, contentDescription = "Kembalikan Posisi Layar")
                    }
                    if (selectedItem != null && !selectedItem.locked) {
                        FilledTonalIconButton(onClick = viewModel::snapSelectedToCenter) {
                            Icon(Icons.Default.CenterFocusStrong, contentDescription = "Taruh di Tengah Bagian Target")
                        }
                    }
                }
            }

            // Bottom Control Panel (38% tinggi layar)
            Surface(
                tonalElevation = 3.dp,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(0.38f)
            ) {
                Column(modifier = Modifier.fillMaxSize()) {
                    TabRow(selectedTabIndex = selectedTab) {
                        Tab(
                            selected = selectedTab == 0,
                            onClick = { selectedTab = 0 },
                            text = { Text("Item (${project.customItems.size})", maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                        )
                        Tab(
                            selected = selectedTab == 1,
                            onClick = { selectedTab = 1 },
                            text = { Text("Warna", maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                        )
                        Tab(
                            selected = selectedTab == 2,
                            onClick = { selectedTab = 2 },
                            text = { Text("Bagian", maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                        )
                        Tab(
                            selected = selectedTab == 3,
                            onClick = { selectedTab = 3 },
                            text = { Text("Gerak", maxLines = 1, softWrap = false, overflow = TextOverflow.Ellipsis) }
                        )
                    }

                    when (selectedTab) {
                        0 -> ItemTab(
                            project = project,
                            summary = summary,
                            selectedItemId = state.selectedItemId,
                            copiedPlacement = state.copiedPlacement,
                            onSelectItem = viewModel::selectItem,
                            onImportPng = { uri -> viewModel.openPngCropper(uri) },
                            onDuplicateWithNewPng = { uri, itemId ->
                                viewModel.openPngCropper(uri, templateItemId = itemId, replaceExisting = false)
                            },
                            onReplaceWithNewPng = { uri, itemId ->
                                viewModel.openPngCropper(uri, templateItemId = itemId, replaceExisting = true)
                            },
                            onImportPsd = viewModel::openPsdPicker,
                            onOpenReferenceGuide = { viewModel.openReferenceGuide() },
                            onImportFullCostume = viewModel::openFullCostumeSplitter,
                            onUpdateItem = viewModel::updateItem,
                            onMoveOrder = viewModel::moveItemOrder,
                            onDuplicateInPlace = viewModel::duplicateItemInPlace,
                            onPairBackLayer = viewModel::pairAccessoryBackLayer,
                            onDuplicateMirror = viewModel::duplicateAndMirrorItem,
                            onCopyPlacement = viewModel::copyItemPlacement,
                            onPastePlacement = viewModel::pasteItemPlacement,
                            onFitToPart = viewModel::fitItemToTargetPart,
                            onRemoveItem = viewModel::removeItem,
                            onResetTransform = viewModel::resetSelectedTransform,
                            onSetScaleLive = viewModel::setItemScaleLive,
                            onScaleGestureEnd = viewModel::endItemTransformGesture,
                            onToggleLock = viewModel::toggleItemLocked,
                            onSetOpacityLive = viewModel::setItemOpacityLive,
                            onSetPivot = viewModel::setItemPivotPreservingPosition
                        )
                        1 -> ColorTab(
                            project = project,
                            summary = summary,
                            onUpsertPreset = viewModel::upsertRecolorPreset,
                            onAddCustomRule = viewModel::addCustomRecolorRule,
                            onToggleEnabled = viewModel::toggleRecolorRuleEnabled,
                            onResetRule = viewModel::resetRecolorRule,
                            onRemoveRule = viewModel::removeRecolorRule,
                            onUpdateRuleLive = viewModel::updateRecolorRuleLive,
                            onCommitGesture = viewModel::commitRecolorGesture,
                            onUpdateRuleImmediate = viewModel::updateRecolorRuleImmediate,
                            onToggleSplitEyes = viewModel::toggleSplitEyesHeterochromia,
                            onToggleBrowsFollowHair = viewModel::toggleBrowsFollowHair,
                            onOpenHeadShape = { showHeadShapeSheet = true }
                        )
                        2 -> PartTab(
                            parts = summary?.parts.orEmpty(),
                            meshes = summary?.meshes.orEmpty(),
                            hiddenPartIds = project.hiddenPartIds,
                            hiddenMeshIds = project.hiddenMeshIds,
                            onTogglePart = viewModel::togglePartHidden,
                            onToggleMesh = viewModel::toggleMeshHidden,
                            onQuickHideClothes = viewModel::toggleQuickHideOldClothes
                        )
                        3 -> MotionTestTab(
                            parameters = summary?.parameters.orEmpty(),
                            paramValues = state.paramValues,
                            motions = state.availableMotions,
                            activeMotionId = state.activeMotionId,
                            isPreviewPlaying = state.isPreviewPlaying,
                            onToggleMotion = viewModel::playMotionClip,
                            onParamChange = viewModel::setParamValue,
                            onResetPose = viewModel::resetPoseNeutral,
                            onValidateWebView = viewModel::runCubismWebValidator
                        )
                    }
                }
            }
        }
    }

    if (state.pendingPngCrop != null) {
        PngCropDialog(
            pending = state.pendingPngCrop,
            onConfirm = viewModel::confirmPngCrop,
            onDismiss = viewModel::cancelPngCrop
        )
    }

    if (state.pendingReferenceGuide != null) {
        ReferenceGuideDialog(
            projectName = project.name,
            guide = state.pendingReferenceGuide,
            onUpdateOptions = { applyHidden, solidWhite, useAPose, headOnly ->
                viewModel.openReferenceGuide(
                    applyHiddenParts = applyHidden,
                    solidWhiteBg = solidWhite,
                    useAPose = useAPose,
                    headOnly = headOnly
                )
            },
            onSaveToUri = viewModel::saveReferenceGuideToUri,
            onDismiss = viewModel::dismissReferenceGuide
        )
    }

    if (state.pendingFullCostumeSplit != null) {
        FullCostumeSplitterDialog(
            pending = state.pendingFullCostumeSplit,
            aiSettings = state.aiProviderSettings,
            onTogglePose = viewModel::switchFullCostumeSplitPose,
            onSaveAiSettings = viewModel::saveAiProviderSettings,
            onTestAiConnection = viewModel::testAiProviderConnection,
            onRunAiDetection = viewModel::runAiZoneDetection,
            onConfirm = viewModel::confirmFullCostumeSplit,
            onDismiss = viewModel::cancelFullCostumeSplit
        )
    }

    if (state.pendingHeadSplit != null) {
        HeadSplitterDialog(
            pending = state.pendingHeadSplit,
            onToggleGuideMode = viewModel::switchHeadSplitFrame,
            onBuildDefaultZones = viewModel::buildDefaultHeadZones,
            onConfirm = viewModel::confirmHeadSplit,
            onDismiss = viewModel::cancelHeadSplit
        )
    }

    if (state.psdLayers.isNotEmpty()) {
        PsdLayerPickerDialog(
            layers = state.psdLayers,
            onConfirm = viewModel::confirmPsdLayers,
            onDismiss = viewModel::cancelPsdPicker
        )
    }

    if (showHeadShapeSheet) {
        HeadSwapSheet(
            project = project,
            summary = summary,
            onUpdateHeadShapeLive = viewModel::updateHeadShapeLive,
            onCommitHeadShapeGesture = viewModel::commitHeadShapeGesture,
            onUpdateHeadShapeImmediate = viewModel::updateHeadShapeImmediate,
            onResetHeadShape = viewModel::resetHeadShape,
            onRestoreOriginalHeadMeshes = viewModel::restoreOriginalHeadMeshes,
            onToggleHideOriginalHair = viewModel::toggleHideOriginalHair,
            onOpenHeadGuide = {
                showHeadShapeSheet = false
                viewModel.openReferenceGuide(headOnly = true)
            },
            onRequestPickHeadSplitter = { autoHide ->
                pendingHeadSplitAutoHide = autoHide
                headSplitPicker.launch("image/*")
            },
            onRequestPickHeadSwapPng = { slot, autoHide ->
                pendingHeadSwapSlotName = slot.name
                pendingHeadSwapAutoHide = autoHide
                headSwapPicker.launch("image/*")
            },
            onDismiss = { showHeadShapeSheet = false }
        )
    }

    if (showExportSheet) {
        ExportSheet(
            projectName = project.name,
            initialAtlasSize = project.maxAtlasSize,
            exportReport = state.exportReport,
            onExport = { uri, atlasSize -> viewModel.exportToSafUri(uri, atlasSize) },
            onDismiss = {
                viewModel.dismissExportReport()
                showExportSheet = false
            }
        )
    }

    if (state.validatorModelDir != null) {
        WebViewValidatorDialog(
            modelDirPath = state.validatorModelDir,
            onDismiss = viewModel::dismissValidator
        )
    }

    if (state.isBusy) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.55f)),
            contentAlignment = Alignment.Center
        ) {
            Surface(shape = RoundedCornerShape(16.dp), tonalElevation = 6.dp) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.padding(20.dp)
                ) {
                    CircularProgressIndicator()
                    Spacer(Modifier.width(16.dp))
                    Text(state.busyMessage ?: "Memproses...")
                }
            }
        }
    }

    if (state.errorMessage != null) {
        AlertDialog(
            onDismissRequest = viewModel::dismissError,
            title = { Text("Terjadi Kesalahan") },
            text = { Text(state.errorMessage) },
            confirmButton = {
                TextButton(onClick = viewModel::dismissError) { Text("OK") }
            }
        )
    }
}
