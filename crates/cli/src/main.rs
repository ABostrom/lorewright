//! `lorewright check`: the same report as `scripts/check_vault.py`, driven by `.types/`.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use lorewright_core::{Schema, Vault, check};

#[derive(Parser)]
#[command(name = "lorewright", about = "Typed Markdown vault tools")]
struct Cli {
    /// The vault's repo root (holds docs/ and .types/).
    #[arg(long, default_value = ".")]
    root: PathBuf,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Check notes against the trait schemas.
    Check {
        /// Counts only.
        #[arg(long)]
        summary: bool,
        /// Only findings whose path contains this text.
        #[arg(long, default_value = "")]
        only: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Check { summary, only } => {
            let schema = match Schema::load(&cli.root.join(".types")) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let vault = match Vault::open(&cli.root) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            let findings = check(&vault, &schema);
            let mut total = 0;
            for kind in lorewright_core::check::ORDER {
                let items: Vec<_> = findings
                    .get(kind)
                    .into_iter()
                    .flatten()
                    .filter(|f| f.rel.contains(&only))
                    .collect();
                total += items.len();
                if items.is_empty() {
                    continue;
                }
                println!("\n## {kind} ({})", items.len());
                if summary {
                    continue;
                }
                for f in items {
                    println!("- {}: {}", f.rel, f.message);
                }
            }
            let typed = vault.notes.iter().filter(|n| !n.components.is_empty()).count();
            println!(
                "\n{} notes, {typed} with components, {total} findings",
                vault.notes.len()
            );
            if total > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}
