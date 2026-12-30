use super::*;
use std::cell::RefCell;

// A cache lives for one invocation. Never import approval or evidence from stdin.
#[derive(Clone)]
struct Run {
    id: String,
    path: PathBuf,
    checksum: String,
    steps: Vec<Value>,
    check: Check,
}
pub(crate) struct Batch {
    pub key: String,
    pub ids: Vec<String>,
    pub revision: String,
    series: bool,
    runs: RefCell<BTreeMap<String, Run>>,
}
impl Batch {
    pub fn new(ids: Vec<String>) -> Result<Self> {
        Ok(Self {
            key: uuid::Uuid::new_v4().to_string(),
            ids,
            revision: crate::revision::revision(Path::new("."))?,
            series: false,
            runs: RefCell::new(BTreeMap::new()),
        })
    }
    pub fn series(ids: Vec<String>, sha: &str) -> Self {
        Self {
            key: uuid::Uuid::new_v4().to_string(),
            ids,
            revision: sha.to_owned(),
            series: true,
            runs: RefCell::default(),
        }
    }

    pub(super) fn contract(
        state: &Value,
        source: &Path,
        sha: &str,
        plan: &Plan,
        versions: &BTreeMap<String, String>,
        env: &Environment,
    ) -> Result<String> {
        let mut hash = Sha256::new();
        hash.update(serde_json::to_vec(&json!([
            source,
            sha,
            state["verificationBase"],
            plan.project,
            versions
        ]))?);
        for (name, value) in env {
            for field in [name, value] {
                let bytes = field.as_encoded_bytes();
                hash.update(bytes.len().to_le_bytes());
                hash.update(bytes);
            }
        }
        Ok(format!("{:x}", hash.finalize()))
    }
    pub(super) fn reuse(
        &self,
        key: &str,
        actor: &mut Value,
        steps: &mut Vec<Value>,
        path: &mut Option<PathBuf>,
    ) -> Result<Option<Check>> {
        let cache = self.runs.borrow();
        let Some(run) = cache.get(key) else {
            ensure!(
                !self.series || cache.is_empty(),
                "Series verification inputs changed"
            );
            return Ok(None);
        };
        ensure!(
            checksum(&run.id, &run.path)? == run.checksum,
            "Shared evidence changed"
        );
        actor["sharedFrom"] = json!(run.id);
        *path = Some(run.path.clone());
        steps.extend_from_slice(&run.steps);
        Ok(Some(run.check.clone()))
    }
    pub(super) fn store(
        &self,
        key: String,
        id: &str,
        path: &Path,
        steps: &[Value],
        check: &Check,
    ) -> Result<()> {
        self.runs.borrow_mut().insert(
            key,
            Run {
                id: id.into(),
                path: path.into(),
                checksum: checksum(id, path)?,
                steps: steps.to_vec(),
                check: check.clone(),
            },
        );
        Ok(())
    }
}
fn checksum(id: &str, path: &Path) -> Result<String> {
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .context("Invalid evidence folder")?;
    evidence::evidence_digest(Path::new("."), id, name)?.context("Shared evidence changed")
}
