package com.ecosystemku.costumestudio.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddPhotoAlternate
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ContentCut
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Face
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.delay
import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.EarShapePreset
import com.ecosystemku.costumestudio.model.HeadShapeAdjustments
import com.ecosystemku.costumestudio.model.HeadShapeCapabilities
import com.ecosystemku.costumestudio.model.ModelSummary
import java.util.Locale
import kotlin.math.roundToInt

enum class HeadSwapSlot(val displayLabel: String) {
    HAIR_BACK("Rambut Belakang"),
    HAIR_SIDE("Rambut Samping"),
    HAIR_BANGS("Poni"),
    EAR_LEFT_SCREEN("Telinga (Kiri)"),
    EAR_RIGHT_SCREEN("Telinga (Kanan)"),
    BROW_LEFT_SCREEN("Alis (Kiri)"),
    BROW_RIGHT_SCREEN("Alis (Kanan)")
}

private val HEAD_SWAP_PART_TOKENS = setOf(
    "hair", "fronthair", "sidehair", "backhair", "kami", "bang", "bangs", "poni", "ahoge",
    "ear", "ears", "earr", "earl", "mimi",
    "brow", "brows", "eyebrow", "eyebrows", "browr", "browl", "mayu"
)

private val HEAD_SWAP_PART_EXCLUDES = setOf(
    "earring", "earrings", "pierce", "tear", "heart", "wear", "footwear", "headgear", "spear",
    "gear", "ribbon", "pin", "clip", "hat", "acc", "ornament"
)

internal fun splitIdTokens(raw: String): List<String> {
    val out = mutableListOf<String>()
    val cur = StringBuilder()
    var prevLowerOrDigit = false
    for (i in raw.indices) {
        val ch = raw[i]
        if (!ch.isLetterOrDigit() || ch.code > 127) {
            if (cur.isNotEmpty()) {
                out.add(cur.toString())
                cur.setLength(0)
            }
            prevLowerOrDigit = false
            continue
        }
        val nextIsLower = i + 1 < raw.length && raw[i + 1] in 'a'..'z'
        if (ch in 'A'..'Z' && cur.isNotEmpty() && (prevLowerOrDigit || nextIsLower)) {
            out.add(cur.toString())
            cur.setLength(0)
        }
        cur.append(ch.lowercaseChar())
        prevLowerOrDigit = ch in 'a'..'z' || ch in '0'..'9'
    }
    if (cur.isNotEmpty()) out.add(cur.toString())
    return out
}

internal fun isHeadSwapPartId(partId: String): Boolean {
    val tokens = splitIdTokens(partId)
    if (tokens.any { it in HEAD_SWAP_PART_EXCLUDES }) return false
    return tokens.any { it in HEAD_SWAP_PART_TOKENS }
}

internal fun formatBrowOffsetLabel(value: Float, maxBrowOffsetY: Float): String {
    return if (maxBrowOffsetY < 5f) {
        "Tinggi Alis: ${String.format(Locale.US, "%+.2f", value)}"
    } else {
        "Tinggi Alis: ${if (value >= 0f) "+" else ""}${value.roundToInt()}"
    }
}

@Composable
fun HeadSwapSheet(
    project: CostumeProject,
    summary: ModelSummary?,
    onUpdateHeadShapeLive: ((HeadShapeAdjustments) -> HeadShapeAdjustments) -> Unit,
    onCommitHeadShapeGesture: () -> Unit,
    onUpdateHeadShapeImmediate: ((HeadShapeAdjustments) -> HeadShapeAdjustments) -> Unit,
    onResetHeadShape: () -> Unit,
    onRestoreOriginalHeadMeshes: () -> Unit,
    onToggleHideOriginalHair: (Boolean) -> Unit,
    onOpenHeadGuide: () -> Unit,
    onRequestPickHeadSplitter: (Boolean) -> Unit,
    onRequestPickHeadSwapPng: (HeadSwapSlot, Boolean) -> Unit,
    onDismiss: () -> Unit
) {
    val caps = summary?.headShapeCapabilities ?: HeadShapeCapabilities()
    val adj = project.headShape ?: HeadShapeAdjustments()
    val maxBrowOffsetY = remember(summary) { computeMaxBrowOffsetY(summary) }
    var autoHideOriginal by rememberSaveable { mutableStateOf(true) }

    val allHairHidden = caps.hairMeshIds.isNotEmpty() && caps.hairMeshIds.all { it in project.hiddenMeshIds }
    val anyHeadHidden = remember(project.hiddenMeshIds, project.hiddenPartIds, caps) {
        val tracked = (caps.hairMeshIds + caps.earRMeshIds + caps.earLMeshIds + caps.browRMeshIds + caps.browLMeshIds).toSet()
        project.hiddenMeshIds.any { it in tracked } || project.hiddenPartIds.any(::isHeadSwapPartId)
    }

    fun launchSlot(slot: HeadSwapSlot) {
        onRequestPickHeadSwapPng(slot, autoHideOriginal)
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            tonalElevation = 6.dp,
            modifier = Modifier
                .fillMaxWidth(0.95f)
                .fillMaxHeight(0.86f)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Default.Face, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text(
                            "Bentuk Kepala & Gaya",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Default.Close, contentDescription = "Tutup")
                    }
                }

                Column(
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier
                        .weight(1f)
                        .verticalScroll(rememberScrollState())
                        .padding(vertical = 6.dp)
                ) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Button(
                            onClick = onOpenHeadGuide,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("Panduan Kepala", maxLines = 1)
                        }
                        OutlinedButton(
                            onClick = { onRequestPickHeadSplitter(autoHideOriginal) },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                            modifier = Modifier.weight(1f)
                        ) {
                            Icon(Icons.Default.ContentCut, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("Pecah Kepala", maxLines = 1)
                        }
                    }
                    if (anyHeadHidden) {
                        OutlinedButton(
                            onClick = onRestoreOriginalHeadMeshes,
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text("Pulihkan Asli", maxLines = 1)
                        }
                    }

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                "Otomatis sembunyikan bagian asli",
                                style = MaterialTheme.typography.bodySmall,
                                fontWeight = FontWeight.Medium
                            )
                            Text(
                                "Bisa selalu dimunculkan lagi lewat tab Bagian atau Pulihkan Asli.",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Spacer(Modifier.width(8.dp))
                        Switch(
                            checked = autoHideOriginal,
                            onCheckedChange = { autoHideOriginal = it }
                        )
                    }

                    HorizontalDivider()

                    SectionHeader("Gaya Rambut (Ganti PNG)")
                    Text(
                        "Lapisan otomatis dipisah (Belakang, Samping, Poni) dengan ayunan fisika ringan. Untuk rambut panjang lewat bahu, pakai Panduan Full Karakter — Pecah Kepala otomatis menyesuaikan.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        SwapActionButton("Tambah Poni") { launchSlot(HeadSwapSlot.HAIR_BANGS) }
                        SwapActionButton("Tambah Samping") { launchSlot(HeadSwapSlot.HAIR_SIDE) }
                        SwapActionButton("Tambah Belakang") { launchSlot(HeadSwapSlot.HAIR_BACK) }
                    }
                    if (caps.hairMeshIds.isNotEmpty()) {
                        OutlinedButton(
                            onClick = { onToggleHideOriginalHair(!allHairHidden) },
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text(
                                if (allHairHidden) "Tampilkan Semua Rambut Asli" else "Sembunyikan Semua Rambut Asli",
                                style = MaterialTheme.typography.labelMedium
                            )
                        }
                    }
                    HeadSwapPromptBox(
                        sectionKey = "hair",
                        slots = listOf(
                            HeadSwapSlot.HAIR_BANGS to "Poni",
                            HeadSwapSlot.HAIR_SIDE to "Samping",
                            HeadSwapSlot.HAIR_BACK to "Belakang"
                        ),
                        tipText = "Lampirkan bersama Panduan Fokus Kepala (Latar Putih Polos), lalu ubah teks [...]."
                    )

                    HorizontalDivider()

                    SectionHeader("Bentuk Telinga")
                    if (caps.supportsEarDeform) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState())
                        ) {
                            val presets = listOf(
                                EarShapePreset.NONE to "Asli",
                                EarShapePreset.ELF_POINTED to "Elf Lancip",
                                EarShapePreset.LONG_ELF to "Elf Panjang",
                                EarShapePreset.ROUND_SMALL to "Bulat Kecil"
                            )
                            presets.forEach { (preset, label) ->
                                FilterChip(
                                    selected = adj.earPreset == preset,
                                    onClick = { onUpdateHeadShapeImmediate { it.copy(earPreset = preset) } },
                                    label = { Text(label, maxLines = 1) }
                                )
                            }
                        }

                        LabeledSlider(
                            label = "Lebar Telinga: ${(adj.earScaleX * 100f).roundToInt()}%",
                            value = adj.earScaleX,
                            valueRange = 0.6f..1.6f,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(earScaleX = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                        LabeledSlider(
                            label = "Panjang Telinga: ${(adj.earScaleY * 100f).roundToInt()}%",
                            value = adj.earScaleY,
                            valueRange = 0.6f..1.6f,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(earScaleY = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                        LabeledSlider(
                            label = "Tarikan Ujung: ${(adj.earTipPull * 100f).roundToInt()}%",
                            value = adj.earTipPull,
                            valueRange = -0.3f..1.2f,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(earTipPull = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                        LabeledSlider(
                            label = "Sudut Kemiringan: ${adj.earAngleDeg.roundToInt()}°",
                            value = adj.earAngleDeg,
                            valueRange = -30f..30f,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(earAngleDeg = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                    } else {
                        Card(
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(
                                "Telinga menyatu dengan wajah pada model ini, jadi tidak bisa ditarik langsung agar pipi tidak ikut berubah. Gunakan tombol Ganti PNG Telinga di bawah.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(10.dp)
                            )
                        }
                    }
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        SwapActionButton("Telinga Kiri Layar") { launchSlot(HeadSwapSlot.EAR_LEFT_SCREEN) }
                        SwapActionButton("Telinga Kanan Layar") { launchSlot(HeadSwapSlot.EAR_RIGHT_SCREEN) }
                    }
                    Text(
                        "Titik putar otomatis di pangkal telinga. Pasang satu sisi lalu pakai Duplikat & Cermin di tab Item untuk sisi satunya.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    HeadSwapPromptBox(
                        sectionKey = "ear",
                        slots = listOf(
                            HeadSwapSlot.EAR_LEFT_SCREEN to "Telinga Kiri",
                            HeadSwapSlot.EAR_RIGHT_SCREEN to "Telinga Kanan"
                        ),
                        tipText = "Cukup generate 1 sisi lalu pakai Duplikat & Cermin di tab Item."
                    )

                    HorizontalDivider()

                    SectionHeader("Bentuk Alis")
                    if (caps.supportsBrowOffset) {
                        Text(
                            "Perubahan ditanam langsung ke bentuk alis asli sehingga tidak tertimpa saat karakter bergerak atau berekspresi.",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        LabeledSlider(
                            label = formatBrowOffsetLabel(adj.browOffsetY, maxBrowOffsetY),
                            value = adj.browOffsetY.coerceIn(-maxBrowOffsetY, maxBrowOffsetY),
                            valueRange = -maxBrowOffsetY..maxBrowOffsetY,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(browOffsetY = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                        LabeledSlider(
                            label = "Sudut Alis: ${adj.browAngleDeg.roundToInt()}°",
                            value = adj.browAngleDeg,
                            valueRange = -30f..30f,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(browAngleDeg = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                        LabeledSlider(
                            label = "Ketebalan Alis: ${(adj.browThicknessScale * 100f).roundToInt()}%",
                            value = adj.browThicknessScale,
                            valueRange = 0.5f..2.0f,
                            onValueChange = { v -> onUpdateHeadShapeLive { it.copy(browThicknessScale = v) } },
                            onValueChangeFinished = onCommitHeadShapeGesture
                        )
                    } else {
                        Card(
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(
                                "Alis terpisah tidak terdeteksi otomatis. Kamu tetap bisa memasang PNG alis baru di bawah.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(10.dp)
                            )
                        }
                    }
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        SwapActionButton("Alis Kiri Layar") { launchSlot(HeadSwapSlot.BROW_LEFT_SCREEN) }
                        SwapActionButton("Alis Kanan Layar") { launchSlot(HeadSwapSlot.BROW_RIGHT_SCREEN) }
                    }
                    HeadSwapPromptBox(
                        sectionKey = "brow",
                        slots = listOf(
                            HeadSwapSlot.BROW_LEFT_SCREEN to "Alis Kiri",
                            HeadSwapSlot.BROW_RIGHT_SCREEN to "Alis Kanan"
                        ),
                        tipText = "Lampirkan bersama Panduan Fokus Kepala agar warna & ketebalan garis serasi."
                    )
                }

                HorizontalDivider()
                Row(
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp)
                ) {
                    TextButton(
                        onClick = onResetHeadShape,
                        enabled = project.headShape != null
                    ) {
                        Icon(Icons.Default.RestartAlt, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Reset Bentuk")
                    }
                    Button(onClick = onDismiss) {
                        Text("Selesai")
                    }
                }
            }
        }
    }
}

@Composable
private fun SectionHeader(title: String) {
    Text(
        title,
        style = MaterialTheme.typography.titleSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.primary
    )
}

@Composable
private fun SwapActionButton(label: String, onClick: () -> Unit) {
    OutlinedButton(
        onClick = onClick,
        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
    ) {
        Icon(Icons.Default.AddPhotoAlternate, contentDescription = null, modifier = Modifier.size(16.dp))
        Spacer(Modifier.width(4.dp))
        Text(label, maxLines = 1, style = MaterialTheme.typography.labelMedium)
    }
}

@Composable
private fun LabeledSlider(
    label: String,
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit
) {
    Column {
        Text(label, style = MaterialTheme.typography.labelSmall)
        Slider(
            value = value.coerceIn(valueRange.start, valueRange.endInclusive),
            valueRange = valueRange,
            onValueChange = onValueChange,
            onValueChangeFinished = onValueChangeFinished
        )
    }
}

internal fun computeMaxBrowOffsetY(summary: ModelSummary?): Float {
    val headHeight = summary?.parts
        ?.firstOrNull { it.id.equals("PartHead", ignoreCase = true) && it.height > 0f }
        ?.height
        ?: summary?.parts
            ?.firstOrNull { it.id.contains("face", ignoreCase = true) && it.height > 0f }
            ?.height
        ?: summary?.canvas?.height?.times(0.25f)
        ?: 120f
    return (headHeight * 0.22f).coerceAtLeast(0.05f)
}

@Composable
private fun HeadSwapPromptBox(
    sectionKey: String,
    slots: List<Pair<HeadSwapSlot, String>>,
    tipText: String
) {
    val clipboard = LocalClipboardManager.current
    var expanded by rememberSaveable(sectionKey) { mutableStateOf(false) }
    var selectedSlotName by rememberSaveable(sectionKey) { mutableStateOf(slots.first().first.name) }
    var copiedTick by remember(sectionKey) { mutableStateOf(0) }

    val selectedSlot = slots.firstOrNull { it.first.name == selectedSlotName }?.first ?: slots.first().first
    val promptText = remember(selectedSlot) { buildHeadSwapBasePrompt(selectedSlot) }

    LaunchedEffect(copiedTick) {
        if (copiedTick > 0) {
            delay(1800L)
            copiedTick = 0
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        TextButton(
            onClick = { expanded = !expanded },
            contentPadding = PaddingValues(horizontal = 4.dp, vertical = 0.dp)
        ) {
            Icon(Icons.Default.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
            Spacer(Modifier.width(6.dp))
            Text("Prompt Generate AI", style = MaterialTheme.typography.labelMedium)
            Icon(
                if (expanded) Icons.Default.ExpandLess else Icons.Default.ExpandMore,
                contentDescription = null,
                modifier = Modifier.size(18.dp)
            )
        }

        if (expanded) {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.padding(10.dp)
                ) {
                    Text(
                        tipText,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        slots.forEach { (slot, label) ->
                            FilterChip(
                                selected = slot == selectedSlot,
                                onClick = {
                                    selectedSlotName = slot.name
                                    copiedTick = 0
                                },
                                label = { Text(label, maxLines = 1, style = MaterialTheme.typography.labelSmall) }
                            )
                        }
                    }
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            promptText,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(10.dp)
                        )
                    }
                    Button(
                        onClick = {
                            clipboard.setText(AnnotatedString(promptText))
                            copiedTick += 1
                        },
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Icon(
                            if (copiedTick > 0) Icons.Default.Check else Icons.Default.ContentCopy,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            if (copiedTick > 0) "Prompt Tersalin!" else "Salin Prompt ${selectedSlot.displayLabel}",
                            maxLines = 1
                        )
                    }
                }
            }
        }
    }
}

internal fun buildHeadSwapBasePrompt(slot: HeadSwapSlot): String {
    val renderStyle = "Render style matching the original 2D anime Live2D character: smooth, matte, clean surface " +
        "with zero photo grain or canvas texture; thin, neat, uniform colored lineart matching the material " +
        "(no thick pure-black outlines); clean 2-step anime cel shading with soft subtle airbrush gradients; " +
        "neutral even front-top lighting with no dramatic rim light or colored background bounce light; " +
        "simplified graphic shapes optimized for 2D Live2D mesh rigging and warping."
    val anti3dAndBg = "Flat 2D front view only — do NOT create 3D perspective depth, heavy inner shadows, or cast shadows. " +
        "Draw ONLY this isolated part on a pure solid flat white background (#FFFFFF) with no text, no watermark, and no cropping."
    val consistency = "Make ONLY the requested edit. Strictly preserve the exact proportions, scale, placement, " +
        "head angle, pose, and original image dimensions of the attached head guide so this layer drops in perfectly aligned."

    return when (slot) {
        HeadSwapSlot.HAIR_BANGS ->
            "Front bangs / fringe hair layer only for a 2D anime Live2D model: [style, e.g. wispy layered bangs, blunt hime bangs, parted left] " +
                "in [hair color], with clean simple anime hair highlight bands. " +
                "Align strictly to the forehead and hairline of the attached head guide while keeping the eyes visible underneath. " +
                "Flat 2D front-facing hair strands only — do NOT cast shadow onto the forehead or face. " +
                "Do NOT draw face, eyes, eyebrows, ears, neck, side locks, back hair, or clothes. " +
                "$renderStyle $anti3dAndBg $consistency"
        HeadSwapSlot.HAIR_SIDE ->
            "Left and right side hair locks only framing the cheeks/temples for a 2D anime Live2D model: " +
                "[style & length, e.g. cheek-length curved sidelocks, shoulder-length wavy strands] in [hair color], " +
                "with clean simple anime hair highlight bands. " +
                "Align strictly to the temples of the attached head guide. " +
                "Flat 2D front-facing hair strands only — do NOT cast shadow onto the cheeks or neck. " +
                "Do NOT draw face, eyes, eyebrows, ears, front bangs, neck, back hair, or clothes. " +
                "$renderStyle $anti3dAndBg $consistency"
        HeadSwapSlot.HAIR_BACK ->
            "Back hair mass only for a 2D anime Live2D model: " +
                "[style & length, e.g. long straight hair, fluffy bob, twin tails] in [hair color], " +
                "with clean simple anime hair shading. " +
                "Draw the solid flat 2D back hair silhouette aligned behind the head of the attached guide, " +
                "keeping the center fully filled (no empty hole) so nothing tears when the head turns. " +
                "Do NOT draw face, eyes, eyebrows, ears, front bangs, side locks, or clothes. " +
                "$renderStyle $anti3dAndBg $consistency"
        HeadSwapSlot.EAR_LEFT_SCREEN ->
            "Single isolated ear for the LEFT side of the character's head on screen: " +
                "[ear type, e.g. pointed elf ear, long elf ear, rounded human ear, animal ear] in [skin/fur color matching the attached guide]. " +
                "Smooth matte skin/fur surface with simplified clean inner ear lines and zero deep 3D cavity shading. " +
                "The outer tip points LEFT and the straight clean inner attachment edge faces the RIGHT edge with generous padding so it pivots naturally at the base. " +
                "Do NOT draw the head, face, hair, earrings, or the other ear. " +
                "$renderStyle $anti3dAndBg $consistency"
        HeadSwapSlot.EAR_RIGHT_SCREEN ->
            "Single isolated ear for the RIGHT side of the character's head on screen: " +
                "[ear type, e.g. pointed elf ear, long elf ear, rounded human ear, animal ear] in [skin/fur color matching the attached guide]. " +
                "Smooth matte skin/fur surface with simplified clean inner ear lines and zero deep 3D cavity shading. " +
                "The outer tip points RIGHT and the straight clean inner attachment edge faces the LEFT edge with generous padding so it pivots naturally at the base. " +
                "Do NOT draw the head, face, hair, earrings, or the other ear. " +
                "$renderStyle $anti3dAndBg $consistency"
        HeadSwapSlot.BROW_LEFT_SCREEN ->
            "Single isolated eyebrow for the LEFT side of the screen: " +
                "[shape & thickness, e.g. thin arched brow, thick straight brow, sharp serious brow] in [brow/hair color], " +
                "matching the exact horizontal placement, width, angle, and thin colored lineart weight of the attached head guide. " +
                "Clean flat 2D graphic brow stroke with zero 3D shading or shadow underneath. " +
                "Do NOT draw eyes, eyelashes, face skin, hair, or the other eyebrow. " +
                "$renderStyle $anti3dAndBg $consistency"
        HeadSwapSlot.BROW_RIGHT_SCREEN ->
            "Single isolated eyebrow for the RIGHT side of the screen: " +
                "[shape & thickness, e.g. thin arched brow, thick straight brow, sharp serious brow] in [brow/hair color], " +
                "matching the exact horizontal placement, width, angle, and thin colored lineart weight of the attached head guide. " +
                "Clean flat 2D graphic brow stroke with zero 3D shading or shadow underneath. " +
                "Do NOT draw eyes, eyelashes, face skin, hair, or the other eyebrow. " +
                "$renderStyle $anti3dAndBg $consistency"
    }
}
