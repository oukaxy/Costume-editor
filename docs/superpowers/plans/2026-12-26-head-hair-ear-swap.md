# Head, Hair, Ear & Brow Shape/Swap Implementation Plan (Draf Fase 2)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> [!IMPORTANT]
> **Status: Draf — Eksekusi setelah Fase 1 selesai & 3 keputusan di bawah ini dikonfirmasi pengguna:**
> 1. **Offset bentuk alis bawaan (`browOffsetY`, `browAngleOffsetDeg`, `browFormOffset`):** rekomendasi default di rencana ini = **bake offset langsung ke keyform vertex mesh alis** (agar animasi `.motion3.json` yang meng-key `PARAM_BROW_*` tidak menimpa hasil edit).
> 2. **Deformasi telinga bawaan (`elf_tip`, `width_scale`, `height_scale`, `angle_deg`):** rekomendasi default = **aktif hanya bila model memiliki `ArtMesh` telinga terpisah**; bila telinga menyatu di `PartFace`/`PartHead`, UI mengarahkan pengguna ke alur **Swap PNG Telinga**.
> 3. **Swap PNG alis & rambut/telinga:** rekomendasi default = baking perpindahan IDW dari mesh alis asli untuk alis PNG agar tetap ikut berekspresi, plus opsi toggle **Auto-sembunyikan part asli** (default aktif saat pengguna menekan pasang dari preset swap).

**Goal:** Melengkapi kustomisasi karakter dengan perubahan **gaya rambut** (panduan kepala close-up & swap multi-lapis), **bentuk telinga** (deformasi preset bila terpisah + swap PNG telinga dengan auto-mirror), dan **bentuk alis** (offset keyform alis bawaan + swap PNG alis yang ikut gerak ekspresi).

**Architecture:** Memperluas `CostumeProject` dengan `HeadShapeAdjustments` terpisah dari `recolor_rules`, menambah mode `HEAD_ONLY` pada `costume_core::template`, menambah baking deformasi telinga/alis di `costume_core::head_shape`, serta menambahkan preset alur **Ganti Rambut / Telinga / Alis** di Android (memakai ulang pipeline atlas, `PhysicsSwayPreset`, dan `ItemTransform` yang sudah ada).

**Tech Stack:** Sama dengan Fase 1 (Rust Edition 2024, `ayatsuri-*`, Kotlin / Jetpack Compose Material 3, OpenGL ES 3.0; nol dependensi baru).

**Spec:** [`docs/superpowers/specs/2026-12-26-character-appearance-design.md`](../specs/2026-12-26-character-appearance-design.md)

## Global Constraints

- Prasyarat: seluruh task pada [Plan 1 (`2026-12-26-appearance-recolor.md`)](./2026-12-26-appearance-recolor.md) telah selesai dan lulus pengujian.
- Mematuhi lint ketat Rust (`forbid(unsafe_code)`, `unwrap_used`/`expect_used`/`panic`/`indexing_slicing` = `deny`) dan *non-destructive* terhadap `base_model/`.
- Seluruh field baru di `CostumeProject` bersifat opsional (`#[serde(default)]` / default Kotlin).
- Konvensi sisi layar tetap: `R` = **Kiri Layar**, `L` = **Kanan Layar**.

## Review Focus

1. **Telinga menyatu dengan wajah (`PartFace`/`PartHead`):** detektor tidak boleh salah menarik kulit pipi/wajah saat preset `elf_tip` dipilih; harus melaporkan `supportsEarDeform = false` dan menyarankan Swap PNG.
2. **Animasi `.motion3.json` menimpa posisi alis:** offset alis yang di-bake ke keyform vertex tetap terlihat saat klip motion menggerakkan `PARAM_BROW_*`, tanpa merusak range parameter.
3. **Swap rambut menutupi wajah/ekspresi:** preset lapisan rambut harus otomatis memisahkan `Rambut Belakang` (`Blkg Kepala`), `Rambut Samping`, dan `Poni` (`Dpn Wajah` / `after PartFace`) dengan `Ikut Gerakan: HEAD` (atau `HEAD_WITH_BODY` untuk rambut panjang).
4. **Cermin otomatis telinga kiri ↔ kanan:** `Duplikat & Cermin` pada item telinga harus menjaga proporsi dan titik poros di pangkal telinga (bukan tengah gambar).
5. **Pengembalian bagian asli saat swap dihapus:** pengguna selalu bisa mengaktifkan kembali rambut/telinga/alis asli melalui `PartTab` atau tombol `Reset Bentuk`.

---

## Struktur File

| Status | Path | Tanggung Jawab |
| :--- | :--- | :--- |
| Modify | `rust/costume_core/src/project.rs` | `EarShapePreset`, `HeadShapeAdjustments`, field `head_shape` (`Option<HeadShapeAdjustments>`) di `CostumeProject`. |
| Create | `rust/costume_core/src/head_shape.rs` | `HeadShapeCapabilities` (deteksi mesh telinga & alis terpisah), `apply_ear_deformation`, `apply_brow_vertex_offsets`, serta `try_bake_brow_swap_binding`. |
| Modify | `rust/costume_core/src/template.rs` | Mode crop close-up kepala (`use_head_only: bool`) agar panduan rambut/telinga/alis beresolusi tinggi. |
| Modify | `rust/costume_core/src/inspect.rs` | Tambahkan `head_shape_capabilities` pada `ModelSummary` (dengan default). |
| Modify | `rust/costume_core/src/pipeline.rs` | Panggil `apply_ear_deformation` & `apply_brow_vertex_offsets` di `build_modified_model` bila `project.head_shape` ada; dukung `AttachTarget::BrowL` / `BrowR` (atau `CUSTOM` + IDW brow follow). |
| Modify | `rust/costume_core_jni/src/lib.rs` & `CostumeCoreBridge.kt` | Teruskan flag `headOnly` pada `nativeRenderReferenceTemplate`. |
| Create | `android/app/src/main/java/com/ecosystemku/costumestudio/ui/HeadSwapSheet.kt` | Sheet alur **Gaya Rambut / Telinga / Alis** (slider deformasi telinga/alis + tombol panduan close-up kepala + preset impor swap). |
| Modify | `android/app/src/main/java/com/ecosystemku/costumestudio/ui/tabs/ColorTab.kt` / `EditorScreen.kt` | Akses cepat ke **`Bentuk Kepala`** (rambut/telinga/alis) tanpa menambah tab ke-5 di bilah bawah. |
| Create | `rust/costume_core/tests/head_shape_tests.rs` | Pengujian deformasi telinga, offset keyform alis, capability guard, dan swap IDW alis. |

---

### Task 1: Skema `HeadShapeAdjustments` & Deteksi `HeadShapeCapabilities`

- [ ] Definisikan `EarShapePreset` (`None`, `ElfPointed`, `LongElf`, `RoundSmall`), `HeadShapeAdjustments` (`ear_preset`, `ear_scale_x`, `ear_scale_y`, `ear_tip_pull`, `ear_angle_deg`, `brow_offset_y`, `brow_angle_deg`, `brow_thickness_scale`) di `project.rs` & `ProjectModels.kt`.
- [ ] Implementasikan `detect_head_shape_capabilities(model: &Model) -> HeadShapeCapabilities` di `head_shape.rs` (`ear_l_mesh_ids`, `ear_r_mesh_ids`, `brow_l_mesh_ids`, `brow_r_mesh_ids`, `supports_ear_deform`, `supports_brow_offset`).
- [ ] Tulis test di `head_shape_tests.rs`: model dengan mesh telinga terpisah → `supports_ear_deform == true`; model dengan telinga menyatu di `PartFace` → `supports_ear_deform == false`.
- [ ] Commit.

### Task 2: Deformasi Vertex Telinga & Offset Keyform Alis

- [ ] Implementasikan `apply_ear_deformation(model: &mut Model, adj: &HeadShapeAdjustments)` (hanya menyentuh `ear_*_mesh_ids`, menarik ujung atas-luar memakai bobot *smoothstep* untuk `ElfPointed`/`LongElf`, skala di sekitar pangkal telinga dalam).
- [ ] Implementasikan `apply_brow_vertex_offsets(model: &mut Model, adj: &HeadShapeAdjustments)` pada seluruh keyform `positions` milik `brow_*_mesh_ids` (bukan mengubah default parameter).
- [ ] Integrasikan di `pipeline.rs::build_modified_model` (hanya dieksekusi jika `project.head_shape.is_some()` — nol perubahan untuk proyek tanpa `head_shape`).
- [ ] Tulis test: ujung telinga berpindah jauh saat `ElfPointed` sementara pangkal telinga tetap (`< 1.0` unit); offset alis bertahan meski parameter `PARAM_BROW_R_Y` digerakkan.
- [ ] Commit.

### Task 3: Template Panduan Close-Up Kepala (`HEAD_ONLY`)

- [ ] Tambahkan `render_reference_template_head_only` (atau parameter `head_only: bool` pada helper internal di `template.rs`) yang memfokuskan bounding box ke `PartHead` + `PartFrontHair` + `PartSideHair` + `PartBackHair` + `PartNeck` dengan margin aman.
- [ ] Teruskan flag lewat JNI dan `ReferenceGuideDialog.kt` (pilihan **Full Karakter** vs **Fokus Kepala**).
- [ ] Tulis test bahwa rasio tinggi kepala di gambar `HEAD_ONLY` jauh lebih besar daripada mode full karakter.
- [ ] Commit.

### Task 4: Alur Swap Gaya Rambut, Telinga, & Alis + IDW Brow Follow

- [ ] Tambahkan `AttachTarget::BrowL` / `AttachTarget::BrowR` (atau fungsi helper `try_bake_brow_swap_binding` berbasis pola IDW di `pipeline.rs`) sehingga PNG alis baru ikut naik-turun & miring mengikuti ekspresi alis asli.
- [ ] Buat `HeadSwapSheet.kt` berisi 3 sub-bagian: **Rambut** (tombol cepat tambah `Poni`, `Samping`, `Belakang` dengan anchor & draw order otomatis + `Ayunan Fisika`), **Telinga** (kontrol deformasi bila didukung + tombol swap PNG telinga ber-pivot pangkal + auto-mirror kiri↔kanan), dan **Alis** (slider offset keyform + tombol swap PNG alis), lengkap dengan toggle **Otomatis Sembunyikan Bagian Asli**.
- [ ] Verifikasi dengan unit test Rust & Android, perbarui `README.md` & `docs/PANDUAN_PENGGUNA.md`, lalu commit.
