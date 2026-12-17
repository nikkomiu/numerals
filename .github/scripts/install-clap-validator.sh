#!/usr/bin/env bash
# Download a clap-validator release for this runner and put it on the PATH of later steps.
#
# Usage: install-clap-validator.sh <version>   (needs GH_TOKEN for the GitHub CLI)
set -euo pipefail

version="${1:?usage: install-clap-validator.sh <version>}"

case "${RUNNER_OS:-$(uname -s)}" in
  Linux) pattern="*ubuntu-22.04.zip" ;;
  macOS | Darwin) pattern="*macos-universal.zip" ;;
  Windows) pattern="*windows.zip" ;;
  *) echo "unsupported OS: ${RUNNER_OS:-$(uname -s)}" >&2; exit 1 ;;
esac

dir="${RUNNER_TEMP:-/tmp}/clap-validator"
rm -rf "$dir"
mkdir -p "$dir"
gh release download "$version" --repo free-audio/clap-validator --pattern "$pattern" --dir "$dir"

cd "$dir"
for z in *.zip; do unzip -q -o "$z"; done
# Some builds wrap the binary in a tarball inside the zip.
find . -name '*.tar.gz' -exec tar -xzf {} \;

bin="$(find . -type f \( -name clap-validator -o -name clap-validator.exe \) | head -n 1)"
if [[ -z "$bin" ]]; then
  echo "clap-validator binary not found in the $version release download" >&2
  find . -maxdepth 3 >&2
  exit 1
fi
chmod +x "$bin"
bin_dir="$(cd "$(dirname "$bin")" && pwd)"
# GITHUB_PATH wants a native path; Git Bash on Windows gives /d/a/... paths.
if command -v cygpath > /dev/null; then bin_dir="$(cygpath -w "$bin_dir")"; fi
echo "$bin_dir" >> "${GITHUB_PATH:-/dev/null}"
"$bin" --version
