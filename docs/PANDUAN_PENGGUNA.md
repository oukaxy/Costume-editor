# Panduan Pengguna Rem Costume Studio

Dokumentasi lengkap tata cara penggunaan **Rem Costume Studio** (`com.ecosystemku.costumestudio`) secara runtut, detail setiap fitur dan label tombol di dalam aplikasi, resep praktis untuk berbagai jenis kostum & aksesoris, tips dan trik, serta solusi masalah umum (*troubleshooting*).

> [!NOTE]
> Untuk dokumentasi teknis arsitektur, Rust engine, JNI, dan build APK, lihat [`README.md`](../README.md), [`rust/README.md`](../rust/README.md), dan [`android/README.md`](../android/README.md).

---

## Daftar Isi

1. [Pengenalan & Persiapan File](#1-pengenalan--persiapan-file)
2. [Konsep Penting: Kiri Layar vs Kanan Layar](#2-konsep-penting-kiri-layar-vs-kanan-layar)
3. [Alur Kerja Standar yang Baik & Benar (7 Langkah)](#3-alur-kerja-standar-yang-baik--benar-7-langkah)
4. [Panduan Lengkap Tiap Layar & Fitur](#4-panduan-lengkap-tiap-layar--fitur)
   - [4.1 Layar Daftar Proyek](#41-layar-daftar-proyek)
   - [4.2 Layar Editor & Kontrol Kanvas](#42-layar-editor--kontrol-kanvas)
   - [4.3 Tab `Item (N)`](#43-tab-item-n)
   - [4.4 Tab `Warna` (Rambut, Mata, Alis, Kulit & Kustom)](#44-tab-warna-rambut-mata-alis-kulit--kustom)
   - [4.5 Tab `Bagian Asli`](#45-tab-bagian-asli)
   - [4.6 Tab `Tes Gerak`](#46-tab-tes-gerak)
   - [4.7 Ekspor Hasil (`Simpan Kostum Jadi (ZIP)`)](#47-ekspor-hasil-simpan-kostum-jadi-zip)
5. [Resep Praktis, Tips & Trik per Jenis Kostum](#5-resep-praktis-tips--trik-per-jenis-kostum)
6. [Troubleshooting & FAQ](#6-troubleshooting--faq)
7. [Checklist Sebelum Ekspor Final](#7-checklist-sebelum-ekspor-final)

---

## 1. Pengenalan & Persiapan File

**Rem Costume Studio** adalah editor Android *standalone* untuk mengganti baju, menyembunyikan pakaian bawaan, dan menambahkan aksesoris (tas, payung, jubah, pita, efek cahaya, dll.) pada model karakter **Live2D Cubism 4** tanpa merusak rig atau tekstur aslinya.

### Sifat Non-Destructive (Aman untuk Rig Asli)
- Tekstur bawaan (`textures/texture_00.png`, dst.) **tidak pernah diubah**; item kostum baru dikemas ke halaman atlas baru (`textures/texture_01.png`, `texture_02.png`, dst.).
- Menyembunyikan baju lama tidak menghapus slot `Part`/`ArtMesh` dari `.moc3`, sehingga animasi `.motion3.json`, fisika rambut/rok (`.physics3.json`), dan ekspresi wajah tetap utuh.

### Format File yang Didukung

| Kebutuhan | Format yang Disarankan | Catatan Penting |
| :--- | :--- | :--- |
| **Model Karakter** | `.zip` berisi model **Live2D Cubism 4** | Wajib memiliki `*.model3.json`, `*.moc3`, dan file tekstur PNG yang direferensikan. File `.motion3.json` dan `.physics3.json` opsional tetapi disarankan. |
| **ZIP Subfolder / Datar** | Otomatis didukung | Aplikasi mencari `model3.json` hingga kedalaman 3 subfolder. Jika tekstur terlanjur rata (*flattened*) di root ZIP, aplikasi akan memperbaikinya otomatis saat impor. |
| **Item Satuan / Aksesoris** | **PNG transparan** (RGBA) | Gunakan margin transparan secukupnya (bisa dipotong rapi dengan fitur `Potong Area Kosong` saat impor). |
| **Desain Berlapis** | **Adobe PSD** (`.psd`) | Layer kosong/transparan otomatis disaring; posisi awal layer langsung menyesuaikan kanvas model. |
| **1 Set Kostum Utuh** | **PNG transparan full kostum** | Paling akurat jika dibuat mengikuti gambar dari tombol **`Panduan`** (ukuran terkunci `1664 × 2496 px`). |

> [!TIP]
> Pastikan resolusi gambar item **tidak jauh melampaui** kualitas ekspor yang kamu pilih (`1024` atau `2048`). Jika satu gambar melebihi batas halaman atlas saat ekspor, pilih kualitas `2048` atau potong area kosong pada gambar.

---

## 2. Konsep Penting: Kiri Layar vs Kanan Layar

Ini adalah sumber kebingungan paling umum saat mengedit model Live2D. Di dalam file rig Live2D, penamaan `L` dan `R` mengikuti **sisi tubuh karakter**, bukan sisi layar HP kamu:

| Istilah di Aplikasi (Ramah Awam) | Sisi di Layar HP Kamu | Nama Teknis di Rig Live2D |
| :--- | :--- | :--- |
| **`Lgn Kiri Layar` / `Tangan Kiri (Kaku)` / `Kaki Kiri Layar`** | **Sebelah KIRI layar** | `ARM_R` / `HAND_R` / `LEG_R` (kanan karakter) |
| **`Lgn Kanan Layar` / `Tangan Kanan (Kaku)` / `Kaki Kanan Layar`** | **Sebelah KANAN layar** | `ARM_L` / `HAND_L` / `LEG_L` (kiri karakter) |

> [!IMPORTANT]
> **Selalu ikuti label di layar aplikasi** (misal `Lgn Kiri Layar` = lengan yang tampak di sebelah kiri layar HP). Jika kostum lengan di kiri layar bergerak mengikuti lengan kanan, hampir pasti target `Ikut Gerakan`-nya tertukar.

---

## 3. Alur Kerja Standar yang Baik & Benar (7 Langkah)

Ikuti urutan ini agar hasil rapi, cepat, dan minim revisi:

```mermaid
flowchart LR
    A["1. Impor ZIP Model"] --> B["2. Sembunyikan Baju Lama"]
    B --> C["3. Tambah Kostum<br/>(Pecah / PSD / Gambar)"]
    C --> D["4. Atur Posisi, Skala<br/>& Ikut Gerakan"]
    D --> E["5. Atur Urutan Lapisan<br/>& Efek Visual"]
    E --> F["6. Tes Gerak & Kunci Item"]
    F --> G["7. Cek Hasil Akhir<br/>& Simpan ZIP"]
```

1. **Buat proyek dari ZIP model** → tekan `Buat Kostum Baru (Pilih File ZIP)`, beri `Nama Kostum`, lalu `Mulai Edit`.
2. **Sembunyikan baju bawaan terlebih dahulu** → buka tab `Bagian Asli`, tekan `Sembunyikan / Tampilkan Baju Lama`, lalu rapikan bagian tambahan bila masih ada pita/kerah lama yang tersisa.
3. **Masukkan item dari belakang ke depan** (atau gunakan alur `Panduan` → `Pecah` untuk 1 set baju utuh). Mulai dari jubah/rambut belakang, lalu badan/rok, lengan, dan terakhir aksesoris depan seperti tas atau payung.
4. **Atur pengikatan gerak (`Ikut Gerakan`)** untuk tiap item agar deformasi/sendi mengikuti bagian tubuh yang tepat.
5. **Atur `Urutan Lapisan (Depan / Belakang)`**, `Ukuran %`, `Jelas %`, `Mode Warna`, `Titik Putar`, dan `Ayunan Fisika` sesuai jenis item.
6. **Uji di tab `Tes Gerak`** → putar beberapa klip animasi (`.motion3.json`) dan geser slider bahu/siku/badan/kepala ke batas ekstrem. Manfaatkan tombol jeda (`■`) untuk membekukan pose yang bermasalah lalu perbaiki posisinya. Setelah satu item sudah pas, **aktifkan `Kunci Posisi Item`** agar tidak sengaja tergeser.
7. **Validasi & Ekspor** → tekan `Cek Hasil Akhir` di tab `Tes Gerak` untuk memastikan model terbaca sempurna di runtime Cubism 4, lalu tekan ikon unduh (`Simpan Hasil (ZIP)`) di pojok kanan atas untuk menyimpan file final.

---

## 4. Panduan Lengkap Tiap Layar & Fitur

### 4.1 Layar Daftar Proyek

- **`Buat Kostum Baru (Pilih File ZIP)`**: Memilih arsip `.zip` model Live2D Cubism 4, lalu memasukkan `Nama Kostum` dan menekan `Mulai Edit`.
- **`Duplikat`**: Menyalin seluruh isi proyek (termasuk gambar item dan pengaturan) menjadi proyek baru — sangat berguna untuk membuat varian warna atau cadangan (*checkpoint*) sebelum bereksperimen.
- **`Hapus`**: Menghapus proyek dari penyimpanan internal aplikasi (muncul dialog konfirmasi `Hapus Kostum Ini?`).

> [!TIP]
> Selalu **duplikat proyek** sebelum melakukan perubahan besar (misalnya merombak zona `Pecah` atau mengganti banyak urutan lapisan) agar kamu punya cadangan yang aman.

---

### 4.2 Layar Editor & Kontrol Kanvas

Layar editor terbagi menjadi **62% viewport kanvas Live2D** di bagian atas dan **38% panel kontrol** di bagian bawah (`Item (N)`, `Bagian Asli`, `Tes Gerak`).

#### Bilah Atas (Top Bar)
- **`Kembali`**: Kembali ke daftar proyek (draf tersimpan otomatis).
- **`Urungkan` (Undo) & `Ulangi` (Redo)**: Menyimpan hingga **30 riwayat** perubahan. Setiap satu kali geser/cubit/putar di kanvas atau satu kali menarik slider `Ukuran` dicatat sebagai **1 langkah undo utuh**, bukan puluhan langkah kecil.
- **`Gerakkan Karakter` / `Hentikan Gerakan`**: Memutar atau menjeda animasi pratinjau. Saat dijeda, karakter **berhenti di frame saat itu dan tetap mempertahankan motion yang dipilih** (tidak me-reset ke *idle*).
- **`Simpan Hasil (ZIP)`**: Membuka lembar ekspor hasil akhir.

#### Mode Awal Aman & Gestur Kanvas
- **Saat pertama kali membuka proyek**, **tidak ada item yang terpilih**. Artinya geser dan cubit di kanvas otomatis menggerakkan **kamera (zoom/geser layar)**, sehingga kamu aman melihat-lihat tanpa takut menggeser item secara tidak sengaja.
- **Saat item dipilih & tidak terkunci**:
  - Gestur **1 jari geser**, **2 jari cubit (zoom)**, dan **2 jari putar** mengubah posisi, skala, dan rotasi item tersebut.
  - Overlay **kotak biru (*gizmo*)** mengikuti ukuran asli gambar PNG (bukan kotak besar kosong), lengkap dengan 4 titik sudut & titik pusat oranye. Saat item dikunci, kotak berubah menjadi warna **amber**.
  - **Badge Mode di pojok kiri atas kanvas**:
    - `Geser: <nama> • Ketuk: Zoom Layar` → ketuk badge untuk beralih sementara ke zoom/geser kamera **tanpa melepas pilihan item**.
    - `Zoom Layar • Ketuk: Geser <nama>` → ketuk lagi untuk kembali mengedit item.
    - `Terkunci: <nama> • Geser = Zoom Layar` → item aman dari sentuhan; geser otomatis mengatur kamera.

#### Tombol Melayang di Kanvas
- **Pojok kiri bawah (Tombol Panah 4 Arah — *Fine Nudge*)**: Muncul saat item dipilih, tidak terkunci, dan tidak di mode kamera. Menggeser item sedikit demi sedikit secara presisi; langkah pergeseran otomatis mengecil saat layar di-zoom in.
- **Pojok kanan bawah**:
  - **Ganti mode** (`Ganti ke Zoom/Geser Layar` ↔ `Kembali ke Geser Item`).
  - **Ikon Gizmo** (`Tampilkan/Sembunyikan Kotak Pengatur`): Menyembunyikan kotak biru saat ingin menilai kerapian visual akhir.
  - **Ikon Reset Kamera** (`Kembalikan Posisi Layar`): Mengembalikan kamera ke tampilan penuh tengah.
  - **Ikon Bidik Tengah** (`Taruh di Tengah Bagian Target`): Memindahkan item terpilih tepat ke titik tengah bagian tubuh target `Ikut Gerakan`-nya (muncul bila item tidak terkunci).

---

### 4.3 Tab `Item (N)`

#### A. 4 Tombol Impor di Bagian Atas

1. **`Gambar`** — Menambah item satuan dari PNG/JPG, membuka dialog **`Potong Gambar`**:
   - Geser 4 sudut, 4 sisi, atau bagian dalam kotak biru.
   - **Kaca pembesar (*loupe*)** otomatis muncul saat menyeret sudut/sisi agar titik potong tidak tertutup jari.
   - **`Zoom Otomatis`**: Otomatis memperbesar area di sekitar kotak potongan.
   - **`Potong Area Kosong`**: Sekali ketuk untuk memangkas margin transparan berlebih (dengan padding aman 2 px agar tepi halus tidak terpotong).
   - **`Gambar Utuh`** & ikon **`Lihat Gambar Penuh`**: Mengembalikan tampilan/potongan ke ukuran asli gambar.
   - Tekan **`Pakai Gambar`** untuk memasukkan item.

2. **`File PSD`** — Membuka **`Pilih Bagian dari File PSD (N)`**:
   - Centang layer mana saja yang ingin dimasukkan (layer yang semula *visible* otomatis tercentang).
   - Aplikasi otomatis memotong area transparan (*auto-trim*) dan menempatkan tiap layer mendekati koordinat aslinya di kanvas PSD, lalu tekan **`Masukkan yang Dipilih`**.

3. **`Panduan`** — Mengekspor gambar acuan karakter berukuran terkunci **`1664 × 2496 px`**:
   - **`Pose Normal`** vs **`A-Pose (Lengan Terbuka)`**: Pilih **A-Pose** jika ingin membuat baju/dress di AI image generator agar lengan baju tidak menabrak rok lebar.
   - **`Karakter Utuh`** vs **`Sesuai Bagian Asli`**: `Karakter Utuh` menampilkan seluruh tubuh asli; `Sesuai Bagian Asli` mengikuti bagian mana yang sedang disembunyikan di tab `Bagian Asli`.
   - **`Latar Putih Polos (Cocok AI)`** vs **`Latar Transparan`**: Gunakan latar putih polos saat mengunggah referensi ke generator gambar AI, lalu hapus background menjadi PNG transparan sebelum diimpor kembali.
   - Tekan **`Simpan PNG`**.

4. **`Pecah`** — Alur 2 langkah untuk memecah 1 gambar PNG full kostum transparan menjadi potongan-potongan siap gerak:
   - **Langkah 1/2: `Paskan Posisi Kostum`**
     - Pilih **`Pose Panduan:`** (`Pose Normal` atau `A-Pose (Lengan Terbuka)`) agar sesuai dengan pose gambar kostum kamu.
     - Pada mode **A-Pose**, lengan kostum akan **otomatis diputar balik** ke pose normal saat dipasang!
     - **`Hapus Latar Putih`**: jika gambar dari AI masih memiliki latar putih polos (mis. dari **`Panduan` → `Latar Putih Polos`**), langsung aktifkan tombol ini — **ukuran dan posisi model tidak berubah sama sekali (0 piksel bergeser)** dan baju putih di dalam garis tetap aman.
       - Geser **`Kepekaan`** jika masih ada sisa putih tipis di pinggir atau jika ingin lebih hati-hati.
       - Aktifkan **`Ketuk Sela`** lalu ketuk area putih yang masih terkurung di sela lengan/badan atau di antara kaki (tekan tombol urungkan bila salah ketuk).
     - **`Pas Otomatis`**: otomatis menyamakan ukuran & posisi siluet gambar ke siluet **`Panduan`** (mengatasi gambar hasil AI yang mengecil 2%–4%, tetap menambatkan sol sepatu walau ada mahkota/topi tinggi).
     - **Kontrol Presisi**: tampilan angka **`Skala X.X%`**, tombol **`-4%` / `-0.5%` / `+0.5%` / `+4%`**, dan **pad panah geser halus 4 arah** di pojok kiri bawah kanvas untuk merapikan selisih 1–2 piksel.
     - Geser & cubit gambar kostum di atas siluet karakter; atur slider **`Transparansi`** untuk mencocokkan bahu, pinggang, dan pergelangan tangan, atau tekan **`Reset Pas`** bila perlu.
     - Tekan **`Lanjut: Cek Zona`**.
   - **Langkah 2/2: `Cek & Poles Zona`**
     - **Bilah atas kanvas**: Pill status mode (`Kuas: <zona>` / `Mode: Zoom/Geser`), tombol ganti mode **`Zoom / Geser Layar`** ↔ **`Kembali ke Kuas`**, **`Urungkan`**, **`Ulangi`**, dan **`Reset Zona Otomatis`**.
     - **Pinch-zoom langsung di mode kuas**: Gunakan 1 jari untuk mengecat zona (lingkaran pratinjau ukuran kuas mengikuti jari), atau **2 jari sekaligus** untuk memperbesar/menggeser tanpa mencoret kanvas.
     - **Baris **`Deteksi AI`** (opsional)**: Menjalankan **AI + Kode** untuk memetakan poligon zona kostum secara lebih pintar. Tekan ikon pengaturan (**`Pengaturan Provider AI`**) untuk memilih **`Gemini API`** atau **`OpenAI-Compatible`**, mengisi `Base URL`, `API Key` (tersimpan lokal hanya di HP kamu), dan `Nama Model` yang mendukung gambar (*Vision*). Gunakan tombol **`Tes Koneksi`** sebelum **`Simpan`**.
     - **Palet Zona (10 pilihan)**:
       | Zona | Fungsi & Pengikatan |
       | :--- | :--- |
       | **`Kepala`** | Topi, pita kepala, hiasan rambut. Ikut `HEAD`. |
       | **`Badan`** | Atasan depan, kerah, dada, rompi. Ikut `BODY`. |
       | **`Jubah Depan`** | Kerah jubah, tudung bahu, pita/kain jubah di depan dada (`FRONT_CAPE`). Otomatis pakai **`Badan + Bahu`**, **Titik Putar `Atas`**, mesh **`Sangat Halus`**, **Ayunan Fisika `Ringan`**, dan ditaruh tepat di depan `Badan`. |
       | **`Jubah Belakang`** | Sayap jubah, cape belakang, lapisan belakang baju (`BACK_BODY`). Otomatis pakai **`Badan + Bahu`**, **Titik Putar `Atas`**, mesh **`Sangat Halus`**, **Ayunan Fisika `Ringan`**, ditaruh **di belakang badan/rok/lengan/kaki**, dan hanya menyelip tipis di belakang `Jubah Depan` (terisolasi dari lengan/badan/rok). |
       | **`Lgn Kiri`** | Lengan kostum di sisi kiri layar (`ARM_R`). |
       | **`Lgn Kanan`** | Lengan kostum di sisi kanan layar (`ARM_L`). |
       | **`Rok`** | Rok, pinggul, ikat pinggang. Ikut `BODY`. |
       | **`Kaki Kiri`** | Kaus kaki, celana, sepatu di kiri layar (`LEG_R`). |
       | **`Kaki Kanan`** | Kaus kaki, celana, sepatu di kanan layar (`LEG_L`). |
       | **`Abaikan`** | Piksel yang tidak ingin dipasang (mis. sisa artefak background). |
     - **Ukuran `Kuas:`**: `Kecil`, `Sedang`, `Besar`.
     - **`Sambungan Anti-Bolong:`**: `Mati`, `Tipis`, `Sedang`, `Lebar` — menambah area tumpang tindih kecil di sambungan antar zona agar tidak muncul celah kosong saat sendi berputar (default disarankan `Sedang`; gunakan `Lebar` jika lengan/bahu sering bergerak jauh).
     - Tekan **`Pecah & Pasang (N Bagian)`**.

#### B. Tombol Header di Setiap Kartu Item
Dari kiri ke kanan:
- **Ikon Mata** (`Toggle Tampil`): Sembunyikan/tampilkan sementara item saat menata lapisan lain.
- **Ikon Gembok** (`Kunci Posisi Item` / `Buka Kunci Item`): Melindungi item dari geser/skala/putar/cermin/tempel posisi/reset/hapus. (*Catatan: kamu tetap bisa mengatur opasitas, mode warna, urutan lapisan, dan fisika.*)
- **Panah Atas / Bawah** (`Geser ke Atas` / `Geser ke Bawah`): Mengubah urutan daftar item.
- **Ikon Flip** (`Balik Kiri-Kanan`): Mencerminkan gambar item secara horizontal.
- **Ikon Salin** (`Duplikat, Salin Posisi & Paskan`):
  - **`Duplikat di Tempat (Posisi Sama)`**
  - **`Pasangkan Lapisan Belakang (Tas/Aksesoris)`** — otomatis membuat duplikat di posisi persis sama dengan urutan lapisan di belakang badan/karakter (sangat praktis untuk membuat tas/aksesoris 2 lapis!).
  - **`Duplikat & Ganti Gambar (Posisi Sama)`** — ideal untuk mengganti gambar lapisan depan/belakang sambil mempertahankan skala & koordinat identik.
  - **`Ganti Gambar (Posisi Tetap)`** — mengganti file PNG item yang ada tanpa mengubah posisi, skala, atau pengaturannya.
  - **`Duplikat & Cermin (Kiri ↔ Kanan)`** — membuat pasangan simetris otomatis (seperti anting, pita bahu, atau manset).
  - **`Salin Posisi & Ukuran`** & **`Tempel Posisi (<nama>)`**
  - **`Paskan ke Ukuran Bagian Target`** — otomatis menghitung skala item agar pas dengan dimensi bagian tubuh targetnya.
- **Ikon Reset** (`Kembalikan Ukuran Awal`, muncul saat item dipilih).
- **Ikon Sampah** (`Hapus Item`).

#### C. Pengaturan `Ikut Gerakan`
Menentukan bagian tubuh/sendi mana yang menggerakkan item:

| Opsi | Kegunaan Terbaik |
| :--- | :--- |
| **`Badan`** | Baju utama, gaun, rok, kerah depan, jubah belakang, kalung. |
| **`Badan + Bahu`** | **Kostum mengelilingi bahu & lengan** (*off-shoulder*, bolero, selendang bahu, *capelet*). Dada & pinggang tetap terkunci di badan, sementara ujung bahu kiri & kanan ikut melentur mengikuti masing-masing bahu secara independen. |
| **`Kepala`** | Topi, bando, jepit rambut, kacamata, anting, **topeng wajah** pendek. |
| **`Kepala + Badan`** | **Kerudung, hijab, tudung, syal tinggi, atau helm yang menyambung dari kepala hingga leher/dada.** Bagian atas ikut menoleh bersama kepala (`Angle X/Y/Z`), sementara bagian leher bawah & dada tetap tertambat halus ke `Badan` (mewarisi napas/gerak badan). |
| **`Leher`** | Choker, dasi pita leher, syal leher pendek. |
| **`Lgn Kiri Layar` / `Lgn Kanan Layar`** | Lengan baju, manset, sarung tangan panjang (mendukung tekukan multi-sendi bahu → siku). |
| **`Tangan Kiri (Kaku)` / `Tangan Kanan (Kaku)`** | **Properti genggam yang tidak boleh melar/bengkok**, seperti payung, tongkat sihir, pedang, kipas, atau tas jinjing. Item bergerak & berputar **kaku** mengikuti pergelangan tangan. |
| **`Kaki Kiri Layar` / `Kaki Kanan Layar` / `Kedua Kaki`** | Sepatu, kaus kaki, celana, stoking. |
| **`Diam`** | Bingkai, watermark, latar dekorasi, objek yang tidak ikut gerak tubuh. |
| **`Pilih Bagian Lain...`** | Membuka daftar lengkap deformer model dengan filter kategori (`Semua`, `Lengan`, `Kaki`, `Badan`, `Kepala`) dan kolom pencarian. |

#### D. Pengaturan `Urutan Lapisan (Depan / Belakang)`
Menentukan apakah item berada di depan atau di belakang bagian tubuh model:
- **Preset cepat**: `Blkg Kepala`, `Blkg Wajah`, `Blkg Poni`, `Blkg Badan`, `Dpn Badan`, `Dpn Kaki`, `Blkg Rok`, `Paling Dpn`.
- **`Bagian Lain...`** (membuka 3 mode presisi):
  - **`Potongan`**: Menyelipkan item tepat `Di Belakang` atau `Di Depan` satu potongan (`ArtMesh`) tertentu — sangat ampuh saat urutan lapisan antar potongan berdempetan (mis. menyelipkan aksesoris di antara lengan atas dan lengan bawah).
  - **`Bagian`**: Menyelipkan di depan/belakang grup `Part`.
  - **`Atur Bebas`**: Slider manual `0` (paling belakang) hingga `1000` (paling depan) dengan tombol cepat `-10`, `-1`, `+1`, `+10` dan daftar patokan lapisan karakter ini. Saat mode `Atur Bebas` aktif, kartu item langsung menampilkan tombol geser halus **`-5`**, **`-1`**, **`+1`**, **`+5`**.

#### E. Pengaturan `Kelenturan Lipatan & Tampil Otomatis`
- **Kerapatan Mesh**:
  - **`Lipatan Ringan`** (grid 80 px): Hemat vertex, cocok untuk properti kaku, pin, atau perhiasan kecil.
  - **`Normal`** (grid 50 px): Standar untuk sebagian besar baju dan aksesoris.
  - **`Sangat Halus`** (grid 30 px): Terbaik untuk lengan panjang, rok berlipat, dan kostum `Badan + Bahu` agar lengkungan halus.
- **`Ikut Tampil...`**: Membuat item otomatis muncul/hilang mengikuti visibilitas sebuah `Part` atau `ArtMesh` asli (filter: `Ganti Pose`, `Bagian`, `Gambar`). Aktifkan **`Mode: Kebalikan`** untuk menukar 2 gambar berbeda (misalnya lengan tampak luar vs lengan tampak dalam saat pose menyapa).
- **`Sembunyi Saat Gerak...`**: Item tampil saat karakter diam/pose awal, lalu **otomatis menghilang** ketika parameter pemicu bergerak melewati batas kepekaan (maks. **4 pemicu**, ikut tersimpan permanen ke `.moc3`):
  - Preset cepat: `Selalu Tampil`, `Kedua Bahu/Lgn`, `Lgn Kiri Layar`, `Lgn Kanan Layar`.
  - Kepekaan Hilang: **`Sensitif`** (`0.10`), **`Normal`** (`0.18`), **`Gerak Jauh`** (`0.35`).

#### F. Kontrol Tambahan Saat Item Dipilih
Muncul di bagian bawah kartu item yang sedang aktif:
- **`Ukuran X%`**: Slider skala langsung `10%–400%` (sinkronisasi live), tombol perkecil/perbesar bertahap, serta putar kiri/kanan **`-10°` / `+10°`**.
- **`Jelas X%`**: Slider opasitas/transparansi (`0%–100%`).
- **`Mode Warna:`**:
  - **`Normal`**: Warna standar apa adanya.
  - **`Terang (Add)`**: Efek menyala/cahaya (aura, kilau, bintang, efek sihir).
  - **`Gelap (Multiply)`**: Efek bayangan, *blush*, renda gelap, atau lapisan warna transparan yang menyatu dengan warna di bawahnya.
- **`Titik Putar:`**: Memindahkan titik poros putar/ayun **tanpa menggeser posisi visual gambar di layar**:
  - **`Tengah`** (default untuk baju/aksesori simetris).
  - **`Atas`** (ideal untuk **tas jinjing/selempang**, anting gantung, lonceng, pita gantung).
  - **`Bawah`** (ideal untuk **gagang payung, tongkat, kipas, senjata**).
  - **`Kiri`** / **`Kanan`** (ideal untuk sayap, pedang miring, atau aksesoris yang menempel di satu sisi).
- **`Ayunan Fisika:`**: Menambahkan ayunan pendulum *real-time* di sekitar `Titik Putar` item (ikut diekspor ke `Character.physics3.json`):
  - **`Mati`**: Diam mengikuti target (cocok untuk baju ketat, senjata yang digenggam erat, kerah).
  - **`Ringan`**: Ayunan halus (tas agak berat, kalung pendek, payung ringan).
  - **`Sedang`**: Ayunan natural (anting, pita gantung, tas kecil).
  - **`Kuat`**: Ayunan lebar & ringan (gantungan kunci, rumbai, lonceng, hiasan panjang).

---

### 4.4 Tab `Warna` (Rambut, Mata, Alis, Kulit & Kustom)

Tab **`Warna`** memungkinkan kamu mengubah warna bagian bawaan karakter tanpa menimpa file tekstur asli dan tanpa merusak animasi, kedip, lirik, atau fisika rambut:
- **Preset Cepat:** ketuk **`Rambut`**, **`Mata`**, **`Alis`**, **`Kulit`**, atau **`+ Kustom`** untuk menambah aturan warna.
- **Palet Warna & Mode:**
  - Ketuk lingkaran **warna cepat** (*swatch*) untuk langsung beralih ke mode **`Ganti Warna`** (cocok untuk ubah warna drastis, misalnya biru → cokelat/pirang/merah).
  - Pilih **`Geser Warna`** bila hanya ingin memutar rona dari warna asli sambil mempertahankan variasi gradasi bawaan.
- **Mata Kiri & Kanan Berbeda (*Heterochromia*):** aktifkan **`Pisah Mata Kiri & Kanan`** di atas daftar kartu mata. Putih mata (*sclera*) dan kilau cahaya tetap terjaga tidak ikut berubah.
- **Alis Ikut Warna Rambut:** pada kartu **`Alis`**, aktifkan **`Ikut Warna Rambut`** (selama kartu **`Rambut`** aktif). Jika kartu rambut dimatikan atau dihapus, tautan dilepas otomatis tanpa menghilangkan warna alis terakhir.
- **Atur Potongan Target & Filter:**
  - Jika auto-deteksi pada model tertentu kurang pas, ketuk **`Atur Potongan Target`** untuk mencentang/mengecualikan `Part` atau `ArtMesh` secara manual (tersedia tombol **`Gunakan Deteksi Otomatis`**).
  - Buka **`Filter`** untuk mengatur toleransi **`Min Kepekatan`**, **`Min Terang`**, **`Maks Terang`** (melindungi putih mata/kilau/lineart), pelebaran **`Tepi`** (`0–2px`), serta **`Lindungi UV Bersama`**.
- **Performa Mulus:** saat menggeser slider, pratinjau dirender ringan agar tidak macet; begitu jari dilepas dan saat menyimpan ZIP, hasilnya otomatis dirender pada resolusi penuh. Gambar **`Panduan`** juga otomatis mengikuti warna karakter terbarumu.
- **Bentuk & Gaya (Rambut, Telinga, Alis):** ketuk tombol **`Bentuk & Gaya (Rambut, Telinga, Alis)`** di bagian atas tab **`Warna`** untuk membuka panel khusus:
  - **`Panduan Kepala`**: menyimpan gambar acuan *close-up* kepala (`1664 × 1664 px`) untuk poni, rambut pendek, telinga, dan alis dengan detail tajam. Untuk **rambut panjang** melewati bahu hingga pinggang/lutut, gunakan mode **`Full Karakter`** (`1664 × 2496 px`) agar ujung rambut tidak terpotong.
  - **`Pecah Kepala`**: alur 2 langkah untuk memecah satu gambar hasil AI/ilustrasi (termasuk dukungan **`Hapus Latar Putih`** dan **`Ketuk Sela`**) menjadi lapisan **`Poni`**, **`Rambut Samping`**, **`Rambut Belakang`**, **`Telinga Kiri`**, **`Telinga Kanan`**, **`Alis Kiri`**, dan **`Alis Kanan`**. Gambar persegi otomatis memakai panduan **`Fokus Kepala`**, sedangkan gambar potret tinggi otomatis memakai **`Full Karakter (Rambut Panjang)`** (bisa diganti manual di Langkah 1/2). Mulai dari kanvas **`Abaikan`** agar tidak ada kulit/mata yang ikut terpotong, atau tekan **`Pola Awal`** untuk isian cepat — opsi **`Tumpang Rambut`** hanya memadukan sesama lapisan rambut agar telinga dan alis tetap rapi.
  - **Gaya Rambut (Ganti PNG)**: tombol **`Tambah Poni`**, **`Tambah Samping`**, dan **`Tambah Belakang`** otomatis mengatur urutan lapisan depan/belakang kepala serta ayunan fisika ringan.
  - **Bentuk Telinga**: jika model memiliki potongan telinga terpisah, tersedia pilihan **`Asli`**, **`Elf Lancip`**, **`Elf Panjang`**, **`Bulat Kecil`** beserta slider lebar, panjang, tarikan ujung, dan sudut. Bila telinga menyatu dengan wajah pada model tersebut, aplikasi otomatis mengarahkanmu ke tombol **Ganti PNG Telinga** (titik putar otomatis di pangkal telinga dan mendukung **`Duplikat & Cermin`** di tab `Item`).
  - **Bentuk Alis**: slider tinggi, sudut, dan ketebalan alis ditanam langsung ke seluruh posisi ekspresi sehingga tidak tertimpa saat karakter bergerak; kamu juga bisa memasang PNG alis baru (**`Alis Kiri Layar`** / **`Alis Kanan Layar`**) yang ikut naik-turun mengikuti ekspresi alis asli.
  - **`Prompt Generate AI`**: di masing-masing bagian (**Rambut**, **Telinga**, **Alis**) tersedia tombol untuk melihat & menyalin *prompt* dasar siap pakai — cukup lampirkan bersama gambar **`Panduan Kepala`**, ganti teks di dalam tanda `[...]`, lalu impor hasilnya (satuan atau lewat **`Pecah Kepala`**).
  - Toggle **`Otomatis sembunyikan bagian asli`** menyembunyikan bagian lama saat kamu memasang PNG baru — dan kapan saja bisa dikembalikan lewat **`Pulihkan Asli`** atau tab **`Bagian`** (sedangkan **`Reset Bentuk`** mengembalikan bentuk telinga/alis ke ukuran semula).

---

### 4.5 Tab `Bagian Asli`

- **`Sembunyikan / Tampilkan Baju Lama`**: Tombol cepat untuk menyembunyikan sekaligus bagian pakaian bawaan yang terdeteksi otomatis.
- **Daftar Pohon Bagian Asli**: Buka tiap bagian untuk menyembunyikan/menampilkan potongan individual di dalamnya (misalnya hanya menyembunyikan pita dada lama sambil tetap membiarkan kancing atau kerah asli).

> [!TIP]
> Jika masih ada bayangan baju lama yang mengintip di belakang kerah/lengan baru, buka tab `Bagian Asli` lalu periksa satu per satu potongan yang berhubungan dengan `Body`, `Arm`, atau `Cloth` — sembunyikan potongan tersebut tanpa khawatir merusak animasi.

---

### 4.6 Tab `Tes Gerak`

- **`Pose Awal`**: Mengembalikan semua parameter ke posisi netral (diam/default) dan membatalkan pilihan motion aktif.
- **`Cek Hasil Akhir`**: Membuka **`Pratinjau Hasil Akhir`** (validator WebView **Live2D Cubism 4** *offline*) untuk memastikan file `.moc3`, `.model3.json`, atlas, dan *physics* hasil ekspor terbaca tanpa error di runtime Cubism resmi.
- **Chip Klip Motion (`.motion3.json`)**:
  - Ketuk untuk memutar animasi bawaan karakter.
  - Ketuk lagi untuk menjeda — label berubah menjadi **`<Nama Motion> (Jeda)`** dan **karakter membeku pada frame itu** sehingga kamu bisa memperbaiki posisi item sambil melihat pose yang bermasalah.
  - Mengetuk tombol putar (`▶`) di bilah atas akan **melanjutkan klip tersebut**, bukan me-reset ke *idle*.
- **Slider Pose Manual**: Menguji langsung `Kepala Kiri-Kanan`/`Atas-Bawah`/`Miring`, `Badan Kiri-Kanan`/`Atas-Bawah`/`Miring`, `Napas`, `Angkat Bahu`, `Bahu Kiri/Kanan Layar`, `Siku Kiri/Kanan Layar`, `Tangan Kiri/Kanan Layar`, hingga `Lapisan Lengan Kiri/Kanan Layar` (jika model memilikinya).

---

### 4.7 Ekspor Hasil (`Simpan Kostum Jadi (ZIP)`)

Diakses dari ikon unduh di kanan atas editor:
- **`Nama file kostum`**: Tentukan nama file output `.zip`.
- **`Kualitas Gambar Kostum`**:
  - **`1024`**: File lebih ringan, hemat memori HP, cocok untuk aksesoris sederhana.
  - **`2048`**: Lebih tajam untuk kostum penuh/detail tinggi dan ruang atlas lebih lega.
- Tekan **`Simpan ZIP`**, pilih folder penyimpanan di Android, lalu tunggu hingga selesai.
- **Isi bundel ZIP hasil ekspor**: `Character.moc3` (Cubism `4.2` / `V4_02`), `Character.model3.json` yang sudah diperbarui, `Character.physics3.json` (digabung otomatis bila ada item dengan `Ayunan Fisika`), tekstur asli (`texture_00.png`, dst.), atlas item baru (`texture_01.png`, dst.), serta seluruh file `.motion3.json`.

---

## 5. Resep Praktis, Tips & Trik per Jenis Kostum

### 5.1 Membuat Kostum Utuh dengan AI Image Generator (Rekomendasi Utama)
1. Buka tab `Bagian Asli` → sembunyikan baju lama (opsional bila ingin memakai mode `Sesuai Bagian Asli`).
2. Di tab `Item`, tekan **`Panduan`** → pilih **`A-Pose (Lengan Terbuka)`** + **`Latar Putih Polos (Cocok AI)`** → **`Simpan PNG`**.
3. Berikan gambar panduan itu ke generator gambar AI dengan instruksi mempertahankan **posisi tubuh, pose lengan terbuka, dan proporsi yang persis sama** (ganti bajunya saja, tanpa latar belakang ramai).
4. **Langsung impor gambar berlatar putih itu lewat tombol `Pecah`** (tidak perlu minta AI hapus background agar ukuran & posisi tidak bergeser/mengecil!).
5. Di Langkah 1/2: aktifkan **`A-Pose (Lengan Terbuka)`** → aktifkan **`Hapus Latar Putih`** (atur **`Kepekaan`** bila perlu & pakai **`Ketuk Sela`** untuk sela lengan/kaki yang masih putih) → paskan bahu & pinggang → di Langkah 2/2 cek warna zona (opsional tekan **`Deteksi AI`**) → set `Sambungan Anti-Bolong:` ke `Sedang` (atau `Lebar`) → **`Pecah & Pasang`**.

### 5.2 Kostum yang Mengelilingi Bahu & Lengan (*Off-Shoulder*, Bolero, Selendang, *Capelet*)
Bagian bahu kostum sering kali tertarik aneh jika hanya diikat ke `Badan` (menjadi kaku) atau hanya ke satu lengan (sisi satunya tertarik):
- Gunakan **`Ikut Gerakan`**: **`Badan + Bahu`** (bukan `Badan`).
- Gunakan **Kerapatan Mesh**: **`Sangat Halus`** agar lipatan bahu tidak patah.
- Hasilnya: tengah dada dan pinggang bawah tetap terkunci mantap di `Badan`, sedangkan bahu kiri dan kanan masing-masing ikut melentur secara independen saat lengan terangkat.
- **Trik ekstra:** Jika lengan kostum sering menutupi garis bahu saat pose ekstrem, selipkan bagian ujung belakangnya memakai `Urutan Lapisan` → `Bagian Lain...` → `Potongan` atau `Belakang`.

### 5.3 Jubah, Cape, Sayap, atau Lapisan Belakang Baju
- Pada alur **`Pecah`**, tersedia dua chip khusus jubah:
  - **`Jubah Depan`** (`FRONT_CAPE`, warna merah): untuk kerah jubah, tudung bahu, pita dada, atau kain jubah yang jatuh di depan baju. Otomatis ditempatkan tepat di depan **`Badan`** (`AFTER PartUpperBody`).
  - **`Jubah Belakang`** (`BACK_BODY`, warna nila): untuk sayap jubah atau kain belakang yang menggantung di belakang badan, rok, lengan, dan kaki (tetap di depan rambut belakang).
  - Kedua chip ini otomatis memakai **`Badan + Bahu`** (sayap jubah melengkung lembut mengikuti gerak bahu), **Titik Putar `Atas`** (kerah/bahu terkunci, ujung bawah melengkung luwes seperti kain), mesh **`Sangat Halus`**, dan **Ayunan Fisika `Ringan`**.
  - `Jubah Belakang` otomatis menyelip tipis di belakang `Jubah Depan` agar tidak muncul celah saat bahu bergerak, tanpa pernah bocor ke lengan, badan, atau rok.
- Jika impor satuan via **`Gambar`**: set `Ikut Gerakan` ke **`Badan + Bahu`**, `Titik Putar` ke **`Atas`**, `Kerapatan Mesh` ke **`Sangat Halus`**, `Ayunan Fisika` ke **`Ringan`/`Sedang`**, lalu pilih `Urutan Lapisan` **`Dpn Badan`** (jubah depan) atau **`Blkg Badan`** (jubah belakang).

### 5.4 Tas Selempang / Tas Jinjing (2 Lapisan & Berayun)
Agar badan karakter terlihat masuk **di antara tali belakang dan badan tas depan**:
1. Impor PNG tas via **`Gambar`**, paskan posisinya di bahu/tangan.
2. Pilih `Ikut Gerakan`:
   - **Tas selempang di badan**: **`Badan`**.
   - **Tas jinjing yang dipegang tangan**: **`Tangan Kiri (Kaku)`** atau **`Tangan Kanan (Kaku)`**.
3. Jika perlu lapisan belakang (misalnya tali/sisi dalam tas di belakang badan), buka menu salin pada kartu item → pilih **`Pasangkan Lapisan Belakang (Tas/Aksesoris)`**.
4. Pilih item tas depan → set **`Titik Putar:`** ke **`Atas`** (tali/pegangan atas) → set **`Ayunan Fisika:`** ke **`Ringan`** atau **`Sedang`**.
5. Uji dengan **`Gerakkan Karakter`** di tab `Tes Gerak` — tas akan berayun alami dari titik pegangan atasnya!

### 5.5 Payung, Tongkat Sihir, Kipas, atau Pedang
Properti keras tidak boleh bengkok seperti kain:
1. Impor PNG properti via **`Gambar`** (pakai **`Potong Area Kosong`**).
2. Pilih `Ikut Gerakan`: **`Tangan Kiri (Kaku)`** atau **`Tangan Kanan (Kaku)`** sesuai tangan di layar.
3. Set **Kerapatan Mesh**: **`Lipatan Ringan`**.
4. Set **`Titik Putar:`** ke **`Bawah`** (atau **`Kiri`/`Kanan`** sesuai posisi gagang). Sekarang saat kamu memutar properti dengan `-10°`/`+10°` atau 2 jari, gagangnya tetap tepat di genggaman tangan!
5. Set **`Ayunan Fisika:`** ke **`Mati`** untuk gagang keras yang dipegang erat (atau **`Ringan`** hanya untuk bagian hiasan/gantungan yang terpisah).
6. Gunakan **`Urutan Lapisan`** → **`Bagian Lain...`** → **`Potongan`** untuk menyelipkan gagang tepat di belakang jari depan atau di depan telapak tangan.

### 5.6 Topeng, Kerudung / Hijab & Penutup Kepala hingga Leher
Gunakan pengaturan yang berbeda sesuai seberapa jauh item menutupi tubuh:

#### A. Topeng, Kacamata, atau Penutup Wajah Pendek
1. Impor PNG via **`Gambar`** (pakai **`Potong Area Kosong`**).
2. **`Ikut Gerakan`**: **`Kepala`**.
3. **Kerapatan Mesh**: **`Sangat Halus`** agar permukaan topeng ikut melengkung 3D saat karakter menoleh (`Kepala Kiri-Kanan` / `Atas-Bawah`).
4. **`Urutan Lapisan`**: pilih **`Blkg Poni`** supaya poni rambut tetap jatuh di depan topeng. Bila perlu tepat di depan mata/mulut namun di belakang alis/poni, pakai **`Bagian Lain...` → `Potongan`**.
5. Untuk topeng transparan/bermotif cahaya, manfaatkan **`Jelas X%`** atau **`Mode Warna`** (`Terang (Add)` / `Gelap (Multiply)`).

#### B. Kerudung, Hijab, Tudung, atau Helm (1 Gambar utuh dari Kepala hingga Leher & Dada)
1. Impor PNG via **`Gambar`**.
2. **`Ikut Gerakan`**: **`Kepala + Badan`** (*hybrid multi-zone binding*).
   - Bagian atas (kepala, pipi, dagu) otomatis ikut menoleh & miring bersama kepala (`Angle X/Y/Z`).
   - Bagian leher ke bawah (dada/bahu) otomatis tertambat halus ke **`Badan`** sehingga tidak ikut melayang ke samping saat karakter menoleh, sekaligus mewarisi napas/gerak badan.
3. **Kerapatan Mesh**: **`Sangat Halus`** agar lengkungan transisi di sekitar leher tetap mulus tanpa patah.
4. **`Urutan Lapisan`**: pakai **`Blkg Poni`** (bila poni ingin tampil di depan) atau **`Dpn Badan`** / **`Bagian Lain...` → `Potongan`** (bila ingin menutup wajah penuh).
5. **Ekor belakang / cadar panjang (opsional)**: tambahkan gambar lapisan belakang terpisah → **`Ikut Gerakan: Badan`** (atau **`Kepala`**), **`Urutan Lapisan: Blkg Kepala`** / **`Blkg Badan`**, plus **`Titik Putar: Atas`** dan **`Ayunan Fisika: Ringan`** atau **`Sedang`**.
6. **Sembunyikan rambut asli yang menembus**: buka tab **`Bagian Asli`**, lalu matikan bagian rambut/telinga/bando asli yang tertutup penuh.

### 5.7 Efek Cahaya, Aura, Kaca, atau Bayangan Halus
- Gunakan slider **`Jelas X%`** untuk transparansi (kaca, kerudung tipis, aura lembut).
- Gunakan **`Terang (Add)`** untuk kilau mata, bintang, efek sihir, atau *rim light*.
- Gunakan **`Gelap (Multiply)`** untuk bayangan lembut di bawah kerah, *blush*, atau motif gelap agar detail garis di bawahnya tetap terlihat.

### 5.8 Trik Produktivitas yang Menghemat Banyak Waktu
- **Kunci item yang sudah selesai (`Lock`)**: Saat menata banyak aksesoris berdekatan, selalu tekan ikon gembok pada baju utama agar tidak pernah tergeser saat menyeret tas/pita.
- **Membuat pasangan kiri-kanan**: Cukup rapikan satu sisi (mis. pita kiri), lalu buka menu salin → **`Duplikat & Cermin (Kiri ↔ Kanan)`**. Jangan lupa periksa kembali target `Ikut Gerakan` sisi pasangannya.
- **Ganti revisi gambar tanpa mengulang tata letak**: Jika ada perbaikan warna/garis di PNG baru, pakai **`Ganti Gambar (Posisi Tetap)`** — posisi, skala, rotasi, urutan lapisan, dan fisika semuanya tetap terjaga.
- **Kombinasi `Badan`/`Lengan` yang suka menabrak saat pose menyapa**: Buat 2 varian gambar (`Luar` & `Dalam`), pakai **`Duplikat & Ganti Gambar (Posisi Sama)`**, lalu atur **`Ikut Tampil...`** dengan satu item mode normal dan satu item **`Mode: Kebalikan`**. Atau gunakan **`Sembunyi Saat Gerak...`** untuk menyembunyikan aksesoris sementara ketika bahu/lengan bergerak jauh.

---

## 6. Troubleshooting & FAQ

| Masalah | Penyebab Umum | Solusi Cepat |
| :--- | :--- | :--- |
| **Saya cuma mau zoom layar, takut item bergeser** | Item masih dalam keadaan terpilih & tidak terkunci. | Ketuk kartu item untuk membatalkan pilihan, ketuk **badge mode** di kiri atas kanvas (`Zoom Layar`), atau tekan ikon **Gembok** (`Kunci Posisi Item`). |
| **Lengan baju yang bergerak malah sisi sebaliknya** | Tertukar antara sisi layar vs sisi rig karakter. | Ingat: `ARM_R` = **`Lgn Kiri Layar`**, `ARM_L` = **`Lgn Kanan Layar`**. Ganti pilihan `Ikut Gerakan`. |
| **Lengan panjang malah menutupi tali bahu / dada baju** | Pada model yang bahu & lengan atasnya di belakang badan (seperti Rem), sebelumnya 1 gambar lengan utuh ikut meloncat ke depan. | Biarkan **`Ikut Gerakan`** = `Lgn Kiri/Kanan Layar` dan **`Urutan Lapisan`** = `Dpn Lengan Kiri/Kanan Layar`: engine kini otomatis membelah tepat di siku (bahu/lengan atas di belakang baju, lengan bawah ikut gerak depan/belakang). Jika memang ingin seluruh lengan di depan, pilih **`Dpn Badan`** atau **`Paling Dpn`**. |
| **Payung / tongkat ikut melar & bengkok saat tangan diangkat** | Terpasang pada `Lgn Kiri/Kanan Layar` (multi-sendi lentur). | Ubah `Ikut Gerakan` ke **`Tangan Kiri (Kaku)`** atau **`Tangan Kanan (Kaku)`**, dan set `Titik Putar` ke gagang (`Bawah`). |
| **Ujung bawah kerudung/hijab melayang saat kepala menoleh** | Terikat ke `Kepala` saja (atau kaku di atas jika terikat ke `Badan`/`Leher` saja). | Ganti `Ikut Gerakan` menjadi **`Kepala + Badan`** dengan mesh **`Sangat Halus`**. |
| **Kerah/bolero di bahu robek atau melar kaku** | Terikat ke `Badan` saja atau `Sambungan Anti-Bolong` terlalu tipis. | Ganti `Ikut Gerakan` menjadi **`Badan + Bahu`**, mesh **`Sangat Halus`**. Pada fitur `Pecah`, naikkan `Sambungan Anti-Bolong` ke **`Sedang`** atau **`Lebar`**. |
| **Muncul celah bolong kecil antara lengan & badan saat bergerak** | Area potong terlalu pas tanpa *overlap*. | Gunakan `Sambungan Anti-Bolong: Lebar` saat memecah, atau tambahkan tambalan warna bahu/lapisan belakang tipis di `Blkg Badan`. |
| **Jubah/tas belakang malah tampil di depan dada atau memotong garis siku lengan panjang** | Urutan lapisan masih di depan badan (`Dpn Badan`) atau jubah masih 1 lembar utuh melewati siku. | Untuk jubah di atas lengan panjang, warnai kerah/bahu depan dengan chip **`Jubah Depan`** (`Dpn Badan`) dan sayap belakang jubah dengan chip **`Jubah Belakang`** (`Blkg Badan`) pada fitur **`Pecah`** (atau pakai tombol **`Pasangkan Lapisan Belakang (Tas/Aksesoris)`**), yang otomatis berada di belakang badan, rok, **serta** seluruh lengan namun tetap di depan rambut belakang, lengkap dengan lentur kain `Badan + Bahu` dan ayunan fisika ringan. |
| **Animasi saya mati lalu saat di-play balik ke *idle*** | Memastikan bukan karena menekan `Pose Awal`. | Di versi terbaru, tombol jeda (`■`) mempertahankan motion aktif (`(Jeda)`). Cukup tekan `▶` di bilah atas atau ketuk ulang chip motion — hindari menekan **`Pose Awal`** jika masih ingin melanjutkan motion itu. |
| **Item tidak berayun walau `Ayunan Fisika` sudah aktif** | `Gerakkan Karakter` belum diputar atau `Titik Putar` masih di `Tengah`. | Pastikan animasi sedang berjalan (fisika dihitung saat waktu berjalan) dan gerakkan badan/tangan. Untuk ayunan tas/anting yang jelas, pindahkan `Titik Putar` ke **`Atas`**. |
| **Gagal impor ZIP (`Tekstur tidak ditemukan`)** | File PNG tekstur terhapus/berbeda nama dari `.model3.json`. | Pastikan seluruh file `texture_*.png` ikut dikompres ke dalam ZIP dengan nama asli sesuai referensi `model3.json`. |
| **Gagal `Deteksi AI`** | API key kosong, kuota habis, URL salah, atau model tidak mendukung gambar (*Vision*). | Buka **`Pengaturan Provider AI`**, pastikan memilih model *Vision* (mis. `gemini-2.5-flash` atau `gpt-4o`), lalu tekan **`Tes Koneksi`** untuk melihat pesan error spesifik. |
| **Ekspor gagal karena `AtlasOverflow`** | Dimensi gambar item lebih besar dari `Kualitas Gambar Kostum`. | Potong margin transparan dengan **`Potong Area Kosong`**, perkecil resolusi PNG sumber, atau ubah kualitas ekspor ke **`2048`**. |

---

## 7. Checklist Sebelum Ekspor Final

Sebelum menekan **`Simpan ZIP`**, pastikan poin berikut sudah centang:

- [ ] Seluruh baju bawaan yang tidak dipakai sudah disembunyikan di tab **`Bagian Asli`**.
- [ ] Tidak ada item yang tertinggal tersembunyi karena lupa menekan ikon mata (**`Toggle Tampil`**) saat proses editing.
- [ ] Setiap item sudah dites dengan **beberapa klip motion** dan **slider ekstrem** di tab **`Tes Gerak`** (bahu, siku, kepala miring, badan miring, napas).
- [ ] Item kaku (payung, tongkat, senjata) memakai **`Tangan Kiri/Kanan (Kaku)`** + **`Titik Putar`** di gagang.
- [ ] Item gantung (tas, anting, pita) memakai **`Titik Putar: Atas`** dan **`Ayunan Fisika`** sudah dicek saat animasi berjalan.
- [ ] Kotak biru *gizmo* disembunyikan sementara untuk mengecek tidak ada tepi putih/pixel sisa background yang mengintip.
- [ ] **`Cek Hasil Akhir`** (WebView Validator) berhasil memuat model tanpa pesan error.
- [ ] Kualitas ekspor dipilih sesuai kebutuhan (`1024` ringan atau `2048` tajam).
