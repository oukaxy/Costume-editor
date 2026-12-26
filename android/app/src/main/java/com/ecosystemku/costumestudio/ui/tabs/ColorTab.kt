package com.ecosystemku.costumestudio.ui.tabs

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Face
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.ecosystemku.costumestudio.model.ArtMeshInfo
import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.ModelSummary
import com.ecosystemku.costumestudio.model.PartInfo
import com.ecosystemku.costumestudio.model.RecolorMode
import com.ecosystemku.costumestudio.model.RecolorPresetKind
import com.ecosystemku.costumestudio.model.RecolorRule
import com.ecosystemku.costumestudio.ui.friendlyMeshName
import com.ecosystemku.costumestudio.ui.friendlyPartName
import kotlin.math.abs
import kotlin.math.roundToInt

private data class ColorSwatch(val label: String, val hue: Float, val sat: Float, val lightShift: Float = 0f)

private val HAIR_EYE_SWATCHES = listOf(
    ColorSwatch("Biru", 214f, 0.78f),
    ColorSwatch("Pirang", 42f, 0.78f, 0.08f),
    ColorSwatch("Cokelat", 26f, 0.52f, -0.06f),
    ColorSwatch("Merah", 356f, 0.76f),
    ColorSwatch("Pink", 330f, 0.72f, 0.05f),
    ColorSwatch("Ungu", 272f, 0.62f),
    ColorSwatch("Hijau", 142f, 0.62f),
    ColorSwatch("Perak", 215f, 0.08f, 0.14f)
)

private val SKIN_SWATCHES = listOf(
    ColorSwatch("Cerah", 24f, 0.62f, 0.05f),
    ColorSwatch("Netral", 26f, 0.54f, 0f),
    ColorSwatch("Sawo", 26f, 0.48f, -0.09f),
    ColorSwatch("Tan", 24f, 0.46f, -0.16f),
    ColorSwatch("Gelap", 22f, 0.36f, -0.26f)
)

@Composable
fun ColorTab(
    project: CostumeProject,
    summary: ModelSummary?,
    onUpsertPreset: (RecolorPresetKind) -> Unit,
    onAddCustomRule: () -> Unit,
    onToggleEnabled: (String) -> Unit,
    onResetRule: (String) -> Unit,
    onRemoveRule: (String) -> Unit,
    onUpdateRuleLive: (String, (RecolorRule) -> RecolorRule) -> Unit,
    onCommitGesture: () -> Unit,
    onUpdateRuleImmediate: (String, (RecolorRule) -> RecolorRule) -> Unit,
    onToggleSplitEyes: () -> Unit,
    onToggleBrowsFollowHair: (Boolean) -> Unit,
    onOpenHeadShape: () -> Unit = {}
) {
    var pickerRuleId by remember { mutableStateOf<String?>(null) }
    val rules = project.recolorRules
    val hasHairRule = rules.any { it.presetKind == RecolorPresetKind.HAIR && it.enabled }
    val hasSplitEyes = rules.any {
        it.presetKind == RecolorPresetKind.EYE_LEFT_SCREEN ||
            it.presetKind == RecolorPresetKind.EYE_RIGHT_SCREEN
    }
    val hasEyesEnabled = rules.any {
        it.enabled && (
            it.presetKind == RecolorPresetKind.EYES_BOTH ||
                it.presetKind == RecolorPresetKind.EYE_LEFT_SCREEN ||
                it.presetKind == RecolorPresetKind.EYE_RIGHT_SCREEN
            )
    }
    val hasEyesAny = hasSplitEyes || rules.any { it.presetKind == RecolorPresetKind.EYES_BOTH }

    LazyColumn(
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier.fillMaxSize()
    ) {
        item {
            OutlinedButton(
                onClick = onOpenHeadShape,
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Icon(Icons.Default.Face, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text(
                    "Bentuk & Gaya (Rambut, Telinga, Alis)",
                    maxLines = 1,
                    style = MaterialTheme.typography.labelLarge
                )
            }
        }

        item {
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                PresetChip(
                    label = "Rambut",
                    active = hasHairRule,
                    onClick = { onUpsertPreset(RecolorPresetKind.HAIR) }
                )
                PresetChip(
                    label = "Mata",
                    active = hasEyesEnabled,
                    onClick = {
                        if (hasSplitEyes) {
                            rules.filter {
                                it.presetKind == RecolorPresetKind.EYE_LEFT_SCREEN ||
                                    it.presetKind == RecolorPresetKind.EYE_RIGHT_SCREEN
                            }.filterNot { it.enabled }.forEach { onToggleEnabled(it.id) }
                        } else {
                            onUpsertPreset(RecolorPresetKind.EYES_BOTH)
                        }
                    }
                )
                PresetChip(
                    label = "Alis",
                    active = rules.any { it.presetKind == RecolorPresetKind.BROWS && it.enabled },
                    onClick = { onUpsertPreset(RecolorPresetKind.BROWS) }
                )
                PresetChip(
                    label = "Kulit",
                    active = rules.any { it.presetKind == RecolorPresetKind.SKIN && it.enabled },
                    onClick = { onUpsertPreset(RecolorPresetKind.SKIN) }
                )
                OutlinedButton(
                    onClick = onAddCustomRule,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp)
                ) {
                    Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Kustom", maxLines = 1)
                }
            }
        }

        if (hasEyesAny) {
            item {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        "Pisah Mata Kiri & Kanan",
                        style = MaterialTheme.typography.bodySmall
                    )
                    Switch(
                        checked = hasSplitEyes,
                        onCheckedChange = { onToggleSplitEyes() }
                    )
                }
            }
        }

        if (rules.isEmpty()) {
            item {
                Card(
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                        modifier = Modifier.padding(12.dp)
                    ) {
                        Text(
                            "Pilih bagian di atas untuk mulai mengubah warna.",
                            style = MaterialTheme.typography.bodyMedium,
                            fontWeight = FontWeight.Medium
                        )
                        Text(
                            "File asli karakter tidak ditimpa. Kamu selalu bisa Reset atau Undo kapan saja.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        }

        items(rules, key = { it.id }) { rule ->
            RecolorRuleCard(
                rule = rule,
                canFollowHair = hasHairRule && rule.presetKind == RecolorPresetKind.BROWS,
                onToggleEnabled = { onToggleEnabled(rule.id) },
                onReset = { onResetRule(rule.id) },
                onRemove = { onRemoveRule(rule.id) },
                onOpenTargetPicker = { pickerRuleId = rule.id },
                onUpdateLive = { transform -> onUpdateRuleLive(rule.id, transform) },
                onCommitGesture = onCommitGesture,
                onUpdateImmediate = { transform -> onUpdateRuleImmediate(rule.id, transform) },
                onToggleBrowsFollowHair = onToggleBrowsFollowHair
            )
        }
    }

    val editingRule = rules.find { it.id == pickerRuleId }
    if (editingRule != null && summary != null) {
        TargetMeshPickerDialog(
            rule = editingRule,
            parts = summary.parts,
            meshes = summary.meshes,
            onDismiss = { pickerRuleId = null },
            onApply = { partIds, meshIds, excludedIds ->
                onUpdateRuleImmediate(editingRule.id) {
                    it.copy(
                        targetPartIds = partIds,
                        targetMeshIds = meshIds,
                        excludedMeshIds = excludedIds
                    )
                }
                pickerRuleId = null
            },
            onResetAuto = {
                val sug = when (editingRule.presetKind) {
                    RecolorPresetKind.HAIR -> summary.recolorSuggestions.hair
                    RecolorPresetKind.EYES_BOTH -> summary.recolorSuggestions.eyesBoth
                    RecolorPresetKind.EYE_LEFT_SCREEN -> summary.recolorSuggestions.eyeLeftScreen
                    RecolorPresetKind.EYE_RIGHT_SCREEN -> summary.recolorSuggestions.eyeRightScreen
                    RecolorPresetKind.BROWS -> summary.recolorSuggestions.brows
                    RecolorPresetKind.SKIN -> summary.recolorSuggestions.skin
                    RecolorPresetKind.CUSTOM -> null
                }
                if (sug != null) {
                    onUpdateRuleImmediate(editingRule.id) {
                        it.copy(
                            targetPartIds = sug.partIds,
                            targetMeshIds = sug.meshIds,
                            excludedMeshIds = emptyList(),
                            sideFilter = sug.sideFilter
                        )
                    }
                }
                pickerRuleId = null
            }
        )
    }
}

@Composable
private fun PresetChip(label: String, active: Boolean, onClick: () -> Unit) {
    FilterChip(
        selected = active,
        onClick = onClick,
        label = { Text(label, maxLines = 1) }
    )
}

@Composable
private fun RecolorRuleCard(
    rule: RecolorRule,
    canFollowHair: Boolean,
    onToggleEnabled: () -> Unit,
    onReset: () -> Unit,
    onRemove: () -> Unit,
    onOpenTargetPicker: () -> Unit,
    onUpdateLive: ((RecolorRule) -> RecolorRule) -> Unit,
    onCommitGesture: () -> Unit,
    onUpdateImmediate: ((RecolorRule) -> RecolorRule) -> Unit,
    onToggleBrowsFollowHair: (Boolean) -> Unit
) {
    var showDetailFilters by remember(rule.id) { mutableStateOf(false) }
    val swatches = if (rule.presetKind == RecolorPresetKind.SKIN) SKIN_SWATCHES else HAIR_EYE_SWATCHES
    val isLinked = rule.linkedToRuleId != null
    val hasTargets = rule.targetPartIds.isNotEmpty() || rule.targetMeshIds.isNotEmpty()

    Card(
        border = if (rule.enabled) BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.4f)) else null,
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            verticalArrangement = Arrangement.spacedBy(6.dp),
            modifier = Modifier.padding(10.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth()
            ) {
                Switch(checked = rule.enabled, onCheckedChange = { onToggleEnabled() })
                Spacer(Modifier.width(8.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(rule.label, style = MaterialTheme.typography.titleSmall)
                    val targetDesc = if (hasTargets) {
                        "${rule.targetMeshIds.size + rule.targetPartIds.size} potongan target"
                    } else {
                        "Belum ada potongan terpilih — ketuk Atur Target"
                    }
                    Text(
                        targetDesc,
                        style = MaterialTheme.typography.labelSmall,
                        color = if (hasTargets) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error
                    )
                }
                IconButton(onClick = onReset) {
                    Icon(Icons.Default.RestartAlt, contentDescription = "Reset warna")
                }
                IconButton(onClick = onRemove) {
                    Icon(Icons.Default.Delete, contentDescription = "Hapus aturan")
                }
            }

            if (rule.presetKind == RecolorPresetKind.BROWS) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        if (canFollowHair) "Ikut Warna Rambut" else "Ikut Warna Rambut (aktifkan Rambut dulu)",
                        style = MaterialTheme.typography.bodySmall,
                        color = if (canFollowHair) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Switch(
                        checked = isLinked,
                        enabled = canFollowHair || isLinked,
                        onCheckedChange = { onToggleBrowsFollowHair(it) }
                    )
                }
            }

            if (!isLinked) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    swatches.forEach { sw ->
                        val swatchColor = Color.hsl(sw.hue, sw.sat, (0.52f + sw.lightShift).coerceIn(0.18f, 0.85f))
                        val isSelected = rule.mode == RecolorMode.COLORIZE &&
                            abs(rule.targetHueDeg - sw.hue) < 3f &&
                            abs(rule.targetSaturation - sw.sat) < 0.05f
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier
                                .clip(MaterialTheme.shapes.small)
                                .clickable {
                                    onUpdateImmediate {
                                        it.copy(
                                            mode = RecolorMode.COLORIZE,
                                            targetHueDeg = sw.hue,
                                            targetSaturation = sw.sat,
                                            lightnessShift = sw.lightShift
                                        )
                                    }
                                }
                                .padding(horizontal = 3.dp, vertical = 2.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(26.dp)
                                    .clip(CircleShape)
                                    .background(swatchColor)
                                    .border(
                                        width = if (isSelected) 2.dp else 1.dp,
                                        color = if (isSelected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                                        shape = CircleShape
                                    )
                            )
                            Text(sw.label, style = MaterialTheme.typography.labelSmall, maxLines = 1)
                        }
                    }
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(
                        selected = rule.mode == RecolorMode.SHIFT,
                        onClick = { onUpdateImmediate { it.copy(mode = RecolorMode.SHIFT) } },
                        label = { Text("Geser Warna", maxLines = 1) }
                    )
                    FilterChip(
                        selected = rule.mode == RecolorMode.COLORIZE,
                        onClick = { onUpdateImmediate { it.copy(mode = RecolorMode.COLORIZE) } },
                        label = { Text("Ganti Warna", maxLines = 1) }
                    )
                }

                if (rule.mode == RecolorMode.SHIFT) {
                    Text(
                        "Geser Hue: ${rule.hueShiftDeg.roundToInt()}°",
                        style = MaterialTheme.typography.labelSmall
                    )
                    Slider(
                        value = rule.hueShiftDeg,
                        valueRange = -180f..180f,
                        onValueChange = { v -> onUpdateLive { it.copy(hueShiftDeg = v) } },
                        onValueChangeFinished = onCommitGesture
                    )
                    Text(
                        "Kepekatan: ${(rule.saturationScale * 100f).roundToInt()}%",
                        style = MaterialTheme.typography.labelSmall
                    )
                    Slider(
                        value = rule.saturationScale,
                        valueRange = 0f..2f,
                        onValueChange = { v -> onUpdateLive { it.copy(saturationScale = v) } },
                        onValueChangeFinished = onCommitGesture
                    )
                } else {
                    Text(
                        "Warna (Hue): ${rule.targetHueDeg.roundToInt()}°",
                        style = MaterialTheme.typography.labelSmall
                    )
                    Slider(
                        value = rule.targetHueDeg,
                        valueRange = 0f..360f,
                        onValueChange = { v -> onUpdateLive { it.copy(targetHueDeg = v) } },
                        onValueChangeFinished = onCommitGesture
                    )
                    Text(
                        "Kepekatan: ${(rule.targetSaturation * 100f).roundToInt()}%",
                        style = MaterialTheme.typography.labelSmall
                    )
                    Slider(
                        value = rule.targetSaturation,
                        valueRange = 0f..1f,
                        onValueChange = { v -> onUpdateLive { it.copy(targetSaturation = v) } },
                        onValueChangeFinished = onCommitGesture
                    )
                }
            }

            Text(
                "Terang: ${if (rule.lightnessShift >= 0f) "+" else ""}${(rule.lightnessShift * 100f).roundToInt()}%",
                style = MaterialTheme.typography.labelSmall
            )
            Slider(
                value = rule.lightnessShift,
                valueRange = -0.6f..0.6f,
                onValueChange = { v -> onUpdateLive { it.copy(lightnessShift = v) } },
                onValueChangeFinished = onCommitGesture
            )

            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.fillMaxWidth()
            ) {
                OutlinedButton(
                    onClick = onOpenTargetPicker,
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(Icons.Default.Tune, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Atur Potongan Target", maxLines = 1)
                }
                TextButton(onClick = { showDetailFilters = !showDetailFilters }) {
                    Text("Filter", maxLines = 1)
                    Icon(
                        if (showDetailFilters) Icons.Default.ExpandLess else Icons.Default.ExpandMore,
                        contentDescription = null
                    )
                }
            }

            if (showDetailFilters) {
                HorizontalDivider()
                Text(
                    "Min Kepekatan: ${(rule.minSaturation * 100f).roundToInt()}%",
                    style = MaterialTheme.typography.labelSmall
                )
                Slider(
                    value = rule.minSaturation,
                    valueRange = 0f..0.6f,
                    onValueChange = { v -> onUpdateLive { it.copy(minSaturation = v) } },
                    onValueChangeFinished = onCommitGesture
                )
                Text(
                    "Min Terang: ${(rule.minLightness * 100f).roundToInt()}%",
                    style = MaterialTheme.typography.labelSmall
                )
                Slider(
                    value = rule.minLightness,
                    valueRange = 0f..0.5f,
                    onValueChange = { v -> onUpdateLive { it.copy(minLightness = v) } },
                    onValueChangeFinished = onCommitGesture
                )
                Text(
                    "Maks Terang (jaga putih mata/kilau): ${(rule.maxLightness * 100f).roundToInt()}%",
                    style = MaterialTheme.typography.labelSmall
                )
                Slider(
                    value = rule.maxLightness,
                    valueRange = 0.5f..1f,
                    onValueChange = { v -> onUpdateLive { it.copy(maxLightness = v) } },
                    onValueChangeFinished = onCommitGesture
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text("Tepi:", style = MaterialTheme.typography.labelSmall)
                    listOf(0, 1, 2).forEach { px ->
                        FilterChip(
                            selected = rule.edgeExpandPx == px,
                            onClick = { onUpdateImmediate { it.copy(edgeExpandPx = px) } },
                            label = { Text("${px}px") }
                        )
                    }
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("Lindungi UV Bersama", style = MaterialTheme.typography.bodySmall)
                    Switch(
                        checked = rule.protectSharedUv,
                        onCheckedChange = { checked ->
                            onUpdateImmediate { it.copy(protectSharedUv = checked) }
                        }
                    )
                }
            }
        }
    }
}

@Composable
private fun TargetMeshPickerDialog(
    rule: RecolorRule,
    parts: List<PartInfo>,
    meshes: List<ArtMeshInfo>,
    onDismiss: () -> Unit,
    onApply: (partIds: List<String>, meshIds: List<String>, excludedIds: List<String>) -> Unit,
    onResetAuto: () -> Unit
) {
    var query by remember { mutableStateOf("") }
    var selectedParts by remember(rule.id) { mutableStateOf(rule.targetPartIds.toSet()) }
    var selectedMeshes by remember(rule.id) { mutableStateOf(rule.targetMeshIds.toSet()) }
    var excludedMeshes by remember(rule.id) { mutableStateOf(rule.excludedMeshIds.toSet()) }

    val filteredMeshes = remember(meshes, query) {
        val q = query.trim().lowercase()
        if (q.isEmpty()) {
            meshes
        } else {
            meshes.filter {
                it.id.lowercase().contains(q) || friendlyMeshName(it.id).lowercase().contains(q)
            }
        }
    }
    val filteredParts = remember(parts, query) {
        val q = query.trim().lowercase()
        if (q.isEmpty()) {
            parts
        } else {
            parts.filter {
                it.id.lowercase().contains(q) || friendlyPartName(it.id).lowercase().contains(q)
            }
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Target: ${rule.label}") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                    placeholder = { Text("Cari nama bagian atau potongan") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                if (rule.presetKind != RecolorPresetKind.CUSTOM) {
                    TextButton(onClick = onResetAuto) {
                        Text("Gunakan Deteksi Otomatis")
                    }
                }
                LazyColumn(modifier = Modifier.heightIn(max = 300.dp)) {
                    if (filteredParts.isNotEmpty()) {
                        item {
                            Text(
                                "Bagian Utuh (Part)",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.padding(vertical = 4.dp)
                            )
                        }
                        items(filteredParts, key = { "part_${it.index}" }) { part ->
                            val checked = part.id in selectedParts
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        selectedParts = if (checked) selectedParts - part.id else selectedParts + part.id
                                    }
                                    .padding(vertical = 2.dp)
                            ) {
                                Checkbox(
                                    checked = checked,
                                    onCheckedChange = {
                                        selectedParts = if (it) selectedParts + part.id else selectedParts - part.id
                                    }
                                )
                                Text(friendlyPartName(part.id), style = MaterialTheme.typography.bodySmall)
                            }
                        }
                    }
                    if (filteredMeshes.isNotEmpty()) {
                        item {
                            Text(
                                "Potongan (ArtMesh)",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.padding(top = 8.dp, bottom = 4.dp)
                            )
                        }
                        items(filteredMeshes, key = { "mesh_${it.index}" }) { mesh ->
                            val inSelectedPart = isMeshInSelectedParts(mesh, parts, selectedParts)
                            val checked = computeEffectiveMeshChecked(
                                meshId = mesh.id,
                                inSelectedPart = inSelectedPart,
                                selectedMeshes = selectedMeshes,
                                excludedMeshes = excludedMeshes
                            )
                            val onToggle: (Boolean) -> Unit = { turnOn ->
                                val (nextSel, nextExc) = toggleTargetMeshSelection(
                                    meshId = mesh.id,
                                    inSelectedPart = inSelectedPart,
                                    turnOn = turnOn,
                                    selectedMeshes = selectedMeshes,
                                    excludedMeshes = excludedMeshes
                                )
                                selectedMeshes = nextSel
                                excludedMeshes = nextExc
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onToggle(!checked) }
                                    .padding(vertical = 2.dp)
                            ) {
                                Checkbox(
                                    checked = checked,
                                    onCheckedChange = onToggle
                                )
                                Column {
                                    Text(friendlyMeshName(mesh.id), style = MaterialTheme.typography.bodySmall)
                                    val sub = if (inSelectedPart && !checked) {
                                        "${mesh.id} (dikecualikan)"
                                    } else {
                                        mesh.id
                                    }
                                    Text(
                                        sub,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(onClick = { onApply(selectedParts.toList(), selectedMeshes.toList(), excludedMeshes.toList()) }) {
                Text("Terapkan")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Batal")
            }
        }
    )
}

internal fun isMeshInSelectedParts(
    mesh: ArtMeshInfo,
    parts: List<PartInfo>,
    selectedParts: Set<String>
): Boolean {
    if (selectedParts.isEmpty()) return false
    val partsByIndex = parts.associateBy { it.index }
    var cur = mesh.parentPart
    var hops = 0
    while (cur != null && hops < 32) {
        val part = partsByIndex[cur] ?: break
        if (part.id in selectedParts) return true
        cur = part.parentPart
        hops += 1
    }
    return false
}

internal fun computeEffectiveMeshChecked(
    meshId: String,
    inSelectedPart: Boolean,
    selectedMeshes: Set<String>,
    excludedMeshes: Set<String>
): Boolean = (meshId in selectedMeshes || inSelectedPart) && meshId !in excludedMeshes

internal fun toggleTargetMeshSelection(
    meshId: String,
    inSelectedPart: Boolean,
    turnOn: Boolean,
    selectedMeshes: Set<String>,
    excludedMeshes: Set<String>
): Pair<Set<String>, Set<String>> {
    return if (turnOn) {
        val nextExc = excludedMeshes - meshId
        val nextSel = if (inSelectedPart) selectedMeshes else selectedMeshes + meshId
        nextSel to nextExc
    } else {
        val nextSel = selectedMeshes - meshId
        val nextExc = if (inSelectedPart) excludedMeshes + meshId else excludedMeshes - meshId
        nextSel to nextExc
    }
}
