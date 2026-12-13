#!/usr/bin/env bash
# Tags the commit on main and creates the GitHub release for the version in Cargo.toml.
# The steps before this script (version, changelog, merge) are in docs/development.md, "Release".
#
# Usage: scripts/release.sh            does the checks, then tags and releases
#        scripts/release.sh --check    does the checks only
set -euo pipefail

cd "$(dirname "$0")/.."

fail() {
  echo "release: $1" >&2
  exit 1
}

# Read the arguments before anything else: a mistyped --check must not make a release.
check_only=false
case "$*" in
  "") ;;
  --check) check_only=true ;;
  *) fail "unknown arguments: $* (use no argument, or --check)" ;;
esac

package_version() {
  sed -n 's/^version = "\(.*\)"$/\1/p' "$1" | head -1
}

version="$(package_version Cargo.toml)"
tag="v$version"
[ -n "$version" ] || fail "no version in Cargo.toml"
[ "$(package_version firmware/Cargo.toml)" = "$version" ] ||
  fail "firmware/Cargo.toml does not say $version"

[ -z "$(git status --porcelain)" ] || fail "the working tree has changes"
git fetch --quiet origin main
commit="$(git rev-parse HEAD)"
[ "$commit" = "$(git rev-parse origin/main)" ] ||
  fail "HEAD is not the commit on origin/main; merge and push main first"
if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null; then
  fail "the tag $tag exists"
fi

# The release notes are the changelog section for this version.
notes="$(mktemp)"
trap 'rm -f "$notes"' EXIT
awk -v heading="## [$version]" '
  index($0, heading) == 1 { found = 1; next }
  found && (/^## / || /^\[[^]]*\]: /) { exit }
  found { print }
' CHANGELOG.md >"$notes"
grep -q '[^[:space:]]' "$notes" || fail "CHANGELOG.md has no section for $version"

# A tag is a public promise that this commit passed the checks.
ci="$(gh run list --workflow ci.yml --commit "$commit" --json conclusion --jq '.[0].conclusion')"
[ "$ci" = "success" ] || fail "the CI run for $commit is '${ci:-not found}', not 'success'"

# SemVer: a version with a hyphen is a pre-release.
flags=()
case "$version" in
  *-*) flags+=(--prerelease) ;;
esac

echo "release: $tag at $commit, checks passed"
if [ "$check_only" = true ]; then
  exit 0
fi

# TODO: sign the tag (git tag -s) after a signing key is chosen.
git tag -a "$tag" -m "$tag"
git push origin "$tag"

# TODO: attach the firmware binary after the firmware runs on the core board (POC-1b).
# TODO: move these steps to a GitHub Actions workflow that starts on a tag push.
gh release create "$tag" --verify-tag --title "$tag" --notes-file "$notes" ${flags[@]+"${flags[@]}"}
