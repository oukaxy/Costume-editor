package com.ecosystemku.costumestudio.gl

import android.graphics.BitmapFactory
import android.opengl.GLSurfaceView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateRotation
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.viewinterop.AndroidView
import com.ecosystemku.costumestudio.model.CostumeItem
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

@Composable
fun Live2DPreviewView(
    renderer: Live2DPreviewRenderer,
    camera: CameraState,
    selectedItem: CostumeItem?,
    showGizmo: Boolean,
    isCameraMode: Boolean = false,
    pixelsPerUnit: Float = 1f,
    onCameraChange: (CameraState) -> Unit,
    onTransformSelectedItem: (dxModel: Float, dyModel: Float, scaleFactor: Float, rotationDeltaDeg: Float) -> Unit,
    onTransformGestureStart: () -> Unit = {},
    onTransformGestureEnd: () -> Unit = {},
    modifier: Modifier = Modifier
) {
    var viewW by remember { mutableIntStateOf(1) }
    var viewH by remember { mutableIntStateOf(1) }

    val selectedPngSize = remember(selectedItem?.sourcePngPath) {
        val path = selectedItem?.sourcePngPath
        if (path.isNullOrBlank()) {
            null
        } else {
            val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, opts)
            if (opts.outWidth > 0 && opts.outHeight > 0) opts.outWidth to opts.outHeight else null
        }
    }

    val latestCamera by rememberUpdatedState(camera)
    val latestSelected by rememberUpdatedState(selectedItem)
    val latestCameraMode by rememberUpdatedState(isCameraMode)
    val latestOnCamera by rememberUpdatedState(onCameraChange)
    val latestOnTransform by rememberUpdatedState(onTransformSelectedItem)
    val latestOnStart by rememberUpdatedState(onTransformGestureStart)
    val latestOnEnd by rememberUpdatedState(onTransformGestureEnd)

    Box(
        modifier = modifier
            .onSizeChanged {
                viewW = it.width.coerceAtLeast(1)
                viewH = it.height.coerceAtLeast(1)
            }
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    var gestureStarted = false
                    var itemTransformActive = false
                    try {
                        do {
                            val event = awaitPointerEvent()
                            val canceled = event.changes.any { it.isConsumed }
                            if (canceled) break

                            val pressedCount = event.changes.count { it.pressed }
                            if (pressedCount == 0) break

                            val pan = event.calculatePan()
                            val zoom = event.calculateZoom()
                            val rotation = event.calculateRotation()
                            val hasMotion =
                                pan != Offset.Zero || abs(zoom - 1f) > 0.002f || abs(rotation) > 0.05f

                            if (hasMotion) {
                                val cam = latestCamera
                                val vt = Live2DPreviewRenderer.computeTransform(
                                    renderer.lastCanvasHeight,
                                    viewW,
                                    viewH,
                                    cam
                                )
                                val dxModel = (pan.x * 2f / viewW) / vt.sx
                                val dyModel = (-pan.y * 2f / viewH) / vt.sy

                                val item = latestSelected
                                if (item != null && !item.locked && !latestCameraMode) {
                                    if (!gestureStarted) {
                                        gestureStarted = true
                                        itemTransformActive = true
                                        latestOnStart()
                                    }
                                    latestOnTransform(dxModel, dyModel, zoom, rotation)
                                } else {
                                    val nextZoom = (cam.zoom * zoom).coerceIn(0.35f, 4.0f)
                                    latestOnCamera(
                                        cam.copy(
                                            zoom = nextZoom,
                                            panX = cam.panX - dxModel,
                                            panY = cam.panY - dyModel
                                        )
                                    )
                                }
                                event.changes.forEach { if (it.positionChanged()) it.consume() }
                            }
                        } while (event.changes.any { it.pressed })
                    } finally {
                        if (itemTransformActive) {
                            latestOnEnd()
                        }
                    }
                }
            }
    ) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                GLSurfaceView(ctx).apply {
                    setEGLContextClientVersion(3)
                    setEGLConfigChooser(8, 8, 8, 8, 0, 0)
                    setRenderer(renderer)
                    renderMode = GLSurfaceView.RENDERMODE_CONTINUOUSLY
                }
            }
        )

        if (showGizmo && selectedItem != null) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val vt = Live2DPreviewRenderer.computeTransform(
                    renderer.lastCanvasHeight,
                    viewW,
                    viewH,
                    camera
                )
                val t = selectedItem.transform
                val safePpu = if (pixelsPerUnit > 1e-4f) pixelsPerUnit else 1f
                val fullW = (selectedPngSize?.first?.let { it.toFloat() / safePpu } ?: 280f) * t.scaleX
                val fullH = (selectedPngSize?.second?.let { it.toFloat() / safePpu } ?: 280f) * t.scaleY
                val pivX = t.pivotX.coerceIn(0f, 1f)
                val pivY = t.pivotY.coerceIn(0f, 1f)
                val left = -pivX * fullW
                val right = (1f - pivX) * fullW
                val top = -pivY * fullH
                val bottom = (1f - pivY) * fullH
                val rad = Math.toRadians(t.rotationDeg.toDouble())
                val cosR = cos(rad).toFloat()
                val sinR = sin(rad).toFloat()

                fun toScreen(lx: Float, ly: Float): Offset {
                    val mx = t.centerX + lx * cosR - ly * sinR
                    val my = t.centerY + lx * sinR + ly * cosR
                    val sx = ((mx * vt.sx + vt.ox) + 1f) * 0.5f * size.width
                    val sy = (1f - (my * vt.sy + vt.oy)) * 0.5f * size.height
                    return Offset(sx, sy)
                }

                val p0 = toScreen(left, top)
                val p1 = toScreen(right, top)
                val p2 = toScreen(right, bottom)
                val p3 = toScreen(left, bottom)
                val center = toScreen(0f, 0f)

                val path = Path().apply {
                    moveTo(p0.x, p0.y)
                    lineTo(p1.x, p1.y)
                    lineTo(p2.x, p2.y)
                    lineTo(p3.x, p3.y)
                    close()
                }
                val isLocked = selectedItem.locked
                val gizmoAlpha = if (isCameraMode || isLocked) 0.55f else 1f
                val strokeColor = if (isLocked) Color(0xFFFFB74D) else Color(0xFF64B5F6)
                val handleColor = if (isLocked) Color(0xFFF57C00) else Color(0xFF1E88E5)
                drawPath(path, color = strokeColor.copy(alpha = gizmoAlpha), style = Stroke(width = 3f))
                for (pt in listOf(p0, p1, p2, p3)) {
                    drawCircle(color = Color.White.copy(alpha = gizmoAlpha), radius = 8f, center = pt)
                    drawCircle(color = handleColor.copy(alpha = gizmoAlpha), radius = 5f, center = pt)
                }
                drawCircle(color = Color(0xFFFFB74D).copy(alpha = gizmoAlpha), radius = 7f, center = center)
            }
        }
    }
}
