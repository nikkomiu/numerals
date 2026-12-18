#!/usr/bin/env bash
# Write the version a build reports into Cargo.toml and Cargo.lock, which hold a placeholder
# (0.0.1-dev) in the repository. Run it in CI before building.
#
#   set-version.sh tag      from the v* tag being built: 0.2.0-beta.2+sha.1a2b3c4
#   set-version.sh preview  for builds of main: 0.2.0-preview+sha.1a2b3c4
#
# Prints the version. A preview is numbered after the newest release tag: the same number while
# that is a pre-release, the next patch once it is final.
set -euo pipefail
cd "$(dirname "$0")/../.."
placeholder='0\.0\.1-dev'
sha="$(git rev-parse --short=7 HEAD)"

case "${1:-}" in
  tag)
    base="${GITHUB_REF_NAME#v}"
    if ! [[ "$base" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
      echo "::error::$GITHUB_REF_NAME is not a version tag such as v1.2.3 or v1.2.3-beta.1" >&2
      exit 1
    fi
    version="$base+sha.$sha"
    ;;
  preview)
    # versionsort.suffix sorts a release's pre-releases before it.
    latest="$(git -c versionsort.suffix=- ls-remote --tags --refs --sort=version:refname origin 'v*' |
      sed 's|.*refs/tags/v||' | grep -E '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' | tail -n 1 || true)"
    core="${latest%%-*}"
    core="${core:-0.0.1}"
    if [[ -n "$latest" && "$latest" != *-* ]]; then
      core="${core%.*}.$((${core##*.} + 1))"
    fi
    version="$core-preview+sha.$sha"
    ;;
  *)
    echo "usage: $0 tag|preview" >&2
    exit 2
    ;;
esac

# Not sed -i, which differs between macOS and GNU.
for file in Cargo.toml Cargo.lock; do
  sed "s/^version = \"$placeholder\"/version = \"$version\"/" "$file" > "$file.tmp"
  if cmp -s "$file" "$file.tmp"; then
    rm "$file.tmp"
    echo "::error::$file does not hold the placeholder version" >&2
    exit 1
  fi
  mv "$file.tmp" "$file"
done
echo "$version"
