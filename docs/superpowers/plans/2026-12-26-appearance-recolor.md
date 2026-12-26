# Appearance Recolor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Menambahkan sistem ubah warna *non-destructive* (rambut, mata gabungan maupun kiri/kanan/*heterochromia*, alis dengan opsi sinkron warna rambut, kulit, dan aturan `Part`/`ArtMesh` kustom) berbasis UV-masked HSL/Colorize di Rust, lengkap dengan pratinjau cepat raw RGBA8 di OpenGL ES 3.0, tab UI **`Warna`**, panduan karakter ter-recolor, serta ekspor ZIP Cubism 4.2.

**Architecture:** `costume_core::recolor` memproses buffer RGBA8 tekstur dasar secara *in-memory* menggunakan peta kepemilikan segitiga UV (mendukung *non-rest-pose meshes*, proteksi UV bersama, ekspansi tepi aman, komposisi *last-rule-wins*, dan fallback pemisahan sisi geometris). `PreviewSession` mendekode tekstur dasar secara *lazy* (penuh & proxy `<= 1024 px`), meng-cache hasil berdasarkan `(recolor_rules, hidden_part_ids, hidden_mesh_ids, preview_max_side)`, lalu mengirim raw RGBA8 lewat JNI ke `Live2DPreviewRenderer` tanpa mengubah `FramePacket`, shader GLSL, atau file `base_model/textures/` di disk.

**Tech Stack:** Rust Edition 2024 (`costume_core`, `costume_core_jni`, `ayatsuri-*`, `image 0.25`, `serde`, `serde_json`, `zip`), Kotlin / Jetpack Compose Material 3, OpenGL ES 3.0, `kotlinx.serialization`, JUnit, `cargo test`, `gradle`.

**Spec:** [`docs/superpowers/specs/2026-12-26-character-appearance-design.md`](../specs/2026-12-26-character-appearance-design.md)

## Global Constraints

- `#![forbid(unsafe_code)]` pada `costume_core`; blok `unsafe` hanya untuk handle JNI di `costume_core_jni`.
- Clippy ketat: `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `indexing_slicing = "deny"` — gunakan `.get()`, `.get_mut()`, `?`, dan fallback eksplisit di seluruh kode Rust non-test.
- **Zero new dependencies** di `rust/Cargo.toml`, `rust/costume_core/Cargo.toml`, dan `android/gradle/libs.versions.toml`.
- **Non-destructive:** file di `base_model/textures/` tidak pernah ditimpa; slot tekstur tanpa aturan recolor aktif wajib disalin *verbatim* saat ekspor `.zip`.
- **Backward compatibility JSON:** semua field baru di `CostumeProject` dan `ModelSummary` wajib memiliki default (`#[serde(default)]` di Rust dan default parameter di akhir constructor Kotlin), `camelCase` untuk field, `SCREAMING_SNAKE_CASE` untuk enum.
- **Konvensi sisi layar:** `R` (kanan karakter) = **Kiri Layar** (`LEFT_SCREEN`), `L` (kiri karakter) = **Kanan Layar** (`RIGHT_SCREEN`), mengikuti `UiLabels.kt`.
- **Konvensi UV:** top-down `[0.0, 1.0]`, `fx = u.clamp(0.0, 1.0) * (width - 1)`, `fy = v.clamp(0.0, 1.0) * (height - 1)` (sesuai `template.rs:92-93` dan `Live2DPreviewRenderer.kt:406`).
- **Jangan mengubah signature** `build_modified_model(...)` (22 callsite tes) dan `render_reference_template(...)` (3 callsite tes) — tambah helper baru bila perlu.
- Seluruh ruang warna filter dan transformasi menggunakan **HSL (`H`, `S`, `L`)**, bukan HSV `V`.
- **Documentation Sync:** perbarui `README.md` dan `docs/PANDUAN_PENGGUNA.md` bersamaan dengan penyelesaian fitur UI.

## Review Focus

1. **Warna anime jenuh terang (`#0066FF`, `#FFEE22`) vs putih mata/kilau (`#FFFFFF`, `#F2F4F8`):** filter `maxLightness` wajib memakai HSL `L` (bukan HSV `V`) agar iris biru/kuning cerah tetap berubah sementara putih mata dan *highlight* tetap tidak tersentuh. (Dipin di Task 2.)
2. **Mesh *non-rest-pose* (`opacity == 0` saat diam, mis. mata kedip/senyum atau varian poni) & baju yang disembunyikan:** mesh mata/rambut dengan keyform `opacity > 0.001` harus tetap direcolor agar tidak berkedip ke warna asli saat animasi, sedangkan mesh yang ada di `hidden_part_ids`/`hidden_mesh_ids` tidak boleh memblokir kulit lewat `OWNER_PROTECTED`. (Dipin di Task 2.)
3. **Komposisi multi-aturan & UV bersama (*shared UV*):** `HAIR` + `CUSTOM` atau `EYES_BOTH` + `EYE_LEFT_SCREEN` harus dievaluasi dari piksel asli (*last-rule-wins*, tanpa *double hue shift*), piksel `OWNER_PROTECTED` tetap aman saat `protect_shared_uv = true`, dan `edge_expand_px` tidak boleh menimpa aturan lain maupun `OWNER_PROTECTED`. (Dipin di Task 2.)
4. **Tautan alis ke rambut (`linkedToRuleId`) saat mode berbeda, siklus, atau induk dihapus:** `SHIFT` parent → `COLORIZE` child mengambil `sample_dominant_hsl` dari piksel rambut yang berubah; siklus/dangling ID tidak panic/loop tak hingga; menghapus/mematikan `HAIR` otomatis melepas tautan alis sambil menyimpan nilai efektif terakhir. (Dipin di Task 2 & Task 6.)
5. **Reversi tekstur slot saat semua aturan dihapus + kehilangan konteks EGL:** saat aturan recolor dihapus, slot base texture kembali menampilkan PNG asli dari disk (bukan tertahan di tekstur recolor lama), dan saat EGL context dibuat ulang, tekstur recolor aktif ikut terunggah kembali. (Dipin di Task 4 & Task 5.)

---

## Struktur File

| Status | Path | Tanggung Jawab |
| :--- | :--- | :--- |
| Modify | `rust/costume_core/src/project.rs` | Enum & struct `RecolorPresetKind`, `RecolorMode`, `ScreenSide`, `RecolorRule`, dan field `recolor_rules` pada `CostumeProject`. |
| Create | `rust/costume_core/src/recolor.rs` | `RecolorSuggestions`, `suggest_recolor_targets`, `rgb_to_hsl`/`hsl_to_rgb`, rasterizer segitiga UV + peta kepemilikan + dilasi aman, `sample_dominant_hsl`, `recolor_textures_rgba`, `encode_recolored_pngs`, serta helper `rule_signature_hash`. |
| Modify | `rust/costume_core/src/lib.rs` | Mengekspos `pub mod recolor;`. |
| Modify | `rust/costume_core/src/inspect.rs` | Menambah `#[serde(default)] pub recolor_suggestions: RecolorSuggestions` pada `ModelSummary`. |
| Modify | `rust/costume_core/src/template.rs` | Menambah `render_reference_template_with_overrides(...)` yang memakai buffer RGBA *in-memory* bila tersedia; `render_reference_template` lama mendelegasikan dengan `None`. |
| Modify | `rust/costume_core/src/pipeline.rs` | Di `export_costume_zip`, merasterisasi & menulis PNG hasil recolor full-res untuk slot tekstur yang terpengaruh; slot lain tetap disalin *verbatim*. |
| Modify | `rust/costume_core/src/session.rs` | Lazy decode RGBA dasar & proxy `<= 1024 px`, cache recolor terpisah dari `custom_items`, `apply_project_with_preview_cap`, `recolored_base_rgba`, dan mengoper recolor full-res ke `render_reference_template_with_overrides`. |
| Create | `rust/costume_core/tests/recolor_tests.rs` | Integration test lengkap untuk seluruh skenario `recolor.rs`, `session.rs`, `template.rs`, dan `export_costume_zip`. |
| Modify | `rust/costume_core_jni/src/lib.rs` | Endpoint `nativeUpdateProjectOnSessionWithPreviewCap` dan `nativeGetRecoloredBaseTextureRgba` (`[w: u32, h: u32, rgba...]`). |
| Modify | `android/app/src/main/java/com/ecosystemku/costumestudio/model/ProjectModels.kt` | Model Kotlin `@Serializable` sejajar dengan Rust (`RecolorRule`, `RecolorSuggestions`, dll.). |
| Modify | `android/app/src/main/java/com/ecosystemku/costumestudio/core/CostumeCoreBridge.kt` | `RecolorTextureFrame`, `parseRecolorRgbaPacket`, `updateProjectOnSessionWithPreviewCap`, `getRecoloredBaseTextureRgba`. |
| Modify | `android/app/src/main/java/com/ecosystemku/costumestudio/gl/Live2DPreviewRenderer.kt` | Cache `latestRecoloredBaseTextures`, upload raw RGBA8 langsung ke slot `idx`, dan revert ke file asli saat `null`. |
| Create | `android/app/src/main/java/com/ecosystemku/costumestudio/ui/tabs/ColorTab.kt` | Tab UI `Warna`, kartu preset, swatch, toggle `SHIFT`/`COLORIZE`, heterochromia, link alis→rambut, `Filter Detail`, dan `TargetMeshPickerDialog`. |
| Modify | `android/app/src/main/java/com/ecosystemku/costumestudio/ui/EditorViewModel.kt` | CRUD `recolorRules`, undo/redo, debounce proxy `~90 ms` + flush full-res saat release, auto-unlink, dan sinkronisasi recolor tanpa re-upload atlas kostum bila tidak berubah. |
| Modify | `android/app/src/main/java/com/ecosystemku/costumestudio/ui/EditorScreen.kt` | Tab ke-4 **`Warna`** (`Item`, `Warna`, `Bagian`, `Gerak`, satu baris). |
| Modify | `android/app/src/test/java/com/ecosystemku/costumestudio/ProjectRepositoryTest.kt` | Unit test JSON backward-compat, roundtrip `recolorRules`, `duplicateProject`, dan parser RGBA packet. |
| Modify | `README.md`, `docs/PANDUAN_PENGGUNA.md` | Sinkronisasi dokumentasi arsitektur & panduan pengguna tab `Warna`. |

---

### Task 1: Skema Data `RecolorRule` & Backward-Compatible JSON di Rust

**Files:**
- Modify: `rust/costume_core/src/project.rs`
- Test: `rust/costume_core/tests/recolor_tests.rs` (file baru)

**Interfaces:**
- Consumes: `CostumeProject` existing di `rust/costume_core/src/project.rs:200-214`.
- Produces:
  - `RecolorPresetKind` (`Hair`, `EyesBoth`, `EyeLeftScreen`, `EyeRightScreen`, `Brows`, `Skin`, `Custom`)
  - `RecolorMode` (`Shift`, `Colorize`)
  - `ScreenSide` (`LeftScreen`, `RightScreen`)
  - `RecolorRule` (`id`, `label`, `preset_kind`, `enabled`, `target_part_ids`, `target_mesh_ids`, `excluded_mesh_ids`, `side_filter`, `mode`, `hue_shift_deg`, `target_hue_deg`, `target_saturation`, `saturation_scale`, `lightness_shift`, `min_saturation`, `min_lightness`, `max_lightness`, `edge_expand_px`, `protect_shared_uv`, `linked_to_rule_id`)
  - `RecolorRule::preset_defaults(kind: RecolorPresetKind) -> Self`
  - `CostumeProject.recolor_rules: Vec<RecolorRule>` (`#[serde(default)]`)

- [ ] **Step 1: Tulis failing test deserialisasi legacy & roundtrip**

Buat `rust/costume_core/tests/recolor_tests.rs`:
```rust
use costume_core::project::{
    CostumeProject, RecolorMode, RecolorPresetKind, RecolorRule, ScreenSide,
};

#[test]
fn legacy_project_json_without_recolor_rules_deserializes_empty() {
    let raw = r#"{
        "id": "p1",
        "name": "Legacy",
        "baseModelDir": "/tmp/model"
    }"#;
    let project: CostumeProject = serde_json::from_str(raw).unwrap();
    assert!(project.recolor_rules.is_empty());
}

#[test]
fn recolor_rule_roundtrips_camel_case_and_preset_defaults_match_spec() {
    let hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    assert_eq!(hair.mode, RecolorMode::Shift);
    assert_eq!(hair.min_saturation, 0.05);
    assert_eq!(hair.min_lightness, 0.08);
    assert_eq!(hair.max_lightness, 0.94);

    let brows = RecolorRule::preset_defaults(RecolorPresetKind::Brows);
    assert_eq!(brows.mode, RecolorMode::Colorize);
    assert_eq!(brows.min_saturation, 0.0);
    assert_eq!(brows.max_lightness, 0.95);

    let mut eye_l = RecolorRule::preset_defaults(RecolorPresetKind::EyeLeftScreen);
    eye_l.side_filter = Some(ScreenSide::LeftScreen);
    eye_l.linked_to_rule_id = Some("hair_1".to_string());
    assert_eq!(eye_l.min_saturation, 0.14);
    assert_eq!(eye_l.max_lightness, 0.92);

    let skin = RecolorRule::preset_defaults(RecolorPresetKind::Skin);
    assert_eq!(skin.min_saturation, 0.04);
    assert_eq!(skin.min_lightness, 0.12);
    assert_eq!(skin.max_lightness, 0.97);

    let json = serde_json::to_string(&eye_l).unwrap();
    assert!(json.contains("\"presetKind\":\"EYE_LEFT_SCREEN\""));
    assert!(json.contains("\"sideFilter\":\"LEFT_SCREEN\""));
    assert!(json.contains("\"linkedToRuleId\":\"hair_1\""));
    let back: RecolorRule = serde_json::from_str(&json).unwrap();
    assert_eq!(back, eye_l);
}
```

- [ ] **Step 2: Jalankan test untuk memverifikasi gagal**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core --test recolor_tests`
Expected: FAIL — `RecolorMode`, `RecolorPresetKind`, `RecolorRule`, `ScreenSide`, dan `recolor_rules` belum didefinisikan.

- [ ] **Step 3: Implementasikan enum, struct `RecolorRule`, dan field `recolor_rules` di `rust/costume_core/src/project.rs`**

Gunakan `#[serde(rename_all = "SCREAMING_SNAKE_CASE")]` untuk enum dan `#[serde(rename_all = "camelCase")]` untuk struct. Berikan fungsi default eksplisit untuk semua field `#[serde(default)]` (`default_true`, `default_one`, `default_half`, `default_one_u32` untuk `edge_expand_px`). Implementasikan `RecolorRule::preset_defaults(kind: RecolorPresetKind) -> Self` sesuai tabel nilai di Spec §5.2 (`HAIR`, `EYES_BOTH`, `EYE_LEFT_SCREEN`, `EYE_RIGHT_SCREEN`, `BROWS`, `SKIN`, `CUSTOM`).

- [ ] **Step 4: Jalankan test untuk memverifikasi lulus**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core --test recolor_tests`
Expected: PASS (2 tests passed).

- [ ] **Step 5: Perbarui literal `CostumeProject { ... }` di tes existing (jika ada), jalankan verifikasi, lalu commit**

Cek seluruh literal `CostumeProject {` di `rust/costume_core/tests/` dan tambahkan `recolor_rules: Vec::new(),` agar seluruh suite test tetap terkompilasi.

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core --no-run`
Expected: kompilasi semua suite test berhasil tanpa error.

Run:
```bash
git add rust/costume_core/src/project.rs rust/costume_core/tests/
git commit -m "feat(core): add RecolorRule schema with backward-compatible defaults"
```

---

### Task 2: Engine `costume_core::recolor` (HSL, Ownership Map, Auto-Suggest, Linked Rules)

**Files:**
- Create: `rust/costume_core/src/recolor.rs`
- Modify: `rust/costume_core/src/lib.rs` (tambahkan `pub mod recolor;`)
- Modify: `rust/costume_core/src/inspect.rs` (tambahkan `#[serde(default)] pub recolor_suggestions: RecolorSuggestions` pada `ModelSummary`)
- Test: `rust/costume_core/tests/recolor_tests.rs`

**Interfaces:**
- Consumes: `ayatsuri_format::model::Model`, `ayatsuri_core::Puppet`, `CostumeProject`, `RecolorRule`, `RecolorPresetKind`, `RecolorMode`, `ScreenSide`.
- Produces:
  - `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")] pub struct RecolorTargetSuggestion { pub part_ids: Vec<String>, pub mesh_ids: Vec<String>, pub side_filter: Option<ScreenSide> }`
  - `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")] pub struct RecolorSuggestions { pub hair: RecolorTargetSuggestion, pub eyes_both: RecolorTargetSuggestion, pub eye_left_screen: RecolorTargetSuggestion, pub eye_right_screen: RecolorTargetSuggestion, pub brows: RecolorTargetSuggestion, pub skin: RecolorTargetSuggestion }`
  - `pub fn suggest_recolor_targets(model: &Model) -> RecolorSuggestions`
  - `pub fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32)` (hue `0..360`, sat `0..1`, light `0..1`)
  - `pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32)`
  - `pub fn sample_dominant_hsl(pixels: &[(u8, u8, u8)]) -> Option<(f32, f32, f32)>` (rata-rata melingkar untuk hue, median untuk saturation & lightness)
  - `pub fn recolor_textures_rgba(model: &Model, project: &CostumeProject, base_textures: &HashMap<usize, (u32, u32, Vec<u8>)>) -> HashMap<usize, (u32, u32, Vec<u8>)>`
  - `pub fn recolor_cache_signature(project: &CostumeProject, preview_max_side: Option<u32>) -> u64`
  - `pub fn encode_recolored_pngs(recolored: &HashMap<usize, (u32, u32, Vec<u8>)>) -> Result<HashMap<usize, Vec<u8>>, CoreError>`

- [ ] **Step 1: Tulis failing tests di `rust/costume_core/tests/recolor_tests.rs` untuk seluruh Review Focus**

Bangun helper `make_synthetic_head_model()` (memakai struct `ayatsuri_format::model::*` langsung, tanpa ketergantungan file eksternal di luar repo) berisi mesh:
- `hair_front` (di `PartFrontHair`), `hair_hidden_alt` (keyform opacity `[0.0, 1.0]`, default `0.0`), `hair_ribbon` (di `PartFrontHair`, harus ter-exclude dari `hair`)
- `eye_iris_r`, `eye_white_r` (di `PartEyeR`), `eye_iris_l`, `eye_highlight_l` (di `PartEyeL`)
- `eye_combined` (varian tes kedua: satu `ArtMesh` melintasi `head_cx` untuk menguji `side_filter`)
- `brow_r` (di `PartEyebrow`)
- `skin_face` (di `PartFace`), `outfit_shirt` (di `PartUpperBody`, untuk menguji UV overlap tersembunyi vs terlihat)

Tambahkan 7 test konkret:
1. `hsl_roundtrip_and_vivid_anime_colors_pass_lightness_gate`: assert roundtrip `rgb_to_hsl` ↔ `hsl_to_rgb` (`#0066FF`, `#FFEE22`, `#FFFFFF`, `#111111` dalam toleransi `0.01`), lalu verifikasi recolor `EYES_BOTH` mengubah piksel `#0066FF` dan `#FFEE22` tetapi membiarkan `#FFFFFF`, `#F2F4F8`, dan `#050505` tidak berubah.
2. `suggest_recolor_targets_excludes_ribbons_sclera_highlights_and_respects_screen_sides`: assert `hair.mesh_ids` memuat `hair_front` + `hair_hidden_alt` dan TIDAK memuat `hair_ribbon`; `eye_left_screen` memuat `eye_iris_r` (bukan `eye_white_r`); `eye_right_screen` memuat `eye_iris_l` (bukan `eye_highlight_l`); `brows` memuat `brow_r`; `skin` memuat `skin_face`.
3. `non_rest_pose_mesh_is_recolored_and_hidden_outfit_does_not_block_skin`: verifikasi `hair_hidden_alt` (rest opacity `0.0`, max keyform opacity `1.0`) ikut berubah warna, dan saat `outfit_shirt` berbagi piksel UV dengan `skin_face`, piksel tumpang tindih **tetap terlindungi** ketika `outfit_shirt` terlihat, lalu **ikut berubah** setelah `outfit_shirt` masuk `hidden_mesh_ids`.
4. `last_rule_wins_without_double_shift_and_edge_expand_respects_protected_pixels`: pasang aturan `HAIR` (`hue_shift_deg = 90.0`) diikuti aturan `CUSTOM` pada sebagian UV rambut (`mode = Colorize, target_hue_deg = 12.0`); assert piksel irisan tepat berada di hue `12° ± 3°` (tidak tergeser `102°`), serta `edge_expand_px = 2` mewarnai piksel kosong tepat di tepi segitiga tetapi TIDAK menimpa piksel `OWNER_PROTECTED` di sebelahnya.
5. `linked_brows_follow_hair_in_colorize_and_shift_modes_and_ignore_cycles`:
   - `HAIR` `COLORIZE` (`target_hue_deg = 30.0`, `target_saturation = 0.7`) → `BROWS` linked ikut hue `30° ± 3°` dengan lineart `L <= 0.03` tidak memudar abu-abu saat `lightness_shift = 0.2`.
   - `HAIR` `SHIFT` (`hue_shift_deg = 120.0`) pada rambut biru (`216°`) → `BROWS` linked mengikuti dominan hue hasil recolor (~`336° ± 8°`).
   - Siklus `A.linked_to_rule_id = Some("B")`, `B.linked_to_rule_id = Some("A")` dan `linked_to_rule_id = Some("missing")` selesai normal tanpa panic/loop.
6. `heterochromia_geometric_split_splits_single_combined_eye_mesh`: pada mesh tunggal `eye_combined` yang membentang `x = -100..+100`, `suggest_recolor_targets` menetapkan `side_filter = Some(LeftScreen)` / `Some(RightScreen)`, dan recolor hanya mengubah sisi kiri layar ketika `EYE_LEFT_SCREEN` aktif sementara piksel sisi kanan tetap asli.
7. `recolor_cache_signature_ignores_custom_items_and_changes_on_hidden_or_rules`: ubah `custom_items` → signature tetap sama; ubah `recolor_rules`, `hidden_part_ids`, `hidden_mesh_ids`, atau `preview_max_side` → signature berubah.

- [ ] **Step 2: Jalankan test untuk memverifikasi gagal**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core --test recolor_tests`
Expected: FAIL — modul `costume_core::recolor` belum ada.

- [ ] **Step 3: Implementasikan `rust/costume_core/src/recolor.rs`, export di `lib.rs`, dan sambungkan `recolor_suggestions` di `inspect.rs`**

Detail algoritma penting yang harus tepat (tanpa `unwrap`/`expect`/`panic`/indexing langsung):
- **Keaktifan mesh asli:** cek `mesh.enabled && !mesh.indices.is_empty()` dan tidak tersembunyi oleh `hidden_part_ids`/`hidden_mesh_ids`, serta `mesh.opacities.is_empty() || mesh.opacities.iter().any(|&o| o > 0.001)`.
- **Rasterizer segitiga UV:** gunakan barycentric coordinates di ruang piksel (`fx = u.clamp(0.0, 1.0) * (w - 1)`, `fy = v.clamp(0.0, 1.0) * (h - 1)`). Ketika `rule.side_filter` bernilai `Some(side)`, interpolasi `world_x` pose istirahat (dari `Puppet::new(model.clone()); puppet.update();`) memakai bobot barycentric dan terima piksel hanya bila `LEFT_SCREEN: wx <= head_cx` atau `RIGHT_SCREEN: wx > head_cx`.
- **Peta kepemilikan per tekstur:**
  - `winner: Vec<Option<usize>>` (indeks rule pemenang; iterasi rule dari `0..rules.len()` sehingga rule lebih bawah menang untuk piksel overlap).
  - `protected: Vec<bool>` (piksel yang dicakup oleh mesh asli aktif yang **tidak** ditarget oleh rule mana pun).
  - Saat menulis hasil rule `r`, jika `r.protect_shared_uv && protected[px]`, lewati piksel tersebut.
  - Untuk `edge_expand_px` (`0..=2`), lakukan iterasi 4-tetangga dari peta `winner` snapshot sebelumnya dan isi hanya piksel `winner == None && !protected`.
- **Resolusi `linked_to_rule_id`:** jalankan pass 1 untuk seluruh rule non-linked (sambil mengumpulkan sampel RGB hasil perubahan tiap rule agar `SHIFT` parent bisa dihitung lewat `sample_dominant_hsl`), lalu pass 2 untuk rule yang terhubung ke rule valid non-linked (jika dangling atau siklus, fallback memakai field tersimpan rule itu sendiri).
- **Atenuasi lineart alis:** saat `rule.preset_kind == RecolorPresetKind::Brows && rule.lightness_shift > 0.0`, kalikan `lightness_shift` dengan `(l / 0.08).clamp(0.0, 1.0)` agar piksel outline hitam (`l <= 0.03`) tidak berubah menjadi abu-abu pucat.
- **`recolor_cache_signature`:** gunakan `std::collections::hash_map::DefaultHasher` atas JSON string `(project.recolor_rules, project.hidden_part_ids, project.hidden_mesh_ids, preview_max_side)`.
- Tambahkan `recolor_suggestions: crate::recolor::suggest_recolor_targets(model)` pada `summarize_model` di `rust/costume_core/src/inspect.rs`.

- [ ] **Step 4: Jalankan test untuk memverifikasi lulus**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core --test recolor_tests`
Expected: PASS (semua 9 tests di `recolor_tests.rs`).

- [ ] **Step 5: Jalankan clippy & test crate penuh lalu commit**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core && cargo clippy --manifest-path rust/Cargo.toml -p costume_core --all-targets`
Expected: PASS tanpa error clippy.

Run:
```bash
git add rust/costume_core/src/recolor.rs rust/costume_core/src/lib.rs rust/costume_core/src/inspect.rs rust/costume_core/tests/recolor_tests.rs
git commit -m "feat(core): add UV-masked HSL recolor engine and target auto-suggestion"
```

---

### Task 3: Integrasi `template.rs`, `pipeline.rs` (`export_costume_zip`), dan `session.rs` (Lazy Cache & Proxy)

**Files:**
- Modify: `rust/costume_core/src/template.rs`
- Modify: `rust/costume_core/src/pipeline.rs:6095-6210`
- Modify: `rust/costume_core/src/session.rs`
- Test: `rust/costume_core/tests/recolor_tests.rs`

**Interfaces:**
- Consumes: `costume_core::recolor::{recolor_textures_rgba, recolor_cache_signature, encode_recolored_pngs}`.
- Produces:
  - `pub fn render_reference_template_with_overrides(..., base_texture_overrides: Option<&HashMap<usize, (u32, u32, Vec<u8>)>>) -> Result<RenderedReferenceTemplate, CoreError>` di `template.rs` (fungsi `render_reference_template` lama tetap utuh memanggil dengan `None`).
  - `PreviewSession::apply_project_with_preview_cap(&mut self, project: &CostumeProject, preview_max_side: Option<u32>) -> Result<(), CoreError>` (fungsi `apply_project` lama memanggil dengan `None`).
  - `PreviewSession::recolored_base_rgba(&self, slot: usize) -> Option<&(u32, u32, Vec<u8>)>`
  - `PreviewSession::base_texture_count(&self) -> usize`

- [ ] **Step 1: Tulis failing tests integrasi export ZIP, template override, dan lazy cache session**

Tambahkan di `rust/costume_core/tests/recolor_tests.rs`:
1. `export_costume_zip_recolors_targeted_slot_and_copies_untouched_slot_verbatim`:
   - Buat folder temp model 2 tekstur (`texture_00.png` = rambut biru, `texture_01.png` = baju merah tanpa aturan recolor).
   - Pasang `RecolorRule` hanya pada mesh di `texture_00.png`.
   - Panggil `export_costume_zip`.
   - Verifikasi `textures/texture_00.png` di dalam ZIP berbeda byte dan warna rata-rata rambut berubah, sedangkan `textures/texture_01.png` **byte-identical** dengan file asli.
   - Verifikasi juga saat `recolor_rules` kosong, `texture_00.png` pun **byte-identical**.
2. `session_lazy_recolor_proxy_and_reference_template_reflect_active_color`:
   - Buka `PreviewSession` → assert `recolored_base_rgba(0).is_none()` saat belum ada aturan.
   - Panggil `apply_project_with_preview_cap(&project, Some(64))` pada tekstur `128×128` → assert `recolored_base_rgba(0)` berukuran maks `64×64`.
   - Panggil `apply_project_with_preview_cap(&project, None)` → assert kembali ke `128×128`.
   - Panggil `session.render_reference_template(...)` → decode `meta.guide_png_path` dan verifikasi piksel rambut pada panduan sudah berwarna baru.
   - Hapus aturan (`recolor_rules = vec![]`) → assert `recolored_base_rgba(0).is_none()`.

- [ ] **Step 2: Jalankan test untuk memverifikasi gagal**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core --test recolor_tests export_costume_zip`
Expected: FAIL — `recolored_base_rgba`, `apply_project_with_preview_cap`, dan integrasi ekspor belum ada.

- [ ] **Step 3: Implementasikan perubahan di `template.rs`, `pipeline.rs`, dan `session.rs`**

- **`template.rs`:** ekstrak loader tekstur di `render_reference_template` menjadi helper `render_reference_template_with_overrides(..., base_texture_overrides: Option<&HashMap<usize, (u32, u32, Vec<u8>)>>)`. Bila slot `i` ada di `base_texture_overrides`, bangun `LoadedTexture` dari buffer memori tersebut; bila tidak, baca dari disk seperti biasa.
- **`pipeline.rs` (`export_costume_zip`):** jika ada `project.recolor_rules.iter().any(|r| r.enabled)`, decode hanya slot tekstur dasar yang benar-benar diperlukan (atau semua `base_tex_rels`), panggil `recolor_textures_rgba(&from_moc3(&base_moc_bytes)?, project, &base_rgba_map)`, encode slot yang berubah lewat `encode_recolored_pngs`, lalu tulis PNG hasil recolor untuk slot tersebut dan salin file asli *verbatim* untuk slot lainnya.
- **`session.rs`:** tambahkan field `base_rgba_full_cache: HashMap<usize, (u32, u32, Vec<u8>)>`, `base_rgba_proxy_cache: HashMap<(usize, u32), (u32, u32, Vec<u8>)>`, `recolored_base_cache: HashMap<usize, (u32, u32, Vec<u8>)>`, `last_recolor_sig: Option<u64>`, dan `last_project_recolor_snapshot: (Vec<RecolorRule>, Vec<String>, Vec<String>)` (agar `render_reference_template` bisa memastikan cache full-res tersedia meski panggilan terakhir adalah proxy drag!). Dekode tekstur dilakukan **hanya** bila ada aturan recolor aktif.

- [ ] **Step 4: Jalankan test integrasi & regression**

Run: `cargo test --manifest-path rust/Cargo.toml -p costume_core`
Expected: PASS seluruh suite (`atlas_tests`, `export_roundtrip`, `inspect_rem`, `session_and_psd`, `recolor_tests`).

- [ ] **Step 5: Commit**

```bash
git add rust/costume_core/src/template.rs rust/costume_core/src/pipeline.rs rust/costume_core/src/session.rs rust/costume_core/tests/recolor_tests.rs
git commit -m "feat(core): wire lazy recolor caching into session, guides, and zip export"
```

---

### Task 4: JNI Bridge (`costume_core_jni`) & Kotlin Bridge/Renderer (`CostumeCoreBridge.kt`, `Live2DPreviewRenderer.kt`)

**Files:**
- Modify: `rust/costume_core_jni/src/lib.rs`
- Modify: `android/app/src/main/java/com/ecosystemku/costumestudio/model/ProjectModels.kt`
- Modify: `android/app/src/main/java/com/ecosystemku/costumestudio/core/CostumeCoreBridge.kt`
- Modify: `android/app/src/main/java/com/ecosystemku/costumestudio/gl/Live2DPreviewRenderer.kt`
- Modify: `android/app/src/test/java/com/ecosystemku/costumestudio/ProjectRepositoryTest.kt`

**Interfaces:**
- Consumes: `PreviewSession::apply_project_with_preview_cap`, `PreviewSession::recolored_base_rgba`, `ModelSummary.recolor_suggestions`.
- Produces:
  - JNI: `nativeUpdateProjectOnSessionWithPreviewCap(handle: Long, projectJson: String, previewMaxSide: Int): String` (`previewMaxSide <= 0` berarti full-res)
  - JNI: `nativeGetRecoloredBaseTextureRgba(handle: Long, slot: Int): ByteArray?` (little-endian `[width: u32, height: u32, rgba: u8[w*h*4]]`)
  - Kotlin `ProjectModels.kt`: `RecolorPresetKind`, `RecolorMode`, `ScreenSide`, `RecolorRule`, `RecolorTargetSuggestion`, `RecolorSuggestions`, `CostumeProject.recolorRules`, `ModelSummary.recolorSuggestions`
  - Kotlin `CostumeCoreBridge.kt`: `RecolorTextureFrame(val width: Int, val height: Int, val rgba: ByteArray)`, `parseRecolorRgbaPacket(bytes: ByteArray): RecolorTextureFrame?`, `updateProjectOnSession(handle, project, previewMaxSide: Int = 0): Result<Int>`, `getRecoloredBaseTextureRgba(handle, slot: Int): RecolorTextureFrame?`
  - Kotlin `Live2DPreviewRenderer.kt`: `setRecoloredBaseTextures(frames: Map<Int, RecolorTextureFrame?>)` (untuk slot bernilai `null` yang sebelumnya ter-recolor, otomatis upload ulang file asli dari `latestBasePaths[slot]`, dan tahan terhadap *EGL context loss*).

- [ ] **Step 1: Tulis failing unit test di `ProjectRepositoryTest.kt`**

Tambahkan 3 unit test:
1. `legacyProjectJsonWithoutRecolorRulesDecodesAndRoundtrips`: decode JSON proyek lama tanpa `recolorRules` → `recolorRules.isEmpty()`; lalu simpan/muat proyek berisi `RecolorRule` (`EYE_LEFT_SCREEN`, `sideFilter = LEFT_SCREEN`, `linkedToRuleId = "hair_1"`) dan pastikan field utuh.
2. `duplicateProjectPreservesRecolorRules`: buat proyek dengan 1 `RecolorRule`, duplikat lewat `ProjectRepository.duplicateProject`, assert `dup.recolorRules == src.recolorRules`.
3. `parseRecolorRgbaPacketDecodesLittleEndianHeaderAndRejectsTruncated`: bangun byte array `[2, 0, 0, 0, 1, 0, 0, 0, r,g,b,a, r2,g2,b2,a2]`, assert `width == 2`, `height == 1`, `rgba.size == 8`; kirim byte terpotong (`size = 12`) → assert returns `null`.

- [ ] **Step 2: Jalankan unit test Android untuk memverifikasi gagal**

Run: `gradle -p android :app:testDebugUnitTest --tests "com.ecosystemku.costumestudio.ProjectRepositoryTest.parseRecolorRgbaPacket*"`
Expected: FAIL — `RecolorRule` dan `parseRecolorRgbaPacket` belum ada.

- [ ] **Step 3: Implementasikan JNI (`rust/costume_core_jni/src/lib.rs`) dan Kotlin model/bridge/renderer**

- Di `rust/costume_core_jni/src/lib.rs`:
  - `nativeUpdateProjectOnSessionWithPreviewCap` membungkus panggilan `guard.apply_project_with_preview_cap(&project, (preview_max_side > 0).then_some(preview_max_side as u32))` dalam `guarded_json`.
  - `nativeGetRecoloredBaseTextureRgba` mengembalikan `std::ptr::null_mut()` bila `slot` tidak punya override, atau byte array `[w.to_le_bytes(), h.to_le_bytes(), rgba]`.
  - Biarkan `nativeUpdateProjectOnSession` lama tetap ada (memanggil full-res `None`).
- Di `ProjectModels.kt`: tambahkan tipe `@Serializable` yang cocok 1:1 dengan Rust; taruh `val recolorRules: List<RecolorRule> = emptyList()` di akhir `CostumeProject` dan `val recolorSuggestions: RecolorSuggestions = RecolorSuggestions()` di akhir `ModelSummary`.
- Di `CostumeCoreBridge.kt`: implementasikan `parseRecolorRgbaPacket` menggunakan `ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)` dengan validasi `bytes.size >= 8` dan `width > 0 && height > 0 && bytes.size - 8 == width.toLong() * height.toLong() * 4L` (cegah overflow integer).
- Di `Live2DPreviewRenderer.kt`:
  - Tambahkan `latestRecoloredBase = AtomicReference<Map<Int, RecolorTextureFrame>>(emptyMap())`, `pendingRecoloredBase = AtomicReference<Map<Int, RecolorTextureFrame?>?>(null)`, dan `activeRecoloredSlots = mutableSetOf<Int>()`.
  - Pada `uploadPendingTextures()`: untuk setiap `(slot, frameOrNull)` di `pendingRecoloredBase`, jika `frame != null`, unggah buffer RGBA8 langsung memakai `GLES30.glTexImage2D(..., frame.width, frame.height, 0, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, directBuf)` ke slot `slot` lalu tandai `activeRecoloredSlots.add(slot)`. Jika `frame == null` dan `activeRecoloredSlots.remove(slot)`, decode & upload ulang `latestBasePaths.get().getOrNull(slot)`.
  - Pada `onSurfaceCreated()`: unggah kembali `latestBasePaths` **dan** `latestRecoloredBase` agar EGL context recreation tetap mempertahankan warna.

- [ ] **Step 4: Jalankan Rust JNI check & Android unit tests**

Run: `cargo check --manifest-path rust/Cargo.toml -p costume_core_jni && gradle -p android :app:testDebugUnitTest`
Expected: PASS seluruh unit test.

- [ ] **Step 5: Commit**

```bash
git add rust/costume_core_jni/src/lib.rs android/app/src/main/java/com/ecosystemku/costumestudio/model/ProjectModels.kt android/app/src/main/java/com/ecosystemku/costumestudio/core/CostumeCoreBridge.kt android/app/src/main/java/com/ecosystemku/costumestudio/gl/Live2DPreviewRenderer.kt android/app/src/test/java/com/ecosystemku/costumestudio/ProjectRepositoryTest.kt
git commit -m "feat(bridge): expose raw RGBA8 recolored base textures via JNI and GL renderer"
```

---

### Task 5: `EditorViewModel` & `ColorTab.kt` (Tab `Warna`, Preset, Link Alis→Rambut, Debounce Proxy)

**Files:**
- Create: `android/app/src/main/java/com/ecosystemku/costumestudio/ui/tabs/ColorTab.kt`
- Modify: `android/app/src/main/java/com/ecosystemku/costumestudio/ui/EditorViewModel.kt`
- Modify: `android/app/src/main/java/com/ecosystemku/costumestudio/ui/EditorScreen.kt:290-366`
- Modify: `android/app/src/test/java/com/ecosystemku/costumestudio/ProjectRepositoryTest.kt`

**Interfaces:**
- Consumes: `CostumeCoreBridge.updateProjectOnSession(..., previewMaxSide)`, `CostumeCoreBridge.getRecoloredBaseTextureRgba`, `Live2DPreviewRenderer.setRecoloredBaseTextures`, `ModelSummary.recolorSuggestions`, `UiLabels.kt` (`friendlyPartName`, `friendlyMeshName`).
- Produces:
  - Metode `EditorViewModel`:
    - `upsertRecolorPreset(kind: RecolorPresetKind)` (membuat rule dari `recolorSuggestions` bila belum ada, atau mengaktifkan kembali)
    - `updateRecolorRuleLive(ruleId: String, transform: (RecolorRule) -> RecolorRule)` (1 undo snapshot per gesture drag + debounce `90 ms` dengan `previewMaxSide = 1024`)
    - `commitRecolorGesture()` (flush simpan & build **full-res** `previewMaxSide = 0`)
    - `toggleRecolorRuleEnabled(ruleId: String)` (jika rule `HAIR` dimatikan, otomatis lepas `linkedToRuleId` pada `BROWS`)
    - `removeRecolorRule(ruleId: String)` (jika rule `HAIR` dihapus, otomatis lepas `linkedToRuleId` pada `BROWS`)
    - `toggleSplitEyesHeterochromia()` (menukar `EYES_BOTH` ↔ `EYE_LEFT_SCREEN` + `EYE_RIGHT_SCREEN`, mewarisi warna sebelumnya)
    - `toggleBrowsFollowHair(enabled: Boolean)` (tautkan/lepas `BROWS.linkedToRuleId` ke rule `HAIR`)
    - `addCustomRecolorRule()`
    - Helper murni internal `unlinkDependentRules(rules: List<RecolorRule>, removedOrDisabledId: String): List<RecolorRule>` (dapat diuji unit test!)
  - Composable `ColorTab(...)` di `ui/tabs/ColorTab.kt`
  - Tab ke-4 **`Warna`** di `EditorScreen.kt` (label 1 baris: `Item (${project.customItems.size})`, `Warna`, `Bagian`, `Gerak`).

- [ ] **Step 1: Tulis failing unit test di `ProjectRepositoryTest.kt` untuk logika murni `unlinkDependentRules` dan `splitEyes`**

Tambahkan unit test:
1. `unlinkDependentRulesDetachesBrowsWhenHairDisabledOrRemoved` — verifikasi `BROWS.linkedToRuleId` berubah menjadi `null` tanpa menghapus aturan alis, sementara aturan lain tidak terdampak.
2. `buildPresetRuleUsesSuggestionsAndDefaultHslRanges` — verifikasi pembuatan `RecolorRule` dari `RecolorSuggestions` menyalin `partIds`, `meshIds`, `sideFilter`, dan rentang default HSL sesuai Spec §5.2 (`maxLightness` 0.94/0.92/0.95/0.97).

- [ ] **Step 2: Jalankan test untuk memverifikasi gagal**

Run: `gradle -p android :app:testDebugUnitTest --tests "com.ecosystemku.costumestudio.ProjectRepositoryTest.unlinkDependentRules*"`
Expected: FAIL — fungsi helper belum ada.

- [ ] **Step 3: Implementasikan logika di `EditorViewModel.kt`, buat `ColorTab.kt`, dan sambungkan ke `EditorScreen.kt`**

Rincian UX penting di `ColorTab.kt`:
- Kartu preset cepat di bagian atas: **`Rambut`**, **`Mata`**, **`Alis`**, **`Kulit`**, dan tombol **`+ Aturan Kustom`** (menampilkan status aktif / tombol `+ Aktifkan`).
- Pada tiap kartu aktif:
  - Toggle **Aktif/Mati**, tombol **Reset Warna**, tombol **Hapus**.
  - Palet *swatch* warna cepat (klik swatch langsung menyetel `mode = COLORIZE` + `targetHueDeg` + `targetSaturation`).
  - Toggle chip **`Geser Warna`** (`SHIFT`) vs **`Ganti Warna`** (`COLORIZE`).
  - Khusus `Mata`: chip **`Pisah Kiri & Kanan`** (mengikuti label `Kiri Layar` / `Kanan Layar`).
  - Khusus `Alis`: switch **`Ikut Warna Rambut`** (nonaktif otomatis jika belum ada rule `HAIR` aktif).
  - Slider **`Warna (Hue)`**, **`Kepekatan`**, **`Terang`** memakai `onValueChange` → `updateRecolorRuleLive` dan `onValueChangeFinished` → `commitRecolorGesture`.
  - Expander **`Filter Detail`**: `Min Kepekatan`, `Min Terang`, `Maks Terang`, `Perluas Tepi (0–2 px)`, switch **`Lindungi UV Bersama`**.
  - Tombol **`Atur Potongan Target`** membuka `TargetMeshPickerDialog` (checkbox `Part` & `ArtMesh` dengan pencarian & tombol *Gunakan Deteksi Otomatis*).
- Di `EditorViewModel.kt`:
  - Saat `openProject`, `applyProjectUpdate`, `undo`, `redo`, atau `commitRecolorGesture`: panggil helper `syncRecoloredBaseTextures(handle, baseTexCount)` yang mengumpulkan map `0 until baseTexCount -> CostumeCoreBridge.getRecoloredBaseTextureRgba(handle, slot)` lalu mengirimkannya ke `previewRenderer.setRecoloredBaseTextures(...)`.
  - Untuk `updateRecolorRuleLive`, jangan unggah ulang `getCustomAtlasPages` bila `customItems` tidak berubah; hanya panggil `updateProjectOnSession(..., previewMaxSide = 1024)` + `syncRecoloredBaseTextures`.

- [ ] **Step 4: Build & jalankan seluruh unit test Android**

Run: `gradle -p android :app:testDebugUnitTest :app:compileDebugKotlin`
Expected: PASS tanpa error kompilasi maupun test.

- [ ] **Step 5: Commit**

```bash
git add android/app/src/main/java/com/ecosystemku/costumestudio/ui/tabs/ColorTab.kt android/app/src/main/java/com/ecosystemku/costumestudio/ui/EditorViewModel.kt android/app/src/main/java/com/ecosystemku/costumestudio/ui/EditorScreen.kt android/app/src/test/java/com/ecosystemku/costumestudio/ProjectRepositoryTest.kt
git commit -m "feat(ui): add Warna tab with hair/eye/brow/skin recolor controls and proxy preview"
```

---

### Task 6: Dokumentasi Sync & Verifikasi Menyeluruh (Rust + `.so` + APK)

**Files:**
- Modify: `README.md`
- Modify: `docs/PANDUAN_PENGGUNA.md`

**Interfaces:**
- Consumes: implementasi Task 1–5.
- Produces: dokumentasi teknis & panduan pengguna akurat + artifact build yang terverifikasi.

- [ ] **Step 1: Perbarui `README.md` dan `docs/PANDUAN_PENGGUNA.md`**

- `README.md`: tambahkan `recolor.rs`, `ColorTab.kt`, endpoint JNI `nativeUpdateProjectOnSessionWithPreviewCap` / `nativeGetRecoloredBaseTextureRgba`, alur tab ke-4 **`Warna`**, dan suite `recolor_tests.rs`.
- `docs/PANDUAN_PENGGUNA.md`: tambahkan bagian **Tab `Warna`** (rambut, mata / *heterochromia*, alis ikut warna rambut, kulit, aturan kustom, koreksi potongan target, serta FAQ bila warna belum cocok/bocor UV).

- [ ] **Step 2: Verifikasi test Rust, clippy, dan Android**

Run:
```bash
cargo test --manifest-path rust/Cargo.toml -p costume_core --verbose
cargo clippy --manifest-path rust/Cargo.toml -p costume_core --all-targets
gradle -p android :app:testDebugUnitTest --no-daemon
```
Expected: semua PASS.

- [ ] **Step 3: Build `libcostume_core.so` (jika `cargo-ndk` tersedia di lingkungan) & `assembleDebug` atau verifikasi lewat CI**

Run: `cargo ndk -t arm64-v8a --platform 26 -o android/app/src/main/jniLibs build --manifest-path rust/Cargo.toml --release -p costume_core_jni` (bila tersedia), lalu `gradle -p android :app:assembleDebug --no-daemon`. Bila toolchain NDK tidak terpasang lokal, catat secara jujur dan verifikasi di GitHub Actions (`.github/workflows/android-apk.yml`).

- [ ] **Step 4: Commit dokumentasi & cek status git**

```bash
git add README.md docs/PANDUAN_PENGGUNA.md
git commit -m "docs: document Warna recolor engine and user guide"
git status -s
```
Expected: working tree bersih.
