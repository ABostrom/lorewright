//! The plugin is ordinary Rust, so its tests need neither the sandbox nor Lorewright.

use std::collections::BTreeMap;

use csv_export::CSV_EXPORT;
use lorewright_plugin_kit::core::Vault;
use lorewright_plugin_kit::plugin::{ExportCx, Plugin, Trust};

const BUNDLE: &str = r#"{
  "traits": ["settlement", "old ruin"],
  "notes": [
    {"name": "Greyvale", "path": "Places/Greyvale.md", "traits": ["settlement"],
     "fields": {"province": "Vasir", "leadership": ["Reeve Ammon", "Edda \"Ash\" Vey"]},
     "text": "A town.\nBy the sea."},
    {"name": "Low Hold", "path": "Low Hold.md", "traits": ["settlement", "old ruin"],
     "fields": {"kind": "keep"}, "text": ""}
  ]
}"#;

fn export(options: &[(&str, &str)]) -> BTreeMap<String, String> {
    let options = options
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let vault = Vault::empty();
    let cx = ExportCx::new(&vault, None, &[], Trust::Public, BUNDLE, "csv", &options);
    let files = CSV_EXPORT.exporters()[0].call(&cx).unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    files.into_iter().map(|f| (f.path, text(f.contents))).collect()
}

#[test]
fn a_file_for_each_trait_with_a_column_for_each_field() {
    let files = export(&[]);
    assert_eq!(
        files["settlement.csv"],
        "name,path,kind,leadership,province\r\n\
         Greyvale,Places/Greyvale.md,,\"Reeve Ammon, Edda \"\"Ash\"\" Vey\",Vasir\r\n\
         Low Hold,Low Hold.md,keep,,\r\n"
    );
    assert_eq!(
        files["old_ruin.csv"],
        "name,path,kind\r\nLow Hold,Low Hold.md,keep\r\n"
    );
    assert_eq!(files.len(), 2);
}

#[test]
fn the_text_comes_when_asked_for() {
    let files = export(&[("text", "yes")]);
    assert!(files["settlement.csv"].contains(",Vasir,\"A town.\nBy the sea.\"\r\n"));
}
