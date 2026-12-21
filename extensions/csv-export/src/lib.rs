//! An example Lorewright exporter: `lorewright export csv --out <dir>` writes one CSV file per
//! trait (`Character.csv`, `Settlement.csv`...), a row per note and a column per field.
//!
//! Options: `--opt text=yes` adds each note's text as a last column.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_extension_api::{self as lw, Extension, OutFile, bundle::Bundle};

struct CsvExport;

/// One CSV cell: quoted when it holds a comma, quote or line break.
fn cell(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn row(cells: impl IntoIterator<Item = String>) -> String {
    let mut line = cells.into_iter().map(|c| cell(&c)).collect::<Vec<_>>().join(",");
    line.push_str("\r\n");
    line
}

/// A file name for a trait, keeping only what is safe on every system.
fn file_name(t: &str) -> String {
    let s: String = t
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{s}.csv")
}

impl Extension for CsvExport {
    fn new() -> Self {
        CsvExport
    }

    fn run_export(
        &self,
        exporter: &str,
        bundle: &Bundle,
        options: &BTreeMap<String, String>,
    ) -> Result<Vec<OutFile>, String> {
        if exporter != "csv" {
            return Err(format!("no exporter called '{exporter}'"));
        }
        let with_text = options
            .get("text")
            .is_some_and(|v| matches!(v.as_str(), "yes" | "true" | "1"));
        let mut files = Vec::new();
        for t in &bundle.traits {
            let notes: Vec<_> = bundle.notes.iter().filter(|n| n.traits.contains(t)).collect();
            let columns: BTreeSet<&String> = notes.iter().flat_map(|n| n.fields.keys()).collect();
            let mut csv = row(["name".to_string(), "path".to_string()]
                .into_iter()
                .chain(columns.iter().map(|c| c.to_string()))
                .chain(with_text.then(|| "text".to_string())));
            for n in &notes {
                csv.push_str(&row([n.name.clone(), n.path.clone()]
                    .into_iter()
                    .chain(columns.iter().map(|c| n.field(c).unwrap_or_default()))
                    .chain(with_text.then(|| n.text.clone()))));
            }
            files.push(OutFile::new(file_name(t), csv));
        }
        lw::log(&format!(
            "{} notes into {} CSV files ({} audience)",
            bundle.notes.len(),
            files.len(),
            bundle.audience
        ));
        Ok(files)
    }
}

lw::register_extension!(CsvExport);
