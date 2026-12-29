package com.ecosystemku.costumestudio.ui.tabs

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddPhotoAlternate
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ContentCut
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Flip
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material.icons.filled.PersonOutline
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.RotateLeft
import androidx.compose.material.icons.filled.RotateRight
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material.icons.filled.ZoomIn
import androidx.compose.material.icons.filled.ZoomOut
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import com.ecosystemku.costumestudio.model.ArtMeshInfo
import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.DeformerInfo
import com.ecosystemku.costumestudio.model.DrawAnchorSide
import com.ecosystemku.costumestudio.model.DrawOrderAnchor
import com.ecosystemku.costumestudio.model.ItemBlendMode
import com.ecosystemku.costumestudio.model.MeshPreset
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.ParamInfo
import com.ecosystemku.costumestudio.model.PartInfo
import com.ecosystemku.costumestudio.ui.CopiedPlacement
import com.ecosystemku.costumestudio.ui.friendlyDeformerKind
import com.ecosystemku.costumestudio.ui.friendlyDeformerName
import com.ecosystemku.costumestudio.ui.friendlyMeshName
import com.ecosystemku.costumestudio.ui.friendlyParamName
import com.ecosystemku.costumestudio.ui.friendlyPartName
import com.ecosystemku.costumestudio.ui.resolveBehindBodyAnchor

internal data class LayerPreset(
    val id: String,
    val label: String,
    val anchor: DrawOrderAnchor
)

internal fun buildLayerPresets(
    partIds: List<String>,
    parts: List<PartInfo> = emptyList(),
    meshes: List<ArtMeshInfo> = emptyList()
): List<LayerPreset> {
    val backHair = partIds.firstOrNull { it.equals("PartBackHair", ignoreCase = true) }
    val headPart = partIds.firstOrNull { it.equals("PartHead", ignoreCase = true) }
    val frontHair = partIds.firstOrNull { it.equals("PartFrontHair", ignoreCase = true) }
    val upperBody = partIds.firstOrNull { it.equals("PartUpperBody", ignoreCase = true) }
    val footOrLeg = partIds.firstOrNull { it.equals("PartFoot", ignoreCase = true) }
        ?: partIds.firstOrNull { it.equals("PartLeg", ignoreCase = true) }
        ?: partIds.firstOrNull { it.contains("foot", ignoreCase = true) || it.contains("leg", ignoreCase = true) }
    val lowerOrSkirt = partIds.firstOrNull { it.equals("PartLowerBody", ignoreCase = true) }
        ?: partIds.firstOrNull { it.equals("PartSkirt", ignoreCase = true) }
        ?: partIds.firstOrNull { it.contains("lowerbody", ignoreCase = true) || it.contains("skirt", ignoreCase = true) }

    return listOf(
        LayerPreset(
            id = "behind_all",
            label = "Blkg Kepala",
            anchor = if (backHair != null) {
                DrawOrderAnchor(DrawAnchorSide.BEFORE, backHair, 100f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 100f)
            }
        ),
        LayerPreset(
            id = "behind_face",
            label = "Blkg Wajah",
            anchor = if (headPart != null) {
                DrawOrderAnchor(DrawAnchorSide.BEFORE, headPart, 350f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 350f)
            }
        ),
        LayerPreset(
            id = "behind_hair",
            label = "Blkg Poni",
            anchor = if (frontHair != null) {
                DrawOrderAnchor(DrawAnchorSide.BEFORE, frontHair, 700f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 700f)
            }
        ),
        LayerPreset(
            id = "behind_body",
            label = "Blkg Badan",
            anchor = resolveBehindBodyAnchor(partIds, parts)
        ),
        LayerPreset(
            id = "front_body",
            label = "Dpn Badan",
            anchor = if (upperBody != null) {
                DrawOrderAnchor(DrawAnchorSide.AFTER, upperBody, 435f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 435f)
            }
        ),
        LayerPreset(
            id = "front_leg",
            label = "Dpn Kaki",
            anchor = if (footOrLeg != null) {
                DrawOrderAnchor(DrawAnchorSide.AFTER, footOrLeg, 300f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 300f)
            }
        ),
        LayerPreset(
            id = "behind_skirt",
            label = "Blkg Rok",
            anchor = if (lowerOrSkirt != null) {
                DrawOrderAnchor(DrawAnchorSide.BEFORE, lowerOrSkirt, 340f)
            } else {
                DrawOrderAnchor(DrawAnchorSide.EXACT, null, 340f)
            }
        ),
        LayerPreset(
            id = "front_all",
            label = "Paling Dpn",
            anchor = DrawOrderAnchor(DrawAnchorSide.EXACT, null, 950f)
        )
    )
}

@Composable
fun ItemTab(
    project: CostumeProject,
    summary: ModelSummary?,
    selectedItemId: String?,
    copiedPlacement: CopiedPlacement?,
    onSelectItem: (String?) -> Unit,
    onImportPng: (Uri) -> Unit,
    onDuplicateWithNewPng: (Uri, String) -> Unit,
    onReplaceWithNewPng: (Uri, String) -> Unit,
    onImportPsd: (Uri) -> Unit,
    onOpenReferenceGuide: () -> Unit,
    onImportFullCostume: (Uri) -> Unit,
    onUpdateItem: (String, (CostumeItem) -> CostumeItem) -> Unit,
    onMoveOrder: (String, Int) -> Unit,
    onDuplicateInPlace: (String) -> Unit,
    onPairBackLayer: (String) -> Unit,
    onDuplicateMirror: (String) -> Unit,
    onCopyPlacement: (String) -> Unit,
    onPastePlacement: (String) -> Unit,
    onFitToPart: (String) -> Unit,
    onRemoveItem: (String) -> Unit,
    onResetTransform: () -> Unit,
    onSetScaleLive: (String, Float) -> Unit = { _, _ -> },
    onScaleGestureEnd: () -> Unit = {},
    onToggleLock: (String) -> Unit = {},
    onSetOpacityLive: (String, Float) -> Unit = { _, _ -> },
    onSetPivot: (String, Float, Float) -> Unit = { _, _, _ -> }
) {
    var pendingImageTargetId by remember { mutableStateOf<String?>(null) }
    var pendingReplaceExisting by remember { mutableStateOf(false) }

    val pngPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onImportPng(uri)
    }
    val itemPngPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val tid = pendingImageTargetId
        val replace = pendingReplaceExisting
        pendingImageTargetId = null
        if (uri != null && tid != null) {
            if (replace) {
                onReplaceWithNewPng(uri, tid)
            } else {
                onDuplicateWithNewPng(uri, tid)
            }
        }
    }
    val psdPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onImportPsd(uri)
    }
    val fullCostumePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onImportFullCostume(uri)
    }

    var anchorDialogItemId by remember { mutableStateOf<String?>(null) }
    var deformerDialogItemId by remember { mutableStateOf<String?>(null) }
    var visibilityDialogItemId by remember { mutableStateOf<String?>(null) }
    var hideOnMotionDialogItemId by remember { mutableStateOf<String?>(null) }
    val parts = remember(summary) { summary?.parts.orEmpty() }
    val meshes = remember(summary) { summary?.meshes.orEmpty() }
    val partIds = remember(parts) { parts.map { it.id } }
    val deformers = remember(summary) { summary?.deformers.orEmpty() }
    val parameters = remember(summary) { summary?.parameters.orEmpty() }
    val presets = remember(partIds, parts, meshes) { buildLayerPresets(partIds, parts, meshes) }

    Column(modifier = Modifier.fillMaxSize()) {
        if (project.customItems.isEmpty()) {
            ItemImportActionRow(
                onImportPng = { pngPicker.launch(arrayOf("image/png", "image/*")) },
                onImportPsd = { psdPicker.launch(arrayOf("image/vnd.adobe.photoshop", "application/octet-stream", "*/*")) },
                onOpenReferenceGuide = onOpenReferenceGuide,
                onImportFullCostume = { fullCostumePicker.launch(arrayOf("image/png", "image/*")) },
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
            )
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(16.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Text(
                    "Belum ada baju atau aksesoris tambahan.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Text(
                    "Tambahkan gambar baju (PNG transparan) atau file desain berlapis (PSD).",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.fillMaxSize()
            ) {
                item(key = "import_actions_row") {
                    ItemImportActionRow(
                        onImportPng = { pngPicker.launch(arrayOf("image/png", "image/*")) },
                        onImportPsd = { psdPicker.launch(arrayOf("image/vnd.adobe.photoshop", "application/octet-stream", "*/*")) },
                        onOpenReferenceGuide = onOpenReferenceGuide,
                        onImportFullCostume = { fullCostumePicker.launch(arrayOf("image/png", "image/*")) }
                    )
                }
                items(project.customItems, key = { it.id }) { item ->
                    val isSelected = item.id == selectedItemId
                    ItemRowCard(
                        item = item,
                        isSelected = isSelected,
                        presets = presets,
                        parts = parts,
                        meshes = meshes,
                        deformers = deformers,
                        onSelect = { onSelectItem(if (isSelected) null else item.id) },
                        onToggleVisible = { onUpdateItem(item.id) { it.copy(visible = !it.visible) } },
                        onMoveUp = { onMoveOrder(item.id, -1) },
                        onMoveDown = { onMoveOrder(item.id, 1) },
                        onSetAttach = { target ->
                            onUpdateItem(item.id) {
                                it.copy(attachTarget = target, targetDeformerId = null)
                            }
                        },
                        onOpenDeformerPicker = { deformerDialogItemId = item.id },
                        onSetMesh = { preset -> onUpdateItem(item.id) { it.copy(meshPreset = preset) } },
                        onSetAnchor = { anchor ->
                            onUpdateItem(item.id) { it.copy(drawOrderAnchor = anchor) }
                        },
                        onOpenCustomAnchorPicker = { anchorDialogItemId = item.id },
                        onOpenVisibilityPicker = { visibilityDialogItemId = item.id },
                        hasVisibilityTargets = parts.isNotEmpty() || meshes.isNotEmpty(),
                        onOpenHideOnMotionPicker = { hideOnMotionDialogItemId = item.id },
                        hasMotionParams = parameters.isNotEmpty(),
                        onScaleStep = { factor ->
                            onUpdateItem(item.id) { cur ->
                                val t = cur.transform
                                cur.copy(
                                    transform = t.copy(
                                        scaleX = (t.scaleX * factor).coerceIn(0.1f, 8f),
                                        scaleY = (t.scaleY * factor).coerceIn(0.1f, 8f)
                                    )
                                )
                            }
                        },
                        onSetScaleLive = { newScale -> onSetScaleLive(item.id, newScale) },
                        onScaleGestureEnd = onScaleGestureEnd,
                        onToggleLock = { onToggleLock(item.id) },
                        onSetOpacityLive = { newOpacity -> onSetOpacityLive(item.id, newOpacity) },
                        onSetBlendMode = { mode -> onUpdateItem(item.id) { it.copy(blendMode = mode) } },
                        onSetPivot = { px, py -> onSetPivot(item.id, px, py) },
                        onSetPhysicsSway = { preset -> onUpdateItem(item.id) { it.copy(physicsSway = preset) } },
                        onRotateStep = { deltaDeg ->
                            onUpdateItem(item.id) { cur ->
                                val t = cur.transform
                                cur.copy(
                                    transform = t.copy(
                                        rotationDeg = (t.rotationDeg + deltaDeg) % 360f
                                    )
                                )
                            }
                        },
                        copiedPlacement = copiedPlacement,
                        onMirror = { onUpdateItem(item.id) { it.copy(mirrorX = !it.mirrorX) } },
                        onDuplicateInPlace = { onDuplicateInPlace(item.id) },
                        onPairBackLayer = { onPairBackLayer(item.id) },
                        onDuplicateWithNewPng = {
                            pendingImageTargetId = item.id
                            pendingReplaceExisting = false
                            itemPngPicker.launch(arrayOf("image/png", "image/*"))
                        },
                        onReplaceWithNewPng = {
                            pendingImageTargetId = item.id
                            pendingReplaceExisting = true
                            itemPngPicker.launch(arrayOf("image/png", "image/*"))
                        },
                        onDuplicateMirror = { onDuplicateMirror(item.id) },
                        onCopyPlacement = { onCopyPlacement(item.id) },
                        onPastePlacement = { onPastePlacement(item.id) },
                        onFitToPart = { onFitToPart(item.id) },
                        onResetTransform = onResetTransform,
                        onDelete = { onRemoveItem(item.id) }
                    )
                }
            }
        }
    }

    val targetItem = project.customItems.find { it.id == anchorDialogItemId }
    if (targetItem != null && (parts.isNotEmpty() || meshes.isNotEmpty())) {
        DrawOrderPartPickerDialog(
            current = targetItem.drawOrderAnchor,
            parts = parts,
            meshes = meshes,
            onSelect = { anchor ->
                onUpdateItem(targetItem.id) { it.copy(drawOrderAnchor = anchor) }
                anchorDialogItemId = null
            },
            onDismiss = { anchorDialogItemId = null }
        )
    }

    val deformerTargetItem = project.customItems.find { it.id == deformerDialogItemId }
    if (deformerTargetItem != null && deformers.isNotEmpty()) {
        DeformerPickerDialog(
            currentDeformerId = deformerTargetItem.targetDeformerId,
            deformers = deformers,
            onSelect = { deformerId ->
                onUpdateItem(deformerTargetItem.id) {
                    it.copy(attachTarget = AttachTarget.CUSTOM, targetDeformerId = deformerId)
                }
                deformerDialogItemId = null
            },
            onDismiss = { deformerDialogItemId = null }
        )
    }

    val visibilityTargetItem = project.customItems.find { it.id == visibilityDialogItemId }
    if (visibilityTargetItem != null && (parts.isNotEmpty() || meshes.isNotEmpty())) {
        FollowVisibilityPickerDialog(
            currentId = visibilityTargetItem.followVisibilityId,
            currentInvert = visibilityTargetItem.invertFollowVisibility,
            parts = parts,
            meshes = meshes,
            onSelect = { targetId, invert ->
                onUpdateItem(visibilityTargetItem.id) {
                    it.copy(
                        followVisibilityId = targetId,
                        invertFollowVisibility = if (targetId == null) false else invert
                    )
                }
                visibilityDialogItemId = null
            },
            onDismiss = { visibilityDialogItemId = null }
        )
    }

    val hideMotionTargetItem = project.customItems.find { it.id == hideOnMotionDialogItemId }
    if (hideMotionTargetItem != null && parameters.isNotEmpty()) {
        HideOnMotionPickerDialog(
            currentParamIds = hideMotionTargetItem.hideOnMotionParamIds,
            currentThreshold = hideMotionTargetItem.hideOnMotionThreshold,
            parameters = parameters,
            onSave = { paramIds, threshold ->
                onUpdateItem(hideMotionTargetItem.id) {
                    it.copy(
                        hideOnMotionParamIds = paramIds,
                        hideOnMotionThreshold = threshold
                    )
                }
                hideOnMotionDialogItemId = null
            },
            onDismiss = { hideOnMotionDialogItemId = null }
        )
    }
}

internal fun detectHideOnMotionPresetParams(
    parameters: List<ParamInfo>,
    preset: String
): List<String> {
    fun hasSide(lower: String, side: Char): Boolean {
        val compact = lower.replace(Regex("[^a-z0-9]"), "")
        return when (side) {
            'r' -> lower.contains("_r_") || lower.endsWith("_r") ||
                compact.contains("shoulderr") || compact.contains("sholderr") ||
                compact.contains("armr") || compact.contains("handr")
            'l' -> lower.contains("_l_") || lower.endsWith("_l") ||
                compact.contains("shoulderl") || compact.contains("sholderl") ||
                compact.contains("arml") || compact.contains("handl")
            else -> false
        }
    }

    fun findParam(partToken: String, altToken: String?, side: Char): String? {
        val candidates = parameters.filter { p ->
            val lower = p.id.lowercase()
            val matchesPart = partToken in lower || (altToken != null && altToken in lower)
            matchesPart && hasSide(lower, side) && !lower.contains("order") && (p.max - p.min) > 1e-4f
        }
        return (candidates.firstOrNull { "rot" in it.id.lowercase() } ?: candidates.firstOrNull())?.id
    }

    val shoulderR = findParam("shoulder", "sholder", 'r')
    val shoulderL = findParam("shoulder", "sholder", 'l')
    val armR = findParam("arm", null, 'r')
    val armL = findParam("arm", null, 'l')

    return when (preset) {
        "both_arms" -> listOfNotNull(shoulderR, shoulderL, armR, armL).distinct().take(4)
        "arm_r" -> listOfNotNull(shoulderR, armR).distinct().take(4)
        "arm_l" -> listOfNotNull(shoulderL, armL).distinct().take(4)
        else -> emptyList()
    }
}

@Composable
private fun HideOnMotionPickerDialog(
    currentParamIds: List<String>,
    currentThreshold: Float,
    parameters: List<ParamInfo>,
    onSave: (List<String>, Float) -> Unit,
    onDismiss: () -> Unit
) {
    var selected by remember(currentParamIds) { mutableStateOf(currentParamIds.take(4)) }
    var threshold by remember(currentThreshold) { mutableFloatStateOf(currentThreshold) }
    var category by remember { mutableStateOf("Lengan") }
    var query by remember { mutableStateOf("") }

    val bothPreset = remember(parameters) { detectHideOnMotionPresetParams(parameters, "both_arms") }
    val armRPreset = remember(parameters) { detectHideOnMotionPresetParams(parameters, "arm_r") }
    val armLPreset = remember(parameters) { detectHideOnMotionPresetParams(parameters, "arm_l") }

    val filtered = remember(parameters, category, query) {
        val q = query.trim().lowercase()
        parameters.filter { p ->
            val label = friendlyParamName(p.id)
            val hay = "${p.id} $label".lowercase()
            val matchesCat = when (category) {
                "Lengan" -> listOf("arm", "shoulder", "sholder", "elbow", "hand", "wrist", "lengan", "bahu", "siku", "tangan").any { it in hay }
                "Badan" -> listOf("body", "chest", "torso", "waist", "breath", "badan", "dada", "napas", "leher", "neck").any { it in hay }
                "Kepala" -> listOf("angle", "head", "face", "eye", "mouth", "brow", "kepala", "wajah", "mata", "mulut").any { it in hay }
                "Kaki" -> listOf("leg", "foot", "knee", "thigh", "kaki", "lutut", "paha").any { it in hay }
                else -> true
            }
            val matchesQuery = q.isEmpty() || hay.contains(q)
            val validRange = (p.max - p.min) > 1e-4f
            validRange && matchesCat && matchesQuery
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Sembunyi Otomatis Saat Gerak") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    "Item tampil saat karakter diam (posisi awal) dan otomatis menghilang saat bagian yang dipilih bergerak atau memutar motion. Maks. 4 pemicu & ikut tersimpan ke file .moc3.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    FilterChip(
                        selected = selected.isEmpty(),
                        onClick = { selected = emptyList() },
                        label = { Text("Selalu Tampil", style = MaterialTheme.typography.labelSmall) }
                    )
                    if (bothPreset.isNotEmpty()) {
                        FilterChip(
                            selected = selected.toSet() == bothPreset.toSet(),
                            onClick = { selected = bothPreset },
                            label = { Text("Kedua Bahu/Lgn", style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                    if (armRPreset.isNotEmpty()) {
                        FilterChip(
                            selected = selected.toSet() == armRPreset.toSet(),
                            onClick = { selected = armRPreset },
                            label = { Text("Lgn Kiri Layar", style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                    if (armLPreset.isNotEmpty()) {
                        FilterChip(
                            selected = selected.toSet() == armLPreset.toSet(),
                            onClick = { selected = armLPreset },
                            label = { Text("Lgn Kanan Layar", style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                Text(
                    "Kepekaan Hilang",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    listOf(
                        0.10f to "Sensitif",
                        0.18f to "Normal",
                        0.35f to "Gerak Jauh"
                    ).forEach { (value, label) ->
                        FilterChip(
                            selected = kotlin.math.abs(threshold - value) < 0.03f,
                            onClick = { threshold = value },
                            label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    listOf("Lengan", "Badan", "Kepala", "Kaki", "Semua").forEach { cat ->
                        FilterChip(
                            selected = category == cat,
                            onClick = { category = cat },
                            label = { Text(cat, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    singleLine = true,
                    leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                    placeholder = { Text("Cari bahu, siku, badan...") },
                    modifier = Modifier.fillMaxWidth()
                )
                LazyColumn(
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 200.dp)
                ) {
                    items(filtered, key = { it.id }) { p ->
                        val isPicked = p.id in selected
                        val canAdd = isPicked || selected.size < 4
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = canAdd) {
                                    selected = if (isPicked) {
                                        selected - p.id
                                    } else {
                                        (selected + p.id).take(4)
                                    }
                                }
                                .padding(horizontal = 8.dp, vertical = 8.dp)
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    friendlyParamName(p.id),
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = if (isPicked) FontWeight.Bold else FontWeight.Medium,
                                    color = if (isPicked) {
                                        MaterialTheme.colorScheme.primary
                                    } else if (canAdd) {
                                        MaterialTheme.colorScheme.onSurface
                                    } else {
                                        MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f)
                                    },
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    p.id,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            Text(
                                if (isPicked) "Aktif" else if (canAdd) "Pilih" else "Maks",
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = if (isPicked) FontWeight.Bold else FontWeight.Normal,
                                color = if (isPicked) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                }
                            )
                        }
                    }
                }
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Batal") }
        },
        confirmButton = {
            Button(onClick = { onSave(selected, threshold) }) {
                Text(if (selected.isEmpty()) "Simpan (Selalu Tampil)" else "Simpan (${selected.size})")
            }
        }
    )
}

private data class VisOption(
    val id: String,
    val title: String,
    val subtitle: String,
    val isPart: Boolean,
    val isDynamic: Boolean
)

@Composable
private fun FollowVisibilityPickerDialog(
    currentId: String?,
    currentInvert: Boolean,
    parts: List<PartInfo>,
    meshes: List<ArtMeshInfo>,
    onSelect: (String?, Boolean) -> Unit,
    onDismiss: () -> Unit
) {
    val hasDynamic = remember(parts, meshes) {
        meshes.any { it.opacityParams.isNotEmpty() } || parts.any { it.opacityParams.isNotEmpty() }
    }
    var category by remember(hasDynamic) {
        mutableStateOf(if (hasDynamic) "Ganti Pose" else "Bagian")
    }
    var invert by remember(currentInvert) { mutableStateOf(currentInvert) }
    var query by remember { mutableStateOf("") }

    val allOptions = remember(parts, meshes) {
        val partOpts = parts.map { p ->
            val paramsText = p.opacityParams.map(::friendlyParamName).distinct().take(2).joinToString(", ")
            VisOption(
                id = p.id,
                title = friendlyPartName(p.id),
                subtitle = if (paramsText.isNotEmpty()) {
                    "Bagian • Berubah saat: $paramsText"
                } else {
                    "Bagian (${p.meshCount} gambar)"
                },
                isPart = true,
                isDynamic = p.opacityParams.isNotEmpty()
            )
        }
        val meshOpts = meshes.map { m ->
            val paramsText = m.opacityParams.map(::friendlyParamName).distinct().take(2).joinToString(", ")
            VisOption(
                id = m.id,
                title = friendlyMeshName(m.id),
                subtitle = if (paramsText.isNotEmpty()) {
                    "Gambar • Berubah saat: $paramsText"
                } else {
                    "Gambar asli"
                },
                isPart = false,
                isDynamic = m.opacityParams.isNotEmpty()
            )
        }
        partOpts + meshOpts
    }

    val filtered = remember(allOptions, category, query) {
        val q = query.trim().lowercase()
        allOptions.filter { opt ->
            val matchesCat = when (category) {
                "Ganti Pose" -> opt.isDynamic
                "Bagian" -> opt.isPart
                else -> !opt.isPart
            }
            val matchesQuery = q.isEmpty() ||
                opt.id.lowercase().contains(q) ||
                opt.title.lowercase().contains(q) ||
                opt.subtitle.lowercase().contains(q)
            matchesCat && matchesQuery
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Ikut Tampil / Sembunyi Otomatis") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    "Item ini bisa otomatis hilang/muncul mengikuti bagian atau pose tangan tertentu (misal saat gerakan menyapa).",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    FilterChip(
                        selected = currentId == null,
                        onClick = { onSelect(null, false) },
                        label = { Text("Selalu Tampil", style = MaterialTheme.typography.labelSmall) }
                    )
                    FilterChip(
                        selected = invert,
                        onClick = { invert = !invert },
                        label = {
                            Text(
                                if (invert) "Mode: Kebalikan (Aktif)" else "Mode: Kebalikan",
                                style = MaterialTheme.typography.labelSmall
                            )
                        }
                    )
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    listOf("Ganti Pose", "Bagian", "Gambar").forEach { cat ->
                        FilterChip(
                            selected = category == cat,
                            onClick = { category = cat },
                            label = { Text(cat, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    singleLine = true,
                    leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                    placeholder = { Text("Cari tangan, lengan, pose...") },
                    modifier = Modifier.fillMaxWidth()
                )
                LazyColumn(
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 240.dp)
                ) {
                    items(filtered, key = { (if (it.isPart) "p:" else "m:") + it.id }) { opt ->
                        val isCurrent = currentId == opt.id
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelect(opt.id, invert) }
                                .padding(horizontal = 8.dp, vertical = 8.dp)
                        ) {
                            Text(
                                opt.title,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                                color = if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                opt.subtitle,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Tutup") }
        }
    )
}

@Composable
private fun DeformerPickerDialog(
    currentDeformerId: String?,
    deformers: List<DeformerInfo>,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit
) {
    var category by remember { mutableStateOf("Semua") }
    var query by remember { mutableStateOf("") }

    val filtered = remember(deformers, category, query) {
        val q = query.trim().lowercase()
        deformers.filter { d ->
            val friendlyTitle = friendlyDeformerName(d)
            val friendlyParams = d.boundParams.joinToString(" ") { friendlyParamName(it) }
            val hay = (d.id + " " + friendlyTitle + " " + d.boundParams.joinToString(" ") + " " + friendlyParams).lowercase()
            val matchesCat = when (category) {
                "Lengan" -> listOf("arm", "shoulder", "elbow", "wrist", "hand", "sleeve", "lengan", "bahu", "siku", "tangan").any { it in hay }
                "Kaki" -> listOf("foot", "leg", "thigh", "calf", "knee", "ankle", "shoe", "sock", "lower", "skirt", "kaki", "paha", "lutut", "sepatu", "kaus", "rok").any { it in hay }
                "Badan" -> listOf("body", "chest", "torso", "waist", "skirt", "breath", "neck", "badan", "dada", "rok", "napas", "leher").any { it in hay }
                "Kepala" -> listOf("head", "face", "hair", "angle", "ear", "eye", "mouth", "kepala", "wajah", "rambut", "poni", "mata", "mulut").any { it in hay }
                else -> true
            }
            val matchesQuery = q.isEmpty() || hay.contains(q)
            matchesCat && matchesQuery
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Ikuti Gerakan Bagian Mana?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    listOf("Semua", "Lengan", "Kaki", "Badan", "Kepala").forEach { cat ->
                        FilterChip(
                            selected = category == cat,
                            onClick = { category = cat },
                            label = { Text(cat, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    singleLine = true,
                    leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                    placeholder = { Text("Cari bagian (misal: lengan, kaki, bahu, kepala)...") },
                    modifier = Modifier.fillMaxWidth()
                )
                LazyColumn(
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 260.dp)
                ) {
                    items(filtered, key = { it.index }) { def ->
                        val isCurrent = currentDeformerId == def.id
                        val paramSummary = def.boundParams
                            .map(::friendlyParamName)
                            .distinct()
                            .take(3)
                            .joinToString(", ")
                        val subtitle = if (paramSummary.isNotEmpty()) {
                            "Gerak ${friendlyDeformerKind(def.kind)} • Mengikuti: $paramSummary"
                        } else {
                            "Gerak ${friendlyDeformerKind(def.kind)}"
                        }
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelect(def.id) }
                                .padding(horizontal = 8.dp, vertical = 8.dp)
                        ) {
                            Text(
                                friendlyDeformerName(def),
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                                color = if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                subtitle,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Tutup") }
        }
    )
}

@Composable
private fun DrawOrderPartPickerDialog(
    current: DrawOrderAnchor,
    parts: List<PartInfo>,
    meshes: List<ArtMeshInfo>,
    onSelect: (DrawOrderAnchor) -> Unit,
    onDismiss: () -> Unit
) {
    val partByIndex = remember(parts) { parts.associateBy { it.index } }
    val initialTab = remember(current, meshes) {
        when {
            current.side == DrawAnchorSide.EXACT -> "Atur Bebas"
            current.partId != null && meshes.any { it.id == current.partId } -> "Potongan"
            current.partId != null && parts.any { it.id == current.partId } -> "Bagian"
            meshes.isNotEmpty() -> "Potongan"
            else -> "Bagian"
        }
    }
    var tab by remember(current) { mutableStateOf(initialTab) }
    var side by remember(current) {
        mutableStateOf(
            if (current.side == DrawAnchorSide.BEFORE) DrawAnchorSide.BEFORE else DrawAnchorSide.AFTER
        )
    }
    var category by remember { mutableStateOf("Semua") }
    var query by remember { mutableStateOf("") }

    val initialManualOrder = remember(current, parts, meshes) {
        if (current.side == DrawAnchorSide.EXACT) {
            current.value.coerceIn(0f, 1000f)
        } else {
            val pid = current.partId
            val meshMatch = pid?.let { id -> meshes.firstOrNull { it.id == id } }
            val partMatch = pid?.let { id -> parts.firstOrNull { it.id == id } }
            when {
                meshMatch != null -> meshMatch.drawOrder.coerceIn(0f, 1000f)
                partMatch != null -> (if (current.side == DrawAnchorSide.BEFORE) partMatch.minDrawOrder else partMatch.maxDrawOrder).coerceIn(0f, 1000f)
                else -> current.value.coerceIn(0f, 1000f)
            }
        }
    }
    var manualOrder by remember(current) { mutableFloatStateOf(initialManualOrder.roundToInt().toFloat()) }

    val filteredParts = remember(parts, query) {
        val q = query.trim().lowercase()
        parts
            .filter { p ->
                q.isEmpty() || p.id.lowercase().contains(q) || friendlyPartName(p.id).lowercase().contains(q)
            }
            .sortedBy { it.minDrawOrder }
    }

    val filteredMeshes = remember(meshes, partByIndex, category, query) {
        val q = query.trim().lowercase()
        meshes
            .filter { m ->
                val parentPart = m.parentPart?.let { partByIndex[it] }
                val parentLabel = parentPart?.let { friendlyPartName(it.id) } ?: ""
                val hay = "${m.id} ${friendlyMeshName(m.id)} ${parentPart?.id.orEmpty()} $parentLabel".lowercase()
                val matchesCat = when (category) {
                    "Lengan" -> listOf("arm", "hand", "sleeve", "shoulder", "elbow", "wrist", "lengan", "tangan", "bahu", "siku").any { it in hay }
                    "Badan" -> listOf("body", "chest", "torso", "skirt", "waist", "neck", "cloth", "dress", "badan", "baju", "rok", "leher").any { it in hay }
                    "Kaki" -> listOf("foot", "leg", "thigh", "calf", "knee", "shoe", "sock", "kaki", "paha", "sepatu").any { it in hay }
                    "Kepala" -> listOf("head", "face", "hair", "eye", "mouth", "brow", "cheek", "kepala", "wajah", "rambut", "poni").any { it in hay }
                    else -> true
                }
                val matchesQuery = q.isEmpty() || hay.contains(q)
                matchesCat && matchesQuery
            }
            .sortedBy { it.drawOrder }
    }

    val referenceRanges = remember(parts) {
        parts.filter { p ->
            val n = p.id.lowercase()
            p.meshCount > 0 && (n.contains("arm") || n.contains("upperbody") || n.contains("lowerbody") || n.contains("hand"))
        }.take(4)
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Atur Urutan Lapisan") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    listOf("Potongan", "Bagian", "Atur Bebas").forEach { mode ->
                        FilterChip(
                            selected = tab == mode,
                            onClick = { tab = mode },
                            label = { Text(mode, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }

                if (tab == "Atur Bebas") {
                    Text(
                        "Urutan Lapisan: ${manualOrder.roundToInt()}",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.primary
                    )
                    Text(
                        "Angka lebih kecil = lebih ke belakang, angka lebih besar = lebih ke depan.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Slider(
                        value = manualOrder,
                        onValueChange = { manualOrder = it.roundToInt().toFloat() },
                        valueRange = 0f..1000f,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        listOf(-10, -1, 1, 10).forEach { delta ->
                            OutlinedButton(
                                onClick = {
                                    manualOrder = (manualOrder + delta).coerceIn(0f, 1000f).roundToInt().toFloat()
                                },
                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp),
                                modifier = Modifier.weight(1f)
                            ) {
                                Text(if (delta > 0) "+$delta" else "$delta", style = MaterialTheme.typography.labelSmall)
                            }
                        }
                    }
                    if (referenceRanges.isNotEmpty()) {
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                "Patokan lapisan karakter ini:",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            referenceRanges.forEach { p ->
                                Text(
                                    "• ${friendlyPartName(p.id)}: ${p.minDrawOrder.roundToInt()}–${p.maxDrawOrder.roundToInt()}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                    }
                    Button(
                        onClick = {
                            onSelect(DrawOrderAnchor(side = DrawAnchorSide.EXACT, partId = null, value = manualOrder))
                        },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text("Terapkan Lapisan ${manualOrder.roundToInt()}")
                    }
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(
                            selected = side == DrawAnchorSide.BEFORE,
                            onClick = { side = DrawAnchorSide.BEFORE },
                            label = { Text("Di Belakang") }
                        )
                        FilterChip(
                            selected = side == DrawAnchorSide.AFTER,
                            onClick = { side = DrawAnchorSide.AFTER },
                            label = { Text("Di Depan") }
                        )
                    }
                    if (tab == "Potongan") {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState())
                        ) {
                            listOf("Semua", "Lengan", "Badan", "Kaki", "Kepala").forEach { cat ->
                                FilterChip(
                                    selected = category == cat,
                                    onClick = { category = cat },
                                    label = { Text(cat, style = MaterialTheme.typography.labelSmall) }
                                )
                            }
                        }
                    }
                    OutlinedTextField(
                        value = query,
                        onValueChange = { query = it },
                        singleLine = true,
                        leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                        placeholder = {
                            Text(
                                if (tab == "Potongan") "Cari potongan (misal: lengan, tangan)..."
                                else "Cari bagian (misal: lengan, badan)..."
                            )
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 240.dp)
                    ) {
                        if (tab == "Bagian") {
                            items(filteredParts, key = { "p:${it.id}" }) { p ->
                                val isCurrent = current.partId == p.id && current.side == side
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { onSelect(DrawOrderAnchor(side = side, partId = p.id)) }
                                        .padding(horizontal = 8.dp, vertical = 8.dp)
                                ) {
                                    Text(
                                        friendlyPartName(p.id),
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                                        color = if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    Text(
                                        "${p.meshCount} potongan • Lapisan ${p.minDrawOrder.roundToInt()}–${p.maxDrawOrder.roundToInt()}",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                        } else {
                            items(filteredMeshes, key = { "m:${it.index}" }) { m ->
                                val isCurrent = current.partId == m.id && current.side == side
                                val parentLabel = m.parentPart?.let { partByIndex[it] }?.let { friendlyPartName(it.id) } ?: "Model"
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { onSelect(DrawOrderAnchor(side = side, partId = m.id)) }
                                        .padding(horizontal = 8.dp, vertical = 8.dp)
                                ) {
                                    Text(
                                        friendlyMeshName(m.id),
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                                        color = if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    Text(
                                        "$parentLabel • Lapisan ${m.drawOrder.roundToInt()}",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Tutup") }
        }
    )
}

@Composable
private fun ItemRowCard(
    item: CostumeItem,
    isSelected: Boolean,
    presets: List<LayerPreset>,
    parts: List<PartInfo>,
    meshes: List<ArtMeshInfo>,
    deformers: List<DeformerInfo>,
    copiedPlacement: CopiedPlacement?,
    onSelect: () -> Unit,
    onToggleVisible: () -> Unit,
    onMoveUp: () -> Unit,
    onMoveDown: () -> Unit,
    onSetAttach: (AttachTarget) -> Unit,
    onOpenDeformerPicker: () -> Unit,
    onSetMesh: (MeshPreset) -> Unit,
    onSetAnchor: (DrawOrderAnchor) -> Unit,
    onOpenCustomAnchorPicker: () -> Unit,
    onOpenVisibilityPicker: () -> Unit,
    hasVisibilityTargets: Boolean,
    onOpenHideOnMotionPicker: () -> Unit,
    hasMotionParams: Boolean,
    onScaleStep: (Float) -> Unit,
    onSetScaleLive: (Float) -> Unit,
    onScaleGestureEnd: () -> Unit,
    onToggleLock: () -> Unit,
    onSetOpacityLive: (Float) -> Unit,
    onSetBlendMode: (ItemBlendMode) -> Unit,
    onSetPivot: (Float, Float) -> Unit,
    onSetPhysicsSway: (com.ecosystemku.costumestudio.model.PhysicsSwayPreset) -> Unit,
    onRotateStep: (Float) -> Unit,
    onMirror: () -> Unit,
    onDuplicateInPlace: () -> Unit,
    onPairBackLayer: () -> Unit,
    onDuplicateWithNewPng: () -> Unit,
    onReplaceWithNewPng: () -> Unit,
    onDuplicateMirror: () -> Unit,
    onCopyPlacement: () -> Unit,
    onPastePlacement: () -> Unit,
    onFitToPart: () -> Unit,
    onResetTransform: () -> Unit,
    onDelete: () -> Unit
) {
    var copyMenuExpanded by remember { mutableStateOf(false) }
    val isLocked = item.locked

    val matchedPreset = presets.firstOrNull {
        it.anchor.side == item.drawOrderAnchor.side &&
            it.anchor.partId == item.drawOrderAnchor.partId &&
            (it.anchor.side != DrawAnchorSide.EXACT || it.anchor.value == item.drawOrderAnchor.value)
    }

    Card(
        onClick = onSelect,
        border = if (isSelected) BorderStroke(1.5.dp, MaterialTheme.colorScheme.primary) else null,
        colors = CardDefaults.cardColors(
            containerColor = if (isSelected) {
                MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.25f)
            } else {
                MaterialTheme.colorScheme.surfaceContainerLow
            }
        ),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth()
            ) {
                IconButton(
                    onClick = onToggleVisible,
                    modifier = Modifier.size(36.dp)
                ) {
                    Icon(
                        if (item.visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                        contentDescription = "Toggle Tampil",
                        modifier = Modifier.size(20.dp)
                    )
                }
                IconButton(
                    onClick = onToggleLock,
                    modifier = Modifier.size(36.dp)
                ) {
                    Icon(
                        if (isLocked) Icons.Default.Lock else Icons.Default.LockOpen,
                        contentDescription = if (isLocked) "Buka Kunci Item" else "Kunci Posisi Item",
                        tint = if (isLocked) MaterialTheme.colorScheme.tertiary else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp)
                    )
                }
                Text(
                    item.name,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .weight(1f)
                        .padding(horizontal = 4.dp)
                )
                IconButton(
                    onClick = onDelete,
                    enabled = !isLocked,
                    modifier = Modifier.size(36.dp)
                ) {
                    Icon(
                        Icons.Default.Delete,
                        contentDescription = "Hapus Item",
                        tint = if (isLocked) {
                            MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.38f)
                        } else {
                            MaterialTheme.colorScheme.error
                        },
                        modifier = Modifier.size(20.dp)
                    )
                }
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                IconButton(
                    onClick = onMoveUp,
                    modifier = Modifier.size(34.dp)
                ) {
                    Icon(
                        Icons.Default.ArrowUpward,
                        contentDescription = "Geser ke Atas",
                        modifier = Modifier.size(18.dp)
                    )
                }
                IconButton(
                    onClick = onMoveDown,
                    modifier = Modifier.size(34.dp)
                ) {
                    Icon(
                        Icons.Default.ArrowDownward,
                        contentDescription = "Geser ke Bawah",
                        modifier = Modifier.size(18.dp)
                    )
                }
                IconButton(
                    onClick = onMirror,
                    enabled = !isLocked,
                    modifier = Modifier.size(34.dp)
                ) {
                    Icon(
                        Icons.Default.Flip,
                        contentDescription = "Balik Kiri-Kanan",
                        modifier = Modifier.size(18.dp)
                    )
                }
                Box {
                    IconButton(
                        onClick = { copyMenuExpanded = true },
                        modifier = Modifier.size(34.dp)
                    ) {
                        Icon(
                            Icons.Default.ContentCopy,
                            contentDescription = "Duplikat, Salin Posisi & Paskan",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    DropdownMenu(
                        expanded = copyMenuExpanded,
                        onDismissRequest = { copyMenuExpanded = false }
                    ) {
                        DropdownMenuItem(
                            text = { Text("Duplikat di Tempat (Posisi Sama)") },
                            onClick = {
                                copyMenuExpanded = false
                                onDuplicateInPlace()
                            }
                        )
                        DropdownMenuItem(
                            text = { Text("Pasangkan Lapisan Belakang (Tas/Aksesoris)") },
                            onClick = {
                                copyMenuExpanded = false
                                onPairBackLayer()
                            }
                        )
                        DropdownMenuItem(
                            text = { Text("Duplikat & Ganti Gambar (Posisi Sama)") },
                            onClick = {
                                copyMenuExpanded = false
                                onDuplicateWithNewPng()
                            }
                        )
                        DropdownMenuItem(
                            text = { Text("Ganti Gambar (Posisi Tetap)") },
                            onClick = {
                                copyMenuExpanded = false
                                onReplaceWithNewPng()
                            }
                        )
                        DropdownMenuItem(
                            text = { Text("Duplikat & Cermin (Kiri ↔ Kanan)") },
                            onClick = {
                                copyMenuExpanded = false
                                onDuplicateMirror()
                            }
                        )
                        HorizontalDivider()
                        DropdownMenuItem(
                            text = { Text("Salin Posisi & Ukuran") },
                            onClick = {
                                copyMenuExpanded = false
                                onCopyPlacement()
                            }
                        )
                        if (copiedPlacement != null) {
                            DropdownMenuItem(
                                text = { Text("Tempel Posisi (${copiedPlacement.sourceName})") },
                                enabled = !isLocked,
                                onClick = {
                                    copyMenuExpanded = false
                                    onPastePlacement()
                                }
                            )
                        }
                        DropdownMenuItem(
                            text = { Text("Paskan ke Ukuran Bagian Target") },
                            enabled = !isLocked,
                            onClick = {
                                copyMenuExpanded = false
                                onFitToPart()
                            }
                        )
                    }
                }
                if (isSelected) {
                    IconButton(
                        onClick = onResetTransform,
                        enabled = !isLocked,
                        modifier = Modifier.size(34.dp)
                    ) {
                        Icon(
                            Icons.Default.RestartAlt,
                            contentDescription = "Kembalikan Ukuran Awal",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                }
            }

            // 1. Kategori: Ikut Gerakan
            Text(
                "Ikut Gerakan",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 4.dp, bottom = 2.dp)
            )
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                listOf(
                    AttachTarget.BODY to "Badan",
                    AttachTarget.BODY_WITH_ARMS to "Badan + Bahu",
                    AttachTarget.HEAD to "Kepala",
                    AttachTarget.HEAD_WITH_BODY to "Kepala + Badan",
                    AttachTarget.BROW_R to "Alis Kiri Layar",
                    AttachTarget.BROW_L to "Alis Kanan Layar",
                    AttachTarget.NECK to "Leher",
                    AttachTarget.ARM_R to "Lgn Kiri Layar",
                    AttachTarget.ARM_L to "Lgn Kanan Layar",
                    AttachTarget.HAND_R to "Tangan Kiri (Kaku)",
                    AttachTarget.HAND_L to "Tangan Kanan (Kaku)",
                    AttachTarget.LEG_R to "Kaki Kiri Layar",
                    AttachTarget.LEG_L to "Kaki Kanan Layar",
                    AttachTarget.LEG to "Kedua Kaki",
                    AttachTarget.ROOT to "Diam"
                ).forEach { (target, label) ->
                    FilterChip(
                        selected = item.attachTarget == target,
                        onClick = { onSetAttach(target) },
                        label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                    )
                }
                if (deformers.isNotEmpty()) {
                    val defId = item.targetDeformerId?.takeIf { it.isNotBlank() }
                    val matchedDef = defId?.let { id -> deformers.firstOrNull { it.id == id } }
                    val customDefLabel = if (item.attachTarget == AttachTarget.CUSTOM && defId != null) {
                        "Ikuti: ${matchedDef?.let(::friendlyDeformerName) ?: friendlyPartName(defId)}"
                    } else {
                        "Pilih Bagian Lain..."
                    }
                    FilterChip(
                        selected = item.attachTarget == AttachTarget.CUSTOM,
                        onClick = onOpenDeformerPicker,
                        label = {
                            Text(
                                customDefLabel,
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    )
                }
            }

            // 2. Kategori: Urutan Lapisan (Depan / Belakang)
            Text(
                "Urutan Lapisan (Depan / Belakang)",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 6.dp, bottom = 2.dp)
            )
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                presets.forEach { p ->
                    FilterChip(
                        selected = matchedPreset?.id == p.id,
                        onClick = { onSetAnchor(p.anchor) },
                        label = { Text(p.label, style = MaterialTheme.typography.labelSmall) }
                    )
                }
                if (parts.isNotEmpty() || meshes.isNotEmpty()) {
                    val customTxt = if (matchedPreset == null) {
                        if (item.drawOrderAnchor.side == DrawAnchorSide.EXACT) {
                            "Lapisan ${item.drawOrderAnchor.value.roundToInt()}"
                        } else {
                            val sideTxt = if (item.drawOrderAnchor.side == DrawAnchorSide.BEFORE) "Blkg" else "Dpn"
                            val pid = item.drawOrderAnchor.partId
                            val targetLabel = when {
                                pid == null -> "Bagian"
                                parts.any { it.id == pid } -> friendlyPartName(pid)
                                meshes.any { it.id == pid } -> friendlyMeshName(pid)
                                else -> friendlyPartName(pid)
                            }
                            "$sideTxt $targetLabel"
                        }
                    } else {
                        "Bagian Lain..."
                    }
                    FilterChip(
                        selected = matchedPreset == null,
                        onClick = onOpenCustomAnchorPicker,
                        label = {
                            Text(
                                customTxt,
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    )
                    if (matchedPreset == null && item.drawOrderAnchor.side == DrawAnchorSide.EXACT) {
                        listOf(-5, -1, 1, 5).forEach { delta ->
                            FilterChip(
                                selected = false,
                                onClick = {
                                    val next = (item.drawOrderAnchor.value + delta).coerceIn(0f, 1000f).roundToInt().toFloat()
                                    onSetAnchor(DrawOrderAnchor(DrawAnchorSide.EXACT, null, next))
                                },
                                label = {
                                    Text(
                                        if (delta > 0) "+$delta" else "$delta",
                                        style = MaterialTheme.typography.labelSmall
                                    )
                                }
                            )
                        }
                    }
                }
            }
            val isAutoSplitArmCandidate = (item.attachTarget == AttachTarget.ARM_R || item.attachTarget == AttachTarget.ARM_L) &&
                item.targetDeformerId.isNullOrBlank() &&
                item.physicsSway == com.ecosystemku.costumestudio.model.PhysicsSwayPreset.NONE &&
                item.drawOrderAnchor.side == DrawAnchorSide.AFTER &&
                item.drawOrderAnchor.partId?.let { pid ->
                    pid.contains("arm", ignoreCase = true) &&
                        !pid.contains("hand", ignoreCase = true) &&
                        parts.any { it.id == pid }
                } == true
            if (isAutoSplitArmCandidate) {
                Text(
                    "Bahu/lengan atas otomatis diselipkan di belakang baju pada rig dengan lengan terpisah; lengan bawah tetap ikut gerak depan/belakang. Pilih Dpn Badan atau Paling Dpn bila ingin seluruh lengan di depan.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 2.dp)
                )
            }

            // 3. Kategori: Kelenturan Lipatan & Tampil Otomatis
            Text(
                "Kelenturan Lipatan & Tampil Otomatis",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 6.dp, bottom = 2.dp)
            )
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                listOf(
                    MeshPreset.LIGHT to "Lipatan Ringan",
                    MeshPreset.STANDARD to "Normal",
                    MeshPreset.DENSE to "Sangat Halus"
                ).forEach { (preset, label) ->
                    FilterChip(
                        selected = item.meshPreset == preset,
                        onClick = { onSetMesh(preset) },
                        label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                    )
                }
                if (hasVisibilityTargets) {
                    val fid = item.followVisibilityId?.takeIf { it.isNotBlank() }
                    val visLabel = if (fid != null) {
                        val baseName = if (fid.startsWith("Part", ignoreCase = true)) {
                            friendlyPartName(fid)
                        } else {
                            friendlyMeshName(fid)
                        }
                        if (item.invertFollowVisibility) "Kebalikan: $baseName" else "Ikut Tampil: $baseName"
                    } else {
                        "Ikut Tampil..."
                    }
                    FilterChip(
                        selected = fid != null,
                        onClick = onOpenVisibilityPicker,
                        label = {
                            Text(
                                visLabel,
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    )
                }
                if (hasMotionParams) {
                    val hideCount = item.hideOnMotionParamIds.size
                    FilterChip(
                        selected = hideCount > 0,
                        onClick = onOpenHideOnMotionPicker,
                        label = {
                            Text(
                                if (hideCount > 0) "Sembunyi Gerak ($hideCount)" else "Sembunyi Saat Gerak...",
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    )
                }
            }
            if (isSelected) {
                val curScale = ((item.transform.scaleX + item.transform.scaleY) * 0.5f).coerceIn(0.1f, 8f)
                val pct = (curScale * 100f).roundToInt()
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 4.dp)
                ) {
                    Text(
                        "Ukuran $pct%",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.width(68.dp)
                    )
                    IconButton(
                        onClick = { onScaleStep(0.92f) },
                        enabled = !isLocked,
                        modifier = Modifier.size(32.dp)
                    ) {
                        Icon(
                            Icons.Default.ZoomOut,
                            contentDescription = "Perkecil",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Slider(
                        value = curScale.coerceIn(0.1f, 4f),
                        onValueChange = { onSetScaleLive(it) },
                        onValueChangeFinished = { onScaleGestureEnd() },
                        enabled = !isLocked,
                        valueRange = 0.1f..4f,
                        modifier = Modifier.weight(1f)
                    )
                    IconButton(
                        onClick = { onScaleStep(1.08f) },
                        enabled = !isLocked,
                        modifier = Modifier.size(32.dp)
                    ) {
                        Icon(
                            Icons.Default.ZoomIn,
                            contentDescription = "Perbesar",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    IconButton(
                        onClick = { onRotateStep(-10f) },
                        enabled = !isLocked,
                        modifier = Modifier.size(32.dp)
                    ) {
                        Icon(
                            Icons.Default.RotateLeft,
                            contentDescription = "Putar Kiri",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    IconButton(
                        onClick = { onRotateStep(10f) },
                        enabled = !isLocked,
                        modifier = Modifier.size(32.dp)
                    ) {
                        Icon(
                            Icons.Default.RotateRight,
                            contentDescription = "Putar Kanan",
                            modifier = Modifier.size(18.dp)
                        )
                    }
                }

                // Transparansi (Opacity) + Mode Warna (Blend Mode)
                val opacityPct = (item.opacity.coerceIn(0f, 1f) * 100f).roundToInt()
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        "Jelas $opacityPct%",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.width(68.dp)
                    )
                    Slider(
                        value = item.opacity.coerceIn(0f, 1f),
                        onValueChange = { onSetOpacityLive(it) },
                        onValueChangeFinished = { onScaleGestureEnd() },
                        valueRange = 0f..1f,
                        modifier = Modifier.weight(1f)
                    )
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    Text(
                        "Mode Warna:",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    listOf(
                        ItemBlendMode.NORMAL to "Normal",
                        ItemBlendMode.ADD to "Terang (Add)",
                        ItemBlendMode.MULTIPLY to "Gelap (Multiply)"
                    ).forEach { (mode, label) ->
                        FilterChip(
                            selected = item.blendMode == mode,
                            onClick = { onSetBlendMode(mode) },
                            label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    Text(
                        "Titik Putar:",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    listOf(
                        Triple("Tengah", 0.5f, 0.5f),
                        Triple("Atas", 0.5f, 0.08f),
                        Triple("Bawah", 0.5f, 0.92f),
                        Triple("Kiri", 0.08f, 0.5f),
                        Triple("Kanan", 0.92f, 0.5f)
                    ).forEach { (label, px, py) ->
                        val isSelectedPivot =
                            kotlin.math.abs(item.transform.pivotX - px) < 0.05f &&
                                kotlin.math.abs(item.transform.pivotY - py) < 0.05f
                        FilterChip(
                            selected = isSelectedPivot,
                            enabled = !isLocked,
                            onClick = { onSetPivot(px, py) },
                            label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    Text(
                        "Ayunan Fisika:",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    listOf(
                        com.ecosystemku.costumestudio.model.PhysicsSwayPreset.NONE to "Mati",
                        com.ecosystemku.costumestudio.model.PhysicsSwayPreset.LIGHT to "Ringan",
                        com.ecosystemku.costumestudio.model.PhysicsSwayPreset.MEDIUM to "Sedang",
                        com.ecosystemku.costumestudio.model.PhysicsSwayPreset.STRONG to "Kuat"
                    ).forEach { (preset, label) ->
                        FilterChip(
                            selected = item.physicsSway == preset,
                            onClick = { onSetPhysicsSway(preset) },
                            label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ItemImportActionRow(
    onImportPng: () -> Unit,
    onImportPsd: () -> Unit,
    onOpenReferenceGuide: () -> Unit,
    onImportFullCostume: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        modifier = modifier.fillMaxWidth()
    ) {
        ItemActionTile(
            icon = Icons.Default.AddPhotoAlternate,
            label = "Gambar",
            containerColor = MaterialTheme.colorScheme.primaryContainer,
            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
            border = null,
            onClick = onImportPng,
            modifier = Modifier.weight(1f)
        )
        ItemActionTile(
            icon = Icons.Default.Layers,
            label = "File PSD",
            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            contentColor = MaterialTheme.colorScheme.onSurface,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            onClick = onImportPsd,
            modifier = Modifier.weight(1f)
        )
        ItemActionTile(
            icon = Icons.Default.PersonOutline,
            label = "Panduan",
            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            contentColor = MaterialTheme.colorScheme.onSurface,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            onClick = onOpenReferenceGuide,
            modifier = Modifier.weight(1f)
        )
        ItemActionTile(
            icon = Icons.Default.ContentCut,
            label = "Pecah",
            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            contentColor = MaterialTheme.colorScheme.onSurface,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            onClick = onImportFullCostume,
            modifier = Modifier.weight(1f)
        )
    }
}

@Composable
private fun ItemActionTile(
    icon: ImageVector,
    label: String,
    containerColor: Color,
    contentColor: Color,
    border: BorderStroke?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(10.dp),
        color = containerColor,
        border = border,
        modifier = modifier
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(2.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 4.dp, vertical = 7.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = contentColor,
                modifier = Modifier.size(18.dp)
            )
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.Medium,
                color = contentColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

