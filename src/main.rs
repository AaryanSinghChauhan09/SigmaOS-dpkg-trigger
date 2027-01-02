#![forbid(unsafe_code)]

//! dpkg-trigger CLI — dpkg-trigger-compatible interface.

use sigmaos_dpkg_trigger::{self as so, Await, Failure, Options};
use std::path::PathBuf;
use std::process::ExitCode;

const PROG: &str = "dpkg-trigger";
const HINT: &str = "Type dpkg-trigger --help for help about this utility.";

fn usage_error(msg: &str) -> i32 {
    eprintln!("{PROG}: error: {msg}");
    eprintln!();
    eprintln!("{HINT}");
    2
}

fn parse_args() -> Result<Options, i32> {
    let mut opts = Options::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    let mut positional: Vec<String> = Vec::new();
    let mut end_opts = false;
    while i < args.len() {
        let arg = &args[i];
        if !end_opts && arg == "--" {
            end_opts = true;
        } else if !end_opts && arg.starts_with("--") {
            match arg.as_str() {
                "--help" | "--usage" | "-?" => {
                    print!("{}", usage());
                    return Err(0);
                }
                "--version" => {
                    println!("dpkg-trigger (SigmaOS) 1.22.0");
                    return Err(0);
                }
                "--check-supported" => opts.check_supported = true,
                "--await" => opts.await_ = Await::Await,
                "--no-await" => opts.await_ = Await::NoAwait,
                "--no-act" => opts.no_act = true,
                "--by-package" => {
                    i += 1;
                    match args.get(i) {
                        Some(v) => opts.by_package = Some(v.clone()),
                        None => return Err(usage_error("--by-package option takes a value")),
                    }
                }
                "--admindir" => {
                    i += 1;
                    match args.get(i) {
                        Some(v) => opts.admindir = PathBuf::from(v.clone()),
                        None => return Err(usage_error("--admindir option takes a value")),
                    }
                }
                "--root" => {
                    i += 1;
                    match args.get(i) {
                        Some(v) => {
                            let r = PathBuf::from(v.clone());
                            // --root resets admindir to <root>/var/lib/dpkg.
                            opts.admindir = r.join("var/lib/dpkg");
                            opts.root = Some(r);
                        }
                        None => return Err(usage_error("--root option takes a value")),
                    }
                }
                s if s.starts_with("--by-package=") => {
                    opts.by_package = Some(s["--by-package=".len()..].to_string());
                }
                s if s.starts_with("--admindir=") => {
                    opts.admindir = PathBuf::from(&s["--admindir=".len()..]);
                }
                s if s.starts_with("--root=") => {
                    let r = PathBuf::from(&s["--root=".len()..]);
                    opts.admindir = r.join("var/lib/dpkg");
                    opts.root = Some(r);
                }
                s => return Err(usage_error(&format!("unknown option {s}"))),
            }
        } else if !end_opts && arg.starts_with('-') && arg.len() > 1 {
            // Single-dash: getopt-style, report first char like real.
            let c = arg.chars().nth(1).unwrap_or('?');
            if c == '?' {
                print!("{}", usage());
                return Err(0);
            }
            return Err(usage_error(&format!("unknown option -{c}")));
        } else {
            positional.push(arg.clone());
        }
        i += 1;
    }
    if positional.len() > 1 {
        return Err(usage_error("takes one argument, the trigger name"));
    }
    opts.trigger = positional.pop();
    Ok(opts)
}

fn usage() -> &'static str {
    "Usage: dpkg-trigger [<option>…] <trigger-name>\n       dpkg-trigger [<option>…] <command>\n\nCommands:\n  --check-supported                Check if the running dpkg supports triggers.\n\n  -?, --help                       Show this help message.\n      --version                    Show the version.\n\nOptions:\n  --admindir=<directory>           Use <directory> instead of /var/lib/dpkg.\n  --root=<directory>               Use <directory> instead of /.\n  --by-package=<package>           Override trigger awaiter (normally set\n                                     by dpkg).\n  --await                          Package needs to await the processing.\n  --no-await                       No package needs to await the processing.\n  --no-act                         Just test - don't actually change anything.\n"
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(code) => return ExitCode::from(code as u8),
    };
    match so::run(&opts) {
        Ok(_) => ExitCode::SUCCESS,
        Err(Failure {
            message,
            code,
            hint,
        }) => {
            eprintln!("{PROG}: error: {message}");
            if hint {
                eprintln!();
                eprintln!("{HINT}");
            }
            ExitCode::from(code)
        }
    }
}
