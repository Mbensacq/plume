//! Modèles de transcription : où les trouver, comment les télécharger.
//!
//! Les fichiers viennent des dépôts officiels de whisper.cpp sur Hugging Face.
//! Le téléchargement se fait dans un fichier `.part`, renommé seulement une fois
//! complet : un téléchargement interrompu ne laisse jamais de modèle abîmé.

use anyhow::{Context, Result, bail};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const WHISPER: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
const PARAKEET: &str = "https://huggingface.co/ggml-org/parakeet-GGUF/resolve/main";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelInfo {
    pub name: &'static str,
    pub file: &'static str,
    /// Dossier de téléchargement.
    pub base_url: &'static str,
    pub size_bytes: u64,
    /// Quand le choisir (affiché dans le menu).
    pub about: &'static str,
}

/// Modèles connus (tailles vérifiées sur Hugging Face).
pub const CATALOG: &[ModelInfo] = &[
    ModelInfo {
        name: "parakeet",
        file: "ggml-parakeet-tdt-0.6b-v3-q8_0.bin",
        base_url: PARAKEET,
        size_bytes: 668_757_119,
        about: "le plus rapide, conseillé",
    },
    ModelInfo {
        name: "large-v3-turbo",
        file: "ggml-large-v3-turbo-q8_0.bin",
        base_url: WHISPER,
        size_bytes: 874_188_075,
        about: "accepte le vocabulaire ; carte graphique conseillée",
    },
    ModelInfo {
        name: "large-v3",
        file: "ggml-large-v3.bin",
        base_url: WHISPER,
        size_bytes: 3_095_033_483,
        about: "lent ; carte graphique indispensable",
    },
    ModelInfo {
        name: "medium",
        file: "ggml-medium-q8_0.bin",
        base_url: WHISPER,
        size_bytes: 823_369_779,
        about: "lent sur processeur",
    },
    ModelInfo {
        name: "small",
        file: "ggml-small-q8_0.bin",
        base_url: WHISPER,
        size_bytes: 264_464_607,
        about: "léger, moins précis",
    },
    ModelInfo {
        name: "base",
        file: "ggml-base.bin",
        base_url: WHISPER,
        size_bytes: 147_951_465,
        about: "très léger, approximatif",
    },
    ModelInfo {
        name: "tiny",
        file: "ggml-tiny.bin",
        base_url: WHISPER,
        size_bytes: 77_691_713,
        about: "pour les essais",
    },
];

pub fn find(name: &str) -> Option<&'static ModelInfo> {
    let n = name.trim().to_lowercase();
    CATALOG.iter().find(|m| m.name == n || m.file == n)
}

/// Vrai pour un modèle Parakeet, désigné par son nom ou par son fichier (dont le
/// nom doit contenir « parakeet »). Les autres sont des modèles Whisper.
pub fn is_parakeet(model: &str) -> bool {
    model.rsplit(['/', '\\']).next().is_some_and(|file| file.to_lowercase().contains("parakeet"))
}

/// Où se trouve (ou se trouvera) le modèle demandé dans la config : un nom du
/// catalogue, ou un chemin vers un fichier `.bin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSource {
    Catalog(&'static ModelInfo, PathBuf),
    File(PathBuf),
}

impl ModelSource {
    pub fn resolve(setting: &str, models_dir: &Path) -> Result<ModelSource> {
        if let Some(info) = find(setting) {
            return Ok(ModelSource::Catalog(info, models_dir.join(info.file)));
        }
        let path = PathBuf::from(setting.trim());
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bin")) {
            return Ok(ModelSource::File(path));
        }
        let names: Vec<&str> = CATALOG.iter().map(|m| m.name).collect();
        bail!("modèle inconnu « {setting} » ; choix possibles : {} ou un chemin vers un fichier .bin", names.join(", "))
    }

    pub fn path(&self) -> &Path {
        match self {
            ModelSource::Catalog(_, p) | ModelSource::File(p) => p,
        }
    }

    pub fn is_present(&self) -> bool {
        match self {
            ModelSource::Catalog(info, p) => fs::metadata(p).map(|m| m.len() == info.size_bytes).unwrap_or(false),
            ModelSource::File(p) => p.is_file(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            ModelSource::Catalog(info, _) => info.name.to_string(),
            ModelSource::File(p) => p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }
}

/// Client HTTP : certificats du système (Windows) pour suivre les règles de
/// sécurité de la machine, délais raisonnables.
pub fn http_agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .timeout_connect(Some(Duration::from_secs(20)))
        // Pas de limite sur le corps : un modèle de 3 Go peut prendre longtemps.
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent(concat!("plume/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Télécharge `info` dans `dest`. `progress(reçus, total)` est appelé
/// régulièrement (à peu près tous les pourcents).
pub fn download(info: &ModelInfo, dest: &Path, mut progress: impl FnMut(u64, u64)) -> Result<()> {
    let url = format!("{}/{}", info.base_url, info.file);
    download_url(&url, dest, Some(info.size_bytes), &mut progress)
}

pub fn download_url(url: &str, dest: &Path, expected: Option<u64>, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).with_context(|| format!("création de {}", dir.display()))?;
    }
    let part = dest.with_extension("part");
    let result = fetch(url, &part, expected, progress)
        .and_then(|()| fs::rename(&part, dest).with_context(|| format!("renommage vers {}", dest.display())));
    if result.is_err() {
        // Un téléchargement raté ne laisse pas des gigaoctets inutilisables sur le disque.
        let _ = fs::remove_file(&part);
    }
    result
}

/// Télécharge `url` dans `part` et vérifie que le fichier est complet.
fn fetch(url: &str, part: &Path, expected: Option<u64>, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    let agent = http_agent();
    let mut resp = agent.get(url).call().with_context(|| format!("connexion à {url}"))?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .or(expected)
        .unwrap_or(0);
    if let (Some(exp), true) = (expected, total > 0)
        && exp != total
    {
        bail!("taille inattendue pour {url} : {total} octets au lieu de {exp}");
    }
    let mut reader = resp.body_mut().with_config().limit(u64::MAX).reader();
    let mut file = File::create(part).with_context(|| format!("création de {}", part.display()))?;
    let mut buf = vec![0u8; 1 << 20];
    let mut received: u64 = 0;
    let mut last_report = 0u64;
    loop {
        let n = reader.read(&mut buf).context("téléchargement interrompu")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).context("écriture sur le disque (plus de place ?)")?;
        received += n as u64;
        if total == 0 || received - last_report >= total / 100 {
            progress(received, total);
            last_report = received;
        }
    }
    file.sync_all().ok();
    drop(file);
    if total > 0 && received != total {
        bail!("téléchargement incomplet : {received} octets sur {total}");
    }
    progress(received, total.max(received));
    Ok(())
}

/// Petit serveur HTTP local pour les tests de téléchargement.
#[cfg(test)]
pub(crate) mod test_server {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Sert une seule requête : annonce `declared` octets, envoie `body`, puis
    /// ferme la connexion. Renvoie l'adresse à interroger.
    pub fn serve_once(body: Vec<u8>, declared: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port local");
        let url = format!("http://{}/fichier.bin", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else { return };
            // Lit la requête jusqu'à la ligne vide.
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                request.push(byte[0]);
            }
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {declared}\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        });
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn downloads_to_destination_and_reports_progress() {
        let dir = temp_dir("plume-test-download-ok");
        let dest = dir.join("sous-dossier").join("modele.bin");
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let url = test_server::serve_once(body.clone(), body.len());
        let mut reports = Vec::new();
        download_url(&url, &dest, Some(body.len() as u64), &mut |done, total| reports.push((done, total))).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body);
        assert!(!dest.with_extension("part").exists(), "le fichier temporaire est renommé");
        assert_eq!(reports.last(), Some(&(body.len() as u64, body.len() as u64)));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn interrupted_download_leaves_no_model() {
        let dir = temp_dir("plume-test-download-cut");
        let dest = dir.join("modele.bin");
        // Le serveur annonce 1 000 octets et coupe après 400.
        let url = test_server::serve_once(vec![7u8; 400], 1_000);
        let e = download_url(&url, &dest, Some(1_000), &mut |_, _| {}).unwrap_err();
        assert!(!dest.exists(), "aucun fichier abîmé ne doit rester : {e:#}");
        assert!(!dest.with_extension("part").exists(), "ni de fichier temporaire");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unexpected_size_is_refused_before_writing() {
        let dir = temp_dir("plume-test-download-size");
        let dest = dir.join("modele.bin");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&dest, b"ancien").unwrap();
        let url = test_server::serve_once(vec![1u8; 50], 50);
        let e = download_url(&url, &dest, Some(60), &mut |_, _| {}).unwrap_err();
        assert!(format!("{e:#}").contains("taille inattendue"), "{e:#}");
        assert_eq!(fs::read(&dest).unwrap(), b"ancien", "le fichier en place n'est pas touché");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn resolves_catalog_names_and_paths() {
        let dir = Path::new("/tmp/modeles");
        let s = ModelSource::resolve("Large-V3-Turbo", dir).unwrap();
        assert_eq!(s.path(), dir.join("ggml-large-v3-turbo-q8_0.bin"));
        assert_eq!(s.label(), "large-v3-turbo");
        let s = ModelSource::resolve("D:\\modeles\\perso.bin", dir).unwrap();
        assert!(matches!(s, ModelSource::File(_)));
        let e = ModelSource::resolve("gigantesque", dir).unwrap_err().to_string();
        assert!(e.contains("large-v3-turbo"), "{e}");
    }

    #[test]
    fn parakeet_models_are_recognised_by_name() {
        assert!(is_parakeet("Parakeet"));
        assert!(is_parakeet("D:\\modeles\\ggml-parakeet-tdt-0.6b-v3-q8_0.bin"));
        assert!(!is_parakeet("large-v3-turbo"));
        assert!(!is_parakeet("/parakeet/ggml-small-q8_0.bin"));
    }

    #[test]
    fn partial_files_are_not_present() {
        let dir = std::env::temp_dir().join("plume-test-models");
        fs::create_dir_all(&dir).unwrap();
        let s = ModelSource::resolve("tiny", &dir).unwrap();
        fs::write(s.path(), b"abime").unwrap();
        assert!(!s.is_present(), "un fichier de mauvaise taille n'est pas un modèle");
        let _ = fs::remove_dir_all(dir);
    }
}
