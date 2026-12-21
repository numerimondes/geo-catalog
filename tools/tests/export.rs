//! Exercise the real source snapshot and keep every generated artifact in tmp/.
#[path = "../src/workspace.rs"]
mod workspace;

use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Sandbox(PathBuf);
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_geo-catalog-export"))
}
fn checked(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
fn quick(recipe: &str) -> (Sandbox, String) {
    let output = checked(bin().arg(recipe).output().unwrap());
    let result = PathBuf::from(
        output
            .lines()
            .last()
            .unwrap()
            .strip_prefix("  Files   ")
            .unwrap(),
    );
    let run = result.parent().unwrap().canonicalize().unwrap();
    assert_eq!(
        run.parent().unwrap(),
        workspace::scratch().canonicalize().unwrap()
    );
    (Sandbox(run), output)
}
fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// Compare the exported population to the actual GeoNames row, rather than a
/// made-up expected value or an estimate from some other geographic boundary.
fn fes_population_on_source() -> u64 {
    let mut archive =
        zip::ZipArchive::new(fs::File::open(workspace::sources().join("cities500.zip")).unwrap())
            .unwrap();
    let raw = archive.by_name("cities500.txt").unwrap();
    for line in BufReader::new(raw).lines() {
        let line = line.unwrap();
        let mut fields = line.split('\t');
        if fields.next() == Some("2548885") {
            return fields.nth(13).unwrap().parse().unwrap();
        }
    }
    panic!("Fès is missing from the real source extract");
}

#[test]
fn real_source_keeps_population_labels_and_relationships() {
    let (export, _) = quick("quick-export");
    let (preview, output) = quick("quick-release");
    assert!(output.contains("Preview only"));
    let path = export.0.join("v0.0.0");
    let cities = read(&path.join("cities.json"));
    let city = &cities[0];
    assert_eq!(cities.as_array().unwrap().len(), 1);
    assert_eq!(city["id"], 2548885);
    assert_eq!(city["population"], fes_population_on_source());
    assert_eq!(city["label"]["fr"], "Fès");
    assert_eq!(city["label"]["ar"], "فاس");
    let regions = read(&path.join("regions.json"));
    let countries = read(&path.join("countries.json"));
    let continents = read(&path.join("continents.json"));
    assert_eq!(city["region_id"], regions[0]["id"]);
    assert_eq!(city["country_code"], countries[0]["code"]);
    assert_eq!(regions[0]["country_code"], countries[0]["code"]);
    assert_eq!(countries[0]["continent_code"], continents[0]["code"]);
    assert_eq!(continents[0]["world_id"], "earth");
    assert_eq!(
        fs::read(path.join("manifest.json")).unwrap(),
        fs::read(preview.0.join("v0.0.0/manifest.json")).unwrap()
    );
    let strict = bin()
        .args(["release", "--strict", "--tag", "v0.0.0", "--out"])
        .arg(&export.0)
        .output()
        .unwrap();
    assert!(!strict.status.success());
    let stdout = String::from_utf8(strict.stdout).unwrap();
    assert!(stdout.contains("worlds / earth: label.es"), "{stdout}");
    assert!(String::from_utf8_lossy(&strict.stderr).contains("Strict mode blocked"));
    for engine in ["postgresql", "sqlite", "mysql"] {
        let sql = fs::read_to_string(path.join(format!("{engine}.sql"))).unwrap();
        assert!(sql.contains("FOREIGN KEY(region_id,country_code)"));
        assert!(sql.contains("CREATE VIEW localized_labels"));
    }
}

#[test]
fn missing_sources_fail_without_creating_exports() {
    let dir = Sandbox(workspace::allocate("test").unwrap());
    let out = dir.0.join("exports");
    assert!(
        !bin()
            .arg("export")
            .arg("--source")
            .arg(dir.0.join("absent"))
            .arg("--out")
            .arg(&out)
            .args(["--snapshot", "2026-12-20", "--tag", "v0.1.0"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!out.exists());
}

/// Work on a throwaway repository under tmp/, never the user's Git checkout.
#[test]
fn git_tag_is_a_separate_explicit_operation() {
    let dir = Sandbox(workspace::allocate("test").unwrap());
    let git = |args: &[&str]| {
        Command::new("git")
            .current_dir(&dir.0)
            .args(args)
            .output()
            .unwrap()
    };
    let commit = |message| {
        checked(git(&[
            "-c",
            "user.name=Geo Catalog",
            "-c",
            "user.email=git-test@localhost",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            message,
        ]));
    };
    checked(git(&["init", "-q"]));
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md"),
        dir.0.join("README.md"),
    )
    .unwrap();
    checked(git(&["add", "README.md"]));
    commit("Initial commit");
    let tag = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_geo-catalog-tag"))
            .current_dir(&dir.0)
            .env("GIT_COMMITTER_NAME", "Geo Catalog")
            .env("GIT_COMMITTER_EMAIL", "git-test@localhost")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "tag.gpgSign")
            .env("GIT_CONFIG_VALUE_0", "false")
            .args(["--tag", "v0.0.0"])
            .args(flags)
            .output()
            .unwrap()
    };
    checked(tag(&[]));
    assert!(!tag(&["--create", "--yes"]).status.success());
    let (preview, _) = quick("quick-export");
    fs::create_dir(dir.0.join("dist")).unwrap();
    fs::rename(preview.0.join("v0.0.0"), dir.0.join("dist/v0.0.0")).unwrap();
    assert!(!tag(&["--create", "--yes"]).status.success());
    checked(git(&["add", "dist"]));
    commit("Versioned export");
    checked(tag(&[]));
    assert!(!tag(&["--create"]).status.success());
    assert!(git(&["tag", "--list"]).stdout.is_empty());
    checked(tag(&["--create", "--yes"]));
    assert_eq!(
        git(&["cat-file", "-t", "refs/tags/v0.0.0"]).stdout,
        b"tag\n"
    );
}
