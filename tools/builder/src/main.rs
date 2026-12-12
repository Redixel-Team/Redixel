//! Internal build tool: collects each example's `[package.metadata.game]` into the web playground's `games_manifest.json`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use toml::de;

/// One example's public metadata, serialized to `dist/games_manifest.json`.
///
/// `version` changes whenever its web build does, for a page to load the new
/// one past any cache while loading an unchanged one from it; it is left out
/// when the build is not in `dist/`.
#[derive(Serialize)]
struct GameManifest {
    id:          String,
    title:       String,
    description: String,
    tags:        Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version:     Option<String>,
}

/// Mirrors the `[package]` / `[package.metadata.game]` tables of an example's
/// `Cargo.toml`, just deep enough to read the fields `GameManifest` needs.
#[derive(Deserialize)]
struct CargoManifest {
    package: Package,
}

#[derive(Deserialize)]
struct Package {
    name:     String,
    metadata: Option<Metadata>,
}

#[derive(Deserialize)]
struct Metadata {
    game: Option<GameMetadata>,
}

#[derive(Deserialize)]
struct GameMetadata {
    title:       String,
    description: String,
    #[serde(default)]
    tags:        Vec<String>,
}

/// Scans `examples/*/Cargo.toml` for a `[package.metadata.game]` table and
/// writes the matches to `dist/games_manifest.json`. Examples without that
/// table (internal/dev-only ones) are skipped.
fn main() {
    let examples_dir: &Path = Path::new("examples");
    let dist_dir: &Path = Path::new("dist");
    let mut games: Vec<GameManifest> = Vec::new();

    let mut entries: Vec<fs::DirEntry> = fs::read_dir(examples_dir)
        .expect("examples/ directory not found")
        .filter_map(|e: Result<fs::DirEntry, io::Error>| e.ok())
        .filter(|e: &fs::DirEntry| e.file_type().map(|t: fs::FileType| t.is_dir()).unwrap_or(false))
        .collect();

    entries.sort_by_key(|e: &fs::DirEntry| e.file_name());

    for entry in entries {
        let manifest_path: PathBuf = entry.path().join("Cargo.toml");
        let Ok(content): Result<String, io::Error> = fs::read_to_string(&manifest_path) else {
            continue;
        };

        // A manifest that fails to parse would silently drop its game from the playground.
        let parsed: Result<CargoManifest, de::Error> = toml::from_str(&content);
        let manifest: CargoManifest = match parsed {
            Ok(manifest) => manifest,
            Err(e) => {
                eprintln!("builder: failed to parse {}: {e}", manifest_path.display());
                std::process::exit(1);
            }
        };

        let Some(game): Option<GameMetadata> = manifest.package.metadata.and_then(|m: Metadata| m.game) else {
            continue;
        };

        games.push(GameManifest {
            version:     build_version(&dist_dir.join(&manifest.package.name), &manifest.package.name),
            id:          manifest.package.name,
            title:       game.title,
            description: game.description,
            tags:        game.tags,
        });
    }

    if !dist_dir.exists() {
        fs::create_dir_all(dist_dir).expect("failed to create dist/");
    }

    let json: String = serde_json::to_string_pretty(&games).expect("failed to serialize manifest");
    fs::write(dist_dir.join("games_manifest.json"), json).expect("failed to write games_manifest.json");
}

/// A fingerprint of the web build of `name` in `dir`, its module and its
/// WebAssembly, if both are there.
fn build_version(dir: &Path, name: &str) -> Option<String> {
    let script: Vec<u8> = fs::read(dir.join(format!("{name}.js"))).ok()?;
    let wasm: Vec<u8> = fs::read(dir.join(format!("{name}_bg.wasm"))).ok()?;
    Some(format!("{:016x}", fingerprint([script.as_slice(), wasm.as_slice()])))
}

/// FNV-1a over `parts` in order: the same bytes give the same number on any
/// machine and toolchain, which the standard library's hasher does not promise.
fn fingerprint<const N: usize>(parts: [&[u8]; N]) -> u64 {
    parts
        .iter()
        .flat_map(|part: &&[u8]| part.iter())
        .fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte: &u8| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_follows_the_bytes() {
        assert_eq!(fingerprint([b"".as_slice()]), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fingerprint([b"a".as_slice()]), 0xaf63_dc4c_8601_ec8c);
        let one: u64 = fingerprint([b"module".as_slice(), b"wasm".as_slice()]);
        assert_eq!(one, fingerprint([b"module".as_slice(), b"wasm".as_slice()]));
        assert_ne!(one, fingerprint([b"module".as_slice(), b"wasn".as_slice()]));
    }

    #[test]
    fn a_game_not_built_has_no_version() {
        assert_eq!(build_version(Path::new("no/such/dir"), "pong"), None);
    }
}
