# Android App (`com.ecosystemku.costumestudio`)

Jetpack Compose + Material 3 + OpenGL ES 3.0 frontend for Rem Costume Studio.

## Key Packages

- `core/CostumeCoreBridge.kt`: JNI bindings & compact binary `FramePacket` decoder.
- `data/`: `ProjectRepository.kt` (draft persistence `project.json`, safe ZIP import anti Zip-Slip, texture repair), `MotionClipPlayer.kt`, & `RemBuiltInMotions.kt` (29 built-in `.motion3.json` clips + face/hand/arm-order parameter maps from `Rem-assistant` in `assets/rem_motions/`, falling back to ZIP motions for non-Rem rigs).
- `gl/Live2DPreviewRenderer.kt` & `Live2DPreviewView.kt`: OpenGL ES 3.0 renderer (alpha masks, additive/multiply blends) + `awaitEachGesture` transform gestures with per-gesture undo hooks & PNG-sized gizmo overlay reflecting custom `pivotX`/`pivotY` and `locked` state.
- `ui/`: `ProjectListScreen`, `EditorScreen`, `tabs/{ItemTab (layer presets, part anchor picker, hybrid HEAD_WITH_BODY & BODY_WITH_ARMS, lock, scale/opacity/blend/pivot/physics-sway controls),PartTab (per-part & per-mesh visibility),MotionTestTab (pause/resume preserving selected motion)}`, `FullCostumeSplitterDialog` (`WhiteBackgroundRemover` edge flood-fill + tap-gap + anti-halo, `computeAutoAlignToGuide` + ±0.5%/±4% scale & 4-way fine nudge, AI + code zone splitting incl. `BACK_BODY`, unified brush + 2-finger pinch-zoom + undo/redo), `PsdLayerPickerDialog`, `ExportSheet`, `WebViewValidatorDialog`.

## Build & Signing

Requires `arm64-v8a/libcostume_core.so` in `app/src/main/jniLibs/arm64-v8a/` (built via `rust/` or CI).
Debug builds sign with the committed `app/debug.keystore` (PKCS12, alias `androiddebugkey`, pass `android`) so CI APK updates install cleanly over existing builds without uninstalling:

```bash
gradle :app:testDebugUnitTest :app:assembleDebug --no-daemon
```
