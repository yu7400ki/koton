//! Tasks for the development of koton, run as `cargo xtask <task>`.

use std::process::{Command, ExitCode};

/// The oldest toolchain that builds the workspace, the `rust-version` of `Cargo.toml`.
const MSRV: &str = "+1.88.0";

const USAGE: &str = "\
Usage: cargo xtask <task>

Tasks:
  check  Run every check of the continuous integration
";

/// The commands of the `check` task, in the order in which they run.
const CHECKS: &[&[&str]] = &[
    &["fmt", "--all", "--check"],
    &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ],
    &["test", "--workspace", "--locked"],
    &["doc", "--workspace", "--no-deps", "--locked"],
    &[MSRV, "check", "--workspace", "--all-targets", "--locked"],
];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["check"] => CHECKS.iter().try_for_each(|arguments| cargo(arguments)),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs `cargo` with `arguments` in the root of the workspace.
fn cargo(arguments: &[&str]) -> Result<(), String> {
    let command_line = format!("cargo {}", arguments.join(" "));
    eprintln!("$ {command_line}");
    // The program that `CARGO` names belongs to one toolchain. The one in `PATH` selects
    // the toolchain that a `+` argument names.
    let status = Command::new("cargo")
        .args(arguments)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .env_remove("RUSTUP_TOOLCHAIN")
        .env("RUSTDOCFLAGS", "-D warnings")
        .status()
        .map_err(|error| format!("{command_line}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command_line}: {status}"))
    }
}
