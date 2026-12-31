//! Hardware calibration using deterministic synthetic files, never installed games.
use crate::format::{Assets, Game};
use crate::freeze::{self, Embed, Level, Options};
use crate::memory;
use crate::progress::Progress;
use crate::scan;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FILE_BYTES: usize = 8 * 1024 * 1024;
const PROFILE_SCHEMA: u32 = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadResult {
    pub threads: usize,
    pub seconds: f64,
    pub throughput_mib_s: f64,
    pub verified: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub schema: u32,
    pub generated_bytes: u64,
    pub generated_files: u32,
    pub cpu_logical_threads: usize,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub recommended_threads: usize,
    pub recommended_memory_bytes: u64,
    /// The current compression pipeline has no GPU-accelerated codec implementation.
    pub gpu_acceleration_supported: bool,
    pub results: Vec<ThreadResult>,
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Creates deterministic text, structured, opaque and mixed data.
fn generate_corpus(root: &Path) -> Result<(u64, u32)> {
    let source = root.join("source");
    fs::create_dir_all(&source)?;

    let repeated = b"PERMAFROST-CALIBRATION\0common-resource-data\n";
    let mut text = Vec::with_capacity(FILE_BYTES);
    while text.len() < FILE_BYTES {
        text.extend_from_slice(repeated);
    }
    text.truncate(FILE_BYTES);
    fs::write(source.join("repeated-text.txt"), &text)?;

    let mut structured = String::with_capacity(FILE_BYTES);
    let mut index = 0u32;
    while structured.len() < FILE_BYTES {
        structured.push_str(&format!(
            "{{\"asset\":\"resource_{:05}\",\"type\":\"texture\",\"enabled\":true,\"version\":1}}\n",
            index % 180
        ));
        index = index.wrapping_add(1);
    }
    structured.truncate(FILE_BYTES);
    fs::write(source.join("structured-data.json"), structured.as_bytes())?;

    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = vec![0u8; FILE_BYTES];
    for byte in &mut random {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        *byte = rng as u8;
    }
    fs::write(source.join("opaque-assets.bin"), &random)?;

    let mut mixed = Vec::with_capacity(FILE_BYTES);
    for chunk in 0..(FILE_BYTES / 4096) {
        if chunk % 3 == 0 {
            mixed.extend_from_slice(&text[chunk * 4096..(chunk + 1) * 4096]);
        } else {
            mixed.extend_from_slice(&random[chunk * 4096..(chunk + 1) * 4096]);
        }
    }
    fs::write(source.join("mixed-payload.pak"), &mixed)?;

    Ok(((FILE_BYTES * 4) as u64, 4))
}

fn thread_candidates(max_threads: usize) -> Vec<usize> {
    let max_threads = max_threads.max(1);
    let mut candidates = vec![1, max_threads.div_ceil(2), max_threads];
    candidates.sort_unstable();
    candidates.dedup();
    candidates
}

/// Tests thread scaling with a fixed Deep Freeze workload. It never compares or changes
/// the user's selected compression level; that remains a separate repack setting.
pub fn run(memory_budget: u64, max_threads: usize) -> Result<Profile> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = std::env::temp_dir().join(format!(
        "permafrost-calibration-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root)?;
    let _scratch = Scratch(root.clone());
    let (generated_bytes, generated_files) = generate_corpus(&root)?;
    let source = root.join("source");
    let found = scan::inspect(&source).context("classifying the synthetic benchmark files")?;
    let system_memory = memory::read();
    let total_memory_bytes = system_memory.map_or(8 << 30, |m| m.total);
    let available_memory_bytes = system_memory.map_or(4 << 30, |m| m.free);
    let recommended_memory_bytes = memory_budget
        .min(freeze::most_memory(total_memory_bytes))
        .max((256 << 20).min(freeze::most_memory(total_memory_bytes)));
    let cpu_logical_threads = max_threads.max(1);
    let mut results = Vec::new();

    for threads in thread_candidates(cpu_logical_threads) {
        let out_dir = root.join(format!("threads-{threads}"));
        fs::create_dir_all(&out_dir)?;
        let options = Options {
            source: source.clone(),
            out_dir,
            name: "permafrost-calibration".into(),
            game: Game {
                title: "Permafrost hardware calibration".into(),
                exe: found.exe.clone(),
                ..Game::default()
            },
            level: Level::DeepFreeze,
            memory: recommended_memory_bytes,
            free_memory: Some(memory::free),
            threads,
            split: None,
            embed: Embed::Never,
            exclude: Vec::new(),
            components: found.components.clone(),
            redists: found.redists.iter().cloned().map(Into::into).collect(),
            assets: Assets::default(),
            stub: None,
            test: true,
        };
        let started = Instant::now();
        let report = freeze::freeze(&options, &Progress::new())
            .with_context(|| format!("benchmarking with {threads} threads"))?;
        let seconds = started.elapsed().as_secs_f64().max(f64::EPSILON);
        if !report.tested {
            anyhow::bail!("{threads}-thread run did not complete byte-for-byte verification");
        }
        results.push(ThreadResult {
            threads,
            seconds,
            throughput_mib_s: report.original as f64 / (1024.0 * 1024.0) / seconds,
            verified: report.tested,
        });
    }

    let recommended_threads = results
        .iter()
        .filter(|result| result.verified)
        .max_by(|a, b| a.throughput_mib_s.total_cmp(&b.throughput_mib_s))
        .context("no verified hardware benchmark results were produced")?
        .threads;

    Ok(Profile {
        schema: PROFILE_SCHEMA,
        generated_bytes,
        generated_files,
        cpu_logical_threads,
        total_memory_bytes,
        available_memory_bytes,
        recommended_threads,
        recommended_memory_bytes,
        gpu_acceleration_supported: false,
        results,
    })
}

/// The per-user profile location shared by the CLI and desktop app.
pub fn profile_path() -> Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));

    let base = base.context("could not find the per-user configuration directory")?;
    Ok(base.join("Permafrost").join("calibration.json"))
}

pub fn load_profile(path: &Path) -> Result<Option<Profile>> {
    match fs::read(path) {
        Ok(bytes) => {
            let profile: Profile =
                serde_json::from_slice(&bytes).context("reading the hardware profile")?;
            let current_threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4);
            let current_memory = memory::read().map_or(8 << 30, |m| m.total);
            if profile.schema != PROFILE_SCHEMA
                || profile.results.is_empty()
                || !profile.results.iter().all(|result| result.verified)
                || profile.recommended_threads == 0
                || profile.recommended_memory_bytes == 0
                || profile.cpu_logical_threads != current_threads
                || profile.total_memory_bytes != current_memory
            {
                anyhow::bail!("the hardware profile is incomplete or from an unsupported version");
            }
            Ok(Some(profile))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn save_profile(path: &Path, profile: &Profile) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(profile)?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temporary = path.with_file_name(format!("calibration-{}-{nonce}.tmp", std::process::id()));
    fs::write(&temporary, bytes)?;
    let backup = path.with_extension("json.bak");
    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(path, &backup)?;
    }
    match fs::rename(&temporary, path) {
        Ok(()) => {
            if backup.exists() {
                fs::remove_file(backup)?;
            }
            Ok(())
        }
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            if backup.exists() {
                let _ = fs::rename(&backup, path);
            }
            Err(error.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_corpus_has_the_expected_shape_and_size() {
        let root =
            std::env::temp_dir().join(format!("permafrost-benchmark-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (bytes, files) = generate_corpus(&root).unwrap();
        assert_eq!(files, 4);
        assert_eq!(bytes, (FILE_BYTES * 4) as u64);
        assert_eq!(fs::read_dir(root.join("source")).unwrap().count(), 4);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn thread_candidates_are_unique_and_bounded() {
        assert_eq!(thread_candidates(1), vec![1]);
        assert_eq!(thread_candidates(8), vec![1, 4, 8]);
        assert_eq!(thread_candidates(3), vec![1, 2, 3]);
    }

    #[test]
    fn hardware_profile_round_trips() {
        let root =
            std::env::temp_dir().join(format!("permafrost-profile-test-{}", std::process::id()));
        let path = root.join("calibration.json");
        let profile = Profile {
            schema: PROFILE_SCHEMA,
            generated_bytes: 4096,
            generated_files: 4,
            cpu_logical_threads: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4),
            total_memory_bytes: memory::read().map_or(8 << 30, |m| m.total),
            available_memory_bytes: 8 << 30,
            recommended_threads: 4,
            recommended_memory_bytes: 6 << 30,
            gpu_acceleration_supported: false,
            results: vec![ThreadResult {
                threads: 4,
                seconds: 1.25,
                throughput_mib_s: 3.2,
                verified: true,
            }],
        };
        save_profile(&path, &profile).unwrap();
        let loaded = load_profile(&path).unwrap().unwrap();
        assert_eq!(loaded.recommended_threads, 4);
        assert_eq!(loaded.recommended_memory_bytes, 6 << 30);
        fs::remove_dir_all(root).unwrap();
    }
}
