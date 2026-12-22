//! Tone files and packs from strangers.

use ampwright_presets::*;
use std::fs;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;

const GOOD: &str = r#"
schema = 1
[tone]
name = "Test tone"
author = "Someone"
[[part]]
id = "main"
name = "Main"
role = "riff"
target_pickup = "humbucker-bridge"
confidence = "by-ear"
[part.chain]
amp = { model = "brit-800", gain = 6 }
cab = { model = "4x12-v30" }
"#;

fn error(text: &str) -> String {
    read(text, "user/test", Origin::User)
        .unwrap_err()
        .to_string()
}

#[test]
fn a_small_file_is_enough() {
    let p = read(GOOD, "user/test", Origin::User).unwrap();
    assert_eq!(p.title, "Test tone");
    assert_eq!(p.byline(), "by Someone");
    assert_eq!(p.parts[0].chain.amp.gain, 6.0);
    assert!(!p.parts[0].chain.reverb.on);
    assert_eq!(p.tone.unwrap().license, License::Cc0);
}

#[test]
fn messages_name_the_field() {
    let with = |from: &str, to: &str| {
        assert!(GOOD.contains(from));
        error(&GOOD.replace(from, to))
    };
    assert_eq!(
        with("gain = 6", "gain = 12"),
        "part \"main\", amp.gain: 12 is outside 0 to 10"
    );
    assert!(with("gain = 6", "gian = 6").starts_with("part \"main\", amp.gian: unknown field"));
    assert!(with("gain = 6", "gain = nan").contains("NaN is outside"));
    assert!(
        with("gain = 6", "gain = 1e400").contains("amp.gain")
            || with("gain = 6", "gain = 1e400").contains("line")
    );
    assert!(with("gain = 6", "gain = \"6\"").contains("should be a number, not string"));
    assert!(with("brit-800", "brit-900").contains("unknown id \"brit-900\" (known: us-tweed"));
    assert!(with("humbucker-bridge", "humbucker").contains("target_pickup"));
    assert!(with("\"by-ear\"", "\"documented\"").contains("sources: are needed"));
    assert!(with("id = \"main\"", "id = \"Main Part\"").contains("lower-case"));
    assert!(with("[tone]", "[tonne]").contains("needs a [song] or a [tone]"));
    assert!(with("schema = 1", "").contains("write schema = 1"));
    assert!(with("schema = 1", "schema = 2").contains("newer version"));
    assert!(with("[[part]]", "[part]").contains("part"));
    assert!(with("name = \"Main\"", "name = \"Ma\\u202Ein\"").contains("invisible"));
    assert!(with("name = \"Main\"", "name = \"\\u001b[2J\"").contains("control"));
    assert!(with("brit-800", "brit\n800").starts_with("line "));
    let twice = format!("{GOOD}\n{}", &GOOD[GOOD.find("[[part]]").unwrap()..]);
    assert!(error(&twice).contains("used twice"));
}

#[test]
fn sizes_and_counts_are_limited() {
    let long = "x".repeat(limits::TEXT_CHARS + 1);
    let text = GOOD.replace("role =", &format!("tips = \"{long}\"\nrole ="));
    assert!(error(&text).contains("longer than 1000"));
    assert!(
        error(&format!("{GOOD}#{}", "x".repeat(limits::FILE_BYTES))).contains("larger than 64 KB")
    );
    let part = &GOOD[GOOD.find("[[part]]").unwrap()..];
    let many: String = (0..40)
        .map(|i| part.replace("\"main\"", &format!("\"p{i}\"")))
        .collect();
    let head = &GOOD[..GOOD.find("[[part]]").unwrap()];
    assert!(error(&format!("{head}{many}")).contains("at most 32"));
    // Deep nesting must not overflow the stack.
    let deep = format!("x = {}{}", "[".repeat(20_000), "]".repeat(20_000));
    assert!(read(&deep, "user/test", Origin::User).is_err());
}

#[test]
fn files_cannot_point_anywhere() {
    for name in [
        "../../secret.wav",
        "C:\\\\x.wav",
        "\\\\\\\\server\\\\x.wav",
        "/etc/x.wav",
        ".wav",
        "x.exe",
    ] {
        let text = GOOD.replace(
            "\"4x12-v30\"",
            &format!("\"4x12-v30\", user_ir = \"{name}\""),
        );
        assert!(error(&text).contains("user_ir"), "{name}");
    }
    let text = GOOD.replace("role =", "sources = [\"file:///c:/x\"]\nrole =");
    assert!(error(&text).contains("not a web address"));
}

#[test]
fn random_damage_never_panics() {
    let mut state = 1u32;
    let mut random = |n: usize| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize % n
    };
    for _ in 0..3000 {
        let mut bytes = GOOD.as_bytes().to_vec();
        for _ in 0..=random(4) {
            let at = random(bytes.len());
            match random(3) {
                0 => bytes[at] = random(256) as u8,
                1 => bytes.truncate(at.max(1)),
                _ => bytes.insert(at, b"[]{}=\"\n.#"[random(9)]),
            }
        }
        let _ = read(&String::from_utf8_lossy(&bytes), "user/test", Origin::User);
    }
}

fn zip_with(entries: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap()
}

#[test]
fn the_sustainer_is_part_of_a_tone() {
    let text = GOOD.replace(
        "[part.chain]",
        "[part.chain]\nsustain = { mode = \"harmonic\", amount = 6.5 }",
    );
    let p = read(&text, "user/test", Origin::User).unwrap();
    let sustain = p.parts[0].chain.sustain;
    assert!(sustain.on && sustain.mode.id() == "harmonic" && sustain.amount == 6.5);
    assert_eq!(read(&write(&p), "user/test", Origin::User).unwrap(), p);
}

#[test]
fn packs_round_trip() {
    let folder = tempfile::tempdir().unwrap();
    let one = read(GOOD, "user/a", Origin::User).unwrap();
    let mut two = one.clone();
    two.parts[0].chain.amp.gain = 2.0;
    let mut pack = Cursor::new(Vec::new());
    export_pack([&one, &two], &mut pack).unwrap();
    let import = import_pack(pack.clone(), folder.path()).unwrap();
    assert!(import.problems.is_empty(), "{:?}", import.problems);
    assert_eq!(import.added.len(), 2);
    // The same pack again adds nothing new.
    import_pack(pack, folder.path()).unwrap();
    let library = load_folder(folder.path());
    assert_eq!(library.presets.len(), 2);
    assert!(library.problems.is_empty());
}

#[test]
fn packs_cannot_write_outside_or_fill_the_disk() {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("tones");
    let bomb = vec![b'#'; 50 * 1024 * 1024];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_symlink("link.toml", "../../secret", SimpleFileOptions::default())
        .unwrap();
    let link = zip.finish().unwrap();
    let pack = zip_with(&[
        ("../outside.toml", GOOD.as_bytes()),
        ("..\\outside.toml", GOOD.as_bytes()),
        ("/outside.toml", GOOD.as_bytes()),
        ("C:/outside.toml", GOOD.as_bytes()),
        ("bomb.toml", &bomb),
        ("binary.toml", &[0xff, 0xfe, 0, 1]),
        ("run.exe", b"MZ"),
        ("sub/fine.toml", GOOD.as_bytes()),
    ]);
    let import = import_pack(pack, &folder).unwrap();
    assert_eq!(import.added, [folder.join("test-tone.toml")]);
    assert_eq!(import.problems.len(), 6, "{:?}", import.problems);
    let files: Vec<_> = fs::read_dir(parent.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(files, ["tones"]);

    let import = import_pack(link, &folder).unwrap();
    assert!(import.added.is_empty());
    assert!(import.problems[0].message.contains("links"));
    assert!(import_pack(Cursor::new(b"not a zip".to_vec()), &folder).is_err());
}

#[test]
fn saving_never_overwrites_another_tone() {
    let folder = tempfile::tempdir().unwrap();
    let mut p = read(GOOD, "user/a", Origin::User).unwrap();
    let first = save(folder.path(), &p).unwrap();
    assert_eq!(save(folder.path(), &p).unwrap(), first);
    p.parts[0].chain.amp.gain = 1.0;
    assert_ne!(save(folder.path(), &p).unwrap(), first);
    assert_eq!(slug("NUL"), "tone-nul");
    assert_eq!(slug("../../Ünsafe Näme"), "unsafe-name");
    assert_eq!(slug("日本"), "tone");
}
