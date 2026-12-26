//! Resolve an explicit profile and operational choices before ordinary Config validation.
use crate::{
    Placement, UnitResult,
    artifact::{RunArchive, StorageLocation},
    config::read_config_json,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/// Configuration-only template. A study supplies wf_configs/study.json and
/// parameters.json. A campaign lists these directories in campaign.json.
/// The reserved program or runner value `@runner@` denotes the linked binary.
/// Use ordinary projects for external data and interpreter environments.
pub struct Project {
    source: PathBuf,
    output: PathBuf,
    runner: PathBuf,
    profile: Option<String>,
    threads: usize,
    device: Option<bool>,
    precision: Option<crate::Precision>,
    placement: Option<(Vec<String>, Placement)>,
    reuse: Option<Value>,
    parallel: bool,
}
/// Effective input kept alive until capture. Each call owns a new temporary tree.
pub struct Rendered {
    _directory: TempDir,
    input: PathBuf,
}
impl Rendered {
    /// Pass to the ordinary Workflow check or start functions.
    pub fn input(&self) -> &Path {
        &self.input
    }
    /// Expand and inspect without starting any workload.
    pub fn check(&self) -> Result<crate::CheckReport, crate::WorkflowError> {
        crate::check(self.input())
    }
    /// Start with the current executable as the linked host.
    pub fn start(&self) -> Result<crate::RunHandle, crate::WorkflowError> {
        crate::start(self.input())
    }
}
fn write(path: impl AsRef<Path>, value: &Value) -> UnitResult {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
impl Project {
    /// List member identities in declaration order without executing a runner.
    pub fn studies(source: impl AsRef<Path>) -> UnitResult<Vec<String>> {
        let doc = read_config_json(&source.as_ref().join("campaign.json"))?;
        let mut ids = Vec::new();
        for member in doc["studies"].as_array().ok_or("missing studies")? {
            let id = member["id"].as_str().ok_or("missing study id")?.to_owned();
            if !identifier(&id) || ids.contains(&id) {
                return Err("invalid or duplicate study id".into());
            }
            ids.push(id);
        }
        if ids.is_empty() {
            return Err("empty campaign".into());
        }
        Ok(ids)
    }
    /// Default to host execution, visible CPU capacity and local archives.
    pub fn new(source: impl AsRef<Path>, output: impl AsRef<Path>) -> UnitResult<Self> {
        let source = source.as_ref().canonicalize()?;
        let output = std::path::absolute(output)?;
        if output.starts_with(&source) {
            return Err("output must be outside the input tree".into());
        }
        Ok(Self {
            source,
            output,
            runner: std::env::current_exe()?,
            threads: std::thread::available_parallelism()?.get(),
            device: None,
            precision: None,
            placement: None,
            profile: None,
            reuse: None,
            parallel: false,
        })
    }
    /// Use an explicit executable for runner placeholders.
    pub fn runner(mut self, bin: impl AsRef<Path>) -> UnitResult<Self> {
        self.runner = bin.as_ref().canonicalize()?;
        Ok(self)
    }
    /// Select NAME.json instead of parameters.json where present.
    /// At least one study in the project must define the requested profile.
    pub fn profile(mut self, name: &str) -> UnitResult<Self> {
        if !identifier(name) || matches!(name, "study" | "parameters" | "runtime") {
            return Err("invalid profile identifier".into());
        }
        self.profile = Some(name.to_owned());
        Ok(self)
    }
    /// Bound each selected study by the given number of host threads.
    #[must_use]
    pub fn threads(mut self, count: std::num::NonZeroUsize) -> Self {
        self.threads = count.get();
        self
    }
    /// Permit independent numerical tasks to run concurrently when the phase
    /// does not specify its own limit. Mixed grants remain exclusive.
    #[must_use]
    pub fn parallel_sweeps(mut self) -> Self {
        self.parallel = true;
        self
    }
    /// Admit a mixed backend. Initialization and numerical placement are separate.
    #[must_use]
    pub fn mixed(mut self, require_device: bool) -> Self {
        self.device = Some(require_device);
        self
    }
    /// Explicitly override the scientific precision of each rendered study.
    /// Without an override the authored study value (default binary64) wins.
    pub fn precision(mut self, value: crate::Precision) -> Self {
        self.precision = Some(value);
        self
    }
    /// Supply a placement default for these workload names, or all if empty.
    /// Explicit authored placements always take precedence.
    #[must_use]
    pub fn placement(mut self, units: &[&str], policy: Placement) -> Self {
        self.placement = Some((units.iter().map(|u| u.to_string()).collect(), policy));
        self
    }
    /// Reuse a single archived study from this output store.
    pub fn reuse_from(mut self, id: &str) -> UnitResult<Self> {
        let location = StorageLocation::Filesystem {
            root: self.output.join("store"),
        };
        self.reuse = Some(RunArchive::open(&location, id)?.reuse_source()?);
        Ok(self)
    }
    fn runtime(&self, study: bool) -> Value {
        let limit = if study { 2u64 } else { 12u64 } << 30;
        let mut data = json!({"interface":"headless","storage":{"backend":"filesystem","root":self.output.join("store")},
            "workspace":{"root":self.output.join("workspace"),"max_bytes":limit}});
        if study {
            data["threads"] = json!(self.threads);
            data["compute"] = json!({"mode":"auto"});
            if let Some(required) = self.device {
                data["compute"]["execution"] = json!({"mode":"mixed","require_gpu":required});
            }
            data["persistence"] = json!({"chunk_target_mb":1,"queue_capacity_mb":64});
            if let Some(source) = &self.reuse {
                data["reuse_from"] = source.clone();
            }
        }
        data
    }
    fn graph(&self, graph: &mut Value) -> UnitResult {
        if let Some(precision) = self.precision {
            let study = graph.as_object_mut().ok_or("expected study object")?;
            if let Some(authored) = study.get("precision") {
                serde_json::from_value::<crate::Precision>(authored.clone())?;
            }
            study.insert("precision".into(), json!(precision));
        }
        let phases = graph
            .get_mut("phases")
            .and_then(Value::as_object_mut)
            .ok_or("missing phase map")?;
        for phase in phases.values_mut() {
            let tasks = phase
                .get_mut("tasks")
                .and_then(Value::as_array_mut)
                .ok_or("missing phase tasks")?;
            let mut numeric = false;
            for task in tasks {
                if task["program"] == "@runner@" {
                    task["program"] = json!(self.runner);
                }
                if let Some(name) = task
                    .get("calculation")
                    .or_else(|| task.get("simulation"))
                    .and_then(Value::as_str)
                {
                    numeric = true;
                    if let Some((units, policy)) = &self.placement
                        && (units.is_empty() || units.iter().any(|s| s == name))
                        && task.get("placement").is_none()
                    {
                        task["placement"] = json!(policy);
                    }
                }
            }
            if numeric
                && self.parallel
                && self.device.is_none()
                && phase.get("max_concurrency").is_none()
            {
                phase["max_concurrency"] = json!(self.threads);
            }
        }
        Ok(())
    }
    /// Render all studies or a single campaign member by ID.
    pub fn render(&self, study: Option<&str>) -> UnitResult<Rendered> {
        self.render_with(study, |_, _| Ok(()))
    }
    /// Render and attach application-specific parameters before capture.
    /// The callback sees the selected member ID and complete parameter document.
    pub fn render_with(
        &self,
        study: Option<&str>,
        mut apply: impl FnMut(&str, &mut Value) -> UnitResult,
    ) -> UnitResult<Rendered> {
        let temp = tempfile::Builder::new()
            .prefix("workflow-project-")
            .tempdir()?;
        let mut input = temp.path().to_owned();
        let mut members = Vec::new();
        let path = self.source.join("campaign.json");
        let mut matched = self.profile.is_none();
        if path.is_file() {
            if study.is_none() && self.reuse.is_some() {
                return Err("choose one study for reuse".into());
            }
            let mut doc = read_config_json(&path)?;
            let mut ids = std::collections::HashSet::new();
            let mut paths = std::collections::HashSet::new();
            for m in doc
                .get_mut("studies")
                .and_then(Value::as_array_mut)
                .ok_or("missing campaign studies")?
            {
                let id = m["id"].as_str().ok_or("missing study id")?.to_owned();
                if !identifier(&id) || !ids.insert(id.clone()) {
                    return Err("invalid or duplicate study id".into());
                }
                let rel = PathBuf::from(m["input"].as_str().ok_or("missing member input")?);
                if !paths.insert(rel.clone())
                    || rel.as_os_str().is_empty()
                    || !rel
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
                {
                    return Err("invalid member directory".into());
                }
                if let Some(profile) = &self.profile {
                    matched |= self
                        .source
                        .join(&rel)
                        .join("wf_configs")
                        .join(format!("{profile}.json"))
                        .is_file();
                }
                if m["runner"] == "@runner@" {
                    m["runner"] = json!(self.runner);
                }
                if study.is_none_or(|s| s == id) {
                    members.push((id, rel));
                }
            }
            if members.is_empty() {
                return Err("no matching study".into());
            }
            if study.is_some() {
                input = temp.path().join(&members[0].1);
            } else {
                write(temp.path().join("campaign.json"), &doc)?;
                write(temp.path().join("runtime.json"), &self.runtime(false))?;
            }
        } else {
            if study.is_some() {
                return Err("study selection requires a campaign".into());
            }
            members.push(("study".into(), PathBuf::new()));
        }
        for (id, rel) in members {
            let src = self.source.join(&rel).join("wf_configs").canonicalize()?;
            if !src.starts_with(&self.source) {
                return Err("member escapes input".into());
            }
            let dst = temp.path().join(rel).join("wf_configs");
            fs::create_dir_all(&dst)?;
            let mut graph = read_config_json(&src.join("study.json"))?;
            self.graph(&mut graph)?;
            let selected = self
                .profile
                .as_ref()
                .map(|p| src.join(format!("{p}.json")))
                .filter(|p| p.is_file());
            matched |= selected.is_some();
            let mut data =
                read_config_json(&selected.unwrap_or_else(|| src.join("parameters.json")))?;
            apply(&id, &mut data)?;
            write(dst.join("study.json"), &graph)?;
            write(dst.join("parameters.json"), &data)?;
            write(dst.join("runtime.json"), &self.runtime(true))?;
        }
        if !matched {
            return Err("project does not define this profile".into());
        }
        Ok(Rendered {
            _directory: temp,
            input,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_is_private_and_rejects_ambiguous_members() -> UnitResult {
        let temp = tempfile::tempdir()?;
        let input = temp.path().join("project");
        let cfg = input.join("a/wf_configs");
        fs::create_dir_all(&cfg)?;
        let member = json!({"id":"first","input":"a","runner":"@runner@"});
        let campaign = input.join("campaign.json");
        write(&campaign, &json!({"studies":[member]}))?;
        write(
            cfg.join("study.json"),
            &json!({"phases":{"test":{"tasks":[{"calculation":"step"}]}}}),
        )?;
        write(cfg.join("tiny.json"), &json!({"n":1}))?;
        let out = temp.path().join("out");
        let project = || Project::new(&input, &out);
        assert_eq!(Project::studies(&input)?, vec!["first"]);
        assert!(project()?.profile("../oops").is_err());
        assert!(project()?.render(Some("unknown")).is_err());
        let p = project()?
            .profile("tiny")?
            .parallel_sweeps()
            .precision(crate::Precision::Single);
        let rendered = p.render_with(Some("first"), |_, params| {
            params["n"] = json!(2);
            Ok(())
        })?;
        assert_eq!(
            read_config_json(&rendered.input().join("wf_configs/parameters.json"))?["n"],
            2
        );
        assert_eq!(read_config_json(&cfg.join("tiny.json"))?["n"], 1);
        assert_eq!(
            read_config_json(&rendered.input().join("wf_configs/study.json"))?["precision"],
            "f32"
        );
        assert!(
            read_config_json(&cfg.join("study.json"))?
                .get("precision")
                .is_none()
        );
        assert!(!out.exists());
        for other in [
            json!({"id":"second","input":"a"}),
            json!({"id":"first","input":"b"}),
            json!({"id":"other","input":"../a"}),
        ] {
            write(&campaign, &json!({"studies":[member,other]}))?;
            assert!(p.render(None).is_err());
        }
        Ok(())
    }
}
