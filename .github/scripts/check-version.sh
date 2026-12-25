#!/usr/bin/env bash
# Checks the workspace version and CHANGELOG.md against a pull request or a release tag.
#
#   check-version.sh pr <base-commit> <base-branch> <head-branch>
#   check-version.sh tag <tag>
#
# SKIP_CHANGELOG=true lets a pull request leave CHANGELOG.md untouched.
set -euo pipefail

failed=0

fail() {
  echo "::error::$1"
  failed=1
}

changelog_section() {
  awk -v heading="## [$1]" '
    /^## / { inside = $0 == heading || index($0, heading " ") == 1 }
    inside
  ' CHANGELOG.md
}

check_pr() {
  local base_commit=$1 base_branch=$2 head_branch=$3
  local code changelog section

  # --no-renames also lists the old path of a file moved out of crates/ or tools/.
  code=$(git diff --name-only --no-renames "$base_commit...HEAD" -- crates tools)
  changelog=$(git diff --name-only "$base_commit...HEAD" -- CHANGELOG.md)

  if [[ -n $code && -z $changelog && ${SKIP_CHANGELOG:-} != true ]]; then
    fail "crates/ or tools/ changed without CHANGELOG.md: describe the change there, or add the skip-changelog label"
  fi

  local release='^dev-([0-9]+\.[0-9]+\.[0-9]+)$'
  if [[ $base_branch =~ $release || $head_branch =~ $release ]]; then
    local expected=${BASH_REMATCH[1]}

    if [[ $version != "$expected" ]]; then
      fail "the workspace version in Cargo.toml is '$version', expected '$expected'"
    fi

    section=$(changelog_section "$expected")
    if [[ -z $section ]]; then
      fail "CHANGELOG.md has no '## [$expected]' section"
    fi
  fi
}

check_tag() {
  if [[ $1 != "v$version" ]]; then
    fail "tag '$1' does not match the workspace version in Cargo.toml, '$version'"
  fi

  if ! changelog_section "$version" | grep '^- .' > /dev/null; then
    fail "CHANGELOG.md has no '## [$version]' section with at least one entry"
  fi
}

cd "$(git rev-parse --show-toplevel)"
version=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)".*/\1/p' Cargo.toml)

case "${1:-}:$#" in
  pr:4) check_pr "$2" "$3" "$4" ;;
  tag:2) check_tag "$2" ;;
  *)
    echo "usage: $0 pr <base-commit> <base-branch> <head-branch> | tag <tag>" >&2
    exit 2
    ;;
esac

exit "$failed"
