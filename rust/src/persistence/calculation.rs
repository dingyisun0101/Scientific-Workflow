//! Durable calculation envelopes. The receipt commits the whole task.
use serde::Serialize;
use serde_json::Value;
use std::{
    io::{BufWriter, Write},
    path::Path,
};

pub(crate) const RESULT_FORMAT: &str = "scientific-workflow-calculation.v1";

#[derive(Serialize)]
pub(crate) struct CalculationResult<'a> {
    pub format: &'static str,
    pub workload: &'a str,
    pub task: &'a str,
    pub member: &'a str,
    pub index: usize,
    pub seeds: Option<Value>,
    pub compute: Option<Value>,
    pub value: &'a dyn erased_serde::Serialize,
}

impl CalculationResult<'_> {
    pub(crate) fn write(&self, directory: &Path) -> crate::UnitResult {
        std::fs::create_dir_all(directory)?;
        let path = directory.join("result.json");
        let mut writer = BufWriter::new(super::fs::create_new_file(
            &path,
            "create calculation result",
        )?);
        serde_json::to_writer(&mut writer, self)?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        super::fs::sync_directory(directory, "commit calculation result")?;
        Ok(())
    }
}
