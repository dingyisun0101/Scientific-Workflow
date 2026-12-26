//! Resolve live task selections from verified v4 receipts. Never reopen
//! receipt paths on the host. Reads stay inside the authoritative inventory.
use super::{ArtifactRef, ArtifactRole, RunArchive, validate_key};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

/// One active task's provenance in its original study and replicate.
#[derive(Clone, Debug, Serialize)]
pub struct TaskResult {
    /// Logical task identity including phase.
    pub identity: String,
    /// Parameter configuration ordinal.
    pub configuration: usize,
    /// Current receipt key. Its parents retain campaign and replicate scope.
    pub receipt: String,
    /// Verified output prefix, possibly in the retained source archive.
    pub output: String,
    /// Whether this task reused its original output.
    pub reused: bool,
}
/// Authoritative processed products selected by the current run.
pub struct Results<'a> {
    archive: &'a RunArchive,
    tasks: Vec<TaskResult>,
    products: Vec<&'a ArtifactRef>,
}
#[derive(Deserialize)]
struct Receipt {
    format: String,
    identity: String,
    configuration: usize,
    output_directory: String,
    outputs: BTreeMap<String, (String, u64)>,
}

fn selection(run: &str, key: &str, output: &str) -> io::Result<(String, bool)> {
    let current = key
        .strip_suffix("/workflow-result.json")
        .ok_or_else(|| io::Error::other("missing receipt suffix"))?;
    if output.ends_with(&format!("/{current}")) && !output.contains("/reuse/") {
        return Ok((current.to_owned(), false));
    }
    // Campaign members have an independent workspace and run ID.
    let (prefix, id) = match key.split('/').collect::<Vec<_>>().as_slice() {
        ["executions", member, child, "executions", ..] => {
            (format!("executions/{member}/{child}/"), *child)
        }
        ["executions", "study", ..] => (String::new(), run),
        _ => return Err(io::Error::other("unrecognized receipt path")),
    };
    let relative = output
        .rsplit_once(&format!("/{id}/"))
        .map(|v| v.1)
        .ok_or_else(|| io::Error::other("unknown receipt origin"))?;
    validate_key(relative)?;
    let selected = format!("{prefix}{relative}");
    let reused = relative.starts_with("reuse/");
    if !reused && selected != current {
        return Err(io::Error::other("inconsistent receipt output"));
    }
    Ok((selected, reused))
}
impl RunArchive {
    /// Resolve the one standalone execution that still has raw results.
    /// The current store is implied, as for the runtime reuse_from declaration.
    pub fn reuse_source(&self) -> io::Result<serde_json::Value> {
        let m = self.manifest();
        if m.kind != "study" {
            return Err(io::Error::other("select a standalone study for reuse"));
        }
        let paths = m
            .artifacts
            .keys()
            .filter(|key| key.starts_with("executions/study/") && !m.removed.contains(key))
            .filter_map(|k| k.split_once("/raw/").map(|v| v.0))
            .collect::<BTreeSet<_>>();
        if paths.len() != 1 || !m.removed.is_empty() {
            return Err(io::Error::other("expected one unsealed study execution"));
        }
        Ok(
            serde_json::json!({"kind":"run","run_id":m.run_id,"execution":format!("{}/raw",paths.first().unwrap())}),
        )
    }

    /// Verify active task receipts and resolve committed processed products.
    /// Reused source trees may also contain inactive, superseded products.
    pub fn results(&self) -> io::Result<Results<'_>> {
        let m = self.manifest();
        if m.outcome != crate::protocol::Outcome::Completed {
            return Err(io::Error::other("run has not completed successfully"));
        }
        let mut tasks = Vec::new();
        let mut selected = BTreeSet::new();
        for (key, reference) in &m.artifacts {
            if reference.role != ArtifactRole::Record
                || !key.starts_with("executions/")
                || key.contains("/reuse/")
                || !key.ends_with("/workflow-result.json")
            {
                continue;
            }
            let receipt: Receipt = serde_json::from_reader(self.reader(key)?)?;
            if receipt.format != "scientific-workflow-task-result.v4" {
                return Err(io::Error::other("unsupported receipt format"));
            }
            let (output, reused) = selection(&m.run_id, key, &receipt.output_directory)?;
            for (path, (digest, bytes)) in receipt.outputs {
                let rel = Path::new(&path)
                    .strip_prefix(&receipt.output_directory)
                    .map_err(io::Error::other)?
                    .to_str()
                    .ok_or_else(|| io::Error::other("non-UTF8 product path"))?;
                validate_key(rel)?;
                let file = format!("{output}/{rel}");
                if m.removed.contains(&file) {
                    continue;
                }
                let a = self.artifact(&file)?;
                if a.sha256 != digest || a.bytes != bytes {
                    return Err(io::Error::other(format!(
                        "receipt differs from inventory for {file}"
                    )));
                }
                if a.role == ArtifactRole::Processed {
                    selected.insert(file);
                }
            }
            tasks.push(TaskResult {
                identity: receipt.identity,
                configuration: receipt.configuration,
                receipt: key.clone(),
                output,
                reused,
            });
        }
        let products = selected
            .iter()
            .map(|key| self.artifact(key))
            .collect::<io::Result<_>>()?;
        Ok(Results {
            archive: self,
            tasks,
            products,
        })
    }
}
impl<'a> Results<'a> {
    /// Receipts selected by this run, excluding archived ancestors.
    pub fn tasks(&self) -> &[TaskResult] {
        &self.tasks
    }
    /// Portable inventory with source run, task scope, provenance and digests.
    pub fn manifest(&self) -> serde_json::Value {
        serde_json::json!({"run_id":self.archive.manifest().run_id,"tasks":self.tasks,"reused":self.reused(),"products":self.products})
    }
    /// Count tasks whose output came from another execution.
    pub fn reused(&self) -> usize {
        self.tasks.iter().filter(|r| r.reused).count()
    }
    /// Iterate selected descriptors in logical path order.
    pub fn processed(&self) -> impl ExactSizeIterator<Item = &'a ArtifactRef> + '_ {
        self.products.iter().copied()
    }
    /// Export a new, flat directory of verified files. Reject duplicate names
    /// before writing. A failed read never leaves a partially published directory.
    pub fn export_to(&self, destination: &Path) -> io::Result<()> {
        if destination.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "destination exists",
            ));
        }
        let mut files = BTreeMap::new();
        for p in &self.products {
            let name = Path::new(&p.key)
                .file_name()
                .ok_or_else(|| io::Error::other("missing product name"))?;
            if files.insert(name, &p.key).is_some() {
                return Err(io::Error::other(
                    "duplicate product filename, use processed() for scoped access",
                ));
            }
        }
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let temp = tempfile::Builder::new()
            .prefix(".workflow-export-")
            .tempdir_in(parent)?;
        for (name, key) in files {
            let mut file = fs::File::create_new(temp.path().join(name))?;
            io::copy(&mut self.archive.reader(key)?, &mut file)?;
        }
        fs::rename(temp.path(), destination)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipt_scope_survives_member_reuse() -> io::Result<()> {
        let key = "executions/m/child/executions/study/a/workflow-result.json";
        let (path, reused) = selection("parent", key, "/tmp/child/reuse/from/raw/task")?;
        assert!(reused);
        assert_eq!(path, "executions/m/child/reuse/from/raw/task");
        let (_, reused) = selection("parent", key, "/tmp/child/executions/study/a")?;
        assert!(!reused);
        assert!(selection("parent", key, "/tmp/child/reuse/../b").is_err());
        assert!(selection("parent", key, "/tmp/child/executions/study/b").is_err());
        Ok(())
    }
}
