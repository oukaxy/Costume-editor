package com.ecosystemku.costumestudio.ui

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowLeft
import androidx.compose.material.icons.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.PanTool
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.ecosystemku.costumestudio.model.TemplateRenderMeta
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

data class PendingHeadSplit(
    val sourceFilePath: String,
    val sourceWidth: Int,
    val sourceHeight: Int,
    val imagePreviewBitmap: Bitmap,
    val imagePreviewPixels: IntArray,
    val guidePreviewBitmap: Bitmap,
    val templateMeta: TemplateRenderMeta,
    val initialZoneGrid: ByteArray,
    val autoHideOriginal: Boolean = true,
    val headOnly: Boolean = true
)

@Composable
fun HeadSplitterDialog(
    pending: PendingHeadSplit,
    onToggleGuideMode: (headOnly: Boolean) -> Unit,
    onBuildDefaultZones: (zoneWidth: Int, zoneHeight: Int) -> ByteArray,
    onConfirm: (
        alignment: FullCostumeAlignment,
        editedZoneGrid: ByteArray,
        overlapPreset: JointOverlapPreset,
        whiteBgConfig: WhiteBgRemovalConfig,
        autoHideOriginal: Boolean
    ) -> Unit,
    onDismiss: () -> Unit
) {
    val scope = rememberCoroutineScope()
    val guideImage = remember(pending.guidePreviewBitmap) { pending.guidePreviewBitmap.asImageBitmap() }
    val rawImage = remember(pending.imagePreviewBitmap) { pending.imagePreviewBitmap.asImageBitmap() }
    val guideKey = pending.templateMeta.guidePngPath

    var step by remember(pending.sourceFilePath) { mutableIntStateOf(1) }
    var alignment by remember(pending.sourceFilePath, guideKey) { mutableStateOf(FullCostumeAlignment()) }
    var overlayAlpha by remember(pending.sourceFilePath) { mutableFloatStateOf(0.80f) }
    var isAligningAuto by remember(pending.sourceFilePath, guideKey) { mutableStateOf(false) }
    var autoHideOriginal by remember(pending.sourceFilePath) { mutableStateOf(pending.autoHideOriginal) }
    val guidePreviewPixels = remember(pending.guidePreviewBitmap) {
        val gw = pending.guidePreviewBitmap.width
        val gh = pending.guidePreviewBitmap.height
        IntArray(gw * gh).also { arr ->
            pending.guidePreviewBitmap.getPixels(arr, 0, gw, 0, 0, gw, gh)
        }
    }

    // Step 1: Non-destructive white background removal preserving original dimensions
    val detectedWhiteBorder = remember(pending.sourceFilePath, pending.imagePreviewPixels) {
        hasOpaqueWhiteBorder(
            pending.imagePreviewPixels,
            pending.imagePreviewBitmap.width,
            pending.imagePreviewBitmap.height
        )
    }
    var whiteBgConfig by remember(pending.sourceFilePath) { mutableStateOf(WhiteBgRemovalConfig()) }
    var isTapGapMode by remember(pending.sourceFilePath) { mutableStateOf(false) }
    val cleanedBitmaps = remember(pending.sourceFilePath) {
        arrayOf(
            Bitmap.createBitmap(
                pending.imagePreviewBitmap.width,
                pending.imagePreviewBitmap.height,
                Bitmap.Config.ARGB_8888
            ),
            Bitmap.createBitmap(
                pending.imagePreviewBitmap.width,
                pending.imagePreviewBitmap.height,
                Bitmap.Config.ARGB_8888
            )
        )
    }
    var cleanedBufferIdx by remember(pending.sourceFilePath) { mutableIntStateOf(0) }
    var activeBitmap by remember(pending.sourceFilePath, pending.imagePreviewBitmap) {
        mutableStateOf(pending.imagePreviewBitmap)
    }
    var activeImage by remember(pending.sourceFilePath, rawImage) {
        mutableStateOf(rawImage)
    }
    var activePixels by remember(pending.sourceFilePath, pending.imagePreviewPixels) {
        mutableStateOf(pending.imagePreviewPixels)
    }
    var bgRevision by remember(pending.sourceFilePath) { mutableIntStateOf(0) }

    LaunchedEffect(whiteBgConfig, pending.sourceFilePath) {
        if (!whiteBgConfig.enabled) {
            activeBitmap = pending.imagePreviewBitmap
            activeImage = rawImage
            activePixels = pending.imagePreviewPixels
            bgRevision++
            return@LaunchedEffect
        }
        val w = pending.imagePreviewBitmap.width
        val h = pending.imagePreviewBitmap.height
        val cfgSnapshot = whiteBgConfig
        val cleaned = withContext(Dispatchers.Default) {
            removeWhiteBackgroundArgb(pending.imagePreviewPixels, w, h, cfgSnapshot)
        }
        val nextIdx = (cleanedBufferIdx + 1) and 1
        val targetBmp = cleanedBitmaps[nextIdx]
        targetBmp.setPixels(cleaned, 0, w, 0, 0, w, h)
        cleanedBufferIdx = nextIdx
        activePixels = cleaned
        activeBitmap = targetBmp
        activeImage = targetBmp.asImageBitmap()
        bgRevision++
    }

    // Step 2: Editable head zone grid + brush state + view zoom
    val workingZoneGrid = remember(pending.sourceFilePath, guideKey) { pending.initialZoneGrid.copyOf() }
    val zoneUndoStack = remember(pending.sourceFilePath, guideKey) { ArrayDeque<ByteArray>() }
    val zoneRedoStack = remember(pending.sourceFilePath, guideKey) { ArrayDeque<ByteArray>() }
    var zoneUndoCount by remember(pending.sourceFilePath, guideKey) { mutableIntStateOf(0) }
    var zoneRedoCount by remember(pending.sourceFilePath, guideKey) { mutableIntStateOf(0) }
    var zoneRevision by remember(pending.sourceFilePath, guideKey) { mutableIntStateOf(0) }
    var brushCursorPos by remember(pending.sourceFilePath, guideKey) { mutableStateOf<Offset?>(null) }
    var activeBrush by remember(pending.sourceFilePath) { mutableStateOf(HeadSplitZone.HAIR_BANGS) }
    var brushSize by remember(pending.sourceFilePath) { mutableStateOf(BrushSizePreset.MEDIUM) }
    var overlapPreset by remember(pending.sourceFilePath) { mutableStateOf(JointOverlapPreset.NONE) }
    var isZoomPanMode by remember(pending.sourceFilePath) { mutableStateOf(false) }
    var step2Zoom by remember(pending.sourceFilePath, guideKey) { mutableFloatStateOf(1f) }
    var step2PanX by remember(pending.sourceFilePath, guideKey) { mutableFloatStateOf(0f) }
    var step2PanY by remember(pending.sourceFilePath, guideKey) { mutableFloatStateOf(0f) }

    fun pushZoneUndo(snapshot: ByteArray) {
        zoneUndoStack.addLast(snapshot)
        if (zoneUndoStack.size > 20) zoneUndoStack.removeFirst()
        zoneRedoStack.clear()
        zoneUndoCount = zoneUndoStack.size
        zoneRedoCount = 0
    }

    var canvasSize by remember { mutableStateOf(IntSize(1, 1)) }

    val overlayNorm = remember(
        pending.sourceWidth,
        pending.sourceHeight,
        pending.templateMeta.imageWidth,
        pending.templateMeta.imageHeight,
        alignment
    ) {
        computeOverlayNormRect(
            imageWidth = pending.sourceWidth,
            imageHeight = pending.sourceHeight,
            templateWidth = pending.templateMeta.imageWidth,
            templateHeight = pending.templateMeta.imageHeight,
            alignment = alignment
        )
    }

    val tintBitmaps = remember(pending.sourceFilePath) {
        arrayOf(
            Bitmap.createBitmap(
                pending.imagePreviewBitmap.width,
                pending.imagePreviewBitmap.height,
                Bitmap.Config.ARGB_8888
            ),
            Bitmap.createBitmap(
                pending.imagePreviewBitmap.width,
                pending.imagePreviewBitmap.height,
                Bitmap.Config.ARGB_8888
            )
        )
    }
    var tintBufferIdx by remember(pending.sourceFilePath) { mutableIntStateOf(0) }
    var tintImageBitmap by remember(pending.sourceFilePath) { mutableStateOf(tintBitmaps[0].asImageBitmap()) }
    var activeZoneCount by remember(pending.sourceFilePath, guideKey) { mutableIntStateOf(0) }

    LaunchedEffect(step, overlayNorm, guideKey, bgRevision) {
        if (step != 2) return@LaunchedEffect
        val w = activeBitmap.width
        val h = activeBitmap.height
        val srcPx = activePixels
        val zw = pending.templateMeta.zoneWidth
        val zh = pending.templateMeta.zoneHeight
        val maxZoneId = HeadSplitZone.maxId

        snapshotFlow { zoneRevision }
            .conflate()
            .collect {
                val gridSnapshot = workingZoneGrid.copyOf()
                val (tintPixels, newActiveCount) = withContext(Dispatchers.Default) {
                    val pixels = buildHeadZonePreviewTintArgb(
                        imagePreviewPixels = srcPx,
                        previewWidth = w,
                        previewHeight = h,
                        zoneGrid = gridSnapshot,
                        zoneWidth = zw,
                        zoneHeight = zh,
                        overlay = overlayNorm,
                        tintAlpha = 132
                    )
                    val counts = IntArray(maxZoneId + 1)
                    for (y in 0 until h step 2) {
                        val ty = overlayNorm.top + ((y + 0.5f) / h.toFloat()) * overlayNorm.height
                        val zy = floor(ty * zh.toFloat()).toInt().coerceIn(0, zh - 1)
                        val zRow = zy * zw
                        val pRow = y * w
                        for (x in 0 until w step 2) {
                            if (((srcPx[pRow + x] ushr 24) and 0xFF) > 10) {
                                val tx = overlayNorm.left + ((x + 0.5f) / w.toFloat()) * overlayNorm.width
                                val zx = floor(tx * zw.toFloat()).toInt().coerceIn(0, zw - 1)
                                val zid = gridSnapshot[zRow + zx].toInt()
                                if (zid in 1..maxZoneId) counts[zid]++
                            }
                        }
                    }
                    pixels to (1..maxZoneId).count { counts[it] >= 3 }
                }
                val nextIdx = (tintBufferIdx + 1) and 1
                val targetBmp = tintBitmaps[nextIdx]
                targetBmp.setPixels(tintPixels, 0, w, 0, 0, w, h)
                tintBufferIdx = nextIdx
                tintImageBitmap = targetBmp.asImageBitmap()
                activeZoneCount = newActiveCount
            }
    }

    val tplRect = remember(
        canvasSize,
        pending.templateMeta.imageWidth,
        pending.templateMeta.imageHeight,
        step,
        step2Zoom,
        step2PanX,
        step2PanY
    ) {
        val cw = max(1f, canvasSize.width.toFloat())
        val ch = max(1f, canvasSize.height.toFloat())
        val pad = 12f
        val availW = max(1f, cw - pad * 2f)
        val availH = max(1f, ch - pad * 2f)
        val tw = max(1f, pending.templateMeta.imageWidth.toFloat())
        val th = max(1f, pending.templateMeta.imageHeight.toFloat())
        val baseScale = min(availW / tw, availH / th)
        val z = if (step == 2) step2Zoom else 1f
        val dw = tw * baseScale * z
        val dh = th * baseScale * z
        val ox = (cw - dw) * 0.5f + if (step == 2) step2PanX else 0f
        val oy = (ch - dh) * 0.5f + if (step == 2) step2PanY else 0f
        Rect(ox, oy, ox + dw, oy + dh)
    }

    val latestTplRect by rememberUpdatedState(tplRect)
    val latestAlignment by rememberUpdatedState(alignment)
    val latestBrush by rememberUpdatedState(activeBrush)
    val latestBrushSize by rememberUpdatedState(brushSize)
    val latestOverlayNorm by rememberUpdatedState(overlayNorm)
    val latestWhiteBgConfig by rememberUpdatedState(whiteBgConfig)

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            tonalElevation = 6.dp,
            modifier = Modifier
                .fillMaxWidth(0.96f)
                .fillMaxHeight(0.92f)
        ) {
            Column(
                verticalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier
                    .fillMaxSize()
                    .padding(12.dp)
            ) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        if (step == 1) "Langkah 1/2: Paskan Gambar Kepala" else "Langkah 2/2: Pilih Bagian Kepala",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        if (step == 1) {
                            if (pending.headOnly) {
                                "Geser atau cubit agar sejajar dengan Fokus Kepala. Untuk rambut panjang, ganti ke Full Karakter di bawah."
                            } else {
                                "Mode Full Karakter aktif — cocok untuk rambut panjang melewati bahu hingga pinggang/lutut."
                            }
                        } else if (activeZoneCount == 0) {
                            "Pilih zona di bawah lalu usap bagian gambar yang ingin dipotong — atau ketuk Pola Awal."
                        } else {
                            "Area abu-abu gelap diabaikan. Usap dua jari untuk zoom & geser layar sambil melukis zona."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                // Interactive preview / brush canvas
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .onSizeChanged { canvasSize = it }
                        .pointerInput(pending.sourceFilePath, guideKey, step, isZoomPanMode, isTapGapMode, whiteBgConfig.enabled) {
                            if (step == 1 && isTapGapMode && whiteBgConfig.enabled) {
                                detectTapGestures { pos ->
                                    val tr = latestTplRect
                                    val ov = latestOverlayNorm
                                    val ol = tr.left + ov.left * tr.width
                                    val ot = tr.top + ov.top * tr.height
                                    val ow = max(1f, ov.width * tr.width)
                                    val oh = max(1f, ov.height * tr.height)
                                    if (pos.x in ol..(ol + ow) && pos.y in ot..(ot + oh)) {
                                        val nx = ((pos.x - ol) / ow).coerceIn(0f, 1f)
                                        val ny = ((pos.y - ot) / oh).coerceIn(0f, 1f)
                                        val cur = latestWhiteBgConfig
                                        whiteBgConfig = cur.copy(
                                            extraSeeds = (cur.extraSeeds + (nx to ny)).takeLast(30)
                                        )
                                    }
                                }
                            } else if (step == 1) {
                                detectTransformGestures { _, pan, zoom, _ ->
                                    val tr = latestTplRect
                                    val cur = latestAlignment
                                    alignment = cur.copy(
                                        offsetNormX = (cur.offsetNormX + pan.x / max(1f, tr.width)).coerceIn(-0.8f, 0.8f),
                                        offsetNormY = (cur.offsetNormY + pan.y / max(1f, tr.height)).coerceIn(-0.8f, 0.8f),
                                        scale = (cur.scale * zoom).coerceIn(0.25f, 3.5f)
                                    )
                                }
                            } else if (isZoomPanMode) {
                                detectTransformGestures { _, pan, zoom, _ ->
                                    step2Zoom = (step2Zoom * zoom).coerceIn(1f, 4.5f)
                                    val maxPanX = canvasSize.width * (step2Zoom - 1f) * 0.65f
                                    val maxPanY = canvasSize.height * (step2Zoom - 1f) * 0.65f
                                    step2PanX = (step2PanX + pan.x).coerceIn(-maxPanX, maxPanX)
                                    step2PanY = (step2PanY + pan.y).coerceIn(-maxPanY, maxPanY)
                                }
                            } else {
                                awaitEachGesture {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    val trDown = latestTplRect
                                    val startInside = down.position.x in trDown.left..trDown.right &&
                                        down.position.y in trDown.top..trDown.bottom
                                    var snapshot: ByteArray? = null
                                    var strokeChanged = false
                                    var switchedToPinch = false
                                    var prevNorm: Offset? = null

                                    if (startInside) {
                                        snapshot = workingZoneGrid.copyOf()
                                        val nx = (down.position.x - trDown.left) / max(1f, trDown.width)
                                        val ny = (down.position.y - trDown.top) / max(1f, trDown.height)
                                        val changed = paintZoneBrushCircle(
                                            zoneGrid = workingZoneGrid,
                                            zoneWidth = pending.templateMeta.zoneWidth,
                                            zoneHeight = pending.templateMeta.zoneHeight,
                                            centerNormX = nx,
                                            centerNormY = ny,
                                            radiusNormX = latestBrushSize.radiusNormX,
                                            targetZoneId = latestBrush.id
                                        )
                                        prevNorm = Offset(nx, ny)
                                        brushCursorPos = down.position
                                        if (changed) {
                                            strokeChanged = true
                                            zoneRevision++
                                        }
                                        down.consume()
                                    }

                                    try {
                                        while (true) {
                                            val event = awaitPointerEvent()
                                            val pressed = event.changes.filter { it.pressed }
                                            if (pressed.isEmpty()) break

                                            if (pressed.size >= 2) {
                                                if (!switchedToPinch) {
                                                    switchedToPinch = true
                                                    brushCursorPos = null
                                                    if (strokeChanged && snapshot != null) {
                                                        snapshot.copyInto(workingZoneGrid)
                                                        strokeChanged = false
                                                        zoneRevision++
                                                    }
                                                }
                                                val pan = event.calculatePan()
                                                val zoom = event.calculateZoom()
                                                if (pan != Offset.Zero || abs(zoom - 1f) > 0.002f) {
                                                    step2Zoom = (step2Zoom * zoom).coerceIn(1f, 4.5f)
                                                    val maxPanX = canvasSize.width * (step2Zoom - 1f) * 0.65f
                                                    val maxPanY = canvasSize.height * (step2Zoom - 1f) * 0.65f
                                                    step2PanX = (step2PanX + pan.x).coerceIn(-maxPanX, maxPanX)
                                                    step2PanY = (step2PanY + pan.y).coerceIn(-maxPanY, maxPanY)
                                                }
                                                event.changes.forEach { if (it.positionChanged()) it.consume() }
                                            } else if (!switchedToPinch) {
                                                val change = pressed.first()
                                                if (change.positionChanged()) {
                                                    val tr = latestTplRect
                                                    val inside = change.position.x in tr.left..tr.right &&
                                                        change.position.y in tr.top..tr.bottom
                                                    if (inside) {
                                                        if (snapshot == null) {
                                                            snapshot = workingZoneGrid.copyOf()
                                                        }
                                                        val nx = (change.position.x - tr.left) / max(1f, tr.width)
                                                        val ny = (change.position.y - tr.top) / max(1f, tr.height)
                                                        val last = prevNorm ?: Offset(nx, ny)
                                                        val changed = paintZoneBrushStroke(
                                                            zoneGrid = workingZoneGrid,
                                                            zoneWidth = pending.templateMeta.zoneWidth,
                                                            zoneHeight = pending.templateMeta.zoneHeight,
                                                            fromNormX = last.x,
                                                            fromNormY = last.y,
                                                            toNormX = nx,
                                                            toNormY = ny,
                                                            radiusNormX = latestBrushSize.radiusNormX,
                                                            targetZoneId = latestBrush.id
                                                        )
                                                        prevNorm = Offset(nx, ny)
                                                        brushCursorPos = change.position
                                                        if (changed) {
                                                            strokeChanged = true
                                                            zoneRevision++
                                                        }
                                                    } else {
                                                        prevNorm = null
                                                        brushCursorPos = null
                                                    }
                                                    change.consume()
                                                }
                                            }
                                        }
                                    } finally {
                                        brushCursorPos = null
                                        if (!switchedToPinch && strokeChanged && snapshot != null) {
                                            pushZoneUndo(snapshot)
                                        }
                                    }
                                }
                            }
                        }
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        clipRect {
                            drawRect(color = Color(0xFF12151B))
                            val tr = tplRect

                            drawRect(
                                color = Color(0xFF1D222B),
                                topLeft = Offset(tr.left, tr.top),
                                size = Size(tr.width, tr.height)
                            )

                            drawImage(
                                image = guideImage,
                                dstOffset = IntOffset(tr.left.roundToInt(), tr.top.roundToInt()),
                                dstSize = IntSize(max(1, tr.width.roundToInt()), max(1, tr.height.roundToInt())),
                                alpha = if (step == 1) 0.95f else 0.45f
                            )

                            val ol = tr.left + overlayNorm.left * tr.width
                            val ot = tr.top + overlayNorm.top * tr.height
                            val ow = overlayNorm.width * tr.width
                            val oh = overlayNorm.height * tr.height
                            drawImage(
                                image = activeImage,
                                dstOffset = IntOffset(ol.roundToInt(), ot.roundToInt()),
                                dstSize = IntSize(max(1, ow.roundToInt()), max(1, oh.roundToInt())),
                                alpha = if (step == 1) overlayAlpha else 1f
                            )

                            if (step == 1 && whiteBgConfig.enabled && isTapGapMode && whiteBgConfig.extraSeeds.isNotEmpty()) {
                                for ((sx, sy) in whiteBgConfig.extraSeeds) {
                                    val px = ol + sx * ow
                                    val py = ot + sy * oh
                                    drawCircle(
                                        color = Color(0xFF29B6F6).copy(alpha = 0.85f),
                                        radius = 7f,
                                        center = Offset(px, py)
                                    )
                                    drawCircle(
                                        color = Color.White,
                                        radius = 7f,
                                        center = Offset(px, py),
                                        style = Stroke(width = 2f)
                                    )
                                }
                            }

                            if (step == 2) {
                                drawImage(
                                    image = tintImageBitmap,
                                    dstOffset = IntOffset(ol.roundToInt(), ot.roundToInt()),
                                    dstSize = IntSize(max(1, ow.roundToInt()), max(1, oh.roundToInt()))
                                )
                                val cursor = brushCursorPos
                                if (cursor != null && !isZoomPanMode) {
                                    val radiusPx = max(6f, brushSize.radiusNormX * tr.width)
                                    val brushColor = Color(activeBrush.argbColor)
                                    drawCircle(
                                        color = brushColor.copy(alpha = 0.25f),
                                        radius = radiusPx,
                                        center = cursor
                                    )
                                    drawCircle(
                                        color = brushColor,
                                        radius = radiusPx,
                                        center = cursor,
                                        style = Stroke(width = 3f)
                                    )
                                }
                            }

                            drawRect(
                                color = Color.White.copy(alpha = 0.25f),
                                topLeft = Offset(tr.left, tr.top),
                                size = Size(tr.width, tr.height),
                                style = Stroke(width = 2f)
                            )
                        }
                    }

                    // Step 1 fine nudge pad
                    if (step == 1 && !isTapGapMode) {
                        val nudgeStep = 0.002f
                        Surface(
                            color = Color.Black.copy(alpha = 0.56f),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier
                                .align(Alignment.BottomStart)
                                .padding(8.dp)
                        ) {
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                modifier = Modifier.padding(2.dp)
                            ) {
                                IconButton(
                                    onClick = {
                                        alignment = alignment.copy(
                                            offsetNormY = (alignment.offsetNormY - nudgeStep).coerceIn(-0.8f, 0.8f)
                                        )
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(
                                        Icons.Default.KeyboardArrowUp,
                                        contentDescription = "Geser Atas Halus",
                                        tint = Color.White,
                                        modifier = Modifier.size(20.dp)
                                    )
                                }
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(20.dp)
                                ) {
                                    IconButton(
                                        onClick = {
                                            alignment = alignment.copy(
                                                offsetNormX = (alignment.offsetNormX - nudgeStep).coerceIn(-0.8f, 0.8f)
                                            )
                                        },
                                        modifier = Modifier.size(32.dp)
                                    ) {
                                        Icon(
                                            Icons.Default.KeyboardArrowLeft,
                                            contentDescription = "Geser Kiri Halus",
                                            tint = Color.White,
                                            modifier = Modifier.size(20.dp)
                                        )
                                    }
                                    IconButton(
                                        onClick = {
                                            alignment = alignment.copy(
                                                offsetNormX = (alignment.offsetNormX + nudgeStep).coerceIn(-0.8f, 0.8f)
                                            )
                                        },
                                        modifier = Modifier.size(32.dp)
                                    ) {
                                        Icon(
                                            Icons.Default.KeyboardArrowRight,
                                            contentDescription = "Geser Kanan Halus",
                                            tint = Color.White,
                                            modifier = Modifier.size(20.dp)
                                        )
                                    }
                                }
                                IconButton(
                                    onClick = {
                                        alignment = alignment.copy(
                                            offsetNormY = (alignment.offsetNormY + nudgeStep).coerceIn(-0.8f, 0.8f)
                                        )
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(
                                        Icons.Default.KeyboardArrowDown,
                                        contentDescription = "Geser Bawah Halus",
                                        tint = Color.White,
                                        modifier = Modifier.size(20.dp)
                                    )
                                }
                            }
                        }
                    }

                    // Step 2 floating top toolbar
                    if (step == 2) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                            modifier = Modifier
                                .align(Alignment.TopCenter)
                                .fillMaxWidth()
                                .padding(8.dp)
                        ) {
                            Surface(
                                onClick = { isZoomPanMode = !isZoomPanMode },
                                color = Color.Black.copy(alpha = 0.72f),
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.weight(1f, fill = false)
                            ) {
                                Text(
                                    text = if (isZoomPanMode) {
                                        "Mode: Zoom/Geser"
                                    } else {
                                        "Kuas: ${activeBrush.shortLabel}"
                                    },
                                    color = Color.White,
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp)
                                )
                            }

                            Spacer(Modifier.width(8.dp))

                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                FilledTonalIconButton(
                                    onClick = { isZoomPanMode = !isZoomPanMode },
                                    modifier = Modifier.size(36.dp)
                                ) {
                                    Icon(
                                        if (isZoomPanMode) Icons.Default.Brush else Icons.Default.PanTool,
                                        contentDescription = if (isZoomPanMode) "Kembali ke Kuas" else "Zoom / Geser Layar",
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                FilledTonalIconButton(
                                    enabled = zoneUndoCount > 0,
                                    onClick = {
                                        val prev = zoneUndoStack.removeLastOrNull() ?: return@FilledTonalIconButton
                                        zoneRedoStack.addLast(workingZoneGrid.copyOf())
                                        if (zoneRedoStack.size > 20) zoneRedoStack.removeFirst()
                                        prev.copyInto(workingZoneGrid)
                                        zoneUndoCount = zoneUndoStack.size
                                        zoneRedoCount = zoneRedoStack.size
                                        zoneRevision++
                                    },
                                    modifier = Modifier.size(36.dp)
                                ) {
                                    Icon(
                                        Icons.AutoMirrored.Filled.Undo,
                                        contentDescription = "Urungkan",
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                FilledTonalIconButton(
                                    enabled = zoneRedoCount > 0,
                                    onClick = {
                                        val next = zoneRedoStack.removeLastOrNull() ?: return@FilledTonalIconButton
                                        zoneUndoStack.addLast(workingZoneGrid.copyOf())
                                        if (zoneUndoStack.size > 20) zoneUndoStack.removeFirst()
                                        next.copyInto(workingZoneGrid)
                                        zoneUndoCount = zoneUndoStack.size
                                        zoneRedoCount = zoneRedoStack.size
                                        zoneRevision++
                                    },
                                    modifier = Modifier.size(36.dp)
                                ) {
                                    Icon(
                                        Icons.AutoMirrored.Filled.Redo,
                                        contentDescription = "Ulangi",
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                FilledTonalIconButton(
                                    onClick = {
                                        step2Zoom = 1f
                                        step2PanX = 0f
                                        step2PanY = 0f
                                    },
                                    modifier = Modifier.size(36.dp)
                                ) {
                                    Icon(
                                        Icons.Default.RestartAlt,
                                        contentDescription = "Reset Zoom Layar",
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                            }
                        }
                    }
                }

                // Controls below canvas
                if (step == 1) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        Text(
                            "Panduan:",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        FilterChip(
                            selected = pending.headOnly,
                            onClick = { if (!pending.headOnly) onToggleGuideMode(true) },
                            label = { Text("Fokus Kepala", style = MaterialTheme.typography.labelSmall) }
                        )
                        FilterChip(
                            selected = !pending.headOnly,
                            onClick = { if (pending.headOnly) onToggleGuideMode(false) },
                            label = { Text("Full Karakter (Rambut Panjang)", style = MaterialTheme.typography.labelSmall) }
                        )
                    }

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        FilterChip(
                            selected = whiteBgConfig.enabled,
                            onClick = {
                                val nextEnabled = !whiteBgConfig.enabled
                                whiteBgConfig = whiteBgConfig.copy(enabled = nextEnabled)
                                if (!nextEnabled) isTapGapMode = false
                            },
                            leadingIcon = {
                                Icon(
                                    Icons.Default.AutoFixHigh,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp)
                                )
                            },
                            label = { Text("Hapus Latar Putih", style = MaterialTheme.typography.labelSmall) }
                        )
                        if (whiteBgConfig.enabled) {
                            FilterChip(
                                selected = isTapGapMode,
                                onClick = { isTapGapMode = !isTapGapMode },
                                leadingIcon = {
                                    Icon(
                                        Icons.Default.TouchApp,
                                        contentDescription = null,
                                        modifier = Modifier.size(16.dp)
                                    )
                                },
                                label = {
                                    Text(
                                        if (whiteBgConfig.extraSeeds.isEmpty()) "Ketuk Sela" else "Ketuk Sela (${whiteBgConfig.extraSeeds.size})",
                                        style = MaterialTheme.typography.labelSmall
                                    )
                                }
                            )
                            if (whiteBgConfig.extraSeeds.isNotEmpty()) {
                                FilledTonalIconButton(
                                    onClick = {
                                        whiteBgConfig = whiteBgConfig.copy(
                                            extraSeeds = whiteBgConfig.extraSeeds.dropLast(1)
                                        )
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(
                                        Icons.AutoMirrored.Filled.Undo,
                                        contentDescription = "Urungkan Titik Hapus",
                                        modifier = Modifier.size(16.dp)
                                    )
                                }
                            }
                        } else if (detectedWhiteBorder) {
                            Text(
                                "Latar putih terdeteksi",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.primary
                            )
                        }
                    }

                    if (whiteBgConfig.enabled) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text(
                                "Kepekaan ${whiteBgConfig.tolerance}",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Slider(
                                value = whiteBgConfig.tolerance.toFloat(),
                                onValueChange = {
                                    whiteBgConfig = whiteBgConfig.copy(tolerance = it.roundToInt())
                                },
                                valueRange = 8f..90f,
                                modifier = Modifier.weight(1f)
                            )
                            if (isTapGapMode) {
                                Text(
                                    "Ketuk area putih di sela",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.primary
                                )
                            }
                        }
                    }

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            "Transparansi",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        Slider(
                            value = overlayAlpha,
                            onValueChange = { overlayAlpha = it },
                            valueRange = 0.25f..1f,
                            modifier = Modifier.weight(1f)
                        )
                        TextButton(onClick = { alignment = FullCostumeAlignment() }) {
                            Text("Reset Pas")
                        }
                    }

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        FilterChip(
                            selected = false,
                            enabled = !isAligningAuto,
                            onClick = {
                                if (isAligningAuto) return@FilterChip
                                isAligningAuto = true
                                val cPx = activePixels
                                val cW = activeBitmap.width
                                val cH = activeBitmap.height
                                val gW = pending.guidePreviewBitmap.width
                                val gH = pending.guidePreviewBitmap.height
                                scope.launch {
                                    val fitted = withContext(Dispatchers.Default) {
                                        computeAutoAlignToGuide(
                                            costumePixels = cPx,
                                            costumeWidth = cW,
                                            costumeHeight = cH,
                                            guidePixels = guidePreviewPixels,
                                            guideWidth = gW,
                                            guideHeight = gH,
                                            imageWidth = pending.sourceWidth,
                                            imageHeight = pending.sourceHeight,
                                            templateWidth = pending.templateMeta.imageWidth,
                                            templateHeight = pending.templateMeta.imageHeight
                                        )
                                    }
                                    isAligningAuto = false
                                    if (fitted != null) {
                                        alignment = fitted
                                    }
                                }
                            },
                            leadingIcon = {
                                Icon(
                                    Icons.Default.CenterFocusStrong,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp)
                                )
                            },
                            label = {
                                Text(
                                    if (isAligningAuto) "Mencocokkan..." else "Pas Otomatis",
                                    style = MaterialTheme.typography.labelSmall
                                )
                            }
                        )
                        Text(
                            text = String.format(Locale.US, "Skala %.1f%%", alignment.scale * 100f),
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.primary
                        )
                        listOf(
                            -0.04f to "-4%",
                            -0.005f to "-0.5%",
                            0.005f to "+0.5%",
                            0.04f to "+4%"
                        ).forEach { (delta, label) ->
                            FilterChip(
                                selected = false,
                                onClick = {
                                    alignment = alignment.copy(
                                        scale = (alignment.scale + delta).coerceIn(0.25f, 3.5f)
                                    )
                                },
                                label = { Text(label, style = MaterialTheme.typography.labelSmall) }
                            )
                        }
                    }
                } else {
                    // Quick zone helpers + auto-hide toggle
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        FilterChip(
                            selected = false,
                            onClick = {
                                pushZoneUndo(workingZoneGrid.copyOf())
                                val preset = onBuildDefaultZones(
                                    pending.templateMeta.zoneWidth,
                                    pending.templateMeta.zoneHeight
                                )
                                preset.copyInto(workingZoneGrid, endIndex = min(preset.size, workingZoneGrid.size))
                                zoneRevision++
                            },
                            leadingIcon = {
                                Icon(
                                    Icons.Default.AutoAwesome,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp)
                                )
                            },
                            label = { Text("Pola Awal", style = MaterialTheme.typography.labelSmall) }
                        )
                        FilterChip(
                            selected = false,
                            onClick = {
                                pushZoneUndo(workingZoneGrid.copyOf())
                                workingZoneGrid.fill(HeadSplitZone.SKIP.id)
                                zoneRevision++
                            },
                            leadingIcon = {
                                Icon(
                                    Icons.Default.Close,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp)
                                )
                            },
                            label = { Text("Kosongkan", style = MaterialTheme.typography.labelSmall) }
                        )
                        FilterChip(
                            selected = autoHideOriginal,
                            onClick = { autoHideOriginal = !autoHideOriginal },
                            label = { Text("Sembunyikan Asli", style = MaterialTheme.typography.labelSmall) }
                        )
                    }

                    // Head zone brush palette
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        (listOf(
                            HeadSplitZone.HAIR_BANGS,
                            HeadSplitZone.HAIR_SIDE,
                            HeadSplitZone.HAIR_BACK,
                            HeadSplitZone.EAR_LEFT_SCREEN,
                            HeadSplitZone.EAR_RIGHT_SCREEN,
                            HeadSplitZone.BROW_LEFT_SCREEN,
                            HeadSplitZone.BROW_RIGHT_SCREEN,
                            HeadSplitZone.SKIP
                        )).forEach { zone ->
                            FilterChip(
                                selected = activeBrush == zone && !isZoomPanMode,
                                onClick = {
                                    activeBrush = zone
                                    isZoomPanMode = false
                                },
                                leadingIcon = {
                                    Box(
                                        modifier = Modifier
                                            .size(10.dp)
                                            .clip(CircleShape)
                                            .background(Color(zone.argbColor))
                                    )
                                },
                                label = { Text(zone.shortLabel, style = MaterialTheme.typography.labelSmall) }
                            )
                        }
                    }

                    // Brush size + Hair-only overlap selector
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                    ) {
                        Text(
                            "Kuas:",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        BrushSizePreset.entries.forEach { preset ->
                            FilterChip(
                                selected = brushSize == preset,
                                onClick = { brushSize = preset },
                                label = { Text(preset.label, style = MaterialTheme.typography.labelSmall) }
                            )
                        }
                        Spacer(Modifier.width(6.dp))
                        Text(
                            "Tumpang Rambut:",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        listOf(
                            JointOverlapPreset.NONE,
                            JointOverlapPreset.THIN,
                            JointOverlapPreset.MEDIUM
                        ).forEach { preset ->
                            FilterChip(
                                selected = overlapPreset == preset,
                                onClick = { overlapPreset = preset },
                                label = { Text(preset.label, style = MaterialTheme.typography.labelSmall) }
                            )
                        }
                    }
                }

                // Bottom navigation bar
                Row(
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    if (step == 1) {
                        TextButton(onClick = onDismiss) {
                            Text("Batal")
                        }
                        Button(onClick = { step = 2 }) {
                            Text("Lanjut: Pilih Bagian")
                        }
                    } else {
                        OutlinedButton(onClick = { step = 1 }) {
                            Text("Kembali")
                        }
                        Button(
                            enabled = activeZoneCount > 0,
                            onClick = {
                                onConfirm(
                                    alignment,
                                    workingZoneGrid.copyOf(),
                                    overlapPreset,
                                    whiteBgConfig,
                                    autoHideOriginal
                                )
                            }
                        ) {
                            Text("Pecah & Pasang ($activeZoneCount Bagian)")
                        }
                    }
                }
            }
        }
    }
}
