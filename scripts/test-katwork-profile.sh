#!/usr/bin/env bash
set -euo pipefail

profile=$(cd "$(dirname "$0")" && pwd)/katwork-profile.sh
workspace=$(mktemp -d)
trap 'rm -rf "$workspace"' EXIT
cd "$workspace"
git init -q
mkdir -p scripts src dependency/src
cp "$profile" scripts/
touch src/lib.rs dependency/src/lib.rs
cat > Cargo.toml <<'TOML'
[package]
name = "profile-test"
version = "0.1.0"
edition = "2021"

[dependencies]
profile-dependency = { path = "dependency", optional = true }
TOML
cat > dependency/Cargo.toml <<'TOML'
[package]
name = "profile-dependency"
version = "0.1.0"
edition = "2021"

[features]
known = []
TOML
cargo generate-lockfile --offline
printf '%s\n' 'profile-test native - profile-dependency/known absent' > scripts/katwork-profile.tsv
bash scripts/katwork-profile.sh
printf '%s\n' 'profile-test native - profile-dependency/misspelled absent' > scripts/katwork-profile.tsv
if output=$(bash scripts/katwork-profile.sh 2>&1); then
    printf 'FAIL: a misspelled absent feature passed\n%s\n' "$output"
    exit 1
fi
grep -Fx 'FAIL: row 1: Cargo metadata does not declare profile-dependency/misspelled' <<<"$output"
sed -i 's/optional = true/features = ["known"]/' Cargo.toml
printf '%s\n' 'profile-test native - profile-dependency/known present' > scripts/katwork-profile.tsv
if output=$(bash scripts/katwork-profile.sh 2>&1); then
    printf 'FAIL: an enabled excluded feature passed\n%s\n' "$output"
    exit 1
fi
grep -Fx 'FAIL: profile-dependency is built with known in profile-test (native, KatWork features: -)' <<<"$output"

printf '%s\n' '# No checks' > scripts/katwork-profile.tsv
if output=$(bash scripts/katwork-profile.sh 2>&1); then
    printf 'FAIL: an empty profile passed\n%s\n' "$output"
    exit 1
fi
grep -Fx 'FAIL: scripts/katwork-profile.tsv has no rows' <<<"$output"
echo 'katwork-profile self-test: ok'
