# CI runner operations

CI runs on GitHub's `ubuntu-24.04` runners. Nightly and release jobs also build
for the platforms in their matrix. A Linux result does not show that macOS, Windows or
ARM64 works.

Read a fork's code and workflow changes before you approve its CI run.

## Avoid unnecessary runner work

The main CI workflow classifies the full change before starting the full jobs.
Known root/repository Markdown runs hosted routing, structure/local-link, and
result checks. Published site inputs build on a hosted PR job and deploy through
the site workflow on relevant main pushes. Code, build inputs, CI scripts and
unknown paths retain the complete Cargo/Bazel and migration gates.

PR classification uses the merge base; push classification uses the complete
before/after range. Renames include the old and new paths. Missing comparison
history selects full verification. The final `CI Result` rejects missing routing
outputs and failed/cancelled selected checks. No branch-protection rules are
changed by this routing policy; preserve that result when configuring requirements.

Nightly compares build-relevant changes since the published nightly tag. Docs/site
changes alone skip its platform matrix and publication. Missing baseline history
or an explicit force request still selects the matrix. A manual CI dispatch also
runs every validation job. Tool bootstrap/workflow changes must validate their
own full path; do not classify them as documentation merely because they alter
which checks run.

## Tools that CI installs

Repository bootstrap scripts verify SHA-256 pins before execution, then install the
compiler and components from `rust-toolchain.toml` and Bazel from `.bazelversion`.
Bazel's version and platform must have a committed checksum entry. Do not enable the
cache action's unverified executable downloader. Offline bootstrap regressions run in
CI, including corrupt bytes, failed downloads, unsupported architectures and the
existing-rustup path.

The required CMake CLI fixture additionally installs verified CMake/CTest 3.31.10
archives and verified Bazel in the Cargo job. It uses the runner's Make/C compiler,
isolates fixture Bazel configuration/output, and explicitly exercises both test
success and assertion failure. Its missing tools/fixture inputs are fatal.

The required Java fixture installs verified Temurin 21.0.13+9 and Gradle 9.8.2 in
separate steps, so the published JAVA_HOME/PATH is available before Gradle starts.
Both JDK architectures and the universal Gradle ZIP have committed SHA-256 pins.
Bootstrap regressions check corrupt/failed downloads before extraction, execution
or environment publication. The fixture uses an isolated Gradle home, strict
artifact verification and a reviewed Maven lock. Its original/generated builds
and tests run sequentially with two workers/jobs; assertions must fail visibly.
