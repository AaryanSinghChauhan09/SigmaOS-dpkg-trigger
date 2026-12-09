//! dpkg-trigger-compatible explicit trigger activation utility.
//!
//! Records trigger activations by appending to
//! `<admindir>/triggers/Unincorp` — one `trigger-name party…` line per
//! trigger, where parties are awaiting package names or `-` for
//! non-awaiting activations. New parties are prepended (deduplicated).
//!
//! Semantics verified against real dpkg-trigger 1.22.x (see AGENTS.md
//! for documented divergences).

#![forbid(unsafe_code)]

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// Validate a trigger name: nonempty, printable ASCII without
/// whitespace (real tool rejects empty, spaces, tabs, non-ASCII).
pub fn valid_trigger_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("invalid trigger name '': empty trigger names are not permitted".to_string());
    }
    if !name.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return Err(format!(
            "invalid trigger name '{name}': trigger name contains invalid character"
        ));
    }
    Ok(())
}

/// Validate an awaiting package name (specifier charset).
pub fn valid_package_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.' | b'_'))
    {
        let bad = name
            .bytes()
            .find(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.' | b'_')))
            .map(|b| b as char)
            .unwrap_or(' ');
        return Err(format!(
            "illegal awaited package name '{name}': illegal package name in specifier '{name}': character '{bad}' not allowed (only letters, digits and characters '-+._')"
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Await {
    Await,
    NoAwait,
}

/// CLI options.
#[derive(Debug)]
pub struct Options {
    /// Trigger name positional (exactly one required unless a command).
    pub trigger: Option<String>,
    pub check_supported: bool,
    pub by_package: Option<String>,
    pub await_: Await,
    pub no_act: bool,
    pub admindir: PathBuf,
    pub root: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            trigger: None,
            check_supported: false,
            by_package: None,
            await_: Await::Await,
            no_act: false,
            admindir: PathBuf::from("/var/lib/dpkg"),
            root: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub listed: usize,
}

/// Fatal failure (message already includes full text; main adds prefix).
#[derive(Debug)]
pub struct Failure {
    pub message: String,
    /// Exit code: 2 for usage errors, 1 for --check-supported failure.
    pub code: u8,
    /// Whether to append the "Type dpkg-trigger --help…" hint.
    pub hint: bool,
}

impl Failure {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 2,
            hint: true,
        }
    }
    fn plain(message: impl Into<String>, code: u8) -> Self {
        Self {
            message: message.into(),
            code,
            hint: false,
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::usage(message)
    }
}

fn triggers_dir(opts: &Options) -> PathBuf {
    opts.admindir.join("triggers")
}

fn unincorp_path(opts: &Options) -> PathBuf {
    triggers_dir(opts).join("Unincorp")
}

/// Resolve the awaiting package: --by-package wins; otherwise the
/// DPKG_MAINTSCRIPT_PACKAGE env fallback (documented approximation of
/// the real maintainer-script detection).
fn awaiter(opts: &Options) -> Result<String, Failure> {
    if let Some(p) = &opts.by_package {
        valid_package_name(p).map_err(Failure::usage)?;
        return Ok(p.clone());
    }
    if let Ok(p) = std::env::var("DPKG_MAINTSCRIPT_PACKAGE") {
        if !p.is_empty() {
            valid_package_name(&p).map_err(Failure::usage)?;
            return Ok(p);
        }
    }
    Err(Failure::usage(
        "must be called from a maintainer script (or with a --by-package option)",
    ))
}

/// Parse an Unincorp file into (trigger, parties) preserving order.
fn parse_unincorp(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let Some(name) = it.next() else { continue };
        let parties: Vec<String> = it.map(|s| s.to_string()).collect();
        out.push((name.to_string(), parties));
    }
    out
}

fn serialize_unincorp(entries: &[(String, Vec<String>)]) -> String {
    let mut s = String::new();
    for (name, parties) in entries {
        s.push_str(name);
        for p in parties {
            s.push(' ');
            s.push_str(p);
        }
        s.push('\n');
    }
    s
}

/// Merge a new party into the trigger's party list (prepend if absent).
fn merge_party(parties: &mut Vec<String>, party: &str) {
    if !parties.iter().any(|p| p == party) {
        parties.insert(0, party.to_string());
    }
}

/// Execute the command.
pub fn run(opts: &Options) -> Result<Outcome, Failure> {
    let out = Outcome::default();

    if opts.check_supported {
        if unincorp_path(opts).exists() {
            return Ok(out);
        }
        return Err(Failure::plain("trigger records not yet in existence", 1));
    }

    let trigger = opts
        .trigger
        .clone()
        .ok_or_else(|| Failure::usage("takes one argument, the trigger name"))?;
    valid_trigger_name(&trigger).map_err(Failure::usage)?;

    if opts.no_act {
        // Real tool segfaults here (verified); we validate and succeed
        // without touching the database — documented divergence.
        let _ = awaiter(opts)?;
        return Ok(out);
    }

    let pkg = awaiter(opts)?;
    let party = if opts.await_ == Await::Await {
        pkg
    } else {
        "-".to_string()
    };

    let unincorp = unincorp_path(opts);
    // Transitional state: missing Unincorp → silent no-op (real tool
    // creates only the Lock file and exits 0).
    let text = match fs::read_to_string(&unincorp) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => {
            return Err(Failure::plain(
                format!("unable to read {}: {e}", unincorp.display()),
                2,
            ));
        }
    };

    let mut entries = parse_unincorp(&text);
    match entries.iter_mut().find(|(n, _)| *n == trigger) {
        Some((_, parties)) => merge_party(parties, &party),
        None => entries.push((trigger, vec![party])),
    }

    // Take the trigger lock briefly, then rewrite Unincorp.
    let lock = triggers_dir(opts).join("Lock");
    let mut oo = fs::OpenOptions::new();
    oo.create(true).write(true);
    #[cfg(unix)]
    oo.mode(0o600);
    let _lockfile = oo
        .open(&lock)
        .map_err(|e| Failure::plain(format!("unable to create {}: {e}", lock.display()), 2))?;

    let tmp = triggers_dir(opts).join("Unincorp-new");
    fs::write(&tmp, serialize_unincorp(&entries))
        .map_err(|e| Failure::plain(format!("unable to write {}: {e}", tmp.display()), 2))?;
    fs::rename(&tmp, &unincorp)
        .map_err(|e| Failure::plain(format!("unable to install {}: {e}", unincorp.display()), 2))?;
    Ok(out)
}
