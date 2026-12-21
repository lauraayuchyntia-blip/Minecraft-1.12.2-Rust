# Minecraft 1.12.2 Rust + Menu Diagnosis (Port Infinix Hot 9 Play)

Proyek ini adalah **`Minecraft-1.12.2-Rust`** (port semantik Minecraft Java 1.12.2 dalam Rust dengan dukungan Vulkan + OpenGL + shader gaya OptiFine 1.12.2) yang sudah ditambahkan:

1. **Menu Diagnosis Performa 5 Menit** (`src/launcher/DiagnosisManager.rs` & `src/net/minecraft/client/gui/GuiDiagnosisMenu.rs`)
   - Tombol **Diagnosis** ditambahkan di pojok kanan atas **Pause Menu (`GuiIngameMenu`)** dan **Options (`GuiOptions`)** tanpa mengubah ID/koordinat tombol vanilla.
   - Saat menekan **Mulai Tes Performa (5 Menit)**:
     - Pengaturan awal disimpan ke snapshot (`SettingsSnapshot`).
     - Grafis sengaja dinaikkan agar beban GPU/CPU terlihat jelas selama 5 menit (render distance 12 di Android / 16 di desktop, Fancy, AO penuh, Clouds Fancy, Particles All, Entity Shadows ON, Mipmap 4, VSync OFF).
     - Frame time direkam memakai `std::time::Instant::now()` (dibatasi `50_000` sampel agar hemat RAM untuk varian 2 GB).
   - Setelah ~5 menit bermain, buka **Diagnosis** lagi dan tekan **Gunakan Hasil Tes Performa**:
     - Menghitung rata-rata FPS & `p95` ms.
     - Memilih profil otomatis:
       - **ULTRA LIGHT (Infinix Hot 9 Play)**: `renderDistance: 4`, Fast Graphics, AO OFF, Clouds OFF, Particles Minimal, Entity Shadows OFF, Mipmap 0, `maxFps: 40`, Lazy Chunk Loading ON, Touchscreen ON (Android).
       - **BALANCED**: `renderDistance: 6`, `maxFps: 60`.
       - **HIGH**: `renderDistance: 10`, `maxFps: 120`.
     - Menyimpan hasil ke `options.txt` dan `config/mcdiagnosis_profile.json`.

2. **Profil & Konfigurasi Port Infinix Hot 9 Play** (`android/`)
   - Target ABI: **`aarch64-linux-android` (`arm64-v8a`, API 28 / Android 9.0+)**
   - Hardware target: MediaTek MT6761 Helio A22 (PowerVR GE8300, 2 GB RAM) / MT6762D Helio A25 (PowerVR GE8320, 3–4 GB RAM), layar `720×1640`.
   - File disertakan:
     - `android/infinix_hot9play_profile.json`
     - `android/AndroidManifest.xml`
     - `android/build_infinix_hot9play.sh`
     - `.github/workflows/infinix-hot9play-ci.yml`

## Catatan Jujur Soal Port Android
- Lingkungan sandbox ini **tidak memiliki `rustc`/`cargo`/Android NDK**, sehingga kompilasi Rust & ARM64 dijalankan lewat **GitHub Actions**.
- Workflow `.github/workflows/infinix-hot9play-ci.yml` mem-build **native shared library (`.so`)** untuk `arm64-v8a` (API 28) sekaligus menjalankan unit test `DiagnosisManager`.
- Untuk membungkus `.so` menjadi **`.apk` instalable** di Infinix Hot 9 Play, masih diperlukan langkah *packaging* APK (`cdylib` crate type + `android_main` entry point lewat `android-activity`/`winit` + `aapt2`/`apksigner` atau Gradle wrapper) serta menyesuaikan `ash-window`/`glutin-winit` dengan `EGL`/`OpenGL ES` (karena PowerVR GE8300/GE8320 pada Android 9/10 jauh lebih stabil di OpenGL ES dibanding Vulkan) dan menyalin folder `runtime/assets/` dari `assets/indexes/1.12.json` milikmu sendiri.
