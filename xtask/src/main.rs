//! Tasks for the development of koton, run as `cargo xtask <task>`.

use std::process::{Command, ExitCode};

/// The oldest toolchain that builds the workspace, the `rust-version` of `Cargo.toml`.
const MSRV: &str = "+1.88.0";

const USAGE: &str = "\
Usage: cargo xtask <task>

Tasks:
  check  Run every check of the continuous integration
  compare <crate> [arguments]
         Compare the layouts with those of the implementation that koton replaces,
         whose `spine-core` crate is at <crate>. `--help` lists the arguments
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
        ["compare", path, arguments @ ..] => compare(path, arguments),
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

/// Runs the comparison with the crate at `path`.
fn compare(path: &str, arguments: &[&str]) -> Result<(), String> {
    let path = std::path::absolute(path).map_err(|error| format!("{path}: {error}"))?;
    // The path is only known here, so that it is not in the manifest.
    let patch = format!("patch.crates-io.spine-core.path='{}'", path.display());
    let mut command = vec![
        "run",
        "--release",
        "--locked",
        "--manifest-path=tools/compare/Cargo.toml",
        "--config",
        &patch,
        "--",
    ];
    command.extend(arguments);
    cargo(&command)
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
