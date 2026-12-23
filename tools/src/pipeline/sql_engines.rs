//! Execute the independently rendered SQL in disposable local database servers.

use crate::cli::display::console_eprintln as eprintln;
use crate::datasets::geography::Result;
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Verify all table row counts under both SQL engines before release. The caller
/// must first match each artifact byte-for-byte against deterministic rendering.
pub(crate) fn verify(bundle: &Path, tag: &str, expected: &[(&str, u64)]) -> Result<()> {
    if expected.is_empty()
        || expected.iter().any(|(name, _)| {
            name.is_empty() || !name.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
        })
    {
        return Err(io::Error::other("Invalid table names for SQL verification").into());
    }
    // Database daemons may be confined to specific paths by the host (for
    // example Ubuntu's MariaDB AppArmor profile). CI can supply a private,
    // explicitly authorized scratch directory without relaxing that profile
    // or changing ordinary repository-local exports.
    let scratch_parent = match env::var_os("GEO_CATALOG_SQL_SCRATCH") {
        Some(path) => {
            let path = PathBuf::from(path);
            if !path.is_absolute() || !path.is_dir() {
                return Err(io::Error::other(
                    "GEO_CATALOG_SQL_SCRATCH must name an existing absolute directory",
                )
                .into());
            }
            path
        }
        None => crate::cli::workspace::scratch(),
    };
    let path = scratch_parent.canonicalize()?.join(format!(
        "sql-{}-{:x}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as u32
    ));
    fs::create_dir_all(path.parent().expect("SQL scratch has parent"))?;
    {
        use std::os::unix::fs::DirBuilderExt as _;
        fs::DirBuilder::new().mode(0o700).create(&path)?;
    }
    let scratch = Scratch(fs::canonicalize(&path)?);
    if scratch.0.join(".s.PGSQL.5432").as_os_str().len() >= 104 {
        return Err(
            io::Error::other("Geo Catalog path too long for private database sockets").into(),
        );
    }
    eprintln!("      [SQL import 2/3] {tag}: PostgreSQL");
    postgres(&scratch.0, &bundle.join("postgresql.sql"), expected)?;
    eprintln!("      [2/3 OK] PostgreSQL: all tables verified");
    eprintln!("      [SQL import 3/3] {tag}: MySQL with MariaDB");
    mariadb(&scratch.0, &bundle.join("mysql.sql"), expected)?;
    eprintln!("      [3/3 OK] MariaDB: all tables verified");
    Ok(())
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
    log: PathBuf,
    pg_ctl: Option<PathBuf>,
    data: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(pg_ctl) = &self.pg_ctl {
            let _ = command(pg_ctl)
                .args(["-w", "-t", "10", "-m", "immediate", "-D"])
                .arg(&self.data)
                .arg("stop")
                .output();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn command(path: &Path) -> Command {
    let mut c = Command::new(path);
    // Discard inherited DSNs, passwords, client defaults and TCP redirectors.
    c.env_clear()
        .env(
            "PATH",
            env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into()),
        )
        .env("LC_ALL", "C");
    c
}

fn start(
    mut command: Command,
    log: PathBuf,
    data: PathBuf,
    pg_ctl: Option<PathBuf>,
) -> Result<Server> {
    let file = File::create(&log)?;
    let child = command
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file)
        .spawn()?;
    Ok(Server {
        child,
        log,
        data,
        pg_ctl,
    })
}

fn require(command: &mut Command, operation: &str) -> Result<Output> {
    let output = command
        .output()
        .map_err(|error| io::Error::other(format!("{operation}: {error}")))?;
    if output.status.success() {
        return Ok(output);
    }
    let err = String::from_utf8_lossy(&output.stderr);
    let details: String = err.chars().take(1200).collect();
    Err(io::Error::other(format!("{operation} failed ({}): {details}", output.status)).into())
}

fn ready(server: &mut Server, mut probe: Command, engine: &str) -> Result<()> {
    let timeout = Instant::now() + Duration::from_secs(25);
    loop {
        if server.child.try_wait()?.is_some() || Instant::now() >= timeout {
            let mut details = String::new();
            if let Ok(mut file) = File::open(&server.log) {
                let offset = file.metadata()?.len().saturating_sub(1200);
                file.seek(SeekFrom::Start(offset))?;
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes)?;
                details = String::from_utf8_lossy(&bytes).into_owned();
            }
            return Err(io::Error::other(format!(
                "{engine} disposable server failed to start: {details}"
            ))
            .into());
        }
        if probe.output()?.status.success() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn find(name: &str, family: &str) -> Result<PathBuf> {
    let mut dirs: Vec<_> = env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .filter(|p| p.is_absolute())
        .collect();
    dirs.push(PathBuf::from("/usr/sbin"));
    if family == "PostgreSQL" {
        let mut versions: Vec<_> = fs::read_dir("/usr/lib/postgresql")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_str()?
                    .parse::<u32>()
                    .ok()
                    .map(|version| (version, entry.path().join("bin")))
            })
            .collect();
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        dirs.extend(versions.into_iter().map(|(_, path)| path));
    }
    dirs.into_iter()
        .map(|p| p.join(name))
        .find(|p| p.is_file())
        .ok_or_else(|| {
            io::Error::other(format!("{family} SQL verification requires {name}")).into()
        })
}

fn postgres(root: &Path, artifact: &Path, expected: &[(&str, u64)]) -> Result<()> {
    let initdb = find("initdb", "PostgreSQL")?;
    let dir = initdb.parent().expect("absolute initdb path");
    let postgres = dir.join("postgres");
    let pg_ctl = dir.join("pg_ctl");
    let client = find("psql", "PostgreSQL")?;
    let data = root.join("p");
    require(
        command(&initdb)
            .args([
                "--no-locale",
                "--encoding=UTF8",
                "--auth=trust",
                "--username=geo_verify",
                "-D",
            ])
            .arg(&data),
        "PostgreSQL database initialization",
    )?;
    let client = || {
        let mut c = command(&client);
        c.args(["-X", "-h"]).arg(root).args([
            "-p",
            "5432",
            "-U",
            "geo_verify",
            "-d",
            "postgres",
            "-v",
            "ON_ERROR_STOP=1",
            "-Atq",
        ]);
        c
    };
    let mut launch = command(&postgres);
    launch.arg("-D").arg(&data).args(["-h", "", "-k"]).arg(root);
    let mut server = start(launch, root.join("postgres.log"), data, Some(pg_ctl))?;
    let mut probe = client();
    probe.args(["-c", "SELECT 1"]);
    ready(&mut server, probe, "PostgreSQL")?;
    require(
        client().arg("-f").arg(artifact),
        "PostgreSQL full SQL import",
    )?;
    compare(
        client().args(["-c", &count_query(expected, "geo_catalog.")]),
        expected,
        "PostgreSQL",
    )
}

fn mariadb(root: &Path, artifact: &Path, expected: &[(&str, u64)]) -> Result<()> {
    let init = find("mariadb-install-db", "MariaDB")?;
    let executable = find("mariadbd", "MariaDB")?;
    let client = find("mariadb", "MariaDB")?;
    let data = root.join("m");
    let socket = root.join("m.sock");
    require(
        command(&init)
            .current_dir(root)
            .args([
                "--no-defaults",
                "--auth-root-authentication-method=normal",
                "--skip-test-db",
            ])
            .arg(setting("--datadir=", &data))
            .arg(setting("--tmpdir=", root)),
        "MariaDB database initialization",
    )?;
    let client = || {
        let mut c = command(&client);
        c.args([
            "--no-defaults",
            "--protocol=SOCKET",
            "--user=root",
            "--batch",
            "--skip-column-names",
            "--connect-timeout=3",
        ])
        .arg(setting("--socket=", &socket));
        c
    };
    let mut launch = command(&executable);
    launch
        .current_dir(root)
        .args(["--no-defaults", "--skip-networking"])
        .arg(setting("--datadir=", &data))
        .arg(setting("--socket=", &socket))
        .arg(setting("--pid-file=", &root.join("m.pid")))
        .arg(setting("--tmpdir=", root));
    let mut server = start(launch, root.join("mariadb.log"), data, None)?;
    let mut probe = client();
    probe.args(["-e", "SELECT 1"]);
    ready(&mut server, probe, "MariaDB")?;
    require(
        client().args(["-e", "CREATE DATABASE candidate CHARACTER SET utf8mb4"]),
        "MariaDB schema initialization",
    )?;
    require(
        client().arg("candidate").stdin(File::open(artifact)?),
        "MariaDB full SQL import",
    )?;
    compare(
        client().args(["candidate", "-e", &count_query(expected, "")]),
        expected,
        "MariaDB",
    )
}

fn setting(prefix: &str, path: &Path) -> std::ffi::OsString {
    let mut arg = std::ffi::OsString::from(prefix);
    arg.push(path);
    arg
}

fn count_query(expected: &[(&str, u64)], schema: &str) -> String {
    expected
        .iter()
        .map(|(name, _)| {
            format!("SELECT '{name}' AS name, COUNT(*) AS rows_found FROM {schema}{name}")
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ")
        + " ORDER BY name"
}

fn compare(command: &mut Command, expected: &[(&str, u64)], engine: &str) -> Result<()> {
    let output = require(command, &format!("{engine} row count query"))?;
    let text = String::from_utf8(output.stdout)?;
    let mut actual = std::collections::BTreeMap::new();
    for line in text.lines() {
        let (table, rows) = line
            .split_once(if engine == "PostgreSQL" { '|' } else { '\t' })
            .ok_or_else(|| io::Error::other(format!("Malformed {engine} row count")))?;
        if actual.insert(table, rows.parse::<u64>()?).is_some() {
            return Err(
                io::Error::other(format!("Duplicate {engine} row count for {table}")).into(),
            );
        }
    }
    for &(table, rows) in expected {
        if actual.get(table) != Some(&rows) {
            return Err(io::Error::other(format!(
                "{engine} {table}: expected {rows} rows, got {:?}",
                actual.get(table)
            ))
            .into());
        }
    }
    if actual.len() != expected.len() {
        return Err(io::Error::other(format!("{engine} returned unexpected tables")).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fast preflight: run the same disposable server and import path as the
    /// full release, before downloading hundreds of megabytes of source data.
    #[test]
    #[ignore = "requires PostgreSQL and MariaDB executables"]
    fn disposable_sql_preflight() {
        let fixture = Scratch(crate::cli::workspace::allocate("sql-preflight").unwrap());
        fs::write(fixture.0.join("postgresql.sql"), "CREATE SCHEMA geo_catalog; CREATE TABLE geo_catalog.probe (id INTEGER PRIMARY KEY); INSERT INTO geo_catalog.probe VALUES (1);\n").unwrap();
        fs::write(
            fixture.0.join("mysql.sql"),
            "CREATE TABLE probe (id INTEGER PRIMARY KEY); INSERT INTO probe VALUES (1);\n",
        )
        .unwrap();
        verify(&fixture.0, "preflight", &[("probe", 1)]).unwrap();
    }
}
