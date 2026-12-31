//! `permafrost`: everything the app does, for scripts and batch runs.

use anyhow::{bail, Context, Result};
use kryo::benchmark;
use kryo::format::{open_repack, Assets, Game};
use kryo::freeze::{freeze, most_memory, safe_file_name, Embed, Level, Options};
use kryo::memory;
use kryo::progress::Progress;
use kryo::scan::inspect;
use kryo::thaw::{check_data, thaw, Source, ThawOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const HELP: &str = "\
Kryoto Permafrost

  permafrost freeze <folder> --out <folder> [options]
      --level frost|deep|zero   how hard to work (default deep)
      --title <text>            game title (default: from the folder name)
      --exe <path>              program to start, relative to the folder
      --by <text>               who made the repack
      --memory <GiB>            memory budget (default: calibrated safe budget)
      --threads <n>             threads (default: benchmark recommendation)
      --split <MiB>             largest .kryo part
      --stub <file>             setup program to build a setup with
      --beside                  keep the data beside the setup, even if it fits inside
      --exclude <pattern>       leave files out (repeat for more)
      --no-test                 skip the byte-for-byte check at the end
  permafrost thaw <repack> <folder>     install a setup or .kryo
  permafrost check <repack>             check a repack's data
  permafrost list <repack>              show what a repack holds
  permafrost inspect <folder>           show what the app would suggest
  permafrost benchmark                  calibrate hardware settings using generated data
";

fn size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else {
        format!("{:.0} KB", b / 1e3)
    }
}

fn watch<T: Send>(progress: Arc<Progress>, work: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|scope| {
        let handle = scope.spawn(work);
        let mut stage = "";
        while !handle.is_finished() {
            std::thread::sleep(Duration::from_millis(500));
            let now = progress.stage().id();
            if now != stage {
                if !stage.is_empty() {
                    eprintln!();
                }
                stage = now;
            }
            let done = progress.done.load(Ordering::Relaxed);
            let total = progress.total.load(Ordering::Relaxed).max(1);
            let packed = progress.packed.load(Ordering::Relaxed);
            eprint!(
                "\r{stage:<12} {:>5.1}%  {} of {}  packed {}      ",
                done as f64 * 100.0 / total as f64,
                size(done),
                size(total),
                size(packed)
            );
        }
        eprintln!();
        handle.join().unwrap()
    })
}

/// The memory a job may take: what was asked for (`--memory`, or `PERMAFROST_MEMORY_GIB`),
/// else half of what the PC has, and never all of it.
fn budget(asked_gib: Option<u64>) -> u64 {
    // 8 GiB where the system does not say.
    let total = memory::read().map_or(8 << 30, |m| m.total);
    let asked = asked_gib.or_else(|| std::env::var("PERMAFROST_MEMORY_GIB").ok()?.parse().ok());
    within(asked, total)
}

fn within(asked_gib: Option<u64>, total: u64) -> u64 {
    asked_gib
        .map_or(total / 2, |g| g.saturating_mul(1 << 30))
        .min(most_memory(total))
}

fn run_freeze(mut args: std::vec::IntoIter<String>) -> Result<()> {
    let source = PathBuf::from(args.next().context("which folder?")?);
    let mut out = None;
    let mut options = Options {
        name: String::new(),
        game: Game::default(),
        level: Level::DeepFreeze,
        memory: budget(None),
        free_memory: Some(memory::free),
        threads: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4),
        split: None,
        embed: Embed::Auto,
        exclude: Vec::new(),
        components: Vec::new(),
        redists: Vec::new(),
        assets: Assets {
            tune: true,
            accent: [237, 237, 237],
            ..Default::default()
        },
        stub: None,
        test: true,
        source: source.clone(),
        out_dir: PathBuf::new(),
    };
    let mut title = None;
    let mut exe = None;
    let mut memory_explicit = false;
    let mut threads_explicit = false;
    while let Some(flag) = args.next() {
        let mut value = || args.next().with_context(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value()?)),
            "--level" => {
                options.level = match value()?.as_str() {
                    "frost" => Level::Frost,
                    "deep" => Level::DeepFreeze,
                    "zero" => Level::AbsoluteZero,
                    other => bail!("unknown level {other}"),
                }
            }
            "--title" => title = Some(value()?),
            "--exe" => exe = Some(value()?),
            "--by" => options.game.repacker = value()?,
            "--memory" => {
                memory_explicit = true;
                options.memory = budget(Some(value()?.parse()?));
            }
            "--threads" => {
                threads_explicit = true;
                options.threads = value()?.parse()?;
            }
            "--split" => options.split = Some(value()?.parse::<u64>()? << 20),
            "--stub" => options.stub = Some(std::fs::read(value()?).context("reading the stub")?),
            "--exclude" => options.exclude.push(value()?),
            "--beside" => options.embed = Embed::Never,
            "--no-test" => options.test = false,
            other => bail!("unknown option {other}"),
        }
    }
    let found = inspect(&source)?;
    options.out_dir = out.context("--out is required")?;

    let profile_path = benchmark::profile_path()?;
    let profile = match benchmark::load_profile(&profile_path) {
        Ok(Some(profile)) => profile,
        Ok(None) | Err(_) => {
            eprintln!("No valid calibration profile found. Benchmarking synthetic data first...");
            let total_memory = memory::read().map_or(8 << 30, |m| m.total);
            let max_threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4);
            let profile = benchmark::run(most_memory(total_memory), max_threads)?;
            benchmark::save_profile(&profile_path, &profile)?;
            profile
        }
    };
    if !memory_explicit {
        options.memory = profile
            .recommended_memory_bytes
            .min(most_memory(memory::read().map_or(8 << 30, |m| m.total)));
    }
    if !threads_explicit {
        options.threads = profile.recommended_threads;
    }
    eprintln!(
        "Hardware profile: {} threads, {:.1} GiB memory budget. Compression level remains {:?}.",
        options.threads,
        options.memory as f64 / (1u64 << 30) as f64,
        options.level
    );
    options.game.title = title.unwrap_or(found.title);
    options.game.exe = exe.unwrap_or(found.exe);
    options.name = safe_file_name(&options.game.title);
    options.components = found.components;
    options.redists = found.redists.into_iter().map(Into::into).collect();

    let progress = Arc::new(Progress::new());
    let report = {
        let progress2 = progress.clone();
        let options = &options;
        watch(progress, move || freeze(options, &progress2))?
    };
    println!();
    println!(
        "{} -> {} ({:.1}%) in {:.0}s",
        size(report.original),
        size(report.total_output),
        report.total_output as f64 * 100.0 / report.original.max(1) as f64,
        report.seconds
    );
    for class in &report.classes {
        println!(
            "  {:<18} {:>6} files  {:>10} -> {:>10}  {:>5.1}%",
            class.label,
            class.files,
            size(class.original),
            size(class.packed),
            class.packed as f64 * 100.0 / class.original.max(1) as f64
        );
    }
    println!("repeated data   {}", size(report.duplicate_bytes));
    println!(
        "streams opened  {} ({})",
        report.unwrapped_streams,
        size(report.unwrapped_bytes)
    );
    println!(
        "jpegs           {} (saved {})",
        report.jpegs,
        size(report.jpeg_saved)
    );
    println!("install memory  {}", size(report.memory_to_install));
    for codec in &report.codecs {
        println!(
            "  {:<12} {:>3} blocks  {} -> {}",
            codec.codec,
            codec.blocks,
            size(codec.stored),
            size(codec.packed)
        );
    }
    for path in &report.outputs {
        println!("{}", path.display());
    }
    Ok(())
}

fn run_benchmark() -> Result<()> {
    let total_memory = memory::read().map_or(8 << 30, |m| m.total);
    let profile = benchmark::run(
        most_memory(total_memory),
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4),
    )?;
    let path = benchmark::profile_path()?;
    benchmark::save_profile(&path, &profile)?;
    println!(
        "Hardware calibration complete using {} synthetic files ({}).",
        profile.generated_files,
        size(profile.generated_bytes)
    );
    println!(
        "CPU: {} logical threads; RAM: {:.1} GiB total, {:.1} GiB available.",
        profile.cpu_logical_threads,
        profile.total_memory_bytes as f64 / (1u64 << 30) as f64,
        profile.available_memory_bytes as f64 / (1u64 << 30) as f64
    );
    for result in &profile.results {
        println!(
            "  {:>2} threads  {:>8.1} MiB/s  {:.2}s  verified: {}",
            result.threads, result.throughput_mib_s, result.seconds, result.verified
        );
    }
    println!(
        "Recommended: {} threads, {:.1} GiB memory budget.",
        profile.recommended_threads,
        profile.recommended_memory_bytes as f64 / (1u64 << 30) as f64
    );
    println!("GPU acceleration: not available in this build.");
    println!("Profile: {}", path.display());
    Ok(())
}
fn run_thaw(repack: &Path, dest: &Path) -> Result<()> {
    let (manifest, _) = open_repack(repack)?;
    let options = ThawOptions {
        dest: dest.to_path_buf(),
        source: Source::new(repack),
        selected: manifest.components.iter().map(|c| c.selected).collect(),
        threads: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4),
        memory: budget(None),
        verify: true,
    };
    let progress = Arc::new(Progress::new());
    let started = std::time::Instant::now();
    {
        let progress2 = progress.clone();
        let (manifest, options) = (&manifest, &options);
        watch(progress, move || thaw(manifest, options, &progress2))?;
    }
    println!(
        "Installed {} in {:.0}s.",
        manifest.game.title,
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

fn run_check(repack: &Path) -> Result<()> {
    let (manifest, _) = open_repack(repack)?;
    let selected = vec![true; manifest.components.len()];
    let progress = Progress::new();
    check_data(&manifest, &Source::new(repack), &selected, &progress)?;
    println!("All {} blocks are good.", manifest.blocks.len());
    Ok(())
}

fn run_list(repack: &Path) -> Result<()> {
    let (manifest, assets) = open_repack(repack)?;
    let game = &manifest.game;
    println!("{} {}", game.title, game.version);
    println!("starts {}", game.exe);
    println!(
        "{} files, {} -> {}",
        manifest.stats.files,
        size(manifest.stats.original),
        size(manifest.stats.packed)
    );
    println!("art: {}", if assets.cover.is_some() { "yes" } else { "no" });
    for component in &manifest.components {
        println!(
            "{:<24} {:>10} installed  {:>10} packed  {} part(s)",
            component.name,
            size(component.size),
            size(component.packed),
            component.volumes.len()
        );
    }
    for block in &manifest.blocks {
        println!(
            "  block {:<12?} {} -> {}  {} runs",
            block.codec.label(),
            size(block.stored),
            size(block.packed),
            block.entries.len()
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut args = args.into_iter();
    match args.next().as_deref() {
        Some("freeze") => run_freeze(args),
        Some("thaw") => {
            let repack = PathBuf::from(args.next().context("which repack?")?);
            let dest = PathBuf::from(args.next().context("which folder?")?);
            run_thaw(&repack, &dest)
        }
        Some("check") => run_check(Path::new(&args.next().context("which repack?")?)),
        Some("list") => run_list(Path::new(&args.next().context("which repack?")?)),
        Some("benchmark") => run_benchmark(),
        Some("inspect") => {
            let found = inspect(Path::new(&args.next().context("which folder?")?))?;
            println!("{found:#?}");
            Ok(())
        }
        _ => {
            print!("{HELP}");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// KB-0644: the default was 8 GiB on every PC, also on one with no more than that, and
    /// `--memory` could name all of it.
    #[test]
    fn a_freeze_from_the_terminal_never_gets_all_of_the_pc() {
        assert_eq!(within(None, 8 << 30), 4 << 30);
        assert_eq!(within(Some(6), 32 << 30), 6 << 30);
        assert_eq!(within(Some(16), 16 << 30), most_memory(16 << 30));
    }
}
