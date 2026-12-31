//! Second moteur de transcription : Parakeet (NVIDIA), exécuté par whisper.cpp.
//!
//! Il calcule bien plus vite que Whisper pour une précision comparable en
//! français, processeur seul compris. En contrepartie, il n'accepte ni amorce
//! ni langue imposée : le vocabulaire personnel n'agit qu'avec Whisper (les
//! `[corrections]`, elles, s'appliquent toujours).

use crate::engine::{EngineSettings, gpu_device, system_info, thread_count, warm_up_tone};
use crate::nombres;
use crate::pipeline::Transcriber;
use crate::text;
use anyhow::{Context, Result, anyhow, bail};
use std::ffi::{CStr, CString, c_char, c_void};
use std::time::Instant;
use whisper_rs::whisper_rs_sys as sys;

pub struct Parakeet {
    ctx: *mut sys::parakeet_context,
    threads: i32,
    backend: String,
}

// SAFETY: le contexte appartient à un seul `Parakeet`, utilisé par un fil à la fois (`&mut self`).
unsafe impl Send for Parakeet {}

impl Drop for Parakeet {
    fn drop(&mut self) {
        // SAFETY: `ctx` vient de parakeet_init_from_file_with_params et n'est libéré qu'ici.
        unsafe { sys::parakeet_free(self.ctx) }
    }
}

impl Parakeet {
    pub fn load(settings: &EngineSettings) -> Result<Parakeet> {
        let path = settings.model_path.to_str().context("chemin de modèle invalide")?;
        let path = CString::new(path).context("chemin de modèle invalide")?;
        // SAFETY: fonction de rappel statique, sans données associées.
        unsafe { sys::parakeet_log_set(Some(log_line), std::ptr::null_mut()) };

        let gpu = if settings.use_gpu { gpu_device() } else { None };
        let mut last_err = anyhow!("échec du chargement");
        for name in gpu.map(Some).into_iter().chain([None]) {
            let t0 = Instant::now();
            // SAFETY: paramètres par défaut fournis par la bibliothèque ; chemin terminé par zéro.
            let ctx = unsafe {
                let mut params = sys::parakeet_context_default_params();
                params.use_gpu = name.is_some();
                sys::parakeet_init_from_file_with_params(path.as_ptr(), params)
            };
            let backend = name.map_or("processeur".into(), |n| format!("carte graphique {n}"));
            if ctx.is_null() {
                last_err = anyhow!("modèle illisible ou mémoire insuffisante ({backend})");
                log::warn!("{last_err}");
                continue;
            }
            let mut engine = Parakeet { ctx, threads: thread_count(settings.threads), backend };
            match engine.transcribe(&warm_up_tone(), "") {
                Ok(_) => {
                    log::info!("moteur : {}", system_info());
                    log::info!(
                        "modèle {} chargé sur {} en {:.1} s",
                        settings.model_path.display(),
                        engine.backend,
                        t0.elapsed().as_secs_f32()
                    );
                    return Ok(engine);
                }
                Err(e) => {
                    log::warn!("échec du premier passage sur {} : {e:#}", engine.backend);
                    last_err = e;
                }
            }
        }
        Err(last_err).with_context(|| format!("chargement du modèle {}", settings.model_path.display()))
    }
}

impl Transcriber for Parakeet {
    fn transcribe(&mut self, audio: &[f32], _prompt: &str) -> Result<String> {
        if audio.is_empty() {
            return Ok(String::new());
        }
        // SAFETY: `ctx` est valide ; `audio` vit pendant tout l'appel ; les textes
        // renvoyés sont copiés avant l'appel suivant.
        let raw = unsafe {
            let mut params =
                sys::parakeet_full_default_params(sys::parakeet_sampling_strategy_PARAKEET_SAMPLING_GREEDY);
            params.n_threads = self.threads;
            let code = sys::parakeet_full(self.ctx, params, audio.as_ptr(), i32::try_from(audio.len())?);
            if code != 0 {
                bail!("échec de la transcription (code {code})");
            }
            (0..sys::parakeet_full_n_segments(self.ctx))
                .map(|i| sys::parakeet_full_get_segment_text(self.ctx, i))
                .filter(|p| !p.is_null())
                .map(|p| CStr::from_ptr(p).to_string_lossy().into_owned())
                .collect::<String>()
        };
        if text::is_parakeet_noise(&raw) {
            log::debug!("morceau écarté (bruit) : {}", raw.trim());
            return Ok(String::new());
        }
        Ok(nombres::to_digits(&text::clean_chunk(&raw)))
    }

    fn describe(&self) -> String {
        self.backend.clone()
    }
}

/// Messages de la bibliothèque, vers le journal de Plume.
unsafe extern "C" fn log_line(level: sys::ggml_log_level, message: *const c_char, _: *mut c_void) {
    if message.is_null() {
        return;
    }
    // SAFETY: chaîne terminée par zéro, valide pendant l'appel.
    let message = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    match level {
        sys::ggml_log_level_GGML_LOG_LEVEL_ERROR => log::error!("{}", message.trim_end()),
        sys::ggml_log_level_GGML_LOG_LEVEL_WARN => log::warn!("{}", message.trim_end()),
        _ => log::trace!("{}", message.trim_end()),
    }
}
