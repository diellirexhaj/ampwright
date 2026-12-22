//! Checks for preset files, and the loudness table that ships with them.

use ampwright_engine::loudness::makeup_db;
use ampwright_engine::model::ChainSettings;
use ampwright_presets::{Confidence, Origin, Preset, fingerprint, read, slug, stored_makeup_db};
use std::error::Error;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, thread};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Claims that nobody can prove about a sound.
const NO_CLAIMS: [&str; 5] = [
    "identical",
    "exact copy",
    "exactly like",
    "perfect match",
    "100%",
];

struct File {
    path: PathBuf,
    key: String,
    text: String,
}

fn collect(folder: &Path, root: &Path, files: &mut Vec<File>) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)?.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect(&path, root, files)?;
        } else if path.extension().is_some_and(|e| e == "toml") && !path.ends_with("levels.toml") {
            let key = path.strip_prefix(root)?.with_extension("");
            files.push(File {
                key: key.to_string_lossy().replace('\\', "/"),
                text: fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                path,
            });
        }
    }
    Ok(())
}

fn origin(key: &str) -> Origin {
    match key.split('/').next() {
        Some("songs") => Origin::Song,
        Some("styles") => Origin::Style,
        _ => Origin::Community,
    }
}

/// Rules beyond the file format itself.
fn house_rules(file: &File, preset: &Preset) -> Vec<String> {
    let mut problems = Vec::new();
    for part in &preset.parts {
        if part.user_ir.is_some() {
            problems.push(format!(
                "part \"{}\", cab.user_ir: shared tones use the built-in cabinets only",
                part.id
            ));
        }
        let texts = [Some(&part.name), part.gear.as_ref(), part.tips.as_ref()];
        for text in texts.into_iter().flatten() {
            let lower = text.to_lowercase();
            if let Some(claim) = NO_CLAIMS.iter().find(|c| lower.contains(**c)) {
                problems.push(format!(
                    "part \"{}\": please do not write \"{claim}\", it cannot be checked",
                    part.id
                ));
            }
        }
    }
    let folders: Vec<&str> = file.key.split('/').collect();
    if folders[0] != "community" {
        return problems;
    }
    let Some(tone) = &preset.tone else {
        problems.push("a community tone needs a [tone] section".into());
        return problems;
    };
    match &tone.author {
        None => problems.push("tone.author: is missing".into()),
        Some(author) => {
            if folders.len() != 3 || folders[1] != slug(author) {
                problems.push(format!(
                    "should be stored as presets/community/{}/{}.toml",
                    slug(author),
                    slug(&preset.title)
                ));
            }
        }
    }
    if tone.description.is_none() {
        problems.push("tone.description: is missing".into());
    }
    if !file
        .text
        .lines()
        .any(|l| l.trim_start().starts_with("license"))
    {
        problems.push(
            "tone.license: write it down for a shared tone (\"CC0-1.0\" or \"CC-BY-4.0\")".into(),
        );
    }
    for part in &preset.parts {
        if part.confidence == Confidence::Estimated && part.gear.is_none() {
            problems.push(format!(
                "part \"{}\", gear: say what the estimate is based on, or use confidence = \"by-ear\"",
                part.id
            ));
        }
    }
    problems
}

/// Returns true when everything is fine.
pub fn check(folder: &Path) -> Result<bool> {
    let mut files = Vec::new();
    collect(folder, folder, &mut files)?;
    if files.is_empty() {
        return Err(format!("no .toml files below {}", folder.display()).into());
    }
    let (mut parts, mut problems, mut stale) = (0, 0, 0);
    let mut report = |file: &File, message: &str| {
        println!("{}: {message}", file.path.display());
        problems += 1;
    };
    for file in &files {
        match read(&file.text, &file.key, origin(&file.key)) {
            Err(e) => report(file, &e.to_string()),
            Ok(preset) => {
                parts += preset.parts.len();
                for message in house_rules(file, &preset) {
                    report(file, &message);
                }
                stale += preset
                    .parts
                    .iter()
                    .filter(|p| stored_makeup_db(&preset.key, p).is_none())
                    .count();
            }
        }
    }
    println!("{} files, {parts} parts, {problems} problems", files.len());
    if stale > 0 {
        println!("{stale} parts have no current loudness value; run `cargo xtask levels`");
    }
    Ok(problems == 0)
}

/// Measures every part and writes `presets/levels.toml`.
pub fn levels(folder: &Path) -> Result<bool> {
    let mut files = Vec::new();
    collect(folder, folder, &mut files)?;
    let mut jobs: Vec<(String, ChainSettings)> = Vec::new();
    for file in &files {
        let preset = read(&file.text, &file.key, origin(&file.key))
            .map_err(|e| format!("{}: {e}", file.path.display()))?;
        for part in &preset.parts {
            jobs.push((format!("{}#{}", preset.key, part.id), part.chain));
        }
    }
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    // Half of the cores: this may run on a machine that somebody is using.
    let threads = thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((key, chain)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let db = makeup_db(chain);
                    let entry = (key.clone(), db, fingerprint(chain));
                    results.lock().expect("no thread panics").push(entry);
                }
            });
        }
    });
    let mut results = results.into_inner()?;
    results.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = String::from(
        "# Written by `cargo xtask levels`. Loudness correction of every part in dB, and the\n\
         # fingerprint of the settings it was measured with.\n",
    );
    for (key, db, of) in &results {
        writeln!(out, "\"{key}\" = {{ db = {db:.2}, of = \"{of:016x}\" }}")?;
    }
    fs::write(folder.join("levels.toml"), out)?;

    results.sort_by(|a, b| a.1.total_cmp(&b.1));
    println!("{} parts measured. Largest corrections:", results.len());
    for (key, db, _) in results.iter().take(5).chain(results.iter().rev().take(5)) {
        println!("  {db:+6.1} dB  {key}");
    }
    Ok(true)
}
