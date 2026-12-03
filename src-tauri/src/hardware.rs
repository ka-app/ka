//! Détection de la machine et choix du profil de modèles au premier lancement.
//! Tout reste local : rien de ce qui est mesuré ici ne quitte l'ordinateur.
use crate::engine::catalog;
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Gpu {
    /// Nom du périphérique côté llama.cpp, par exemple `Vulkan0`, `CUDA0` ou `MTL0`.
    pub device: String,
    pub name: String,
    pub total_mib: u64,
    pub free_mib: u64,
    pub integrated: bool,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub os: &'static str,
    pub arch: &'static str,
    pub ram_mib: u64,
    pub threads: usize,
    pub gpus: Vec<Gpu>,
    /// Dossiers de moteurs llama.cpp présents dans les ressources.
    pub runtimes: Vec<&'static str>,
}

/// Modèles toujours utiles : recherche, entités, classement, vérification, dictée.
const BASE_PACKS: [&str; 5] = ["search", "entities", "rank", "verify", "parakeet"];

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub tier: &'static str,
    pub writer: Option<&'static str>,
    pub backend: &'static str,
    pub packs: Vec<&'static str>,
    pub reasons: Vec<String>,
}

static MACHINE: OnceLock<Machine> = OnceLock::new();
static DEFAULT_WRITER: OnceLock<String> = OnceLock::new();

pub fn ram_mib() -> u64 {
    total_ram().unwrap_or(0) / (1024 * 1024)
}

#[cfg(windows)]
fn total_ram() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys)
}
#[cfg(target_os = "macos")]
fn total_ram() -> Option<u64> {
    let out = Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse().ok()
}
#[cfg(all(not(windows), not(target_os = "macos")))]
fn total_ram() -> Option<u64> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

/// Les puces graphiques intégrées partagent la mémoire vive et sont souvent plus lentes que le processeur pour un 2B.
fn integrated(name: &str) -> bool {
    let n = name.to_lowercase();
    ["intel(r) uhd", "intel(r) hd", "intel(r) iris", "uhd graphics", "iris(r) xe", "radeon(tm) graphics", "radeon graphics", "llvmpipe", "microsoft basic"]
        .iter()
        .any(|k| n.contains(k))
}

/// Lit la sortie de `llama-server --list-devices` :
/// `  Vulkan0: NVIDIA GeForce RTX 4060 Ti (16380 MiB, 15200 MiB free)`.
pub fn parse_devices(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|line| {
            let (device, rest) = line.trim().split_once(": ")?;
            if device.contains(' ') || !device.chars().last()?.is_ascii_digit() {
                return None;
            }
            let open = rest.rfind(" (")?;
            let name = rest[..open].trim().to_string();
            let numbers: Vec<u64> = rest[open + 2..]
                .split(|c: char| !c.is_ascii_digit())
                .filter(|s| !s.is_empty())
                .filter_map(|s| s.parse().ok())
                .collect();
            let (total_mib, free_mib) = (*numbers.first()?, *numbers.get(1).unwrap_or(numbers.first()?));
            Some(Gpu { integrated: integrated(&name), device: device.to_string(), name, total_mib, free_mib })
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn hidden(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x08000000);
}
#[cfg(not(target_os = "windows"))]
fn hidden(_: &mut Command) {}

fn server_exe(dir: &Path) -> PathBuf {
    dir.join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" })
}

/// Interroge un moteur llama.cpp sur les cartes qu'il voit, avec une limite de temps : un pilote défectueux ne bloque pas l'app.
fn list_devices(dir: &Path) -> Vec<Gpu> {
    let exe = server_exe(dir);
    if !exe.is_file() {
        return vec![];
    }
    let mut cmd = Command::new(exe);
    hidden(&mut cmd);
    let Ok(mut child) = cmd
        .current_dir(dir)
        .arg("--list-devices")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return vec![];
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(15) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return vec![];
            }
        }
    }
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut text);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut text);
    }
    parse_devices(&text)
}

pub fn runtime_dirs() -> [(&'static str, &'static str); 3] {
    // (dossier, moteur) dans l'ordre de préférence.
    [("llama-gpu", "cuda"), ("llama-vulkan", "vulkan"), ("llama", if cfg!(target_os = "macos") { "metal" } else { "cpu" })]
}

pub fn detect(resources: &Path) -> Machine {
    let mut gpus = Vec::new();
    let mut runtimes = Vec::new();
    for (dir, backend) in runtime_dirs() {
        let path = resources.join(dir);
        if !server_exe(&path).is_file() {
            continue;
        }
        runtimes.push(backend);
        if backend == "cpu" {
            continue;
        }
        for gpu in list_devices(&path) {
            if !gpus.iter().any(|g: &Gpu| g.name == gpu.name) {
                gpus.push(gpu);
            }
        }
    }
    Machine {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        ram_mib: ram_mib(),
        threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        gpus,
        runtimes,
    }
}

pub fn machine(resources: &Path) -> &'static Machine {
    MACHINE.get_or_init(|| detect(resources))
}

fn pack_mib(key: &str) -> u64 {
    catalog()[key]["files"]
        .as_array()
        .map(|f| f.iter().filter_map(|x| x["size"].as_u64()).sum::<u64>())
        .unwrap_or(0)
        / (1024 * 1024)
}

/// Mémoire qu'il faut sur la carte pour y charger un modèle de rédaction, contexte de 8 192 jetons compris.
pub fn vram_needed_mib(writer: &str) -> u64 {
    pack_mib(writer) * 13 / 10 + 600
}

/// Règles du profil. Les seuils visent la mémoire vive totale annoncée par le système
/// (une machine de 8 Go en annonce environ 7,7).
pub fn recommend(m: &Machine) -> Profile {
    let mut reasons = vec![format!("{:.0} Go de mémoire vive", m.ram_mib as f64 / 1024.0)];
    let apple = m.os == "macos" && m.arch == "aarch64";
    let discrete = m
        .gpus
        .iter()
        .filter(|g| !g.integrated || apple)
        .max_by_key(|g| g.total_mib);
    if let Some(g) = discrete {
        reasons.push(format!("{} ({:.1} Go)", g.name, g.total_mib as f64 / 1024.0));
    }
    let (tier, writer) = match m.ram_mib {
        0..6000 => ("minimal", None),
        6000..12000 => ("leger", Some("writer")),
        12000..20000 => ("standard", Some("gemma")),
        _ => {
            let fast = apple || discrete.is_some_and(|g| g.total_mib >= 6000);
            if fast { ("confort", Some("writer_large")) } else { ("standard", Some("gemma")) }
        }
    };
    if writer.is_none() {
        reasons.push("réponses par extraits sourcés, sans rédaction".into());
    }
    let backend = match writer {
        None => "cpu",
        Some(w) => {
            let need = vram_needed_mib(w);
            if apple && m.runtimes.contains(&"metal") {
                "metal"
            } else if m.runtimes.contains(&"cuda") && m.gpus.iter().any(|g| g.device.starts_with("CUDA") && g.total_mib >= need) {
                "cuda"
            } else if m.runtimes.contains(&"vulkan")
                && m.gpus.iter().any(|g| g.device.starts_with("Vulkan") && !g.integrated && g.total_mib >= need)
            {
                "vulkan"
            } else {
                "cpu"
            }
        }
    };
    let mut packs: Vec<&'static str> = BASE_PACKS.to_vec();
    if writer.is_none() {
        // Sans rédaction, la vérification des phrases ne sert pas.
        packs.retain(|k| *k != "verify");
    }
    packs.extend(writer);
    Profile { tier, writer, backend, packs, reasons }
}

fn chosen_file(base: &Path) -> PathBuf {
    base.join("profil.json")
}

/// Profil enregistré par l'utilisateur au premier lancement, sinon la recommandation.
pub fn current(base: &Path, resources: &Path) -> (Profile, bool) {
    let rec = recommend(machine(resources));
    let saved: Option<Value> = fs::read_to_string(chosen_file(base)).ok().and_then(|s| serde_json::from_str(&s).ok());
    if let Some(tier) = saved.as_ref().and_then(|v| v["tier"].as_str()) {
        let writer = match tier {
            "minimal" => None,
            "leger" => Some("writer"),
            "confort" => Some("writer_large"),
            _ => Some("gemma"),
        };
        if writer != rec.writer {
            let mut packs: Vec<&'static str> = BASE_PACKS.to_vec();
            if writer.is_none() {
                packs.retain(|k| *k != "verify");
            }
            packs.extend(writer);
            let tier = match writer { None => "minimal", Some("writer") => "leger", Some("writer_large") => "confort", _ => "standard" };
            return (Profile { tier, writer, packs, reasons: vec!["choix manuel".into()], ..rec }, true);
        }
        return (rec, true);
    }
    (rec, false)
}

pub fn save(base: &Path, tier: &str, updates: bool) -> crate::vault::Result<()> {
    if !["minimal", "leger", "standard", "confort"].contains(&tier) {
        return Err("Profil inconnu".into());
    }
    fs::write(chosen_file(base), json!({"tier":tier,"updates":updates}).to_string())?;
    Ok(())
}

/// Vérification des mises à jour au démarrage : désactivée tant que l'utilisateur ne l'a pas demandée.
pub fn updates_opt_in(base: &Path) -> bool {
    fs::read_to_string(chosen_file(base))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .is_some_and(|v| v["updates"] == true)
}

pub fn set_updates(base: &Path, on: bool) -> crate::vault::Result<()> {
    let mut v: Value = fs::read_to_string(chosen_file(base))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}));
    v["updates"] = json!(on);
    fs::write(chosen_file(base), v.to_string())?;
    Ok(())
}

/// Modèle de rédaction par défaut des coffres qui n'en ont pas choisi.
pub fn init_default_writer(base: &Path, resources: &Path) {
    let (p, _) = current(base, resources);
    let _ = DEFAULT_WRITER.set(p.writer.unwrap_or("gemma").to_string());
}
pub fn default_writer() -> String {
    DEFAULT_WRITER.get().cloned().unwrap_or_else(|| "gemma".into())
}

pub fn describe(base: &Path, resources: &Path, installed: impl Fn(&str) -> bool) -> Value {
    let m = machine(resources);
    let (p, saved) = current(base, resources);
    let rec = recommend(m);
    let missing: Vec<&str> = p.packs.iter().copied().filter(|k| !installed(k)).collect();
    let bytes: u64 = missing
        .iter()
        .map(|k| catalog()[*k]["files"].as_array().map(|f| f.iter().filter_map(|x| x["size"].as_u64()).sum::<u64>()).unwrap_or(0))
        .sum();
    json!({
        "os": m.os, "arch": m.arch, "ramMib": m.ram_mib, "threads": m.threads,
        "gpus": m.gpus.iter().map(|g| json!({"device":g.device,"name":g.name,"totalMib":g.total_mib,"freeMib":g.free_mib,"integrated":g.integrated})).collect::<Vec<_>>(),
        "runtimes": m.runtimes,
        "profile": {"tier":p.tier,"writer":p.writer,"backend":p.backend,"packs":p.packs,"reasons":p.reasons},
        "recommended": rec.tier,
        "saved": saved,
        "missing": missing,
        "missingBytes": bytes,
        "updates": updates_opt_in(base),
        "updateChannel": option_env!("COFFRE_UPDATE_URL").is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn machine(os: &'static str, arch: &'static str, ram_gib: u64, gpus: Vec<Gpu>, runtimes: Vec<&'static str>) -> Machine {
        Machine { os, arch, ram_mib: ram_gib * 1024 - 300, threads: 8, gpus, runtimes }
    }
    fn gpu(device: &str, name: &str, total: u64) -> Gpu {
        Gpu { device: device.into(), name: name.into(), total_mib: total, free_mib: total, integrated: integrated(name) }
    }

    #[test]
    fn parse_llama_devices() {
        let out = "ggml_vulkan: Found 2 Vulkan devices:\nAvailable devices:\n  Vulkan0: NVIDIA GeForce RTX 4060 Ti (16380 MiB, 15200 MiB free)\n  Vulkan1: Intel(R) UHD Graphics 770 (8000 MiB, 7900 MiB free)\n";
        let d = parse_devices(out);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].device, "Vulkan0");
        assert_eq!(d[0].name, "NVIDIA GeForce RTX 4060 Ti");
        assert_eq!((d[0].total_mib, d[0].free_mib), (16380, 15200));
        assert!(!d[0].integrated && d[1].integrated);
        assert!(parse_devices("Available devices:\nbuild: 12816 (abc)\n").is_empty());
    }

    #[test]
    fn profiles_follow_memory_and_gpu() {
        let p = recommend(&machine("windows", "x86_64", 4, vec![], vec!["cpu"]));
        assert_eq!((p.tier, p.writer, p.backend), ("minimal", None, "cpu"));
        assert!(!p.packs.contains(&"verify"));

        let p = recommend(&machine("windows", "x86_64", 8, vec![gpu("Vulkan0", "Intel(R) UHD Graphics 620", 4000)], vec!["cpu", "vulkan"]));
        assert_eq!((p.tier, p.writer, p.backend), ("leger", Some("writer"), "cpu"));

        let p = recommend(&machine("windows", "x86_64", 16, vec![gpu("Vulkan0", "AMD Radeon RX 6600", 8176)], vec!["vulkan", "cpu"]));
        assert_eq!((p.tier, p.writer, p.backend), ("standard", Some("gemma"), "vulkan"));
        assert!(p.packs.contains(&"gemma") && p.packs.contains(&"verify"));

        let p = recommend(&machine("windows", "x86_64", 32, vec![gpu("Vulkan0", "NVIDIA GeForce RTX 4060 Ti", 16380)], vec!["vulkan", "cpu"]));
        assert_eq!((p.tier, p.writer, p.backend), ("confort", Some("writer_large"), "vulkan"));

        let p = recommend(&machine("windows", "x86_64", 32, vec![], vec!["cpu"]));
        assert_eq!((p.tier, p.backend), ("standard", "cpu"));

        let p = recommend(&machine("macos", "aarch64", 8, vec![gpu("MTL0", "Apple M1", 5461)], vec!["metal"]));
        assert_eq!((p.tier, p.writer, p.backend), ("leger", Some("writer"), "metal"));

        let p = recommend(&machine("macos", "aarch64", 24, vec![gpu("MTL0", "Apple M3", 16384)], vec!["metal"]));
        assert_eq!((p.tier, p.backend), ("confort", "metal"));
    }

    #[test]
    fn small_card_is_not_used() {
        let p = recommend(&machine("windows", "x86_64", 16, vec![gpu("Vulkan0", "NVIDIA GeForce GTX 1050", 2048)], vec!["vulkan", "cpu"]));
        assert_eq!(p.backend, "cpu");
    }

    #[test]
    fn manual_choice_and_update_opt_in_are_saved() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!updates_opt_in(dir.path()));
        save(dir.path(), "leger", false).unwrap();
        set_updates(dir.path(), true).unwrap();
        assert!(updates_opt_in(dir.path()));
        let (p, saved) = current(dir.path(), dir.path());
        assert!(saved);
        assert_eq!(p.writer, Some("writer"));
        assert!(save(dir.path(), "inconnu", false).is_err());
    }
}
