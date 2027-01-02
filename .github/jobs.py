"""Selects the jobs of the CI for changed files.

Reads the paths of the files from the standard input, and prints `<job>=true` or `<job>=false` for each job.
"""

import sys
from fnmatch import fnmatchcase

JOBS = ["rust", "fuzz", "android", "aozora", "readme", "site"]

# The first pattern that matches a path has the jobs that read the file. `*` matches `/` too.
# The job `devices` runs after `android`.
RULES = [
    ("README.md", ["readme"]),
    ("*.md", []),
    (".gitignore", []),
    (".github/workflows/actions.lock", []),
    (".github/workflows/aozora.yml", []),
    (".github/workflows/release.yml", []),
    (".github/workflows/site.yml", []),
    (".github/workflows/verify-lockfile.yml", []),
    ("assets/logo/*", ["site"]),
    ("tools/central.sh", []),
    ("tools/fonts/*", []),
    ("tools/logo/*", []),
    ("assets/sample/*", ["rust"]),
    ("crates/koton/examples/*", ["rust"]),
    ("crates/koton/tests/*", ["rust"]),
    ("crates/koton-ffi/*", ["rust", "android", "aozora"]),
    ("crates/uniffi-bindgen/*", ["rust", "android", "aozora"]),
    ("fixtures/layouts.txt", ["rust"]),
    ("fixtures/*", ["rust", "fuzz", "android"]),
    ("fuzz/*", ["rust", "fuzz"]),
    ("xtask/*", ["rust", "fuzz"]),
    ("tools/measure/*", ["rust"]),
    ("tools/consumer/*", ["android"]),
    ("site/wasm/*", ["rust", "site"]),
    ("site/*", ["site"]),
    ("android/aozora/src/main/assets/fonts/*", ["aozora", "site"]),
    ("android/aozora/*", ["aozora"]),
    ("android/sample/*", ["android"]),
    ("android/koton-*/src/*Test/*", ["android"]),
    ("android/koton-*/src/test/*", ["android"]),
    ("android/*", ["android", "aozora"]),
]

# The jobs for a path without a pattern. `rust` and `android` have the checks of `readme` too.
OTHERS = ["rust", "fuzz", "android", "aozora", "site"]


def jobs_of(path: str) -> list[str]:
    return next((jobs for pattern, jobs in RULES if fnmatchcase(path, pattern)), OTHERS)


if __name__ == "__main__":
    selected = {job for path in sys.stdin.read().splitlines() for job in jobs_of(path)}
    for job in JOBS:
        print(f"{job}={str(job in selected).lower()}")
