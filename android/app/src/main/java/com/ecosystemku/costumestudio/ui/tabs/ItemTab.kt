package com.ecosystemku.costumestudio.ui.tabs

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddPhotoAlternate
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Flip
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ecosystemku.costumestudio.model.AttachTarget
import com.ecosystemku.costumestudio.model.CostumeItem
import com.ecosystemku.costumestudio.model.CostumeProject
import com.ecosystemku.costumestudio.model.DrawAnchorSide
import com.ecosystemku.costumestudio.model.MeshPreset
import com.ecosystemku.costumestudio.model.ModelSummary

@Composable
fun ItemTab(
    project: CostumeProject,
    summary: ModelSummary?,
    selectedItemId: String?,
    onSelectItem: (String?) -> Unit,
    onImportPng: (Uri) -> Unit,
    onImportPsd: (Uri) -> Unit,
    onUpdateItem: (String, (CostumeItem) -> CostumeItem) -> Unit,
    onMoveOrder: (String, Int) -> Unit,
    onRemoveItem: (String) -> Unit,
    onResetTransform: () -> Unit
) {
    val pngPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onImportPng(uri)
    }
    val psdPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) onImportPsd(uri)
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp)
        ) {
            Button(
                onClick = { pngPicker.launch(arrayOf("image/png", "image/*")) },
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Default.AddPhotoAlternate, contentDescription = null)
                Spacer(Modifier.width(6.dp))
                Text("+ Tambah PNG")
            }
            OutlinedButton(
                onClick = { psdPicker.launch(arrayOf("image/vnd.adobe.photoshop", "application/octet-stream", "*/*")) },
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Default.Layers, contentDescription = null)
                Spacer(Modifier.width(6.dp))
                Text("+ Impor PSD")
            }
        }

        if (project.customItems.isEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(16.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Text(
                    "Belum ada item kostum atau aksesoris.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Text(
                    "Tambahkan PNG transparan atau file .psd berlapis.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.fillMaxSize()
            ) {
                items(project.customItems, key = { it.id }) { item ->
                    val isSelected = item.id == selectedItemId
                    ItemRowCard(
                        item = item,
                        isSelected = isSelected,
                        parts = summary?.parts?.map { it.id }.orEmpty(),
                        onSelect = { onSelectItem(if (isSelected) null else item.id) },
                        onToggleVisible = { onUpdateItem(item.id) { it.copy(visible = !it.visible) } },
                        onMoveUp = { onMoveOrder(item.id, -1) },
                        onMoveDown = { onMoveOrder(item.id, 1) },
                        onSetAttach = { target ->
                            onUpdateItem(item.id) {
                                it.copy(attachTarget = target, targetDeformerId = null)
                            }
                        },
                        onSetMesh = { preset -> onUpdateItem(item.id) { it.copy(meshPreset = preset) } },
                        onMirror = { onUpdateItem(item.id) { it.copy(mirrorX = !it.mirrorX) } },
                        onCycleDrawAnchor = { partIds ->
                            if (partIds.isNotEmpty()) {
                                onUpdateItem(item.id) { cur ->
                                    val curIdx = partIds.indexOf(cur.drawOrderAnchor.partId)
                                    val nextPart = partIds[(curIdx + 1) % partIds.size]
                                    val nextSide = if (cur.drawOrderAnchor.side == DrawAnchorSide.AFTER) {
                                        DrawAnchorSide.BEFORE
                                    } else {
                                        DrawAnchorSide.AFTER
                                    }
                                    cur.copy(
                                        drawOrderAnchor = cur.drawOrderAnchor.copy(
                                            side = nextSide,
                                            partId = nextPart
                                        )
                                    )
                                }
                            }
                        },
                        onResetTransform = onResetTransform,
                        onDelete = { onRemoveItem(item.id) }
                    )
                }
            }
        }
    }
}

@Composable
private fun ItemRowCard(
    item: CostumeItem,
    isSelected: Boolean,
    parts: List<String>,
    onSelect: () -> Unit,
    onToggleVisible: () -> Unit,
    onMoveUp: () -> Unit,
    onMoveDown: () -> Unit,
    onSetAttach: (AttachTarget) -> Unit,
    onSetMesh: (MeshPreset) -> Unit,
    onMirror: () -> Unit,
    onCycleDrawAnchor: (List<String>) -> Unit,
    onResetTransform: () -> Unit,
    onDelete: () -> Unit
) {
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
                IconButton(onClick = onToggleVisible) {
                    Icon(
                        if (item.visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                        contentDescription = "Toggle Tampil"
                    )
                }
                Text(
                    item.name,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                IconButton(onClick = onMoveUp) {
                    Icon(Icons.Default.ArrowUpward, contentDescription = "Naik Layer")
                }
                IconButton(onClick = onMoveDown) {
                    Icon(Icons.Default.ArrowDownward, contentDescription = "Turun Layer")
                }
                IconButton(onClick = onMirror) {
                    Icon(Icons.Default.Flip, contentDescription = "Mirror Horizontal")
                }
                if (isSelected) {
                    IconButton(onClick = onResetTransform) {
                        Icon(Icons.Default.RestartAlt, contentDescription = "Reset Transform")
                    }
                }
                IconButton(onClick = onDelete) {
                    Icon(Icons.Default.Delete, contentDescription = "Hapus Item")
                }
            }

            // Induk Gerak Pills
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                listOf(
                    AttachTarget.BODY to "Badan",
                    AttachTarget.HEAD to "Kepala",
                    AttachTarget.NECK to "Leher",
                    AttachTarget.ARM_L to "Lengan Ki",
                    AttachTarget.ARM_R to "Lengan Ka",
                    AttachTarget.ROOT to "Statis"
                ).forEach { (target, label) ->
                    FilterChip(
                        selected = item.attachTarget == target,
                        onClick = { onSetAttach(target) },
                        label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                    )
                }
            }

            // Kepadatan Mesh & Draw Order Anchor
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
            ) {
                listOf(
                    MeshPreset.LIGHT to "Ringan",
                    MeshPreset.STANDARD to "Standar",
                    MeshPreset.DENSE to "Halus"
                ).forEach { (preset, label) ->
                    FilterChip(
                        selected = item.meshPreset == preset,
                        onClick = { onSetMesh(preset) },
                        label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                    )
                }
                if (parts.isNotEmpty()) {
                    FilterChip(
                        selected = false,
                        onClick = { onCycleDrawAnchor(parts) },
                        label = {
                            val sideTxt = if (item.drawOrderAnchor.side == DrawAnchorSide.BEFORE) "Di Blkg" else "Di Dpn"
                            Text(
                                "$sideTxt ${item.drawOrderAnchor.partId ?: "Model"}",
                                style = MaterialTheme.typography.labelSmall
                            )
                        }
                    )
                }
            }
        }
    }
}
