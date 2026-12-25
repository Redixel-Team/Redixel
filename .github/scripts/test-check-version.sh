#!/usr/bin/env bash
# Runs check-version.sh on a throwaway repository, through cases that must pass and cases that must fail.
set -euo pipefail

check="$(cd "$(dirname "$0")" && pwd)/check-version.sh"
repo=$(mktemp -d)
trap 'rm -rf "$repo"' EXIT
cd "$repo"

export GIT_CONFIG_GLOBAL=/dev/null
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@localhost
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@localhost
unset SKIP_CHANGELOG

failures=0

# expect <name> <error text, empty when the check must pass> <check-version.sh arguments...>
expect() {
  local name=$1 error=$2 output status=0
  shift 2
  output=$("$check" "$@" 2>&1) || status=$?

  if [[ -z $error && $status == 0 ]] || [[ -n $error && $status == 1 && $output == *"$error"* ]]; then
    echo "ok: $name"
  else
    echo "FAILED: $name (exit $status) $output"
    failures=$((failures + 1))
  fi
}

# commit <file to change>...: starts over from the base commit and changes the files in a new one
commit() {
  git reset -q --hard base
  local file
  for file in "$@"; do
    echo "- Changed." >> "$file"
  done
  git add -A
  git commit -q --allow-empty -m change
}

git init -q
mkdir -p crates/a tools/b docs
touch crates/a/lib.rs tools/b/main.rs docs/a.md
cat > Cargo.toml <<'TOML'
[workspace.package]
version = "0.8.0"

[workspace.dependencies.other]
version = "9.9.9"
TOML
cat > CHANGELOG.md <<'MD'
# Changelog

## [0.9.0]

### Added

## [0.8.0]

### Added

- Something.
MD
git add -A
git commit -q -m base
git tag base

changelog='without CHANGELOG.md'

commit crates/a/lib.rs
expect 'crates/ without changelog' "$changelog" pr base develop feat/a
SKIP_CHANGELOG=true expect 'crates/ without changelog, with the label' '' pr base develop feat/a
SKIP_CHANGELOG=false expect 'crates/ without changelog, with other labels' "$changelog" pr base develop feat/a

commit tools/b/main.rs
expect 'tools/ without changelog' "$changelog" pr base develop feat/a

commit crates/a/lib.rs CHANGELOG.md
expect 'crates/ with changelog' '' pr base develop feat/a

commit docs/a.md
expect 'only docs' '' pr base develop feat/a

commit
git mv crates/a/lib.rs docs/lib.rs
git commit -q -m move
expect 'file moved out of crates/' "$changelog" pr base develop feat/a

commit
expect 'right version into dev' '' pr base dev-0.8.0 feat/a
expect 'right version from dev to main' '' pr base main dev-0.8.0
expect 'wrong version into dev' "expected '0.7.0'" pr base dev-0.7.0 feat/a
expect 'wrong version from dev to develop' "expected '0.7.0'" pr base develop dev-0.7.0
expect 'no section for the version' "no '## [0.7.0]' section" pr base dev-0.7.0 feat/a
SKIP_CHANGELOG=true expect 'the label does not skip the version' "expected '0.7.0'" pr base dev-0.7.0 feat/a

expect 'right tag' '' tag v0.8.0
expect 'wrong tag' 'does not match' tag v0.7.0
expect 'tag with a suffix' 'does not match' tag v0.8.0-rc1

sed -i 's/^version = "0.8.0"/version = "0.9.0"/' Cargo.toml
expect 'tag with an empty section' 'at least one entry' tag v0.9.0

sed -i 's/^version = "0.9.0"/version = "0.8.0"/; s/^## \[0.8.0\]/## [0x8y0]/' Cargo.toml CHANGELOG.md
expect 'section that only looks like the version' "no '## [0.8.0]' section" pr base dev-0.8.0 feat/a
expect 'tag without a section' 'at least one entry' tag v0.8.0

exit "$((failures > 0))"
