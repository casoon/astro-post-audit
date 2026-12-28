use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use crate::report::{self, Finding};

#[derive(Debug, Serialize, Deserialize)]
struct BaselineEntry {
    rule_id: String,
    file: String,
    #[serde(default)]
    selector: String,
    /// Tells findings with the same rule, file and selector apart. Missing in files
    /// written before 0.16.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    message: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct BaselineFile {
    version: u32,
    findings: Vec<BaselineEntry>,
}

/// Write the current findings to `path` as a baseline file. Returns the count written.
pub fn write(findings: &[Finding], path: &str) -> Result<usize> {
    let entries: Vec<BaselineEntry> = findings
        .iter()
        .map(|f| BaselineEntry {
            rule_id: f.rule_id.clone(),
            file: report::datei_von(f).to_string(),
            selector: f.location.selector.clone().unwrap_or_default(),
            message: f.message.clone(),
        })
        .collect();
    let count = entries.len();
    let file = BaselineFile {
        version: 1,
        findings: entries,
    };
    report::write_file(path, &serde_json::to_string_pretty(&file)?)?;
    Ok(count)
}

/// Rule id, file and selector of a finding.
type Key = (String, String, String);

/// The findings recorded in a baseline file. Every entry stands for one finding: a
/// second problem of the same rule at the same place is new.
pub struct Baseline {
    /// Per key the comparable messages of the entries not used up yet.
    known: HashMap<Key, Vec<String>>,
}

impl Baseline {
    /// Load the baseline at `path`; `None` if the file does not exist yet.
    pub fn load(path: &str) -> Result<Option<Self>> {
        if !Path::new(path).exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(path)?;
        let baseline: BaselineFile = serde_json::from_str(&raw)?;
        // Eine committete Baseline kann noch die alten Kennungen tragen. Sie wird
        // beim Einlesen uebersetzt, nicht beim Schreiben -- geschrieben wird
        // ausschliesslich neu.
        let mut known: HashMap<Key, Vec<String>> = HashMap::new();
        for e in baseline.findings {
            for kennung in crate::rule_ids::beide_kennungen(&e.rule_id, "baseline file") {
                known
                    .entry((kennung, e.file.clone(), e.selector.clone()))
                    .or_default()
                    .push(comparable(&e.message));
            }
        }
        Ok(Some(Self { known }))
    }

    /// Drop the recorded findings; each entry suppresses one. Entries with the same
    /// message go first, so what remains is the finding that was added.
    pub fn suppress(&mut self, findings: &mut Vec<Finding>) {
        findings.retain(|f| !self.take(f, |known, message| known == message));
        findings.retain(|f| !self.take(f, |_, _| true));
    }

    /// Use up one matching entry. An entry without a selector covers any selector.
    fn take(&mut self, finding: &Finding, matches: impl Fn(&str, &str) -> bool) -> bool {
        let message = comparable(&finding.message);
        let file = report::datei_von(finding);
        let selector = finding.location.selector.as_deref().unwrap_or_default();
        [selector, ""].into_iter().any(|selector| {
            let key = (
                finding.rule_id.clone(),
                file.to_string(),
                selector.to_string(),
            );
            let Some(entries) = self.known.get_mut(&key) else {
                return false;
            };
            let Some(i) = entries.iter().position(|known| matches(known, &message)) else {
                return false;
            };
            entries.swap_remove(i);
            true
        })
    }
}

/// A message without what changes from build to build: numbers (lines, counts) and the
/// hashes in asset names.
fn comparable(message: &str) -> String {
    static HASH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\.[\w-]{8}(_\w+)?\.").expect("valid regex"));
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").expect("valid regex"));
    let message = HASH.replace_all(message, ".");
    NUMBER.replace_all(&message, "0").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_numbers_and_asset_hashes_do_not_matter() {
        assert_eq!(comparable("at line 12:3: x"), comparable("at line 9:14: x"));
        assert_eq!(
            comparable("'/_astro/hero.C5SGy5oD_Z1abc.webp' missing"),
            comparable("'/_astro/hero.D-aa0_Zx_Q2.webp' missing")
        );
        assert_ne!(
            comparable("'/a.png' missing"),
            comparable("'/b.png' missing")
        );
    }
}
