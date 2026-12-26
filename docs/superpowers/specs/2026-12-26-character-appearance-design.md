# Desain Kustomisasi Penampilan Karakter (Warna, Rambut, Telinga, Alis, Kulit, Mata)

**Tanggal:** 2026-12-26  
**Status:** Draf v2 (telah melewati *builder check*) — Menunggu review pengguna

## 1. Tujuan & Alasan

Rem Costume Studio saat ini berfokus pada modifikasi kostum dan aksesoris secara *non-destructive* terhadap model Live2D Cubism 4 (`.model3.json` + `.moc3`). Tekstur asli (`textures/texture_00.png`, dst.) tidak diubah dan bagian asli pada `PartTab` hanya dapat disembunyikan atau ditampilkan.

Kebutuhan yang muncul dari pengguna adalah memperluas editor agar bisa menyesuaikan identitas visual karakter secara menyeluruh:
- **Kelompok A — Ubah Warna (Recolor):** warna rambut, warna mata (keduanya atau kiri/kanan berbeda / *heterochromia*), warna alis (independen atau mengikuti warna rambut), dan warna kulit.
- **Kelompok B — Ubah Bentuk & Ganti Bagian (Shape & Swap):** gaya rambut, bentuk telinga, dan bentuk alis baru.

Kedua kelompok ini dipecah menjadi **dua sub-proyek independen** agar masing-masing menghasilkan perangkat lunak yang berfungsi penuh dan teruji:
1. **Fase 1 — Appearance Recolor ([Plan 1](../plans/2026-12-26-appearance-recolor.md)):** siap dieksekusi; sistem recolor UV-masked untuk rambut, mata (kiri/kanan), alis, kulit, dan pilihan `ArtMesh`/`Part` kustom.
2. **Fase 2 — Head / Hair / Ear / Brow Shape & Swap ([Plan 2 — Draf](../plans/2026-12-26-head-hair-ear-swap.md)):** panduan kepala close-up, penggantian gaya rambut multi-lapis, preset deformasi/swap telinga, dan penyesuaian/swap bentuk alis. (Memerlukan konfirmasi 3 pilihan desain di bagian atas dokumen sebelum dieksekusi.)

## 2. Goals, Non-Goals, dan Anti-Goals

### Goals
- Mengubah warna **rambut**, **mata** (gabungan maupun terpisah kiri/kanan), **alis** (termasuk opsi sinkron ke warna rambut), dan **kulit** tanpa merusak rig, animasi `.motion3.json`, *clipping mask*, ekspresi kedip/lirik, maupun fisika rambut bawaan.
- Mendukung perubahan warna drastis (mis. rambut biru → pirang/cokelat/putih/merah) sekaligus mempertahankan gradasi bayangan, highlight, dan ketajaman *lineart*.
- Tetap **100% *non-destructive*** di penyimpanan proyek: file `base_model/textures/texture_*.png` tidak pernah ditimpa di disk, sehingga Reset dan Undo/Redo selalu kembali ke warna asli secara instan.
- Menyediakan *fallback* manual (pilih/kecualikan `Part` atau `ArtMesh` individual) jika heuristik auto-deteksi gagal pada model non-standar.
- Panduan karakter (`ReferenceGuideDialog` / `FullCostumeSplitterDialog`) otomatis mencerminkan warna aktif hasil recolor agar kostum/rambut AI sesuai warna karakter terbaru.
- Untuk Fase 2: memungkinkan penggantian gaya rambut, bentuk telinga (deformasi ringan maupun swap PNG), dan bentuk alis (preset offset maupun swap PNG yang tetap mengikuti gerak alis asli).

### Non-Goals
- Bukan editor lukis piksel bebas (*bitmap paint/brush editor*) di atas atlas tekstur.
- Bukan *re-rigging* penuh untuk membuat fisika 3D helai rambut baru secara otomatis seperti Live2D Cubism Editor desktop.
- Tidak mengubah *keyform* ekspresi mulut/mata/pipi bawaan di Fase 1.
- Tidak memodifikasi format runtime selain paket `.zip` hasil ekspor standar Cubism `4.2` (`V4_02`).

### Anti-Goals (Kegagalan Walau Secara Teknis Jalan)
- **Lineart hitam, putih mata (*sclera*), atau kilau mata (*highlight*) ikut berubah warna** saat pengguna mengubah warna mata/rambut/kulit.
- **Warna anime jenuh terang** (mis. biru `#0066FF` atau kuning `#FFEE22`) **gagal berubah** karena filter kecerahan keliru memakai HSV `V` alih-alih HSL `L`.
- **Warna baju, aksesori, atau bagian lain bocor ikut berubah** karena salah klasifikasi mesh atau *bleeding* di batas pulau UV atlas.
- **Mata/rambut kembali ke warna asli saat kedip, senyum, atau ganti pose** karena mesh dengan *rest-pose opacity == 0* tidak ikut di-recolor.
- **Lag atau lonjakan memori di Android** saat slider digeser atau saat proyek sama sekali tidak memakai fitur warna.
- **Proyek lama (`project.json` tanpa field baru) gagal dimuat** atau menghasilkan file ekspor berbeda saat fitur warna tidak diaktifkan.

## 3. Batasan Teknis (Constraints)

- **Workspace Rust:** `#![forbid(unsafe_code)]` pada `costume_core`, serta lint Clippy ketat (`unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `indexing_slicing = "deny"`).
- **Dependensi:** Tidak menambah crate Rust baru maupun library Gradle baru (`image 0.25`, `ayatsuri-*`, `serde`, `kotlinx.serialization`, Jetpack Compose Material 3, dan OpenGL ES 3.0).
- **Kompatibilitas JSON:** Seluruh field baru di `CostumeProject` dan `ModelSummary` wajib memiliki nilai default (`#[serde(default)]` di Rust dan default parameter di Kotlin `ProjectModels.kt`), format `camelCase`, enum `SCREAMING_SNAKE_CASE`.
- **Konvensi Sisi Layar:** Mengikuti `UiLabels.kt` (`R` = **Kiri Layar**, `L` = **Kanan Layar**).
- **Konvensi UV & Tekstur:** UV di `ayatsuri`/`moc3` dan buffer `Bitmap` Android sama-sama *top-down* (`v = 0` di atas, sesuai `template.rs:92-93` dan `Live2DPreviewRenderer.kt:406`).
- **Arsitektur Ekspor:** `export_costume_zip` tetap menghasilkan `.moc3` versi `ExportVersion::V4_02`; slot tekstur dasar yang **tidak** terkena aturan recolor wajib disalin *verbatim* tanpa kompresi ulang.

## 4. Pendekatan yang Dipertimbangkan (Approaches)

### Fase 1 (Ubah Warna: Rambut, Mata, Alis, Kulit)

| Pendekatan | Kelebihan | Kekurangan | Keputusan |
| :--- | :--- | :--- | :--- |
| **A. Cubism 4.2 `multiply` / `screen` tint per `ArtMesh`** | Sangat ringan, tidak menyentuh tekstur, field sudah ada di `ArtMesh` (`ayatsuri_mit`) dan `moc3_export.rs` mendukung `V4_02`. | `multiply` hanya menggelapkan (tidak bisa ubah biru → pirang/putih/kuning cerah); `screen` memudarkan *lineart* hitam; butuh perubahan format biner `FramePacket` + shader GLSL; tidak bisa memisahkan iris vs putih mata jika satu mesh. | **Tidak dipilih** sebagai mesin utama. |
| **B. UV-Masked HSL/Colorize Recolor di Rust (In-Memory + Proxy Drag + Full-Res Release/Export)** | Mengubah hue penuh sambil menjaga bayangan, *highlight*, dan *lineart* lewat filter **HSL `L`/`S`**; `base_model/textures/` di disk tetap asli; **nol perubahan** `FramePacket` maupun shader GLSL; ekspor kompatibel 100% dengan semua player Cubism 4 (termasuk `WebViewValidatorDialog` tanpa ubahan). | Perlu pemrosesan CPU per tekstur; diatasi dengan cache lazy, proxy `<= 1024 px` + raw RGBA8 saat geser slider, dan full-res saat jari dilepas & ekspor. | **Dipilih (Fase 1).** |
| **C. Shader GLSL per-mesh secara *real-time* saat render** | Pratinjau 60 FPS tanpa rebuild tekstur di CPU. | Tetap wajib menulis ulang PNG saat ekspor `.zip` (duplikasi logika GLSL vs Rust = risiko warna pratinjau ≠ ekspor), plus mengubah `FramePacket`. | **Tidak dipilih**. |

### Fase 2 (Gaya Rambut, Bentuk Telinga, Bentuk Alis)

| Pendekatan | Kelebihan | Kekurangan | Keputusan |
| :--- | :--- | :--- | :--- |
| **A. Deformasi Vertex Langsung pada `ArtMesh` Bawaan Saja** | Mempertahankan tekstur & fisika asli. | Hanya cocok untuk perubahan ringan (telinga elf/proporsi, alis), tidak bisa mengubah potongan rambut pendek menjadi kuncir dua. | **Dipakai sebagian** (preset bentuk telinga & alis). |
| **B. Swap Part PNG Berpanduan (`HEAD_ONLY` Template + Anchor Rig)** | Mendukung gaya rambut, telinga, dan alis apa pun tanpa batas. | Fisika rambut baru memakai `Ayunan Fisika` item kustom; alis baru perlu binding perpindahan (*keyform baking* / IDW) agar tetap ikut naik-turun. | **Dipakai bersama A** (hybrid). |

## 5. Keputusan Desain Fase 1 (Appearance Recolor)

> [!NOTE]
> Seluruh keputusan teknis di bawah ini adalah ketetapan arsitektur hasil *builder check* dan tetap dapat diubah saat review pengguna sebelum implementasi dimulai.

### 5.1 Skema Data (`project.rs` & `ProjectModels.kt`)
- `RecolorPresetKind`: `HAIR`, `EYES_BOTH`, `EYE_LEFT_SCREEN`, `EYE_RIGHT_SCREEN`, `BROWS`, `SKIN`, `CUSTOM`
- `RecolorMode`: `SHIFT`, `COLORIZE`
- `ScreenSide`: `LEFT_SCREEN`, `RIGHT_SCREEN`
- `RecolorRule`:
  - `id: String`
  - `label: String`
  - `presetKind: RecolorPresetKind`
  - `enabled: Boolean = true`
  - `targetPartIds: List<String> = emptyList()`
  - `targetMeshIds: List<String> = emptyList()`
  - `excludedMeshIds: List<String> = emptyList()`
  - `sideFilter: ScreenSide? = null` *(fallback geometris jika kedua mata digabung dalam satu `ArtMesh`)*
  - `mode: RecolorMode` *(default: `COLORIZE` untuk `BROWS`, `SHIFT` untuk `HAIR` / `EYES_*` / `SKIN` / `CUSTOM`; memilih swatch warna otomatis beralih ke `COLORIZE`)*
  - `hueShiftDeg: Float = 0f` (`-180..180`, dipakai saat `SHIFT`)
  - `targetHueDeg: Float = 0f` (`0..360`, dipakai saat `COLORIZE`)
  - `targetSaturation: Float = 0.5f` (`0..1`, dipakai saat `COLORIZE`)
  - `saturationScale: Float = 1f` (`0..2`, dipakai saat `SHIFT`)
  - `lightnessShift: Float = 0f` (`-0.6..0.6`, dipakai pada kedua mode)
  - `minSaturation: Float`, `minLightness: Float`, `maxLightness: Float` *(semua dalam ruang warna **HSL**, bukan HSV)*
  - `edgeExpandPx: Int = 1` (`0..2`)
  - `protectSharedUv: Boolean = true`
  - `linkedToRuleId: String? = null` *(mis. `BROWS` mengikuti `HAIR`)*
- `CostumeProject` menambah `#[serde(default)] pub recolor_rules: Vec<RecolorRule>` (Kotlin: `val recolorRules: List<RecolorRule> = emptyList()`).

### 5.2 Filter HSL Default per Preset (Menjaga Warna Cerah, *Sclera*, *Highlight*, dan *Lineart*)
Pemilihan **HSL** memastikan warna anime cerah (mis. `#0066FF` → `L = 0.50`, `#FFEE22` → `L = 0.57`) tetap lolos, sementara putih mata (`#FFFFFF` → `S = 0.0, L = 1.0`) dan kilau putih lembut (`#F2F4F8` → `S ≈ 0.02, L ≈ 0.96`) tetap terlindungi:

| Preset | Default `mode` | `minSaturation` | `minLightness` | `maxLightness` | `edgeExpandPx` |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `HAIR` | `SHIFT` | `0.05` | `0.08` | `0.94` | `1` |
| `EYES_BOTH` / `EYE_LEFT_SCREEN` / `EYE_RIGHT_SCREEN` | `SHIFT` | `0.14` | `0.06` | `0.92` | `1` |
| `BROWS` | `COLORIZE` | `0.00` | `0.00` | `0.95` | `1` |
| `SKIN` | `SHIFT` | `0.04` | `0.12` | `0.97` | `1` |
| `CUSTOM` | `SHIFT` | `0.00` | `0.00` | `1.00` | `1` |

**Proteksi *lineart* saat `lightnessShift > 0`:** pada aturan `BROWS` (yang menerima `minLightness = 0.0`), piksel sangat gelap (`L <= 0.03`) tidak dinaikkan ke abu-abu secara agresif (faktor atenuasi linear `(L / 0.08).clamp(0.0, 1.0)`) kecuali pengguna memakai `CUSTOM` atau sengaja menggeser ke warna sangat terang.

### 5.3 Aturan Kepemilikan UV, *Non-Rest-Pose Meshes*, dan Komposisi Multi-Aturan
- **Mesh mana yang masuk kandidat (`effective_original_meshes`):**
  - Hitung visibilitas historis tiap mesh asli: sebuah mesh dianggap **aktif** apabila `mesh.enabled && !mesh.indices.is_empty()` **dan** tidak disembunyikan oleh `project.hidden_part_ids` atau `project.hidden_mesh_ids`, **dan** memiliki setidaknya satu keyform dengan `opacity > 0.001` (atau `opacities` kosong).
  - Artinya: mesh mata kedip/senyum atau varian poni yang `opacity == 0` di pose istirahat **tetap** masuk `OWNER_TARGET` sehingga tidak kembali ke warna asli saat animasi berjalan.
  - Mesh baju/aksesoris yang sedang disembunyikan di `PartTab` (`hidden_part_ids` / `hidden_mesh_ids`) **dikeluarkan** dari `OWNER_PROTECTED`, sehingga tidak menghalangi recolor kulit bila suatu model berbagi pulau UV.
  - Mesh yang hanya dipakai sebagai `art.masks` hanya masuk `OWNER_TARGET` bila memang cocok dengan token aturan (masker putih mata otomatis ter-exclude oleh filter sclera).
- **Komposisi Multi-Aturan (Deterministik, Anti Double-Shift):**
  - Semua aturan aktif dievaluasi terhadap **buffer tekstur dasar asli** (bukan menumpuk pergeseran HSL berulang kali).
  - Untuk tiap piksel di peta pemilik `owner_map`:
    - Jika piksel dicakup oleh aturan aktif, **aturan terakhir di daftar (urutan bawah / lebih spesifik) menang** (`winner = Some(rule_idx)`), sehingga `CUSTOM` di bawah `HAIR` atau `EYE_LEFT_SCREEN` di bawah `EYES_BOTH` menimpa piksel tersebut secara bersih tanpa *double hue shift*.
    - Jika piksel juga dicakup oleh mesh aktif **non-target** (tidak terkena aturan aktif mana pun) dan `rule.protect_shared_uv == true`, piksel tersebut berstatus **dilindungi** (`PROTECTED`) dan tidak diubah.
    - Ekspansi tepi (`edgeExpandPx`, 1–2 px) hanya mengisi piksel kosong/tidak dimiliki (bukan `PROTECTED` dan bukan milik aturan lain).
- **Cache Invalidasi:**
  - Signature cache recolor di `PreviewSession` dihitung dari `(recolor_rules, hidden_part_ids, hidden_mesh_ids, preview_max_side)`. Mengubah `custom_items` (geser/ubah baju) **tidak** memicu ulang recolor tekstur dasar.

### 5.4 Resolusi `linkedToRuleId` (`BROWS` → `HAIR`)
- Urutan evaluasi: aturan non-linked dievaluasi lebih dulu; siklus (`A -> B -> A`) dan `linkedToRuleId` menggantung diabaikan dengan aman (kembali memakai nilai tersimpan rule itu sendiri).
- Jika induk memakai `COLORIZE`: aturan anak menyalin `targetHueDeg` dan `targetSaturation` induk (sambil mempertahankan `lightnessShift` dan filter HSL miliknya sendiri).
- Jika induk memakai `SHIFT`: hitung **median/dominan HSL** dari piksel yang benar-benar berubah pada aturan induk (`sample_dominant_hsl`, memakai rata-rata melingkar untuk hue & median untuk saturasi), lalu pakai sebagai `targetHueDeg`/`targetSaturation` efektif pada aturan anak `COLORIZE`.
- Saat aturan induk **dinonaktifkan atau dihapus** di UI, `EditorViewModel` otomatis melepas tautan (`linkedToRuleId = null`) sambil menyimpan nilai efektif terakhir pada aturan anak agar warna alis tidak mendadak lompat atau hilang.

### 5.5 Deteksi Otomatis & Fallback *Heterochromia* (`EYE_LEFT_SCREEN` / `EYE_RIGHT_SCREEN`)
- Token nama (case-insensitive, strip `_`/`-`):
  - `HAIR`: `hair`, `kami`, `bang`, `poni`, `ahoge`, `fronthair`, `sidehair`, `backhair` (exclude: `ribbon`, `pin`, `clip`, `band`, `acc`, `hat`, `ornament`, `star`, `flower`).
  - `EYE_LEFT_SCREEN` (`R` rig) & `EYE_RIGHT_SCREEN` (`L` rig): `iris`, `pupil`, `eyeball`, `hitomi`, `doukou`, atau mesh di bawah `PartEyeR`/`PartEyeL` (exclude: `white`, `sclera`, `shirome`, `lash`, `matsuge`, `highlight`, `kira`, `shine`, `glint`, `light`, `shadow`, `kage`, `tear`, `namida`, `line`, `fold`, `lid`, `mabuta`).
  - `BROWS`: `eyebrow`, `brow`, `mayu`.
  - `SKIN`: `skin`, `hada`, atau mesh di bawah part `face`/`neck`/`body`/`arm`/`hand`/`leg`/`foot` dengan exclude ketat (`cloth`, `shirt`, `dress`, `skirt`, `sleeve`, `sock`, `shoe`, `suit`, `ribbon`, `belt`, `eye`, `brow`, `mouth`, `teeth`, `tongue`, `hair`, `cheek`, `blush`, `shadow`, `line`, `tear`, `sweat`, `nail`, `acc`, `pin`, `hat`, `bag`).
- **Fallback *Heterochromia* Geometris:** jika mesh iris/mata tidak memiliki token sisi `R`/`L`:
  - Hitung `head_cx` (pusat X mesh kepala/wajah pada pose istirahat, fallback ke `0.0`).
  - Bila satu mesh berada seluruhnya di sisi kiri (`max_x <= head_cx + eps`) → `EYE_LEFT_SCREEN`; sisi kanan (`min_x >= head_cx - eps`) → `EYE_RIGHT_SCREEN`.
  - Bila **satu `ArtMesh` menggabungkan kedua iris** melintasi `head_cx`, `suggest_recolor_targets` menyertakan `sideFilter = Some(LEFT_SCREEN)` / `Some(RIGHT_SCREEN)`; rasterizer UV memeriksa koordinat world-X pose istirahat yang diinterpolasi per segitiga untuk memisahkan sisi kiri & kanan layar.

### 5.6 Transport, Lazy Cache, Proxy Preview, dan Panduan Karakter
- **Lazy Decode:** `PreviewSession` **tidak** mendekode tekstur dasar saat `open()`. Buffer RGBA penuh & proxy (`max_side = 1024` via `Lanczos3`) baru didekode saat minimal satu aturan recolor aktif.
- **Mode Preview Proxy vs Full-Res:**
  - Saat slider warna digeser (*live drag*, debounce `~90 ms`), `apply_project_with_preview_cap(..., Some(1024))` memproses proxy `<= 1024 px` sehingga latensi CPU tetap ringan di perangkat Android.
  - Saat jari dilepas (*commit*) dan saat ekspor (`export_costume_zip`), pemrosesan selalu berjalan pada **resolusi asli penuh**.
- **Transport JNI Biner Raw RGBA8:**
  - `nativeGetRecoloredBaseTextureRgba(handle: Long, slot: Int): ByteArray?` mengembalikan `null` jika slot tidak direcolor, atau paket little-endian `[width: u32, height: u32, rgba: u8[w*h*4]]`.
  - Menghindari biaya PNG encode di Rust dan `BitmapFactory.decodeByteArray` di Kotlin saat slider digeser.
  - `Live2DPreviewRenderer.setRecoloredBaseTexture(slot, width, height, rgbaOrNull)`: mengunggah RGBA8 langsung via `glTexImage2D`, atau bila `null` (dan slot sebelumnya pernah direcolor), menandai `pendingBasePaths` agar mengunggah kembali file asli `baseTexturePaths[slot]`.
  - Saat konteks EGL hilang dan dibuat ulang (`onSurfaceCreated`), `Live2DPreviewRenderer` mengunggah ulang `latestRecoloredBaseTextures` di atas `latestBasePaths`.
- **Ekspor & Panduan Karakter:**
  - `export_costume_zip`: slot yang punya aturan aktif menulis PNG hasil recolor full-res ke `textures/<file_name>`; slot lain tetap disalin *verbatim*. (`WebViewValidatorDialog` otomatis ikut akurat karena memakai `export_costume_zip`.)
  - `render_reference_template`: menerima override `HashMap<usize, (u32, u32, Vec<u8>)>` agar gambar panduan **`Panduan`** & **`Pecah`** ikut menampilkan warna rambut/mata/alis/kulit terbaru.

### 5.7 Antarmuka Pengguna (`ColorTab.kt`)
- `EditorScreen.kt` diperluas menjadi 4 tab dengan label ringkas satu baris: `Item`, `Warna`, `Bagian`, `Gerak`.
- Kartu cepat di `ColorTab.kt`: `Rambut`, `Mata` (dengan toggle `Pisah Mata Kiri & Kanan`), `Alis` (dengan toggle `Ikut Warna Rambut`), `Kulit`, serta `+ Aturan Kustom`.
- Tiap kartu menyediakan toggle aktif, palet *swatch* cepat (otomatis `COLORIZE`), mode `Geser Warna` / `Ganti Warna`, slider `Warna (Hue)`, `Kepekatan`, `Terang`, expander `Filter Detail` (toleransi HSL + *expand edge* + `Lindungi UV Bersama`), dan dialog `Atur Potongan Target` untuk koreksi manual.

## 6. Keputusan Terbuka Khusus Fase 2 (Dikonfirmasi Sebelum Eksekusi Plan 2)

Tiga pilihan arsitektur di [Plan 2](../plans/2026-12-26-head-hair-ear-swap.md) disiapkan dengan rekomendasi default namun perlu persetujuan pengguna sebelum Fase 2 dikerjakan:
1. **Offset bentuk alis bawaan (`PARAM_BROW_*`):** *rekomendasi* = bake offset langsung ke keyform vertex mesh alis (bukan mengubah default parameter, supaya `.motion3.json` yang meng-key `PARAM_BROW_*` tidak menimpa pengaturan pengguna).
2. **Deformasi telinga bawaan (`elf_tip`, `width`, `height`, `angle`):** *rekomendasi* = aktif hanya jika model memiliki `ArtMesh` telinga terpisah; bila telinga menyatu di `PartFace`/`PartHead`, UI otomatis menyarankan alur **Swap PNG Telinga**.
3. **Swap PNG alis mengikuti gerak ekspresi:** *rekomendasi* = baking perpindahan IDW/rigid dari mesh alis asli (mengikuti pola arm/leg baking di `pipeline.rs`), dengan opsi toggle **Auto-sembunyikan part/mesh asli** saat memasang swap rambut/telinga/alis.
