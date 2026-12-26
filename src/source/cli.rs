//! What the command line says of the sources that may be read.
use super::Readers;
use super::bigquery::{BigQuery, Google, Limits};
use super::pg::Postgres;
use super::web::{Https, Web};

/// The hosts and the datasets that whoever runs the program allows, and the limits of what is read. Without one, nothing is.
pub struct Access {
    project: Option<String>,
    allowed: Vec<String>,
    hosts: Vec<String>,
    max_bytes: u64,
    max_rows: usize,
    max_pages: u64,
}
impl Default for Access {
    fn default() -> Self {
        let (allowed, hosts) = (vec![], vec![]);
        Self { project: None, allowed, hosts, max_bytes: 1_000_000_000, max_rows: 100_000, max_pages: 100 }
    }
}
impl Access {
    /// Takes an option of the command line. False when it is not one of the sources.
    pub fn option<'a>(&mut self, name: &str, rest: &mut impl Iterator<Item = &'a String>) -> Result<bool, String> {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("{name} needs a value"));
        let whole = |v: String| v.parse::<u64>().map_err(|_| format!("{name} is a whole number"));
        match name {
            "--project" => self.project = Some(value()?),
            "--allow" => self.allowed.push(value()?),
            "--host" => self.hosts.push(value()?.to_ascii_lowercase()),
            "--max-bytes" => self.max_bytes = whole(value()?)?,
            "--max-rows" => self.max_rows = whole(value()?)? as usize,
            "--max-pages" => self.max_pages = whole(value()?)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// Whether some source may be read.
    pub fn any(&self) -> bool {
        !self.allowed.is_empty() || !self.hosts.is_empty()
    }
    pub fn readers(self) -> Readers {
        let var = |n| std::env::var(n).ok().filter(|v| !v.is_empty());
        let Self { project, allowed, hosts, max_bytes, max_rows, max_pages } = self;
        let project = project.or_else(|| var("GOOGLE_CLOUD_PROJECT")).unwrap_or_default();
        let bigquery = BigQuery { api: Google::default(), limits: Limits { project, allowed, max_bytes, max_rows } };
        let (user, password, roots) = (var("PGUSER").unwrap_or_default(), var("PGPASSWORD"), var("PGSSLROOTCERT"));
        let postgres = Postgres { user, password, roots, hosts: hosts.clone(), max_bytes, max_rows };
        let web = Web { get: Https::default(), hosts, max_bytes, max_rows, max_pages };
        Readers::from([("bigquery", Box::new(bigquery) as _), ("postgres", Box::new(postgres) as _), ("web", Box::new(web) as _)])
    }
}
