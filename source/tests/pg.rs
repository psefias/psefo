//! Over a PostgreSQL that the test starts and ends, in a folder of its own.
use psefo_source::pg::Postgres;
use psefo_source::{Reader, Readers, check, mcp::Server};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Cluster {
    bin: PathBuf,
    dir: PathBuf,
    port: u16,
}
fn run(c: &mut Command) {
    let o = c.output().unwrap();
    assert!(o.status.success(), "{c:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}
/// Where `initdb` is: `PG_BIN`, the path, or where Linux and Homebrew keep it.
fn bin() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut all: Vec<PathBuf> =
        std::env::var_os("PG_BIN").map(PathBuf::from).into_iter().chain(std::env::split_paths(&path)).collect();
    for root in ["/usr/lib/postgresql", "/opt/homebrew/opt"] {
        all.extend(std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path().join("bin")));
    }
    all.into_iter().find(|p| p.join("initdb").is_file() && p.join("pg_ctl").is_file())
}
impl Cluster {
    fn start(bin: PathBuf) -> Self {
        let dir = std::env::temp_dir().join(format!("psefo-pg-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let c = Self { bin, dir, port };
        let (word, data) = (c.dir.join("word"), c.dir.join("data"));
        std::fs::write(&word, "secret").unwrap();
        run(Command::new(c.bin.join("initdb"))
            .args(["-U", "owner", "-A", "scram-sha-256", "-E", "UTF8", "--locale", "C", "--pwfile"])
            .arg(&word)
            .arg("-D")
            .arg(&data));
        let (cert, key) = (data.join("server.crt"), data.join("server.key"));
        run(Command::new("openssl")
            .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost"])
            .args(["-addext", "subjectAltName=DNS:localhost", "-addext", "basicConstraints=critical,CA:FALSE", "-keyout"])
            .arg(&key)
            .arg("-out")
            .arg(&cert));
        #[cfg(unix)]
        std::fs::set_permissions(&key, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        let options = format!("-p {port} -c listen_addresses=localhost -c unix_socket_directories= -c ssl=on -c fsync=off");
        // the server keeps the output open, so nothing waits for its end
        let up = Command::new(c.bin.join("pg_ctl"))
            .args(["-w", "-o", &options, "-l"])
            .arg(c.dir.join("log"))
            .arg("-D")
            .arg(&data)
            .arg("start")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(up.success(), "{}", std::fs::read_to_string(c.dir.join("log")).unwrap_or_default());
        c
    }
    fn source(&self) -> Postgres {
        Postgres {
            user: "owner".into(),
            password: Some("secret".into()),
            hosts: vec![format!("localhost:{}", self.port)],
            max_bytes: 1000,
            max_rows: 3,
            ..Postgres::default()
        }
    }
    fn address(&self) -> String {
        format!("localhost:{}/postgres", self.port)
    }
}
impl Drop for Cluster {
    fn drop(&mut self) {
        let _ = Command::new(self.bin.join("pg_ctl")).args(["-m", "immediate", "stop", "-D"]).arg(self.dir.join("data")).output();
        let _ = std::fs::remove_dir_all(Path::new(&self.dir));
    }
}

fn text(address: &str, print: &str, winner: &str) -> String {
    format!(
        "source base\n  kind postgres\n  address \"{address}\"\n
dataset \"loans\"\n  source \"City libraries\"\n  from base\n  rows 2\n  rows_sha256 \"{print}\"\n  sql\n    select id, city, loans from library order by id;\n
period y2026\n  covers 2026\n  name en \"2026\"\n
universe cities\n  from \"loans\"\n  key id\n  label city\n  size 2\n  name en \"cities\"\n
measure loans\n  from \"loans\"\n  value loans\n  unit \"loans\"\n  during y2026\n  name en \"books lent\"\n
claim first\n  \"{winner}\" is 1st highest\n  of 2 cities\n  by loans\n  without_ties\n"
    )
}

#[test]
fn an_address_that_was_not_named_receives_no_password() {
    let source = Postgres { user: "u".into(), hosts: vec!["db.example.org".into()], ..Postgres::default() };
    for (address, why) in [
        ("other.org/data", "--host other.org"),
        ("db.example.org:5433/data", "--host db.example.org:5433"),
        ("db.example.org", "server/database"),
        ("postgres://u:p@db.example.org/data", "server/database"),
        ("db.example.org/data?host=other.org", "server/database"),
    ] {
        let e = source.read(address, Some("select 1")).unwrap_err();
        assert!(e.contains(why), "{address}: {e}");
    }
    assert!(source.read("db.example.org/data", None).unwrap_err().contains("has sql"));
}

#[test]
fn a_real_database_is_read_and_never_written() {
    let Some(bin) = bin() else {
        assert!(std::env::var_os("CI").is_none(), "the CI has PostgreSQL");
        return eprintln!("no PostgreSQL here: not tested");
    };
    let c = Cluster::start(bin);
    let (at, source) = (c.address(), c.source());
    let mut owner = postgres::Client::connect(
        &format!("host=localhost port={} user=owner password=secret dbname=postgres sslmode=disable", c.port),
        postgres::NoTls,
    )
    .unwrap();
    owner
        .batch_execute(
            "create table library (id int, city text, loans numeric, day date, open bool);
             insert into library values (1, 'Alfa', 10, '2026-01-31', true), (2, 'São', 20.50, null, false);",
        )
        .unwrap();

    let read = |sql: &str| source.read(&at, Some(sql));
    let a = read("select *, 0.1::float8 as part, 12345678901234567890.5::numeric as long from library order by id").unwrap();
    let long = "12345678901234567890.5";
    assert_eq!(
        json!(a.rows),
        json!([
            { "id": 1, "city": "Alfa", "loans": 10, "day": "2026-01-31", "open": true, "part": 0.1, "long": long },
            { "id": 2, "city": "São", "loans": 20.50, "day": null, "open": false, "part": 0.1, "long": long }
        ])
    );

    for (sql, why) in [
        ("delete from library", "syntax"),
        ("select 1 as x; select 2 as x", "syntax"),
        ("with x as (delete from library returning id) select * from x", "top level"),
        ("select 1) q; delete from library; select * from (select 1", "multiple commands"),
        ("select nextval('s')", "does not exist"),
        ("select now() as x", "the query converts it"),
        ("select array[1] as x", "the query converts it"),
        ("select 'NaN'::numeric as x", "not a finite number"),
        ("select 'NaN'::float8 as x", "not a finite number"),
        ("select 1 as x, 2 as x", "ambiguous"),
        ("select generate_series(1, 4) as x", "more than 3 rows"),
        ("select repeat('a', 1001) as x", "more than 1000 bytes"),
    ] {
        let e = read(sql).unwrap_err();
        assert!(e.contains(why), "{sql}: {e}");
    }
    owner.batch_execute("create sequence s").unwrap();
    assert!(read("select nextval('s') as x").unwrap_err().contains("read-only"), "a function writes nothing either");
    assert_eq!(owner.query_one("select count(*) from library", &[]).unwrap().get::<_, i64>(0), 2);

    let wrong = Postgres { password: Some("other".into()), ..c.source() };
    assert!(wrong.read(&at, Some("select 1 as x")).unwrap_err().contains("password"));

    // with certificates, the server is spoken to under TLS and has to be the one they name
    let roots = |f: PathBuf| Postgres { roots: Some(f.to_str().unwrap().into()), ..c.source() };
    let ssl = "select ssl from pg_stat_ssl where pid = pg_backend_pid()";
    assert_eq!(read(ssl).unwrap().rows[0]["ssl"], false);
    assert_eq!(roots(c.dir.join("data/server.crt")).read(&at, Some(ssl)).unwrap().rows[0]["ssl"], true);
    let stranger = c.dir.join("stranger.crt");
    run(Command::new("openssl")
        .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=other", "-keyout"])
        .arg(c.dir.join("stranger.key"))
        .arg("-out")
        .arg(&stranger));
    assert!(roots(stranger).read(&at, Some(ssl)).is_err(), "a certificate nobody trusts");

    let readers = || Readers::from([("postgres", Box::new(c.source()) as Box<dyn Reader>)]);
    let ask = json!({ "sql": "select id, city, loans from library", "address": at });
    let ask = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "query", "arguments": ask } });
    let print =
        Server::new(readers()).answer(&ask).unwrap()["result"]["structuredContent"]["rows_sha256"].as_str().unwrap().to_owned();
    let verdict = |print: &str, w: &str| check(&readers(), vec![("a.psefo".into(), text(&at, print, w))], &HashMap::new());
    assert_eq!(verdict(&print, "São").unwrap()["ok"], true);
    assert_eq!(verdict(&print, "Alfa").unwrap()["ok"], false);
    owner.batch_execute("update library set loans = 11 where id = 1").unwrap();
    assert!(verdict(&print, "São").unwrap_err().contains("E402"));
}
