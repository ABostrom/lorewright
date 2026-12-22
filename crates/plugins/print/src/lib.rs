//! The print plugin: provides the contract `lorewright.print` with a browser already on the computer
//! (Chrome, Chromium or Edge, run headless), so Lorewright carries no PDF library.
//!
//! It is always built in and never a package, because a package can't run programs. Plugins that
//! print, packaged or not, ask it.

mod browser;

use lorewright_plugin::contract::Contract;
use lorewright_plugin::{Info, Kind, Plugin};
use lorewright_print_api as api;

pub struct Print;

/// The plugin, for the app's and the CLI's lists.
pub static PRINT: Print = Print;

impl Plugin for Print {
    fn info(&self) -> Info {
        Info {
            id: "print",
            name: "Print",
            about: "Makes PDFs and pictures of pages for other plugins, such as Handouts, with the Chrome or Edge on this computer",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(api::NAME, api::VERSION, "HTML pages as PDFs and pictures")
                .answer(&api::PAGE, |_, page| {
                    browser::print(&page).map(|f| api::Printed::new(&f))
                }),
        ]
    }
}
