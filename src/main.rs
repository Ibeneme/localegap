mod compare;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use compare::Messages;

const HELP: &str = "\
localegap: finds missing translations and broken placeholders in JSON language files.

USAGE:
    localegap [OPTIONS] [FOLDER]

FOLDER holds either en.json, fr.json... or en/, fr/... [default: .]

OPTIONS:
    -b, --base <LANG>  Language to compare with [default: en]
        --extra        Also fail on keys the base language does not have
    -o, --only <LANG>  Check only this language, and can be repeated
    -h, --help         Show this help
    -V, --version      Show the version

EXIT CODES:
    0  no gaps    1  problems found    2  something went wrong
";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("localegap: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let (mut folder, mut base, mut fail_on_extra) = (None, "en".to_string(), false);
    let mut only: Vec<String> = Vec::new();
    let mut args = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-b" | "--base" => base = args.next().ok_or("--base needs a value")?,
            "--extra" => fail_on_extra = true,
            "-o" | "--only" => only.push(args.next().ok_or("--only needs a language")?),
            "-h" | "--help" => return print(HELP).map(|()| true),
            "-V" | "--version" => {
                return print(concat!("localegap ", env!("CARGO_PKG_VERSION"), "\n")).map(|()| true)
            }
            other if other.starts_with('-') => return Err(format!("unknown option '{other}'")),
            path if folder.is_none() => folder = Some(PathBuf::from(path)),
            _ => return Err("give only one folder".into()),
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    let mut languages = load(&folder, &base)?;
    let source = languages.remove(&base).expect("load always includes the base language");
    if let Some(name) = only.iter().find(|name| !languages.contains_key(*name)) {
        return Err(format!("there is no '{name}' language to check"));
    }
    languages.retain(|name, _| only.is_empty() || only.contains(name));
    if languages.is_empty() {
        return Err(format!("found '{base}' but no other language to compare it with"));
    }

    let mut out = String::new();
    let mut passed = true;
    for (language, messages) in &languages {
        let gaps = compare::compare(&source, messages);
        let done = compare::percent_done(source.len(), gaps.missing.len() + gaps.empty.len());
        let _ = writeln!(out, "{language}  {done}% translated");
        section(&mut out, "missing", &gaps.missing);
        section(&mut out, "empty", &gaps.empty);
        section(&mut out, "placeholders differ", &gaps.placeholders);
        section(&mut out, "not in base language", &gaps.extra);
        passed &= gaps.missing.is_empty() && gaps.empty.is_empty() && gaps.placeholders.is_empty();
        passed &= !fail_on_extra || gaps.extra.is_empty();
    }
    print(&out)?;
    Ok(passed)
}

fn section(out: &mut String, title: &str, lines: &[String]) {
    if !lines.is_empty() {
        let _ = writeln!(out, "  {title} ({}):", lines.len());
        for line in lines {
            let _ = writeln!(out, "    {line}");
        }
    }
}

fn load(folder: &Path, base: &str) -> Result<BTreeMap<String, Messages>, String> {
    let mut languages = BTreeMap::new();
    let one_file_each = folder.join(format!("{base}.json")).is_file();
    if !one_file_each && !folder.join(base).is_dir() {
        return Err(format!("no {base}.json or {base}/ in {}", folder.display()));
    }
    for (name, path) in entries(folder)? {
        if one_file_each {
            if let Some(language) = name.strip_suffix(".json") {
                let mut messages = Messages::new();
                read(&path, "", &mut messages)?;
                languages.insert(language.to_string(), messages);
            }
        } else if path.is_dir() && !name.starts_with('.') {
            let mut messages = Messages::new();
            read_folder(&path, "", &mut messages)?;
            // A folder with no JSON, such as `utils`, is not a language.
            if !messages.is_empty() || name == base {
                languages.insert(name, messages);
            }
        }
    }
    Ok(languages)
}

fn read_folder(folder: &Path, prefix: &str, messages: &mut Messages) -> Result<(), String> {
    for (name, path) in entries(folder)? {
        // `is_symlink` keeps linked folders from causing a loop.
        if path.is_dir() && !path.is_symlink() {
            read_folder(&path, &format!("{prefix}{name}/"), messages)?;
        } else if let Some(stem) = name.strip_suffix(".json") {
            read(&path, &format!("{prefix}{stem}:"), messages)?;
        }
    }
    Ok(())
}

fn entries(folder: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let read =
        fs::read_dir(folder).map_err(|error| format!("could not open {}: {error}", folder.display()))?;
    let mut entries: Vec<(String, PathBuf)> = read
        .flatten()
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .collect();
    entries.sort();
    Ok(entries)
}

fn read(path: &Path, prefix: &str, messages: &mut Messages) -> Result<(), String> {
    let text =
        fs::read_to_string(path).map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("{} is not valid JSON: {error}", path.display()))?;
    compare::flatten(&value, prefix, messages);
    Ok(())
}

/// Like `print!`, but piping into `head` ends quietly instead of crashing.
fn print(text: &str) -> Result<(), String> {
    match io::stdout().lock().write_all(text.as_bytes()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error.to_string()),
        _ => Ok(()),
    }
}
