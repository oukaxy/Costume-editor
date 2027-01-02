# Rem Costume Studio

Aplikasi editor Android *standalone* (`com.ecosystemku.costumestudio`) untuk memodifikasi kostum dan aksesoris pada model karakter **Live2D Cubism 4** (`.model3.json` + `.moc3`), ditenagai *engine* Rust berlisensi MIT (`libcostume_core.so`) dan antarmuka Jetpack Compose + OpenGL ES 3.0.

> **Baru menggunakan aplikasi ini?** Baca [**Panduan Pengguna Lengkap (`docs/PANDUAN_PENGGUNA.md`)**](docs/PANDUAN_PENGGUNA.md) untuk tata cara pemakaian langkah demi langkah, penjelasan detail tiap fitur, resep kostum & aksesoris, tips & trik, serta troubleshooting.

---

## Daftar Isi

1. [Ringkasan Proyek & Konsep Dasar](#1-ringkasan-proyek--konsep-dasar)
2. [Arsitektur Sistem End-to-End](#2-arsitektur-sistem-end-to-end)
3. [Struktur Direktori & Modul](#3-struktur-direktori--modul)
4. [Lapisan Engine Native Rust (`rust/`)](#4-lapisan-engine-native-rust-rust)
   - [4.1 Konfigurasi Workspace & Lints](#41-konfigurasi-workspace--lints)
   - [4.2 Crate MIT Vendored (`ayatsuri_mit`)](#42-crate-mit-vendored-ayatsuri_mit)
   - [4.3 Skema Data Proyek (`project.rs`)](#43-skema-data-proyek-projectrs)
   - [4.4 Inspeksi Rig & Resolusi Deformer (`inspect.rs`)](#44-inspeksi-rig--resolusi-deformer-inspectrs)
   - [4.5 Normalisasi Gambar & Texture Atlas Packing (`atlas.rs`)](#45-normalisasi-gambar--texture-atlas-packing-atlasrs)
   - [4.6 Ekstraksi Layer PSD (`psd.rs`)](#46-ekstraksi-layer-psd-psdrs)
   - [4.7 Pipeline Modifikasi `.moc3`, Auto-Mesh, Arm Binding & Ekspor (`pipeline.rs`)](#47-pipeline-modifikasi-moc3-auto-mesh-arm-binding--ekspor-pipeliners)
   - [4.8 Evaluasi Frame Real-Time (`session.rs`)](#48-evaluasi-frame-real-time-sessionrs)
5. [Jembatan JNI & Protokol Biner `FramePacket`](#5-jembatan-jni--protokol-biner-framepacket)
6. [Lapisan Aplikasi Android (`android/`)](#6-lapisan-aplikasi-android-android)
   - [6.1 Renderer OpenGL ES 3.0 & Clipping Mask (`gl/`)](#61-renderer-opengl-es-30--clipping-mask-gl)
   - [6.2 Manajemen Proyek & Keamanan ZIP (`ProjectRepository.kt`)](#62-manajemen-proyek--keamanan-zip-projectrepositorykt)
   - [6.3 State Management & Undo/Redo (`EditorViewModel.kt`)](#63-state-management--undoredo-editorviewmodelkt)
   - [6.4 Antarmuka Pengguna & Kamus Istilah Awam (`ui/`)](#64-antarmuka-pengguna--kamus-istilah-awam-ui)
   - [6.5 Validator Runtime Cubism 4 Offline (`WebViewValidatorDialog.kt`)](#65-validator-runtime-cubism-4-offline-webviewvalidatordialogkt)
7. [Pengujian (Unit & Integration Tests)](#7-pengujian-unit--integration-tests)
8. [Build, Signing APK & CI/CD (GitHub Actions)](#8-build-signing-apk--cicd-github-actions)

---

## 1. Ringkasan Proyek & Konsep Dasar

**Rem Costume Studio** memungkinkan pengguna mengganti pakaian, menyembunyikan baju bawaan, serta menambahkan aksesoris pada model karakter Live2D Cubism 4 langsung dari perangkat Android tanpa perlu melakukan *re-rigging* ulang di PC.

### Prinsip Desain Utama
1. **Non-Destructive terhadap Rig & Tekstur Asli:**
   - Seluruh animasi gerak bawaan (`.motion3.json`), fisika rambut/rok (`Character.physics3.json`), ekspresi wajah, dan parameter rig asli dipertahankan.
   - Tekstur bawaan model (`textures/texture_00.png`, dst.) tidak pernah dimodifikasi atau dikompres ulang; item kostum baru dikemas ke halaman atlas terpisah (`textures/texture_01.png`, `texture_02.png`, dst.).
   - Menyembunyikan bagian/baju lama tidak menghapus slot `Part` atau `ArtMesh` dari tabel biner `.moc3` sehingga seluruh referensi indeks *motion* dan *physics* tetap valid.
2. **Pemrosesan Native Berperforma Tinggi di Android:**
   - Seluruh parsing biner `.moc3`, pembuatan *triangular lattice mesh*, *texture packing*, *skinning* multi-sendi, simulasi fisika, dan serialisasi ekspor Cubism `4.2` (`V4_02`) berjalan di Rust (`libcostume_core.so`, arsitektur `arm64-v8a`) tanpa ketergantungan SDK berlisensi tertutup.
3. **Antarmuka Ramah Pengguna Awam:**
   - Istilah teknis Live2D (seperti `PartUpperBody`, `PARAM_ARM_R_ROTATE`, `Deformer`, `ArtMesh`, `Draw Order`, `Atlas`) diterjemahkan ke istilah sehari-hari melalui modul `UiLabels.kt`, sementara pencarian tetap mendukung kata kunci teknis maupun awam.

---

## 2. Arsitektur Sistem End-to-End

```text
+-----------------------------------------------------------------------------+
|                        Android App (Kotlin / Jetpack Compose)               |
|                                                                             |
|  ProjectListScreen   EditorScreen (ItemTab | PartTab | MotionTestTab)       |
|         |                  |                |                |              |
|         +------------------+----------------+----------------+              |
|                            |                                                |
|                            v                                                |
|                    EditorViewModel                                          |
|              (StateFlow, Undo/Redo, Idle Preview)                           |
|                 |                      |                                    |
|                 v                      v                                    |
|        ProjectRepository      Live2DPreviewView + Live2DPreviewRenderer     |
|      (ZIP import/anti-ZipSlip,    (Touch Drag/Pinch/Rotate + Gizmo +        |
|       project.json persistence)    OpenGL ES 3.0 Dual-Pass Mask Renderer)   |
|                 |                      ^                                    |
|                 |                      | FramePacket (Binary Little-Endian) |
|                 v                      |                                    |
|               CostumeCoreBridge (JNI Bindings + JsonEnvelope<T>)            |
+----------------------------------------+------------------------------------+
                                         | libcostume_core.so (arm64-v8a)
+----------------------------------------v------------------------------------+
|                     Rust Native Engine (costume_core_jni)                   |
|                                                                             |
|   costume_core:                                                             |
|     - inspect.rs   : Inspeksi .moc3, scoring deformer, rantai sendi lengan  |
|     - psd.rs       : Parsing & trimming layer .psd via tinypsd              |
|     - atlas.rs     : Normalisasi RGBA + Shelf Bin-Packing ke halaman PNG    |
|     - pipeline.rs  : Automesh, LBS/IDW Arm Baking, modifikasi & ekspor ZIP  |
|     - session.rs   : PreviewSession, Puppet kinematics + physics step       |
|                                                                             |
|   vendor/ayatsuri_mit (MIT):                                                |
|     - openmoc3 | ayatsuri-format | ayatsuri-core | ayatsuri-import | cmo3   |
+-----------------------------------------------------------------------------+
```

### Alur Validasi Ekspor Sekunder (WebView)
Sebelum atau saat menguji hasil ekspor, `WebViewValidatorDialog` mengekspor bundel sementara dan memuatnya menggunakan `WebViewAssetLoader` bersama runtime JavaScript Cubism 4 (`live2dcubismcore.min.js`, `pixi.min.js`, `cubism4.min.js`) secara *offline* dari `app/src/main/assets/validator/` untuk memastikan file `.moc3` dan `.model3.json` terbaca sempurna oleh *player* Cubism 4 resmi.

---

## 3. Struktur Direktori & Modul

```text
.
├── .github/workflows/android-apk.yml    # Pipeline CI/CD: test Rust, build .so, test & build APK
├── README.md                            # Dokumentasi utama proyek
├── docs/
│   ├── PANDUAN_PENGGUNA.md              # Panduan pengguna lengkap, tips & trik, troubleshooting
│   └── superpowers/plans/               # Rencana implementasi awal
├── rust/                                # Engine native & JNI (lihat rust/README.md)
│   ├── Cargo.toml                       # Cargo workspace (Edition 2024, lints ketat)
│   ├── README.md
│   ├── costume_core/                    # Crate inti logika modder & pipeline (forbid unsafe)
│   │   ├── src/
│   │   │   ├── lib.rs                   # Definisi modul & CoreError
│   │   │   ├── project.rs               # Model data JSON (CostumeProject, CostumeItem)
│   │   │   ├── inspect.rs               # Ringkasan model & heuristik pemilihan deformer/lengan
│   │   │   ├── atlas.rs                 # Resize Lanczos3 & Shelf bin-packer PNG
│   │   │   ├── psd.rs                   # Pembaca & pengekstrak layer Adobe PSD
│   │   │   ├── recolor.rs               # Engine recolor tekstur UV-masked HSL/Colorize & auto-suggest
│   │   │   ├── head_shape.rs            # Deteksi telinga/alis terpisah, deformasi telinga & offset keyform alis
│   │   │   ├── pipeline.rs              # Automesh, arm/brow baking (LBS/IDW), build & export ZIP
│   │   │   ├── session.rs               # Evaluator frame real-time, cache recolor lazy & physics
│   │   │   └── template.rs              # Renderer panduan full/close-up kepala & peta zona Voronoi
│   │   └── tests/                       # 6 suite integration test (atlas, roundtrip, inspect_rem, psd, recolor, head_shape)
│   ├── costume_core_jni/                # Bridge JNI cdylib -> libcostume_core.so
│   │   └── src/lib.rs
│   └── vendor/ayatsuri_mit/             # Crate MIT Ayatsuri2D (openmoc3, format, core, import, cmo3)
└── android/                             # Frontend Android (lihat android/README.md)
    ├── build.gradle.kts                 # Plugin Android/Kotlin/Compose/Serialization
    ├── gradle/libs.versions.toml        # Version catalog (AGP 8.7.2, Kotlin 2.0.21, SDK 35)
    ├── README.md
    └── app/
        ├── build.gradle.kts             # Config SDK (min 26, target 35, ABI arm64-v8a, keystore)
        ├── debug.keystore               # Keystore debug PKCS12 konsisten untuk update APK mulus
        └── src/
            ├── main/
            │   ├── AndroidManifest.xml  # Mewajibkan OpenGL ES 3.0 (0x00030000) & izin INTERNET (AI opsional)
            │   ├── assets/validator/    # Validator WebView Pixi + Live2D Cubism 4 JS
            │   └── java/com/ecosystemku/costumestudio/
            │       ├── MainActivity.kt
            │       ├── ai/
            │       │   ├── AiProviderConfig.kt        # Konfigurasi & penyimpanan lokal provider Gemini / OpenAI-Compatible
            │       │   └── AiCostumeVisionClient.kt   # Klien HTTP Vision, tes koneksi & parser poligon zona kostum
            │       ├── core/CostumeCoreBridge.kt
            │       ├── data/
            │       │   ├── MotionClipPlayer.kt
            │       │   └── ProjectRepository.kt
            │       ├── gl/
            │       │   ├── Live2DPreviewRenderer.kt
            │       │   └── Live2DPreviewView.kt
            │       ├── model/ProjectModels.kt
            │       └── ui/
            │           ├── AiProviderSettingsDialog.kt
            │           ├── EditorScreen.kt
            │           ├── EditorViewModel.kt
            │           ├── ExportSheet.kt
            │           ├── FullCostumeSplitterDialog.kt
            │           ├── FullCostumeSplitterEngine.kt
            │           ├── HeadSplitterDialog.kt
            │           ├── HeadSplitterEngine.kt
            │           ├── HeadSwapSheet.kt
            │           ├── PngCropDialog.kt
            │           ├── ProjectListScreen.kt
            │           ├── PsdLayerPickerDialog.kt
            │           ├── ReferenceGuideDialog.kt
            │           ├── UiLabels.kt
            │           ├── WebViewValidatorDialog.kt
            │           ├── WhiteBackgroundRemover.kt
            │           └── tabs/
            │               ├── ColorTab.kt
            │               ├── ItemTab.kt
            │               ├── PartTab.kt
            │               └── MotionTestTab.kt
            └── test/java/com/ecosystemku/costumestudio/ProjectRepositoryTest.kt
```

Referensi cepat per sub-modul: [`rust/README.md`](rust/README.md), [`android/README.md`](android/README.md), [`docs/superpowers/plans/`](docs/superpowers/plans/2026-12-16-rem-costume-studio.md).

---

## 4. Lapisan Engine Native Rust (`rust/`)

### 4.1 Konfigurasi Workspace & Lints
Pada `rust/Cargo.toml`:
- **Rust Edition:** `2024`, resolver `3`.
- **Keamanan Memori (`costume_core`):** `#![forbid(unsafe_code)]` pada `lib.rs` dan `[workspace.lints.rust] unsafe_code = "forbid"`. Blok `unsafe` hanya diizinkan secara terkontrol di `costume_core_jni` untuk *pointer handle* sesi JNI.
- **Clippy Strict Policy:** `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `indexing_slicing = "deny"` — seluruh akses array dan *error handling* wajib menggunakan `Result`/`Option` dan `.get(...)` agar tidak terjadi crash di sisi native.
- **Optimasi Release:** `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`.

### 4.2 Crate MIT Vendored (`ayatsuri_mit`)
Engine ini memanfaatkan komponen berlisensi MIT dari proyek **Ayatsuri2D** (tanpa menyertakan modul editor berlisensi GPL):
- `openmoc3`: dekoder dan enkoder biner langsung untuk format `.moc3`.
- `ayatsuri-format`: struktur data model tingkat tinggi (`Model`, `Part`, `Deformer`, `DeformerKind`, `ArtMesh`, `Binding`, `BindingAxis`, `Parameter`, `Blend`).
- `ayatsuri-core`:
  - `Puppet`: mengevaluasi pohon kinematika *deformer*, *keyform interpolation*, *physics simulation*, dan menghasilkan daftar `drawables` terurut beserta koordinat vertex hasil deformasi.
  - `edit`: utilitas manipulasi graf model (`insert_art_mesh`, `set_parent`, `free_mesh_id`).
  - `automesh`: generator *lattice triangular mesh* otomatis dari *alpha channel* gambar PNG.
- `ayatsuri-import`: `from_moc3`, `to_moc3(ExportVersion::V4_02)`, `export_warnings`, serta `read_document` (dengan `tinypsd` untuk membaca lapisan `.psd`).
- `cmo3`: utilitas kompatibilitas format proyek Cubism.

### 4.3 Skema Data Proyek (`project.rs`)
Seluruh konfigurasi draf kostum diserialisasi sebagai JSON (`camelCase` di JSON, `SCREAMING_SNAKE_CASE` untuk enum) dan dibagikan identik dengan Kotlin (`ProjectModels.kt`):
- `CostumeProject`: menyimpan `id`, `name`, `baseModelDir`, `hiddenPartIds`, `hiddenMeshIds`, `customItems`, `recolorRules`, `headShape` (opsional `HeadShapeAdjustments`: `earPreset`, `earScaleX/Y`, `earTipPull`, `earAngleDeg`, `browOffsetY`, `browAngleDeg`, `browThicknessScale`), `maxAtlasSize` (default `2048`), dan `updatedAtEpochMs`.
- `CostumeItem`:
  - `transform` (`ItemTransform`): `centerX`, `centerY`, `scaleX`, `scaleY`, `rotationDeg`, `pivotX` (default `0.5`), `pivotY` (default `0.5`).
  - `attachTarget` (`AttachTarget`): `HEAD`, `HEAD_WITH_BODY`, `BODY`, `BODY_WITH_ARMS`, `NECK`, `ARM_L`, `ARM_R`, `HAND_L`, `HAND_R`, `LEG`, `LEG_L`, `LEG_R`, `BROW_L`, `BROW_R`, `ROOT`, `CUSTOM`.
  - `targetDeformerId`: ID deformer spesifik jika `attachTarget == CUSTOM`.
  - `meshPreset` (`MeshPreset`): `LIGHT`, `STANDARD`, `DENSE`.
  - `drawOrderAnchor` (`DrawOrderAnchor`): `side` (`BEFORE`, `AFTER`, `EXACT`), `partId`, `value`.
  - `opacity`, `blendMode` (`NORMAL`, `ADD`, `MULTIPLY`), `mirrorX`.
  - `physicsSway` (`PhysicsSwayPreset`): `NONE`, `LIGHT`, `MEDIUM`, `STRONG` (default `NONE`).
  - `locked` (`Boolean`, default `false`, khusus sisi Android/UI editor untuk mengunci item agar tidak tergeser/terhapus).

### 4.4 Inspeksi Rig & Resolusi Deformer (`inspect.rs`)
1. **`summarize_model(model)`:**
   - Menjalankan evaluasi `Puppet` pada pose istirahat untuk menghitung *bounding box* `(cx, cy)` setiap `Part` berdasarkan seluruh vertex `ArtMesh` di bawahnya.
   - Menghimpun daftar `PartInfo` (`meshCount`, rentang `minDrawOrder`..`maxDrawOrder`), `ArtMeshInfo`, `DeformerInfo` (`warp`, `rotation`, `bone`, plus `boundParams`), `ParamInfo`, serta `resolvedAnchors`.
2. **Heuristik Pemilihan Deformer (`find_best_deformer_opts`):**
   - Menilai setiap deformer berdasarkan kecocokan parameter pada dirinya maupun rantai leluhurnya (`chain_hits * 35 + self_hits * 15`), kecocokan ID deformer (`+25` / `-35` dengan *override* otoritatif bila parameter atau bagian di bawahnya cocok—tahan terhadap ID *copy-paste* seperti deformer lengan kiri yang masih bernama `B_ARM_R_*`), kepemilikan mesh terhadap token bagian tubuh, penalti sub-fitur wajah (`-40`), preferensi tipe `Rotation` (`+20` untuk lengan), luas jangkauan `Warp` (`prefer_wide_warp` untuk `HEAD` agar memilih warp kepala penuh bukan sub-warp kecil), dan kedalaman pohon (`-2 * depth`).
   - Untuk `NECK`, mensyaratkan kecocokan bagian `PartNeck` / `collar` / `choker` (`require_part_or_id_hit = true`) sebelum *fallback* ke `BODY`.
   - Untuk `ArmL` dan `ArmR`, terdapat pencarian bertingkat: mencari sendi bahu `Rotation` dulu (`PARAM_SHOULDER_*` dengan `require_param_hit = true`), lalu *fallback* ke sendi siku (`PARAM_ARM_*_ROTATE`).
3. **Resolusi Rantai Sendi Lengan (`resolve_arm_chain` -> `ArmRigChain`):**
   - Mencari `arm_part` (mis. `PartArmR` / `PartArmL`) sambil mengecualikan sisi berlawanan (`opp_tokens`).
   - Menyaring sakelar pose tangan diskret (`PARAM_HAND_R/L_01..11`) dan sakelar urutan gambar (`PARAM_ARM_R/L_ORDER`) melalui `is_non_motion_arm_param`, menahan ID *copy-paste* sisi berlawanan bila parameter/bagian otoritatif cocok, serta memangkas warp daun yang redundan saat kerangka rotasi `Bahu -> Siku -> Pergelangan` sudah terbentuk, lalu menghitung **Lowest Common Ancestor (LCA)** sebagai `top_deformer`.

### 4.5 Normalisasi Gambar & Texture Atlas Packing (`atlas.rs`)
1. **`decode_and_normalize_image(bytes, max_side)`:**
   - Mendekode PNG/JPEG menjadi buffer RGBA8. Jika lebar atau tinggi melebihi `max_side`, gambar diperkecil secara proporsional menggunakan filter `Lanczos3`.
2. **`pack_atlas(items, max_page_size, padding)`:**
   - Menggunakan algoritma **Shelf Bin-Packing**:
     - Mengurutkan item dari yang paling tinggi (*tallest-first*) untuk efisiensi ruang baris (*shelf*).
     - Menyisipkan padding antar slot (`CUSTOM_ATLAS_PADDING = 8px`) guna mencegah *texture bleeding* saat interpolasi bilinear OpenGL.
     - Dimensi setiap halaman otomatis dibulatkan ke *power-of-two* terdekat (`512`, `1024`, `2048`, maks `4096`), menghasilkan PNG byte vector yang nantinya ditulis sebagai `texture_01.png`, dst.
     - Jika ukuran satu item melebihi `max_page_size - 2 * pad`, mengembalikan `CoreError::AtlasOverflow`.

### 4.6 Ekstraksi Layer PSD (`psd.rs`)
- **`list_psd_layers`**: membaca berkas `.psd` via `ayatsuri_import::read_document` (`tinypsd`), menyaring layer dengan ukuran `0` atau *alpha* kosong total, lalu mengembalikan metadata (`index`, `name`, `groups`, `x`, `y`, `width`, `height`, `docWidth`, `docHeight`, `visible`, `opacity`).
- **`extract_psd_layers_to_png`**:
  - Menghitung *bounding box* piksel non-transparan (*auto-trim* margin kosong).
  - Menormalisasi ukuran terhadap batas halaman atlas dan menyimpannya ke folder lokal proyek.
  - Memetakan pusat layer dari ruang piksel PSD ke koordinat kanvas model (`suggested_center_x`, `suggested_center_y`) agar posisi item langsung mendekati letak aslinya di kanvas PSD.

### 4.7 Pipeline Modifikasi `.moc3`, Auto-Mesh, Arm Binding & Ekspor (`pipeline.rs`)
Proses inti `build_modified_model`:
1. **Penyembunyian Bagian Lama (`hide_parts_and_meshes`):**
   - Menandai `Part` target dan seluruh anak pohonnya secara rekursif, serta `ArtMesh` individual yang disembunyikan.
   - Mengosongkan `indices`, menyetel `visible = false`, `enabled = false`, dan `opacities = 0.0` tanpa mengubah indeks array `parts`/`art_meshes`.
2. **Pembuatan Mesh Segitiga (`automesh_params`):**
   - Menghasilkan *triangular lattice mesh* dari mask *alpha* item menggunakan `ayatsuri_core::automesh::generate` dengan jarak grid:
     - `MeshPreset::Light`: `80.0 px`
     - `MeshPreset::Standard`: `50.0 px`
     - `MeshPreset::Dense`: `30.0 px`
   - Adaptif mengecilkan spasi jika sisi minimum gambar `< outline * 2.2`, serta jatuh ke quad 4-titik jika hasil triangulasi kosong atau melebihi batas vertex `u16::MAX`.
3. **Transformasi Geometri & UV:**
   - Setiap titik `(px, py)` dipusatkan ke `(half_w, half_h)`, diskalakan (`scaleX`, `scaleY`), dibalik jika `mirrorX`, dibagi `pixels_per_unit`, diputar `rotationDeg`, lalu digeser ke `(centerX, centerY)`.
   - Koordinat UV dipetakan ke slot atlas dengan *clamping* `[-2, w+2]` piksel di dalam margin padding 8px.
4. **Resolusi Urutan Lapisan & Dynamic Draw-Order (`resolve_draw_order_and_beside`, `detect_dynamic_draw_order`):**
   - Menghitung nilai `draw_order` pose istirahat (menggunakan evaluasi `Puppet` pada nilai default) dan referensi mesh tetangga (`beside`) berdasarkan `DrawAnchorSide::Before` (`min_order - 2`), `After` (`max_order + 2`), atau `Exact`.
   - Mendeteksi parameter pengubah urutan lapisan dinamis pada bagian asli (seperti `PARAM_ARM_R_ORDER` / `PARAM_ARM_L_ORDER` saat animasi menggerakkan tangan ke belakang punggung) lalu otomatis menambahkan sumbu `draw_orders` tersebut ke item kostum lengan sehingga manset/lengan baju ikut masuk ke belakang badan & rok. Khusus item non-lengan (mis. jubah/jaket/tas pada `BODY`) yang dijangkarkan `BEFORE` maupun `AFTER` part lengan (`non_arm_arm_part_side`, `part_peak_max_draw_order`, `hoist_mesh_around_arm_part_if_grouped`), urutannya dijaga **statis** (memakai puncak urutan dinamis lengan untuk `AFTER` dan diangkat keluar dari sub-grup dinamis lengan) agar jubah tidak ikut tertarik ke belakang badan saat lengan bergerak ke belakang.
   - **Pemisahan Kedalaman Siku Otomatis (`resolve_arm_elbow_depth_split`, `slice_mesh_by_signed_dist`, `clip_keep_side`):** Untuk item lengan otomatis (`ARM_R` / `ARM_L`, tanpa deformer kustom maupun `physicsSway`) yang dipasang `AFTER` part lengannya (`Dpn Lengan Kiri/Kanan Layar`), pada rig yang memisahkan mesh bahu/lengan atas statis (di bawah `shoulder_di`, di belakang badan) dan lengan bawah dinamis (di bawah `elbow_di`, seperti `rem` & `rem_swimsuit`), lengan panjang otomatis dibangun dengan skema **3 lapis mulus**: (1) *smoothstep LBS* penuh (`axis_caps` sumbu lengan utama `15` key agar *chord shortening* turun 4x pada tekukan dalam) dipotong satu kali mengikuti **lengkungan siku membulat (*rounded elbow arch*)** (`along - (perp^2 / (2 * arch_radius))`, menyerupai kubah siku `ArtMesh138`/`ArtMesh172`) menjadi `*_upper` (statis di depan kulit bahu & di belakang baju/badan) dan mesh utama lengan bawah (dinamis mengikuti kurva `PARAM_ARM_*_ORDER`) sehingga sambungan siku rapat (`gap < 0.05`) tanpa sudut luar runcing saat dipakai bersama jubah/selendang; serta (2) **`*_cap`** (pita siku `cap_lower_origin..cap_upper_origin` yang diikat langsung ke `elbow_di`, digambar 1 tingkat tepat di bawah lengan bawah, dan diberi *clipping mask* ketat ke mesh lengan bawah dinamis seperti `ArtMesh172`/`ArtMesh138`) sehingga kap siku tidak pernah terbuka bahkan pada `00_Bow_01` (`~155°`) maupun `00_Wave_01` (`~206°`) tanpa satu pun sudut kain menonjol keluar siluet lengan. Lengan pendek (hanya di atas siku) otomatis bertahan statis di belakang badan; manset/lengan bawah saja atau override manual seperti `Dpn Badan` / `Paling Dpn` tidak dipotong.
   - Mendukung **Ikut Tampil/Sembunyi Otomatis (`apply_follow_visibility`)**: item dapat mengikuti visibilitas/opasitas dinamis dari `ArtMesh` atau `Part` asli tertentu (termasuk mode *kebalikan* untuk menukar gambar lengan tampak luar ↔ tampak dalam saat pose menyapa, serta mewarisi `parent_part` bila bagian target tidak disembunyikan agar kurva `PartOpacity` dari `.motion3.json` eksternal ikut berjalan).
   - Memperbarui rentang `min_order`..`max_order` pada `model.draw_groups` untuk seluruh keyform `draw_orders` agar sistem rendering tidak memotong item baru.
5. **Pengikatan Gerak (Binding) — Termasuk Multi-Joint Arm, Leg, Hybrid Badan+Bahu & Hybrid Kepala+Badan (`try_bake_arm_binding`, `try_bake_leg_binding`, `try_bake_body_with_arms_binding`, `try_bake_head_with_body_binding`):**
   - Untuk target tunggal (`HEAD`, `BODY`, `NECK`, `ROOT`, `CUSTOM`), `ArtMesh` baru dipasangkan langsung ke deformer target melalui `edit::set_parent(..., Child::Mesh(...), Some(def_idx))`.
   - Untuk `AttachTarget::BodyWithArms` (**Badan + Bahu**), mesh tetap berinduk pada deformer `BODY` (mewarisi seluruh gerakan badan/napas tanpa keyform tambahan), sementara sumbu bahu kiri & kanan (`resolve_shoulder_side_rig` yang secara ketat memprioritaskan sendi bahu proksimal `chain.joints[0]` seperti `PARAM_SHOULDER_*_ROTATE` agar tidak keliru mengikat ke siku `PARAM_ARM_*_ROTATE`, maks 7×7 = 49 keyform atau 9 keyform jika hanya 1 sisi) dibakar sebagai deformasi residual *smootherstep* (tengah dada, pita kerah & pinggang baju pas terkunci di `BODY`, sisi bahu luar ikut lentur, serta sayap kain lebar di luar bahu `> 1.65×` setengah lebar bahu mendapat *soft cloth drape* halus mengikuti bahu; mendukung baik deformer sendi maupun fallback IDW). Bila digabung dengan **Ayunan Fisika** (`apply_physics_sway`, `resolve_sway_inputs`), mode `BodyWithArms` juga menerima input gerak bahu kiri/kanan, dan seluruh item berporos **`Atas`** (`pivot_y <= 0.35`, seperti jubah, rok, rambut, pita) melengkung progresif secara *soft-cloth* dengan 14% pangkal atas terkunci rapat agar kerah/bahu tidak terlepas saat bagian bawah berkibar.
   - Untuk `AttachTarget::HeadWithBody` (**Kepala + Badan**), mesh berinduk pada **`LCA(head_deformer, body_deformer)`** (mencegah *warp* torso seperti `B_BODY_07` diekstrapolasi liar di atas leher), memilih deformer kepala yang benar-benar menaungi mesh `PartHead` (mis. `Warp42`), lalu membakar hingga 4 sumbu (`Angle Z/X/Y` + `Body Angle X`) dengan pencampuran *smootherstep* melintasi batas anatomis dagu → leher/dada.
   - Khusus untuk `AttachTarget::ArmL` / `AttachTarget::ArmR` serta `AttachTarget::LegR` / `AttachTarget::LegL` / `AttachTarget::Leg` (bila tidak memakai custom deformer tunggal), pipeline menjalankan *multi-joint baking* (LBS untuk rantai sendi bahu/siku maupun paha/lutut/pergelangan kaki, serta IDW *residual deformation transfer* terisolasi per sisi untuk kaki yang digerakkan langsung lewat vertex mesh pada `PartFoot` bersama):
     1. **Probing Parameter Gerak:** Menguji setiap parameter kandidat di cabang lengan terhadap pose istirahat vs nilai ekstrem `[min, max]` untuk mengukur perpindahan spasial (`max_disp > 1.0`), lalu memilih hingga 2–3 sumbu gerak paling dominan (mis. Bahu + Siku).
     2. **Keyform Grid (`build_axis_keys`):** Menyusun titik kunci pada setiap sumbu dengan menjamin keberadaan `min`, `default`, dan `max`, serta membagi rentang terlebar di titik tengah (hingga 9 kunci untuk 1 sumbu, 7x5 untuk 2 sumbu, 4x4x4 untuk 3 sumbu) agar lintasan rotasi melengkung tetap halus.
     3. **Dua Strategi Deformasi per Keyform:**
        - **Bone-Segment Linear Blend Skinning (LBS):** Dipakai jika seluruh sumbu gerak berasal dari rantai sendi deformer (`active_joints.len() >= 2`). Bobot perpindahan antar segmen tulang dihitung menggunakan fungsi transisi *smoothstep* ($3s^2 - 2s^3$) di sekitar posisi sendi, sedangkan inversi koordinat ruang dunia ke ruang lokal deformer dihitung dengan solver **Newton-Raphson** (`to_local_deformer`, maks 40 iterasi menggunakan Jacobian numerik).
        - **IDW (Inverse Distance Weighting) Deformation Transfer:** Dipakai sebagai *fallback* jika model menggerakkan lengan langsung melalui *mesh vertex binding* (tanpa rantai deformer sendi). Setiap vertex lengan baju mengambil $K=8$ vertex sampel lengan asli terdekat dengan bobot $w_i = 1 / (d_i^2 + \sigma^2)$ ($\sigma = 40$) dan menyalin vektor perpindahannya ke ruang lokal `top_deformer`.
6. **Ekspor Paket Portabel (`export_costume_zip`):**
   - Menserialisasi `model` menjadi `Character.moc3` format Cubism `4.2` (`ExportVersion::V4_02`, metode ZIP `Stored` agar cepat dimuat).
   - Menyalin `Character.physics3.json` (atau menggabungkan grup pendulum kustom dari fitur **Ayunan Fisika** melalui `merge_physics_rig` + `ayatsuri_import::to_physics3` sekaligus mendaftarkannya ke `FileReferences.Physics` bila model asal belum memilikinya), seluruh gambar tekstur asli (`textures/texture_00.png`), menambahkan halaman atlas baru (`textures/texture_01.png`, dst.), menyalin semua berkas animasi yang direferensikan (`motions/*.motion3.json`), serta memperbarui seluruh path di `Character.model3.json`.

### 4.8 Evaluasi Frame Real-Time & Fisika (`session.rs`)
`PreviewSession` mempertahankan salinan `base_moc3`, `PhysicsRig` (dimuat otomatis dari `FileReferences.Physics` / `Character.physics3.json` via `ayatsuri_import::from_physics3`), dan instance `Puppet`:
- Saat pengguna mengedit item atau menyembunyikan bagian tubuh, `apply_project` membangun ulang model termodifikasi, menggabungkan fisika asli dengan grup pendulum kustom (`merge_physics_rig`) agar efek **Ayunan Fisika** langsung berayun *real-time* di editor, serta memasang ulang halaman atlas PNG di memori.
- Pada setiap frame rendering, `evaluate_frame(param_overrides, dt_seconds)`:
  1. Mengatur ulang semua parameter ke nilai default, lalu menerapkan `param_overrides` aktif (dari slider manual, animasi `.motion3.json`, atau animasi *idle*).
  2. Jika `dt_seconds > 0` dan model memiliki fisika, memanggil `puppet.step_physics(dt.clamp(0.001, 0.05))` agar rambut, pita, kalung, dan rok ikut berayun alami.
  3. Memanggil `puppet.update()` dan mengumpulkan seluruh `drawables` aktif beserta set unik `mask_geometries` yang dibutuhkan oleh clipping mask.

---

## 5. Jembatan JNI & Protokol Biner `FramePacket`

### Endpoint JNI (`rust/costume_core_jni/src/lib.rs` <-> `CostumeCoreBridge.kt`)
Seluruh panggilan JNI dibungkus `catch_unwind(AssertUnwindSafe(...))` untuk mencegah *panic* Rust menjatuhkan VM Android. Panggilan bertipe kontrol mengembalikan JSON `JsonEnvelope<T>` (`{"ok": true, "data": ...}` atau `{"ok": false, "error": "..."}`), sedangkan evaluasi frame per-detik memakai paket biner langsung:

| Fungsi JNI | Peran | Tipe Return |
| :--- | :--- | :--- |
| `nativeInspectModel` | Membaca ringkasan struktur `.moc3` | JSON (`ModelSummary`) |
| `nativeCreateSession` | Membuka `PreviewSession` di heap & mengembalikan pointer `jlong` | `Long` (Handle) |
| `nativeDestroySession` | Membebaskan memori `Box::from_raw` saat editor ditutup | `Unit` |
| `nativeGetSessionSummary` | Mengambil `ModelSummary` dari sesi aktif | JSON (`ModelSummary`) |
| `nativeUpdateProjectOnSession` | Membangun ulang model + atlas (full-res) pada sesi aktif | JSON (`Int` jumlah halaman atlas) |
| `nativeUpdateProjectOnSessionWithPreviewCap` | Membangun ulang model + recolor proxy (`<= previewMaxSide px`) saat drag slider | JSON (`Int` jumlah halaman atlas) |
| `nativeGetRecoloredBaseTextureRgba` | Paket biner raw RGBA8 `[w: u32, h: u32, rgba...]` slot tekstur dasar hasil recolor | `ByteArray?` |
| `nativeGetBaseTexturePaths` | Daftar path absolut tekstur asli model | `Array<String>` |
| `nativeGetCustomAtlasPages` | Byte PNG halaman atlas tambahan yang dihasilkan | `Array<ByteArray>` |
| `nativeEvaluateFrame` | Evaluasi satu frame animasi/pose menjadi paket biner | `ByteArray` (`FramePacket`) |
| `nativeNormalizePng` | Validasi alpha & downscale gambar PNG/JPG eksternal | JSON (`ImageSize`) |
| `nativeListPsdLayers` | Daftar layer non-kosong dari file `.psd` | JSON (`List<PsdLayerInfo>`) |
| `nativeExtractPsdLayers` | Memotong & mengekstrak layer `.psd` terpilih menjadi PNG | JSON (`List<ExtractedLayerPng>`) |
| `nativeExportZip` | Membungkus modifikasi `.moc3` + aset menjadi `.zip` final | JSON (`ExportReport`) |
| `nativeRenderReferenceTemplate` | Merender gambar panduan full karakter (1664×2496) & peta zona tubuh Voronoi | JSON (`TemplateRenderMeta`) |
| `nativeRenderReferenceTemplateWithHeadOnly` | Merender panduan *close-up* kepala (`HEAD_ONLY`) untuk gaya rambut, telinga, dan alis | JSON (`TemplateRenderMeta`) |

### Format Biner `FramePacket` (Little-Endian)
Dirancang agar *zero-JSON-overhead* di *render thread* OpenGL ES (`onDrawFrame`):
1. **Header (20 byte):**
   - `canvasWidth`: `f32` (4 byte)
   - `canvasHeight`: `f32` (4 byte)
   - `pixelsPerUnit`: `f32` (4 byte)
   - `drawablesCount`: `u32` (4 byte)
   - `masksCount`: `u32` (4 byte)
2. **Array `drawables` (`drawablesCount` elemen), lalu `mask_geometries` (`masksCount` elemen):**
   - `meshIndex` (`i32`), `textureIndex` (`i32`), `flags` (`u32`: bit 0 = Additive, bit 1 = Multiply, bit 2 = DoubleSided, bit 3 = InvertedMask)
   - `opacity` (`f32`)
   - `vertexCount` (`i32`), `indexCount` (`i32`), `maskCount` (`i32`)
   - `maskIndices`: `int32[maskCount]`
   - `positionsXy`: `float32[vertexCount * 2]`
   - `uvs`: `float32[vertexCount * 2]`
   - `indices`: `uint16[indexCount]`

---

## 6. Lapisan Aplikasi Android (`android/`)

### 6.1 Renderer OpenGL ES 3.0 & Clipping Mask (`gl/`)
- **`Live2DPreviewRenderer.kt`**:
  - Shader `#version 300 es` dengan dukungan penuh premultiplied alpha, *Normal blending* (`ONE`, `ONE_MINUS_SRC_ALPHA`), *Additive* (`ONE`, `ONE`), dan *Multiply blending* (`DST_COLOR`, `ONE_MINUS_SRC_ALPHA`, shader mixing `mix(vec3(1.0), tex.rgb, outAlpha)`).
  - **Offscreen Clipping Mask FBO (`maskFbo` & `maskTex`):** Sebelum menggambar *drawable* yang memiliki `maskIndices`, renderer beralih ke framebuffer offscreen seukuran viewport, merender seluruh geometri masker dengan `uMaskPass = 1`, lalu di pass utama mengambil nilai alpha masker melalui `texture(uMaskTex, gl_FragCoord.xy / uViewportSize).a` (mendukung `uInvertMask` bila flag mask terbalik aktif). Mask key di-cache per frame (`lastMaskKey`) agar masker yang sama berturut-turut tidak dirender ulang.
  - **Resiliensi Konteks EGL:** Path tekstur dasar dan PNG atlas kustom disimpan di `AtomicReference`; bila konteks EGL hilang dan dibuat ulang (misalnya setelah membuka pemilih file Android), `onSurfaceCreated` otomatis mengunggah ulang semua tekstur ke GPU.
  - Menggunakan *direct `FloatBuffer`/`ShortBuffer`* yang dipakai ulang (*reusable*) untuk menekan alokasi memori per frame.
- **`Live2DPreviewView.kt`**:
  - Membungkus `GLSurfaceView` dalam `AndroidView` + `pointerInput` (`awaitEachGesture` dengan `calculatePan`/`calculateZoom`/`calculateRotation`).
  - Jika ada item terpilih (tidak terkunci & tidak sedang mode kamera): gesture geser, cubit (*pinch*), dan putar dua jari langsung mengubah posisi, skala, serta rotasi item terpilih dengan hook `onTransformGestureStart`/`onTransformGestureEnd` untuk pencatatan undo per-gesture; di atasnya digambar overlay *gizmo* kotak biru mengikuti dimensi asli gambar PNG (`inJustDecodeBounds` / `pixelsPerUnit`, berubah amber saat item dikunci) dengan 4 titik sudut & titik pusat oranye.
  - Saat proyek pertama dibuka, tidak ada item yang langsung terpilih (`selectedItemId = null`) sehingga pengguna dapat langsung menggeser/zoom layar tanpa menggeser item secara tidak sengaja.
  - Jika tidak ada item terpilih atau item sedang dikunci (`locked = true`): gesture mengontrol `CameraState` (`zoom` `0.35x..4.0x`, `panX`, `panY`).

### 6.2 Manajemen Proyek & Keamanan ZIP (`ProjectRepository.kt`)
- Menyimpan setiap proyek di `filesDir/projects/<id>/` berisi `project.json`, `base_model/`, dan `items/`.
- **Keamanan Ekstraksi ZIP (`extractZipSafely`):**
  - Menormalkan pemisah path Windows (`\` -> `/`).
  - Memverifikasi `outFile.canonicalFile` berada di dalam `canonicalTarget` untuk memblokir serangan **Zip-Slip** (`../../...`) dengan melempar `SecurityException`.
- **Auto-Discovery & Perbaikan Tekstur (`validateAndRepairTextures`):**
  - Mendukung ZIP yang dibungkus subfolder (kedalaman hingga 3 level) untuk mencari pasangan `*.model3.json` dan `*.moc3`.
  - Jika file tekstur seperti `textures/texture_00.png` ternyata diletakkan datar (*flattened*) di root ZIP saat pengguna mengompres ulang, repository otomatis menyalinnya ke jalur yang diharapkan oleh `model3.json`. Jika benar-benar hilang, mengembalikan pesan kesalahan yang jelas.

### 6.3 State Management & Undo/Redo (`EditorViewModel.kt`)
- Mengelola `EditorUiState` via `StateFlow` yang dikonsumsi secara reaktif oleh Compose.
- **Undo/Redo Stack:** Menyimpan hingga 30 snapshot `CostumeProject` pada `undoStack` dan `redoStack` (termasuk 1 snapshot per gesture geser/skala/putar kanvas dan slider ukuran, dijaga nomor versi `projectVersion` agar simpanan lama tidak menimpa hasil undo/redo, serta otomatis dibersihkan saat editor ditutup).
- **Throttled Live Sync:** Saat gesture sentuh atau slider ukuran mengubah transformasi item secara kontinu, UI diperbarui seketika dan sinkronisasi ulang model Rust dijalankan secara *throttled latest-wins* (~32ms) tanpa memutus pembaruan frame, lalu di-*flush* langsung saat jari dilepas.
- **Pemutar Animasi Bawaan (`.motion3.json`) & Idle Preview (`MotionClipPlayer.kt`, `EditorViewModel.kt`):**
  - Saat proyek dibuka, `MotionClipLoader` membaca seluruh klip animasi yang direferensikan di `FileReferences.Motions` pada `model3.json` dan mengevaluasi kurva Cubism 3/4 (Linear, Cubic Bezier, Stepped, InverseStepped) secara *real-time*.
  - Menghentikan atau menjeda animasi **membekukan pose pada frame saat ini** dan tetap mempertahankan klip motion yang dipilih (tidak di-reset ke *Idle*), sehingga tombol Putar (`▶`) melanjutkan klip tersebut. Klip *Idle/Wait* hanya dipakai bila belum ada motion lain yang dipilih atau setelah menekan *Pose Awal*.
  - Tombol *Taruh di Tengah Bagian Target* (`snapSelectedToCenter`) otomatis memusatkan item ke `PartHead`, `PartNeck`, `PartArmR`, `PartArmL`, `PartFoot`/`PartLeg`, atau `PartUpperBody` sesuai target gerak item yang dipilih.

### 6.4 Antarmuka Pengguna & Kamus Istilah Awam (`ui/`)
- **`ProjectListScreen.kt`**: Daftar kostum tersimpan, impor paket ZIP baru, duplikasi proyek, dan hapus proyek.
- **`EditorScreen.kt`**: Tata letak terbagi 62% viewport kanvas Live2D di atas dan 38% panel kontrol 3 tab di bawah (`Item`, `Bagian Asli`, `Tes Gerak`), dilengkapi tombol cepat pergantian mode **Geser Item ↔ Zoom Layar** tanpa melepas pilihan item serta **tombol geser halus 4 arah** (*fine nudge*) di pojok kiri bawah viewport yang otomatis menyesuaikan langkah terhadap tingkat zoom.
- **`ItemTab.kt` & `PngCropDialog.kt`**:
  - Impor gambar PNG dengan layar potong gambar (*crop* manual sudut/sisi/geser kotak, *auto-zoom* halus ke area potongan, kaca pembesar *loupe* saat menarik ujung/sisi agar tidak terhalang jari, serta tombol otomatis *Potong Area Kosong* untuk memangkas margin transparan) atau memilih layer dari file `.psd` (`PsdLayerPickerDialog`).
  - Tombol **Kunci Posisi (`Lock`)** per item untuk melindungi posisi/skala/rotasi/hapus saat menata properti lain.
  - Pengaturan pengikatan gerak cepat (`Badan`, `Badan + Bahu`, `Kepala`, `Kepala + Badan`, `Leher`, `Lgn Kiri Layar`, `Lgn Kanan Layar`, `Tangan Kiri (Kaku)`, `Tangan Kanan (Kaku)`, `Kaki Kiri Layar`, `Kaki Kanan Layar`, `Kedua Kaki`, `Diam`) maupun pemilih sendi lanjutan (`DeformerPickerDialog`) dengan filter kategori (`Semua`, `Lengan`, `Kaki`, `Badan`, `Kepala`) & pencarian.
  - Pengaturan urutan depan/belakang terhadap bagian tubuh (`Blkg Kepala`, `Blkg Wajah`, `Blkg Poni`, `Blkg Badan` yang kini otomatis berada di belakang bagian badan/rok/lengan/kaki terendah via `findLowestBodyOrArmPart`/`resolveBehindBodyAnchor` selaras dengan zona `Jubah Belakang`, `Dpn Badan`, `Dpn Kaki`, `Blkg Rok`, `Paling Dpn`) maupun pemilih lanjutan (`DrawOrderPartPickerDialog`) yang mendukung 3 mode: **Potongan** (selipkan tepat di depan/belakang potongan individual seperti di antara lengan atas dan lengan bawah bahkan saat urutan lapisannya berdempetan/identik), **Bagian**, serta **Atur Bebas** (slider `0..1000` + tombol geser halus langsung `-5/-1/+1/+5` pada kartu item).
  - Baris kontrol **Ukuran (%)** yang selalu terlihat pada kartu item terpilih (slider skala langsung `10%..400%` + tombol `-`/`+` & putar kiri/kanan), slider **Transparansi (`Jelas %`)**, chip **Mode Warna** (`Normal`, `Terang (Add)`, `Gelap (Multiply)`), preset **Titik Putar** (`Tengah`, `Atas`, `Bawah`, `Kiri`, `Kanan`) yang menjaga posisi visual gambar tetap diam saat titik pegang dipindahkan, dan preset **Ayunan Fisika** (`Mati`, `Ringan`, `Sedang`, `Kuat`).
  - Pemilih **Ikut Tampil/Sembunyi Otomatis (`FollowVisibilityPickerDialog`)** dengan filter khusus bagian/gambar yang berubah saat ganti pose serta opsi *Mode Kebalikan*.
  - Kartu setiap item membagi chip ke dalam 3 kategori berlabel jelas (**Ikut Gerakan**, **Urutan Lapisan (Depan / Belakang)**, dan **Kelenturan Lipatan & Tampil Otomatis**), dilengkapi menu salin terpadu (**Duplikat di Tempat**, **Duplikat & Ganti Gambar** di posisi persis sama untuk lapisan depan/belakang, **Ganti Gambar** tanpa mengubah posisi, **Duplikat & Cermin Kiri ↔ Kanan**, **Salin/Tempel Posisi & Ukuran**, serta **Paskan ke Ukuran Bagian Target** yang otomatis menghitung skala dari dimensi bagian tubuh model).
- **`ReferenceGuideDialog.kt` & `FullCostumeSplitterDialog.kt` (`FullCostumeSplitterEngine.kt`)**:
  - **Panduan Full Karakter:** Mengekspor gambar PNG panduan karakter berukuran terkunci (`1664 × 2496 px`) dengan pilihan **Pose Normal** atau **A-Pose (Lengan Terbuka)**, *Karakter Utuh* atau *Sesuai Bagian Asli*, serta *Latar Putih Polos* atau *Transparan* agar lengan kostum hasil AI terpisah rapi dari rok lebar.
  - **Pecah Full Kostum:** Alur 2 langkah untuk mengimpor 1 gambar PNG full kostum transparan, mencocokkan posisinya di atas panduan karakter (mendukung **Pose Normal** maupun **A-Pose** dengan putar-balik otomatis potongan lengan ke pose istirahat saat dipasang), meninjau & memoles zona bagian tubuh otomatis (`Kepala`, `Badan`, `Jubah Depan`, `Jubah Belakang`, `Lgn Kiri Layar`, `Lgn Kanan Layar`, `Rok / Pinggul`, `Kaki Kiri Layar`, `Kaki Kanan Layar`, `Abaikan`) dengan bantuan **Deteksi AI + Kode** (provider kustom Gemini / OpenAI-Compatible), kuas jari terpadu (mendukung sapuan instan 1 jari dengan pratinjau lingkaran kuas, *pinch-zoom/pan* 2 jari langsung di mode kuas, rendering *double-buffered* di background, serta Undo/Redo reaktif), dan pengaturan **Sambungan Anti-Bolong** (*joint overlap*). Zona **`Jubah Depan` (`FRONT_CAPE`)** dan **`Jubah Belakang` (`BACK_BODY`)** otomatis diikat ke **`BODY_WITH_ARMS`** (*Badan + Bahu*), memakai **Titik Putar `Atas` (`pivotY = 0.08`)** dengan kompensasi posisi tanpa pergeseran, **Mesh `Sangat Halus` (`DENSE`)**, serta **Ayunan Fisika `Ringan` (`LIGHT`)**; `Jubah Depan` dipasang tepat di depan `Badan Atas` (`AFTER PartUpperBody`), `Jubah Belakang` dipasang di belakang badan/rok/lengan/kaki (`BEFORE PartArm*`), dan *overlap* `Jubah Belakang` hanya menyelip tipis di belakang `Jubah Depan` (terisolasi penuh dari lengan/badan/rok) agar sambungan kerah–sayap jubah bebas celah.
- **`HeadSplitterDialog.kt` (`HeadSplitterEngine.kt`)**:
  - **Pecah Kepala (`Fokus Kepala` / `Full Karakter`):** Alur 2 langkah dari panel **Bentuk & Gaya** (`HeadSwapSheet.kt`) untuk memecah 1 gambar (`1664 × 1664 px` untuk *close-up* kepala, atau **`Full Karakter`** `1664 × 2496 px` yang dipilih otomatis untuk gambar potret **rambut panjang**, termasuk **`Hapus Latar Putih`** dan **`Ketuk Sela`**) ke zona `Poni`, `Rambut Samping`, `Rambut Belakang`, `Telinga Kiri`, `Telinga Kanan`, `Alis Kiri`, `Alis Kanan`, dan `Abaikan`. Kanvas dimulai kosong (`Abaikan`) dengan tombol 1-ketuk **`Pola Awal`**; *overlap* (**`Tumpang Rambut`**) diisolasi khusus antar-lapisan rambut, dan posisi potongan dikompensasi otomatis terhadap titik putar (*pivot*) pangkal telinga / rambut.
- **`PartTab.kt`**: Tombol cepat *Sembunyikan / Tampilkan Baju Lama* serta daftar pohon bagian asli karakter lengkap dengan rincian potongan di dalamnya untuk disembunyikan secara selektif.
- **`MotionTestTab.kt`**: Pilihan klip animasi bawaan karakter (`.motion3.json`) dengan status *terpilih/jeda* yang dipertahankan saat dihentikan, slider pose manual lengkap (termasuk badan miring, angkat bahu, tangan, dan lapisan lengan), serta tombol *Cek Hasil Akhir* untuk membuka validator WebView.
- **`ExportSheet.kt`**: Memilih nama file output dan resolusi kualitas gambar kostum (`1024` / `2048`), lalu menulis bundel `.zip` final melalui Android Storage Access Framework (`ActivityResultContracts.CreateDocument`).
- **`UiLabels.kt`**: Kamus penerjemah identifier teknis Live2D (`Part*`, `ArtMesh*`, `PARAM_*`, `Deformer*`, nama file `.motion3.json`) ke label bahasa Indonesia yang intuitif, termasuk deteksi otomatis konflik sisi kiri/kanan pada deformer hasil *copy-paste*.

### 6.5 Validator Runtime Cubism 4 Offline (`WebViewValidatorDialog.kt`)
- Menggunakan `androidx.webkit.WebViewAssetLoader` untuk menyajikan aset lokal dari `/assets/validator/` (`AssetsPathHandler`) dan folder hasil ekspor sementara (`/model/`, `InternalStoragePathHandler`) lewat origin aman `https://appassets.androidplatform.net` tanpa membuka akses file sembarangan (`allowFileAccess = false`).
- `validator.html` memuat `live2dcubismcore.min.js`, `pixi.min.js`, dan `cubism4.min.js`, menguji pemuatan `/model/Character.model3.json` + `.moc3`, menggerakkan parameter dasar, serta melaporkan status keberhasilan atau error kembali ke Compose via `@JavascriptInterface` `ValidatorBridge.onStatus`.

---

## 7. Pengujian (Unit & Integration Tests)

### Rust (`rust/costume_core/tests/`)
Dijalankan dengan `cargo test -p costume_core --verbose`:
1. **`atlas_tests.rs`**: Pengujian *shelf bin-packing*, padding, batas `max_page_size`, dan penanganan error `AtlasOverflow`.
2. **`export_roundtrip.rs`**: Pengujian pipeline modifikasi dan ekspor `.zip`, verifikasi struktur `.model3.json`, penyalinan motion/textures, dan validasi `.moc3` hasil `V4_02`.
3. **`inspect_rem.rs`**:
   - Verifikasi deteksi part/deformer/draw-order pada model asli (jika tersedia) serta model sintetis.
   - Uji fallback resolver saat sendi bahu tidak ada dan hanya tersedia sendi siku (`arm_chain_resolves_fallback_when_shoulder_missing`).
   - Uji **multi-joint elbow bending + moc3 roundtrip** (`arm_r_multi_joint_sleeve_bends_at_elbow_and_roundtrips_moc3`): memverifikasi pangkal bahu tetap tertambat (`< 5.0` unit), ujung lengan baju ikut berayun saat siku digerakkan (`> 40.0` unit), dan mesh tetap terlihat di seluruh batas ekstrem kombinasi bahu + siku.
   - Uji resolusi rig model nyata bergaya Konofan (`konofan_style_copy_pasted_left_arm_ids_and_dedicated_neck_head_resolution`): memverifikasi lengan kiri dengan ID *copy-paste* `B_ARM_R_*`, penyaringan sakelar pose tangan diskret, resolusi `PartNeck`, serta pemilihan warp kepala penuh.
   - Uji **hybrid Badan + Bahu**, **hybrid Kepala + Badan**, **properti tangan kaku + pivot kustom**, dan **ayunan fisika (`physics3.json`)**: `body_with_arms_anchors_chest_and_bends_each_shoulder_independently`, `body_with_arms_picks_shoulder_not_elbow_on_rem_rigs`, `body_with_arms_cape_soft_drapes_outer_wing_and_sways_cloth_curve_without_collar_rip` (memverifikasi pada rig nyata `rem` bahwa `Badan + Bahu` memilih `PARAM_SHOULDER_*_ROTATE`, sayap jubah lebar ikut melengkung lembut bersama bahu, ayunan fisika berporos `Atas` melengkungkan ujung bawah jubah sambil menjaga kerah & bahu atas terkunci `< 2` unit, serta pendulum fisika bereaksi terhadap gerak bahu), `head_with_body_anchors_chest_and_turns_upper_head`, `hand_rigid_prop_and_custom_pivot_follow_wrist_without_bending`, dan `physics_sway_swings_item_and_exports_physics3_json`.
   - Uji **pemisahan kedalaman siku otomatis & jangkar jubah di sekitar lengan** (`long_sleeve_auto_splits_at_elbow_behind_body_and_stays_watertight_on_rem_rigs`, `short_upper_sleeve_stays_behind_body_forearm_cuff_dynamic_and_dpn_badan_override_unsplit`, & `body_item_after_arm_part_stays_static_above_arm_peak_and_before_arm_stays_behind_sleeves`): memverifikasi pada rig nyata `rem` dan `rem_swimsuit` bahwa `*_cap` mempertahankan *clipping mask* ke `ArtMesh172` lintas roundtrip `V4_02`, urutan lapis `ORDER=1.0` & `0.0` tepat (`upper_skin < *_upper < badan/baju`, `ArtMesh172 < *_cap < lengan bawah`), sambungan siku `*_upper` dan lengan bawah mulus (`gap < 0.05` di semua pose), gabungan `*_cap ∪ lengan bawah` menutup penuh `ArtMesh172` (`0` vertex terbuka) di pose `REST`, `IDLE2` (`00_Wait_02`), `BOW` (`00_Bow_01`), `WAVE` (`00_Wave_01`), dan `MAX`, lengan pendek tetap statis di belakang badan, override `AFTER PartUpperBody` tidak dipotong, serta item `BODY` yang dijangkarkan `BEFORE`/`AFTER` part lengan tetap statis (di belakang kedua lapis lengan untuk jubah belakang dan di atas puncak urutan dinamis lengan untuk `AFTER PartArm*`, termasuk pada rig `draw_groups` bertingkat).
4. **`session_and_psd.rs`**: Pengujian `PreviewSession`, pemuatan & persistensi `Character.physics3.json`, evaluasi `FramePacket`, dan pembacaan/ekstraksi layer `.psd`.
5. **`recolor_tests.rs`**: Pengujian skema `RecolorRule` & kompatibilitas JSON lama, filter HSL `L` (warna anime cerah vs *sclera*/kilau/*lineart*), auto-suggest termasuk fallback *heterochromia* geometris, mesh *non-rest-pose*, UV bersama & *edge expand*, tautan alis → rambut, cache lazy/proxy, refleksi warna pada panduan karakter, serta ekspor ZIP (*verbatim* vs slot ter-recolor).
6. **`head_shape_tests.rs`**: Pengujian kompatibilitas JSON `headShape`/`EarShapePreset`/`AttachTarget::BrowL`/`BrowR`, deteksi kapabilitas telinga terpisah vs menyatu di wajah, deformasi telinga dengan pangkal dalam terkunci, ketahanan offset keyform alis di seluruh gerak parameter `PARAM_BROW_R_Y`, IDW swap PNG alis, serta zoom framing panduan `HEAD_ONLY`.

### Android (`android/app/src/test/java/.../ProjectRepositoryTest.kt`)
Dijalankan dengan `gradle :app:testDebugUnitTest`:
- `zipSlipEntryIsRejected`: memastikan entri ZIP berbahaya `../../evil.txt` ditolak dengan `SecurityException`.
- `createSaveDuplicateAndDeleteProjectRoundtrip`: memastikan siklus simpan, muat, duplikasi (termasuk remapping path item), dan hapus proyek berjalan benar.
- `parseFramePacketDecodesBinaryLayout`: memverifikasi parser Little-Endian `FramePacketDecoder`.
- `flattenedTextureInZipIsRepairedAndMissingTextureIsRejected`: memverifikasi fitur auto-repair tekstur datar dan penolakan ZIP yang kehilangan tekstur.
- `pngCropPixelRectAndAutoTrimComputeExpectedBounds` & `autoZoomViewRectFramesCropWithPaddingAndClampsToImageBounds`: memverifikasi pemotongan gambar PNG, auto-trim margin transparan, dan pembesaran otomatis area crop.
- `motionClipEvaluatesLinearBezierSteppedAndLoopsFromModelDir` & `uiLabelsTranslateKonofanPartsParamsAndMisnamedArmDeformers`: memverifikasi pemutar klip `.motion3.json` dan kamus istilah awam termasuk koreksi nama deformer *copy-paste*.
- `accessoryLayerPresetsAndBackLayerPairPlaceMidpointBehindArms` & `backBodyZoneAnchorsBehindBodyArmsAndIsolatesOverlapAndAiParsing`: memverifikasi `Blkg Badan`, `createAccessoryBackLayerPair`, `CostumeZone.FRONT_CAPE` (`Jubah Depan`), dan `CostumeZone.BACK_BODY` (`Jubah Belakang`) — termasuk urutan lapisan, *overlap* sambungan jubah depan–belakang yang terisolasi dari lengan/badan/rok, parsing AI (`FRONT_CAPE`/`JUBAH_DEPAN` & `BACK_BODY`/`CAPE`), serta `buildFullCostumeZoneItem` (`BODY_WITH_ARMS`, `pivotY = 0.08` tanpa pergeseran, `DENSE`, dan `LIGHT` sway).
- `bodyWithArmsTargetRoundtripsJsonAndResolvesBodyPart`, `headWithBodyTargetRoundtripsJsonAndResolvesHeadPart`, `itemLockOpacityAndBlendModeRoundtripJson`, `handPropAndCustomPivotRoundtripAndMirror`, dan `physicsSwayPresetRoundtripsJson`.
- `legacyProjectJsonWithoutHeadShapeDecodesNullAndRoundtrips`, `mirrorCostumeItemSwapsBrowRAndBrowLAndPreservesEarBasePivot`, dan `headSwapPresetBuilderMapsScreenLeftAndRightCorrectly`.

---

## 8. Build, Signing APK & CI/CD (GitHub Actions)

### Target & Dependensi Android
- `compileSdk = 35`, `targetSdk = 35`, `minSdk = 26`
- ABI native: `arm64-v8a`
- Library utama: Jetpack Compose BOM `2024.10.01`, Material 3, `androidx.webkit:1.12.1`, `kotlinx-serialization-json:1.7.3`, `kotlinx-coroutines-android:1.9.0`.

### Penandatanganan Debug APK (`android/app/build.gradle.kts`)
Untuk mencegah konflik tanda tangan saat memperbarui APK hasil build CI di perangkat pengguna, repositori menyertakan `android/app/debug.keystore` (PKCS12, alias `androiddebugkey`, password `android`). Konfigurasi signing dibungkus pengecekan `if (localDebugKeystore.exists())` agar tetap aman jika proyek di-*clone* atau di-sync tanpa file `.keystore`.

### Alur CI/CD (`.github/workflows/android-apk.yml`)
Setiap kali ada *push* atau *pull request* ke branch `main` (atau dipicu manual via `workflow_dispatch`), GitHub Actions menjalankan langkah berikut di `ubuntu-latest`:
1. Setup JDK 17 (`temurin`) dan Android SDK (`platforms;android-35`, `build-tools;35.0.0`).
2. Menambahkan target Rust `aarch64-linux-android` dan memasang `cargo-ndk`.
3. Menjalankan `cargo test -p costume_core --verbose`.
4. Mengompilasi pustaka native `libcostume_core.so` ke `android/app/src/main/jniLibs/arm64-v8a/` via `cargo ndk -t arm64-v8a --platform 26 ... build --release -p costume_core_jni`.
5. Setup Gradle `8.9` dan menjalankan `gradle :app:testDebugUnitTest :app:assembleDebug --no-daemon --stacktrace`.
6. Mengunggah artifact `Rem-Costume-Studio-debug-apk` (`android/app/build/outputs/apk/debug/*.apk`) dengan masa simpan 30 hari.
