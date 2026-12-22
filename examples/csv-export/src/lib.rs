//! An example Lorewright plugin: an exporter. `lorewright export csv --out <dir>` writes one CSV file
//! per trait (`character.csv`, `settlement.csv`...), a row per note and a column per field.
//! `--opt text=yes` adds each note's text as a last column.

use std::collections::BTreeSet;

use lorewright_plugin_kit::plugin::{ExportCx, Exporter, Info, Kind, OutFile, Plugin};
use serde_json::Value;

lorewright_plugin_kit::export!(CSV_EXPORT);
pub static CSV_EXPORT: CsvExport = CsvExport;

pub struct CsvExport;

impl Plugin for CsvExport {
    fn info(&self) -> Info {
        Info::new(
            "csv-export",
            "CSV export",
            "Exports notes as spreadsheets: one CSV file per trait, a column per field",
            Kind::Tool,
        )
    }

    fn exporters(&self) -> Vec<Exporter> {
        vec![Exporter::new(
            "csv",
            "one CSV file per trait, a row per note and a column per field (--opt text=yes adds the text)",
            &export,
        )]
    }
}

fn export(cx: &ExportCx) -> Result<Vec<OutFile>, String> {
    let with_text = matches!(
        cx.options.get("text").map(String::as_str),
        Some("yes" | "true" | "1")
    );
    // The bundle has only what the export's readers may see. Its shape is in docs/Export.md.
    let bundle: Value = serde_json::from_str(cx.bundle).map_err(|e| e.to_string())?;
    let notes = list(&bundle["notes"]);
    let files = list(&bundle["traits"]).iter().filter_map(Value::as_str).map(|t| {
        let notes: Vec<&Value> = notes
            .iter()
            .filter(|n| list(&n["traits"]).iter().any(|has| has == t))
            .collect();
        OutFile::new(file_name(t), table(&notes, with_text))
    });
    Ok(files.collect())
}

/// A row for each note, under a row of headings.
fn table(notes: &[&Value], with_text: bool) -> String {
    let fields: BTreeSet<&String> = notes
        .iter()
        .filter_map(|n| n["fields"].as_object())
        .flat_map(|f| f.keys())
        .collect();
    let mut heads = vec!["name".to_string(), "path".to_string()];
    heads.extend(fields.iter().map(|f| f.to_string()));
    heads.extend(with_text.then(|| "text".to_string()));
    let mut csv = line(&heads);
    for n in notes {
        let mut cells = vec![plain(&n["name"]), plain(&n["path"])];
        cells.extend(fields.iter().map(|f| plain(&n["fields"][f.as_str()])));
        cells.extend(with_text.then(|| plain(&n["text"])));
        csv.push_str(&line(&cells));
    }
    csv
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// A value as a reader would write it: a list with commas, and nothing for a field a note lacks.
fn plain(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

/// One line of the file. A cell is quoted when it holds a comma, a quote or a line break.
fn line(cells: &[String]) -> String {
    let quoted = cells.iter().map(|c| {
        if c.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", c.replace('"', "\"\""))
        } else {
            c.clone()
        }
    });
    quoted.collect::<Vec<_>>().join(",") + "\r\n"
}

/// A file name for a trait, with only what is safe on every system.
fn file_name(name: &str) -> String {
    let safe = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    let name: String = name.chars().map(|c| if safe(c) { c } else { '_' }).collect();
    format!("{name}.csv")
}
