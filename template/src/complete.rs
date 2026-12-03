// SPDX-License-Identifier: MIT
//! Shell completion (bash, zsh, fish, PowerShell).
//!
//! The scripts printed by `motion completions <shell>` are small: on every Tab they run `motion`
//! again with `MOTION_COMPLETE=<shell>` set, and motion answers from its own command-line
//! definition (clap_complete's dynamic completion). So completions always match the installed
//! version, and values can be computed at Tab time: scene names come from the scene file on the
//! command line.
use clap::CommandFactory;
use clap_complete::engine::{ArgValueCandidates, ArgValueCompleter, CompletionCandidate, PathCompleter};
use clap_complete::env::{CompleteEnv, Shells};
use std::ffi::OsString;
use std::io::Write;

/// The environment variable that turns a run of motion into a completion request.
pub const VAR: &str = "MOTION_COMPLETE";

/// Answer a completion request (and exit) if this run is one; otherwise do nothing.
pub fn handle_request() {
    CompleteEnv::with_factory(crate::Cli::command).var(VAR).complete();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

impl Shell {
    fn name(self) -> &'static str {
        match self {
            Shell::Bash => "bash",
            Shell::Zsh => "zsh",
            Shell::Fish => "fish",
            Shell::Powershell => "powershell",
        }
    }
}

/// The completion script for `shell`.
pub fn script(shell: Shell) -> String {
    let mut cmd = crate::Cli::command();
    cmd.build();
    let mut buf = Vec::new();
    let shells = Shells::builtins();
    let completer = shells.completer(shell.name()).expect("built-in shell");
    completer.write_registration(VAR, "motion", "motion", "motion", &mut buf).expect("writing to memory");
    let s = String::from_utf8_lossy(&buf).into_owned();
    match shell {
        // The same file must work in two ways: autoloaded from $fpath as `_motion` (then its body
        // runs on the first Tab and has to complete right away), and sourced from ~/.zshrc (then
        // it only registers). clap's script ends with `compdef`; replace that with both cases.
        Shell::Zsh => {
            let func = "_clap_dynamic_completer_motion";
            let body = s.trim_end().strip_suffix(&format!("compdef {func} motion")).unwrap_or(&s).trim_end();
            format!(
                "{body}\n\nif [[ \"${{zsh_eval_context[-1]}}\" == loadautofunc ]]; then\n    {func} \"$@\"\nelse\n    compdef {func} motion\nfi\n"
            )
        }
        _ => s,
    }
}

pub fn print(shell: Shell) -> anyhow::Result<()> {
    std::io::stdout().write_all(script(shell).as_bytes())?;
    Ok(())
}

// ---------------------------------------------------------------- value completers

/// Scene files: .yaml, .yml, .toml, .ron (folders are always offered).
pub fn scene_files() -> ArgValueCompleter {
    ArgValueCompleter::new(PathCompleter::any().filter(|p| p.is_file() && matches!(p.extension().and_then(|e| e.to_str()), Some("yaml" | "yml" | "toml" | "ron"))))
}

pub fn png_files() -> ArgValueCompleter {
    ArgValueCompleter::new(PathCompleter::any().filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))))
}

pub fn any_file() -> ArgValueCompleter {
    ArgValueCompleter::new(PathCompleter::file())
}

/// `--sound`: the six sounds, `all` and `none`.
pub fn sounds() -> ArgValueCandidates {
    ArgValueCandidates::new(|| {
        let mut v: Vec<CompletionCandidate> = crate::intro::SOUNDS.iter().map(|s| CompletionCandidate::new(*s)).collect();
        v.push(CompletionCandidate::new("all").help(Some("one video per sound".into())));
        v.push(CompletionCandidate::new("none").help(Some("the silent video only".into())));
        v
    })
}

/// `motion elements <name>`.
pub fn elements() -> ArgValueCandidates {
    ArgValueCandidates::new(|| crate::elements::names().into_iter().map(|(n, d)| CompletionCandidate::new(n).help(Some(d.into()))).collect())
}

/// Scene names of the scene file given earlier on the command line (render, still, watch).
pub fn scenes() -> ArgValueCompleter {
    ArgValueCompleter::new(|current: &std::ffi::OsStr| -> Vec<CompletionCandidate> {
        // the words being completed are passed to motion after `--`
        let words: Vec<OsString> = std::env::args_os().skip_while(|a| a != "--").skip(1).collect();
        let Some(file) = scene_file_in(&words) else { return vec![] };
        scene_candidates(&file, &current.to_string_lossy())
    })
}

/// The scene file argument in a command line `motion <cmd> [options] <file> ...`.
fn scene_file_in(words: &[OsString]) -> Option<std::path::PathBuf> {
    let w: Vec<String> = words.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let i = w.iter().position(|a| matches!(a.as_str(), "render" | "still" | "watch"))?;
    // options that take a value (their value is not the file)
    const WITH_VALUE: [&str; 12] = ["--scale", "--format", "--encoder", "--fps", "--crf", "--at", "-o", "--out", "-j", "--jobs", "--frames", "--start"];
    let mut k = i + 1;
    while k < w.len() {
        let a = &w[k];
        if WITH_VALUE.contains(&a.as_str()) {
            k += 2;
            continue;
        }
        if !a.starts_with('-') {
            return Some(a.into());
        }
        k += 1;
    }
    None
}

/// `all` and the scene names of `file`; for a comma list, the part after the last comma.
fn scene_candidates(file: &std::path::Path, current: &str) -> Vec<CompletionCandidate> {
    if crate::fonts::init().is_err() {
        return vec![];
    }
    let Ok(l) = crate::scenefile::load(file) else { return vec![] };
    let (done, part) = current.rsplit_once(',').map(|(a, b)| (format!("{a},"), b)).unwrap_or((String::new(), current));
    let mut out = vec![];
    if done.is_empty() && "all".starts_with(part) {
        out.push(CompletionCandidate::new("all").help(Some("every scene".into())));
    }
    for s in l.scenes.iter().filter(|s| s.name.starts_with(part)) {
        out.push(CompletionCandidate::new(format!("{done}{}", s.name)).help(Some(format!("{:.1} s", s.dur).into())));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts() {
        for sh in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::Powershell] {
            let s = script(sh);
            assert!(s.contains("motion") && s.contains(VAR), "{sh:?}");
        }
        let z = script(Shell::Zsh);
        assert!(z.starts_with("#compdef motion"));
        assert!(z.contains("loadautofunc") && z.trim_end().ends_with("fi"));
    }

    #[test]
    fn scene_names() {
        let w: Vec<OsString> = ["motion", "render", "--4k", "--format", "mp4", "examples/demo.yaml", "out", ""].iter().map(OsString::from).collect();
        assert_eq!(scene_file_in(&w).unwrap(), std::path::PathBuf::from("examples/demo.yaml"));
        let c = scene_candidates(std::path::Path::new("examples/demo.yaml"), "");
        let names: Vec<String> = c.iter().map(|c| c.get_value().to_string_lossy().into_owned()).collect();
        assert_eq!(names[0], "all");
        assert!(names.len() > 1);
        let first = names[1].clone();
        let c = scene_candidates(std::path::Path::new("examples/demo.yaml"), &format!("{first},"));
        assert!(!c.is_empty() && c.iter().all(|c| c.get_value().to_string_lossy().starts_with(&format!("{first},"))));
        let c = scene_candidates(std::path::Path::new("examples/demo.yaml"), &first);
        assert!(c.iter().any(|c| c.get_value().to_string_lossy() == first) && c.iter().all(|c| c.get_value() != "all"));
        assert!(!crate::elements::names().is_empty());
    }
}
