use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::launcher::OptionsFile::OptionsFile;
use crate::net::minecraft::client::settings::GameSettings::GameSettings;

/// Default stress-test duration requested by the user (5 minutes).
pub const DIAGNOSIS_DURATION_SECS: u64 = 300;
/// Cap stored frame samples so 2 GB RAM devices (Infinix Hot 9 Play 32/2GB)
/// never suffer unbounded allocation during the 5-minute test.
pub const MAX_FRAME_SAMPLES: usize = 50_000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DiagnosisProfile {
    /// Tuned for Infinix Hot 9 Play (Helio A22/A25, PowerVR GE8300/GE8320, 2-3GB RAM).
    UltraLight,
    /// Tuned for mid-tier devices sustaining 30-54 FPS.
    Balanced,
    /// Tuned for capable GPUs sustaining 55+ FPS.
    High,
}

impl DiagnosisProfile {
    pub const fn label(self) -> &'static str {
        match self {
            Self::UltraLight => "ULTRA LIGHT (Infinix Hot 9 Play)",
            Self::Balanced => "BALANCED",
            Self::High => "HIGH",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::UltraLight => "ULTRA LIGHT",
            Self::Balanced => "BALANCED",
            Self::High => "HIGH",
        }
    }

    pub fn recommend(avg_fps: f32, p95_ms: f32) -> Self {
        if avg_fps < 30.0 || p95_ms > 42.0 {
            Self::UltraLight
        } else if avg_fps < 55.0 || p95_ms > 22.0 {
            Self::Balanced
        } else {
            Self::High
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SettingsSnapshot {
    pub renderDistanceChunks: i32,
    pub fancyGraphics: bool,
    pub ambientOcclusion: i32,
    pub clouds: i32,
    pub particleSetting: i32,
    pub entityShadows: bool,
    pub mipmapLevels: i32,
    pub enableVsync: bool,
    pub limitFramerate: i32,
    pub ofFogType: i32,
    pub ofSmoothFps: bool,
    pub ofLazyChunkLoading: bool,
    pub ofAoLevel: f32,
    pub touchscreen: bool,
}

impl SettingsSnapshot {
    pub fn capture(settings: &GameSettings) -> Self {
        Self {
            renderDistanceChunks: settings.renderDistanceChunks,
            fancyGraphics: settings.fancyGraphics,
            ambientOcclusion: settings.ambientOcclusion,
            clouds: settings.clouds,
            particleSetting: settings.particleSetting,
            entityShadows: settings.entityShadows,
            mipmapLevels: settings.mipmapLevels,
            enableVsync: settings.enableVsync,
            limitFramerate: settings.limitFramerate,
            ofFogType: settings.ofFogType,
            ofSmoothFps: settings.ofSmoothFps,
            ofLazyChunkLoading: settings.ofLazyChunkLoading,
            ofAoLevel: settings.ofAoLevel,
            touchscreen: settings.touchscreen,
        }
    }

    pub fn restore(&self, settings: &mut GameSettings) {
        settings.renderDistanceChunks = self.renderDistanceChunks;
        settings.fancyGraphics = self.fancyGraphics;
        settings.ambientOcclusion = self.ambientOcclusion;
        settings.clouds = self.clouds;
        settings.particleSetting = self.particleSetting;
        settings.entityShadows = self.entityShadows;
        settings.mipmapLevels = self.mipmapLevels;
        settings.enableVsync = self.enableVsync;
        settings.limitFramerate = self.limitFramerate;
        settings.ofFogType = self.ofFogType;
        settings.ofSmoothFps = self.ofSmoothFps;
        settings.ofLazyChunkLoading = self.ofLazyChunkLoading;
        settings.ofAoLevel = self.ofAoLevel;
        settings.touchscreen = self.touchscreen;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiagnosisReport {
    pub target_device: String,
    pub profile: DiagnosisProfile,
    pub avg_fps: f32,
    pub min_fps: f32,
    pub p95_ms: f32,
    pub sample_count: usize,
    pub elapsed_secs: f32,
    pub completed_full_window: bool,
}

/// Manages the 5-minute performance stress test and applies the measured
/// optimization preset back into `GameSettings`, `options.txt`, and
/// `config/mcdiagnosis_profile.json`.
#[derive(Debug, Clone)]
pub struct DiagnosisManager {
    active: bool,
    started_at: Option<Instant>,
    last_frame_at: Option<Instant>,
    elapsed_accum_secs: f32,
    frame_times_ms: Vec<f32>,
    snapshot: Option<SettingsSnapshot>,
    last_report: Option<DiagnosisReport>,
    status_message: String,
}

impl Default for DiagnosisManager {
    fn default() -> Self {
        Self {
            active: false,
            started_at: None,
            last_frame_at: None,
            elapsed_accum_secs: 0.0,
            frame_times_ms: Vec::new(),
            snapshot: None,
            last_report: None,
            status_message: "Siap untuk tes performa 5 menit".to_owned(),
        }
    }
}

impl DiagnosisManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn sample_count(&self) -> usize {
        self.frame_times_ms.len()
    }

    pub fn elapsed_secs(&self) -> f32 {
        if self.active {
            if let Some(started) = self.started_at {
                return started.elapsed().as_secs_f32();
            }
        }
        self.elapsed_accum_secs
    }

    pub fn remaining_secs(&self) -> u64 {
        let elapsed = self.elapsed_secs().max(0.0) as u64;
        DIAGNOSIS_DURATION_SECS.saturating_sub(elapsed)
    }

    pub fn progress_fraction(&self) -> f32 {
        (self.elapsed_secs() / DIAGNOSIS_DURATION_SECS as f32).clamp(0.0, 1.0)
    }

    pub fn is_ready_to_apply(&self) -> bool {
        !self.frame_times_ms.is_empty()
    }

    pub fn has_completed_5min(&self) -> bool {
        self.elapsed_secs() >= DIAGNOSIS_DURATION_SECS as f32
    }

    pub fn last_report(&self) -> Option<&DiagnosisReport> {
        self.last_report.as_ref()
    }

    pub fn status_message(&self) -> &str {
        &self.status_message
    }

    /// Starts the intentional heavy stress-test baseline so the client can
    /// measure real frame times under load for 5 minutes.
    pub fn start_test(&mut self, settings: &mut GameSettings) {
        self.snapshot = Some(SettingsSnapshot::capture(settings));
        self.frame_times_ms.clear();
        self.frame_times_ms.reserve(8_192.min(MAX_FRAME_SAMPLES));
        self.elapsed_accum_secs = 0.0;
        let now = Instant::now();
        self.started_at = Some(now);
        self.last_frame_at = Some(now);
        self.active = true;

        // Intentional heavy baseline during the 5-minute diagnosis window.
        settings.renderDistanceChunks = if cfg!(target_os = "android") { 12 } else { 16 };
        settings.fancyGraphics = true;
        settings.ambientOcclusion = 2;
        settings.clouds = 2;
        settings.particleSetting = 0; // All
        settings.entityShadows = true;
        settings.mipmapLevels = 4;
        settings.enableVsync = false;
        settings.limitFramerate = 260;
        settings.ofFogType = 2;
        settings.ofSmoothFps = false;
        settings.ofLazyChunkLoading = false;
        settings.ofAoLevel = 1.0;

        self.status_message = "Tes aktif: main biasa ~5 menit (grafis sengaja berat)".to_owned();
    }

    /// Cancels an active test and restores the pre-test `GameSettings` snapshot.
    pub fn cancel_and_restore(&mut self, settings: &mut GameSettings) {
        if let Some(snapshot) = self.snapshot.take() {
            snapshot.restore(settings);
        }
        self.active = false;
        self.started_at = None;
        self.last_frame_at = None;
        self.elapsed_accum_secs = 0.0;
        self.frame_times_ms.clear();
        self.status_message = "Tes dibatalkan, pengaturan awal dipulihkan".to_owned();
    }

    /// Records the frame delta using monotonic `Instant::now()`.
    pub fn record_frame(&mut self) {
        if !self.active {
            return;
        }
        let now = Instant::now();
        if let Some(last) = self.last_frame_at {
            let dt_ms = now.duration_since(last).as_secs_f32() * 1000.0;
            self.record_frame_ms(dt_ms);
        }
        self.last_frame_at = Some(now);
        if let Some(started) = self.started_at {
            self.elapsed_accum_secs = started.elapsed().as_secs_f32();
            if started.elapsed() >= Duration::from_secs(DIAGNOSIS_DURATION_SECS) {
                self.status_message =
                    "Tes 5 menit selesai! Tekan 'Gunakan Hasil Tes Performa'.".to_owned();
            }
        }
    }

    /// Records a single frame duration sample in milliseconds (clamped to reject pauses).
    pub fn record_frame_ms(&mut self, dt_ms: f32) {
        if !dt_ms.is_finite() || dt_ms <= 0.1 || dt_ms > 2_000.0 {
            return;
        }
        if self.frame_times_ms.len() < MAX_FRAME_SAMPLES {
            self.frame_times_ms.push(dt_ms);
        }
    }

    pub fn current_stats(&self) -> (f32, f32, f32) {
        if self.frame_times_ms.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let sum: f32 = self.frame_times_ms.iter().copied().sum();
        let avg_ms = sum / self.frame_times_ms.len() as f32;
        let avg_fps = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };

        let mut sorted = self.frame_times_ms.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p95_idx = ((sorted.len() as f32 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        let p95_ms = sorted[p95_idx];
        let max_ms = *sorted.last().unwrap_or(&avg_ms);
        let min_fps = if max_ms > 0.0 { 1000.0 / max_ms } else { 0.0 };
        (avg_fps, min_fps, p95_ms)
    }

    /// Applies the optimized preset derived from collected samples and persists
    /// `options.txt` + `config/mcdiagnosis_profile.json` if `game_dir` is provided.
    pub fn apply_results(
        &mut self,
        settings: &mut GameSettings,
        game_dir: Option<&Path>,
    ) -> Option<DiagnosisReport> {
        if self.frame_times_ms.is_empty() {
            self.status_message = "Belum ada sampel. Mulai tes dulu.".to_owned();
            return None;
        }

        let (avg_fps, min_fps, p95_ms) = self.current_stats();
        let profile = DiagnosisProfile::recommend(avg_fps, p95_ms);
        apply_profile_to_settings(profile, settings);

        let report = DiagnosisReport {
            target_device: if cfg!(target_os = "android") {
                "Infinix Hot 9 Play (Android ARM64)".to_owned()
            } else {
                "Desktop / Portable Profile".to_owned()
            },
            profile,
            avg_fps,
            min_fps,
            p95_ms,
            sample_count: self.frame_times_ms.len(),
            elapsed_secs: self.elapsed_secs(),
            completed_full_window: self.has_completed_5min(),
        };

        if let Some(dir) = game_dir {
            let _ = persist_diagnosis(dir, settings, &report);
        }

        self.active = false;
        self.started_at = None;
        self.last_frame_at = None;
        self.snapshot = None;
        self.status_message = format!(
            "Profil {} aktif (rata2 {:.1} FPS, p95 {:.1} ms)",
            profile.short_label(),
            avg_fps,
            p95_ms
        );
        self.last_report = Some(report.clone());
        Some(report)
    }

    pub fn formatted_remaining(&self) -> String {
        let secs = self.remaining_secs();
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

pub fn apply_profile_to_settings(profile: DiagnosisProfile, settings: &mut GameSettings) {
    match profile {
        DiagnosisProfile::UltraLight => {
            // Tuned for Infinix Hot 9 Play (MT6761/MT6762D, PowerVR GE8300/GE8320, 2-4GB RAM).
            settings.renderDistanceChunks = 4;
            settings.fancyGraphics = false;
            settings.ambientOcclusion = 0;
            settings.clouds = 0;
            settings.particleSetting = 2; // Minimal
            settings.entityShadows = false;
            settings.mipmapLevels = 0;
            settings.enableVsync = false;
            settings.limitFramerate = 40;
            settings.ofFogType = 0;
            settings.ofSmoothFps = true;
            settings.ofLazyChunkLoading = true;
            settings.ofAoLevel = 0.0;
            if cfg!(target_os = "android") {
                settings.touchscreen = true;
            }
        }
        DiagnosisProfile::Balanced => {
            settings.renderDistanceChunks = 6;
            settings.fancyGraphics = false;
            settings.ambientOcclusion = 1;
            settings.clouds = 1;
            settings.particleSetting = 1; // Decreased
            settings.entityShadows = false;
            settings.mipmapLevels = 2;
            settings.enableVsync = false;
            settings.limitFramerate = 60;
            settings.ofFogType = 1;
            settings.ofSmoothFps = true;
            settings.ofLazyChunkLoading = true;
            settings.ofAoLevel = 0.5;
        }
        DiagnosisProfile::High => {
            settings.renderDistanceChunks = 10;
            settings.fancyGraphics = true;
            settings.ambientOcclusion = 2;
            settings.clouds = 2;
            settings.particleSetting = 0; // All
            settings.entityShadows = true;
            settings.mipmapLevels = 4;
            settings.enableVsync = false;
            settings.limitFramerate = 120;
            settings.ofFogType = 2;
            settings.ofSmoothFps = false;
            settings.ofLazyChunkLoading = false;
            settings.ofAoLevel = 1.0;
        }
    }
}

fn persist_diagnosis(
    game_dir: &Path,
    settings: &GameSettings,
    report: &DiagnosisReport,
) -> std::io::Result<()> {
    let options_path = game_dir.join("options.txt");
    let mut opts = OptionsFile::load(&options_path).unwrap_or_default();
    opts.set("renderDistance", settings.renderDistanceChunks.to_string());
    opts.set("fancyGraphics", settings.fancyGraphics.to_string());
    opts.set("ao", settings.ambientOcclusion.to_string());
    opts.set("clouds", settings.clouds.to_string());
    opts.set("particles", settings.particleSetting.to_string());
    opts.set("entityShadows", settings.entityShadows.to_string());
    opts.set("mipmapLevels", settings.mipmapLevels.to_string());
    opts.set("enableVsync", settings.enableVsync.to_string());
    opts.set("maxFps", settings.limitFramerate.to_string());
    opts.set("touchscreen", settings.touchscreen.to_string());
    fs::write(&options_path, opts.render())?;

    let cfg_dir = game_dir.join("config");
    fs::create_dir_all(&cfg_dir)?;
    let profile_path = cfg_dir.join("mcdiagnosis_profile.json");
    if let Ok(json) = serde_json::to_string_pretty(report) {
        fs::write(profile_path, json)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_test_restores_original_snapshot_on_cancel() {
        let mut settings = GameSettings::default();
        settings.renderDistanceChunks = 6;
        settings.fancyGraphics = false;
        let mut mgr = DiagnosisManager::new();
        mgr.start_test(&mut settings);
        assert!(mgr.is_active());
        assert!(settings.fancyGraphics);
        assert!(settings.renderDistanceChunks >= 12);
        mgr.cancel_and_restore(&mut settings);
        assert!(!mgr.is_active());
        assert_eq!(settings.renderDistanceChunks, 6);
        assert!(!settings.fancyGraphics);
    }

    #[test]
    fn slow_frames_select_infinix_ultra_light_profile() {
        let mut settings = GameSettings::default();
        let mut mgr = DiagnosisManager::new();
        mgr.start_test(&mut settings);
        for _ in 0..120 {
            mgr.record_frame_ms(55.0); // ~18 FPS typical heavy test on Helio A22/A25
        }
        let report = mgr.apply_results(&mut settings, None).expect("report");
        assert_eq!(report.profile, DiagnosisProfile::UltraLight);
        assert_eq!(settings.renderDistanceChunks, 4);
        assert!(!settings.fancyGraphics);
        assert_eq!(settings.particleSetting, 2);
        assert_eq!(settings.limitFramerate, 40);
        assert!(settings.ofLazyChunkLoading);
    }

    #[test]
    fn fast_frames_select_high_profile() {
        let mut settings = GameSettings::default();
        let mut mgr = DiagnosisManager::new();
        mgr.start_test(&mut settings);
        for _ in 0..120 {
            mgr.record_frame_ms(12.0); // ~83 FPS
        }
        let report = mgr.apply_results(&mut settings, None).expect("report");
        assert_eq!(report.profile, DiagnosisProfile::High);
        assert_eq!(settings.renderDistanceChunks, 10);
        assert!(settings.fancyGraphics);
    }
}
