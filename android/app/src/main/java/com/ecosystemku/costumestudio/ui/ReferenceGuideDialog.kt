package com.ecosystemku.costumestudio.ui

import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Download
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

data class PendingReferenceGuide(
    val guidePngPath: String,
    val previewBitmap: Bitmap,
    val imageWidth: Int,
    val imageHeight: Int,
    val applyHiddenParts: Boolean,
    val solidWhiteBg: Boolean,
    val useAPose: Boolean = false,
    val aPoseSupported: Boolean = true,
    val headOnly: Boolean = false,
    val savedMessage: String? = null
)

@Composable
fun ReferenceGuideDialog(
    projectName: String,
    guide: PendingReferenceGuide,
    onUpdateOptions: (applyHiddenParts: Boolean, solidWhiteBg: Boolean, useAPose: Boolean, headOnly: Boolean) -> Unit,
    onSaveToUri: (Uri) -> Unit,
    onDismiss: () -> Unit
) {
    val imageBitmap = remember(guide.previewBitmap) { guide.previewBitmap.asImageBitmap() }
    val safeName = remember(projectName) {
        projectName.replace(Regex("[^a-zA-Z0-9_-]"), "_").ifBlank { "karakter" }
    }
    val saveLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("image/png")
    ) { uri ->
        if (uri != null) onSaveToUri(uri)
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
                .fillMaxHeight(0.88f)
        ) {
            Column(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier
                    .fillMaxSize()
                    .padding(14.dp)
            ) {
                Text(
                    if (guide.headOnly) "Simpan Panduan Fokus Kepala" else "Simpan Panduan Full Karakter",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    if (guide.headOnly) {
                        "Close-up kepala (${guide.imageWidth} × ${guide.imageHeight} px) untuk menggambar gaya rambut, telinga, atau alis baru. Impor hasilnya lewat tombol Pecah Kepala di panel Bentuk & Gaya."
                    } else {
                        "Ukuran gambar terkunci (${guide.imageWidth} × ${guide.imageHeight} px). Pakai gambar ini sebagai acuan di AI agar ukuran & pose kostum pas, lalu impor hasilnya lewat tombol Pecah Full Kostum."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    FilterChip(
                        selected = !guide.headOnly,
                        onClick = {
                            if (guide.headOnly) {
                                onUpdateOptions(guide.applyHiddenParts, guide.solidWhiteBg, guide.useAPose, false)
                            }
                        },
                        label = { Text("Full Karakter", style = MaterialTheme.typography.labelSmall) }
                    )
                    FilterChip(
                        selected = guide.headOnly,
                        onClick = {
                            if (!guide.headOnly) {
                                onUpdateOptions(guide.applyHiddenParts, guide.solidWhiteBg, false, true)
                            }
                        },
                        label = { Text("Fokus Kepala (Rambut/Telinga)", style = MaterialTheme.typography.labelSmall) }
                    )
                }

                if (!guide.headOnly) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        FilterChip(
                            selected = !guide.useAPose,
                            onClick = {
                                if (guide.useAPose) {
                                    onUpdateOptions(guide.applyHiddenParts, guide.solidWhiteBg, false, false)
                                }
                            },
                            label = { Text("Pose Normal", style = MaterialTheme.typography.labelSmall) }
                        )
                        FilterChip(
                            selected = guide.useAPose,
                            enabled = guide.aPoseSupported || guide.useAPose,
                            onClick = {
                                if (!guide.useAPose) {
                                    onUpdateOptions(guide.applyHiddenParts, guide.solidWhiteBg, true, false)
                                }
                            },
                            label = { Text("A-Pose (Lengan Terbuka)", style = MaterialTheme.typography.labelSmall) }
                        )
                    }
                }

                if (guide.useAPose && !guide.headOnly) {
                    Text(
                        "A-Pose membuka lengan agar baju lengan tidak menabrak rok. Saat impor lewat Pecah Full Kostum, lengan otomatis diputar balik ke pose normal.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    FilterChip(
                        selected = !guide.applyHiddenParts,
                        onClick = {
                            if (guide.applyHiddenParts) {
                                onUpdateOptions(false, guide.solidWhiteBg, guide.useAPose, guide.headOnly)
                            }
                        },
                        label = { Text("Karakter Utuh", style = MaterialTheme.typography.labelSmall) }
                    )
                    FilterChip(
                        selected = guide.applyHiddenParts,
                        onClick = {
                            if (!guide.applyHiddenParts) {
                                onUpdateOptions(true, guide.solidWhiteBg, guide.useAPose, guide.headOnly)
                            }
                        },
                        label = { Text("Sesuai Bagian Asli", style = MaterialTheme.typography.labelSmall) }
                    )
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    FilterChip(
                        selected = guide.solidWhiteBg,
                        onClick = {
                            if (!guide.solidWhiteBg) {
                                onUpdateOptions(guide.applyHiddenParts, true, guide.useAPose, guide.headOnly)
                            }
                        },
                        label = { Text("Latar Putih Polos (Cocok AI)", style = MaterialTheme.typography.labelSmall) }
                    )
                    FilterChip(
                        selected = !guide.solidWhiteBg,
                        onClick = {
                            if (guide.solidWhiteBg) {
                                onUpdateOptions(guide.applyHiddenParts, false, guide.useAPose, guide.headOnly)
                            }
                        },
                        label = { Text("Latar Transparan", style = MaterialTheme.typography.labelSmall) }
                    )
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawRect(color = Color(0xFF14171D))
                        val pad = 16f
                        val availW = max(1f, size.width - pad * 2f)
                        val availH = max(1f, size.height - pad * 2f)
                        val iw = max(1f, guide.previewBitmap.width.toFloat())
                        val ih = max(1f, guide.previewBitmap.height.toFloat())
                        val scale = min(availW / iw, availH / ih)
                        val dw = iw * scale
                        val dh = ih * scale
                        val ox = (size.width - dw) * 0.5f
                        val oy = (size.height - dh) * 0.5f

                        if (!guide.solidWhiteBg) {
                            val tile = 16f
                            val cols = max(1, (dw / tile).toInt() + 1)
                            val rows = max(1, (dh / tile).toInt() + 1)
                            for (r in 0 until rows) {
                                val y0 = oy + r * tile
                                val y1 = min(oy + dh, y0 + tile)
                                if (y1 <= y0) continue
                                for (c in 0 until cols) {
                                    val x0 = ox + c * tile
                                    val x1 = min(ox + dw, x0 + tile)
                                    if (x1 <= x0) continue
                                    drawRect(
                                        color = if ((r + c) % 2 == 0) Color(0xFF2B2F3A) else Color(0xFF20232C),
                                        topLeft = Offset(x0, y0),
                                        size = Size(x1 - x0, y1 - y0)
                                    )
                                }
                            }
                        }

                        drawImage(
                            image = imageBitmap,
                            dstOffset = IntOffset(ox.roundToInt(), oy.roundToInt()),
                            dstSize = IntSize(max(1, dw.roundToInt()), max(1, dh.roundToInt()))
                        )
                    }
                }

                if (guide.savedMessage != null) {
                    Text(
                        guide.savedMessage,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary,
                        fontWeight = FontWeight.Medium
                    )
                }

                Row(
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    TextButton(onClick = onDismiss) {
                        Text("Tutup")
                    }
                    Spacer(Modifier.width(8.dp))
                    Button(
                        onClick = {
                            val suffix = when {
                                guide.headOnly -> "_head"
                                guide.useAPose -> "_apose"
                                else -> ""
                            }
                            saveLauncher.launch("panduan_${safeName}${suffix}.png")
                        }
                    ) {
                        Icon(Icons.Default.Download, contentDescription = null)
                        Spacer(Modifier.width(6.dp))
                        Text("Simpan PNG")
                    }
                }
            }
        }
    }
}
