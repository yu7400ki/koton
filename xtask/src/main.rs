//! Tasks for the development of koton, run as `cargo xtask <task>`.

use std::process::{Command, ExitCode, Stdio};

/// The oldest toolchain that builds the workspace, the `rust-version` of `Cargo.toml`.
const MSRV: &str = "+1.88.0";

const USAGE: &str = "\
Usage: cargo xtask <task>

Tasks:
  check       Run the checks of the workspace
  check-fuzz  Check the fuzz targets, which need a C++ compiler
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
    &["fmt", "--manifest-path=fuzz/Cargo.toml", "--check"],
    &["test", "--workspace", "--locked"],
    &["doc", "--workspace", "--no-deps", "--locked"],
    &[MSRV, "check", "--workspace", "--all-targets", "--locked"],
];

/// The command of the `check-fuzz` task.
const FUZZ_CHECK: &[&str] = &[
    "clippy",
    "--manifest-path=fuzz/Cargo.toml",
    "--all-targets",
    "--locked",
    "--",
    "-D",
    "warnings",
];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["check"] => check(),
        ["check-fuzz"] => cargo(FUZZ_CHECK),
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

/// The directories of the crates whose licenses are given with their packages or their libraries.
const DISTRIBUTED: &[&str] = &["crates/koton", "crates/koton-ffi"];

const LICENSES: &[&str] = &["LICENSE-MIT", "LICENSE-APACHE"];

fn check() -> Result<(), String> {
    CHECKS.iter().try_for_each(|arguments| cargo(arguments))?;
    check_sample()?;
    DISTRIBUTED.iter().try_for_each(|path| check_licenses(path))
}

/// The arguments of the command that writes the image at [`SAMPLE`].
const DRAW_SAMPLE: &[&str] = &[
    "run",
    "--locked",
    "--package=koton",
    "--example=sample",
    "--",
    "fixtures/fonts/KotonTestSerif-Regular.otf",
];

const SAMPLE: &str = "assets/sample/sample.svg";

/// Checks that the image of the README shows what the layout does now.
fn check_sample() -> Result<(), String> {
    let output = command(DRAW_SAMPLE)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("the example `sample`: {}", output.status));
    }
    let sample =
        std::fs::read(format!("{ROOT}/{SAMPLE}")).map_err(|error| format!("{SAMPLE}: {error}"))?;
    if output.stdout != sample {
        return Err(format!(
            "{SAMPLE} is out of date, and assets/sample/README.md has the command that writes it"
        ));
    }
    Ok(())
}

/// Checks that the package of the crate at `path` has the licenses of the repository.
fn check_licenses(path: &str) -> Result<(), String> {
    let manifest = format!("--manifest-path={path}/Cargo.toml");
    let arguments = ["package", "--list", "--allow-dirty", "--locked", &manifest];
    let output = command(&arguments)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| error.to_string())?;
    let files = String::from_utf8_lossy(&output.stdout);
    for license in LICENSES {
        if !files.lines().any(|file| file == *license) {
            return Err(format!("the package of {path} has no {license}"));
        }
        let read = |path: String| {
            std::fs::read(format!("{ROOT}/{path}")).map_err(|error| format!("{path}: {error}"))
        };
        if read((*license).to_owned())? != read(format!("{path}/{license}"))? {
            return Err(format!("{path}/{license} is not a copy of {license}"));
        }
    }
    Ok(())
}

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Returns the command that runs `cargo` with `arguments` in the root of the workspace.
fn command(arguments: &[&str]) -> Command {
    eprintln!("$ cargo {}", arguments.join(" "));
    // The program that `CARGO` names belongs to one toolchain. The one in `PATH` selects
    // the toolchain that a `+` argument names.
    let mut command = Command::new("cargo");
    command
        .args(arguments)
        .current_dir(ROOT)
        .env_remove("RUSTUP_TOOLCHAIN")
        .env("RUSTDOCFLAGS", "-D warnings");
    command
}

fn cargo(arguments: &[&str]) -> Result<(), String> {
    let status = command(arguments)
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo {}: {status}", arguments.join(" ")))
    }
}
