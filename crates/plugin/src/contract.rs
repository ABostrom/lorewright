//! Contracts: what plugins do for one another, without knowing each other.
//!
//! A contract is a name, a version and some functions that take and answer plain data. It lives in
//! a small crate of its own, belonging to no plugin:
//!
//! ```
//! # use lorewright_plugin::contract::{Contract, Function, Problem, Seat};
//! #[derive(serde::Serialize, serde::Deserialize)]
//! pub struct Greeting { pub note: String }
//!
//! pub const GREET: Function<Greeting, String> = Function::new("greeter.hello", "1.0", "greet");
//!
//! // One plugin provides it (`Plugin::contracts`):
//! let mine = Contract::new("greeter.hello", "1.0", "Says hello to a note")
//!     .answer(&GREET, |_, g| Ok(format!("Hello {}", g.note)));
//!
//! // Another asks, and carries on without when nobody does:
//! let vault = lorewright_core::Vault::empty();
//! let seat = Seat::new(&vault, None);
//! let ask = Greeting { note: "Edda".into() };
//! assert_eq!(GREET.ask(&seat, &ask), Err(Problem::Unavailable));
//! # assert_eq!(mine.name, "greeter.hello");
//! ```
//!
//! What crosses is JSON, so the two plugins may be built apart, by different people, in different
//! languages, and a field added to a contract's data doesn't break a plugin built before it: give
//! new fields `#[serde(default)]`, and never change what one means. A provider works from the vault
//! as the asker sees it: cut to the same reader.
//!
//! By convention a contract has one provider: the one the vault chooses (`[contracts]` in
//! `.lorewright/plugins.toml`), or else the first that is on. [`Function::ask_all`] asks every provider
//! instead, for contracts such as "what have you to add to this page?".

use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::{Arc, OnceLock};

use lorewright_core::visibility::Trust;
use lorewright_core::{Schema, Vault};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// What an answer is worked out from.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Seat<'a> {
    pub vault: &'a Vault,
    pub schema: Option<&'a Schema>,
    /// Who will read the result.
    pub reader: Trust,
    /// The user asked to see what would happen: a provider that writes, sends or publishes says what
    /// it would do, or refuses.
    pub dry_run: bool,
}

impl<'a> Seat<'a> {
    /// For a reader who may see everything.
    pub fn new(vault: &'a Vault, schema: Option<&'a Schema>) -> Self {
        Seat {
            vault,
            schema,
            reader: Trust::Full,
            dry_run: false,
        }
    }

    pub fn reader(self, reader: Trust) -> Self {
        Seat { reader, ..self }
    }

    pub fn dry_run(self, dry_run: bool) -> Self {
        Seat { dry_run, ..self }
    }
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// No plugin that is on provides it: an ordinary answer, to carry on without.
    Unavailable,
    Failed(String),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::Unavailable => write!(f, "no plugin that is on does this"),
            Problem::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Problem {}

type Answer = Arc<dyn Fn(&Seat, &str, &str) -> Result<String, Problem> + Send + Sync>;

/// A contract as one plugin provides it.
#[derive(Clone)]
pub struct Contract {
    /// `<whose>.<what>`: `lorewright.kin`.
    pub name: &'static str,
    /// `major.minor`: a new minor adds functions or fields, a new major may change them.
    pub version: &'static str,
    /// One line on what it does.
    pub about: &'static str,
    functions: Vec<(&'static str, Answer)>,
    rest: Option<Answer>,
}

impl Contract {
    pub fn new(name: &'static str, version: &'static str, about: &'static str) -> Self {
        Contract {
            name,
            version,
            about,
            functions: Vec::new(),
            rest: None,
        }
    }

    /// How this plugin answers one of its functions.
    pub fn answer<A: DeserializeOwned + 'static, R: Serialize + 'static>(
        mut self,
        function: &Function<A, R>,
        f: impl Fn(&Seat, A) -> Result<R, String> + Send + Sync + 'static,
    ) -> Self {
        assert_eq!(function.contract, self.name, "a function of another contract");
        let name = function.name;
        let run = move |seat: &Seat, _: &str, json: &str| {
            let ask = serde_json::from_str(json).map_err(|e| Problem::Failed(format!("{name}: {e}")))?;
            let answer = f(seat, ask).map_err(Problem::Failed)?;
            serde_json::to_string(&answer).map_err(|e| Problem::Failed(e.to_string()))
        };
        self.functions.push((name, Arc::new(run)));
        self
    }

    /// Answer every other function with `f`, which gets its name and the JSON: for a host that
    /// passes the question on.
    pub fn pass_on(
        mut self,
        f: impl Fn(&Seat, &str, &str) -> Result<String, Problem> + Send + Sync + 'static,
    ) -> Self {
        self.rest = Some(Arc::new(f));
        self
    }

    /// Whether it is `contract` in a version that will do where `version` is wanted: the same major
    /// one, and no older.
    fn serves(&self, contract: &str, version: &str) -> bool {
        fn parts(v: &str) -> Option<(u32, u32)> {
            let (major, minor) = v.split_once('.').unwrap_or((v, "0"));
            Some((major.parse().ok()?, minor.parse().ok()?))
        }
        self.name == contract
            && match (parts(self.version), parts(version)) {
                (Some(have), Some(want)) => have.0 == want.0 && have.1 >= want.1,
                _ => false,
            }
    }

    /// Answer in JSON. A function this provider doesn't have is unavailable; one that crashes
    /// has failed.
    pub fn run(&self, seat: &Seat, function: &str, json: &str) -> Result<String, Problem> {
        let f = self
            .functions
            .iter()
            .find(|(n, _)| *n == function)
            .map(|(_, f)| f)
            .or(self.rest.as_ref())
            .ok_or(Problem::Unavailable)?;
        lorewright_core::crash::catch(|| f(seat, function, json))
            .unwrap_or_else(|why| Err(Problem::Failed(format!("{} crashed: {why}", self.name))))
    }
}

/// A contract a plugin asks others for, and what for: shown to the user, and in the sandbox the only
/// ones it may ask. It must do without when there is no provider ([`Problem::Unavailable`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub contract: &'static str,
    /// The oldest version that has what it needs.
    pub version: &'static str,
    pub about: &'static str,
}

/// One function of a contract: its name, with the types it takes and gives.
pub struct Function<A, R> {
    contract: &'static str,
    version: &'static str,
    name: &'static str,
    types: PhantomData<fn(A) -> R>,
}

impl<A: Serialize, R: DeserializeOwned> Function<A, R> {
    /// `version`: the contract's (`1.2`) that has this function as it is described here. A provider of
    /// another major version, or an older minor one, isn't asked.
    pub const fn new(contract: &'static str, version: &'static str, name: &'static str) -> Self {
        Function {
            contract,
            version,
            name,
            types: PhantomData,
        }
    }

    /// What [`crate::Plugin::uses`] says of it: `about` is what the plugin does with the answer.
    pub const fn used(&self, about: &'static str) -> Use {
        Use {
            contract: self.contract,
            version: self.version,
            about,
        }
    }

    /// Ask the vault's provider.
    pub fn ask(&self, seat: &Seat, args: &A) -> Result<R, Problem> {
        let json = self.words(args)?;
        self.read(&ask(seat, self.contract, self.version, self.name, &json)?)
    }

    /// Ask every provider: each one's plugin and answer, in plugin order. One that fails is left out
    /// and reported (`lorewright hooks`).
    pub fn ask_all(&self, seat: &Seat, args: &A) -> Vec<(String, R)> {
        let Ok(json) = self.words(args) else {
            return Vec::new();
        };
        ask_all(seat, self.contract, self.version, self.name, &json)
            .into_iter()
            .filter_map(|(plugin, json)| match self.read(&json) {
                Ok(r) => Some((plugin, r)),
                Err(e) => {
                    lorewright_core::hook::note_trouble(self.contract, &plugin, e.to_string());
                    None
                }
            })
            .collect()
    }

    fn words(&self, args: &A) -> Result<String, Problem> {
        serde_json::to_string(args).map_err(|e| Problem::Failed(e.to_string()))
    }

    fn read(&self, json: &str) -> Result<R, Problem> {
        serde_json::from_str(json).map_err(|e| {
            Problem::Failed(format!(
                "{}.{} answered in a shape this plugin doesn't know: {e}",
                self.contract, self.name
            ))
        })
    }
}

/// Where questions go that no plugin here answers: set by the kit inside the sandbox, to reach the
/// plugins outside it.
pub trait Outside: Send + Sync {
    fn ask(&self, contract: &str, version: &str, function: &str, json: &str) -> Result<String, Problem>;
    fn ask_all(&self, contract: &str, version: &str, function: &str, json: &str) -> Vec<(String, String)>;
}

static OUTSIDE: OnceLock<Box<dyn Outside>> = OnceLock::new();

/// Send questions out of here. Once per process; later calls are ignored.
pub fn set_outside(outside: Box<dyn Outside>) {
    let _ = OUTSIDE.set(outside);
}

thread_local! {
    /// The questions being answered on this thread, outermost first.
    static ASKING: RefCell<Vec<(&'static str, String)>> = const { RefCell::new(Vec::new()) };
}

/// Ask one provider with no loop back to itself: a contract that ends up asking the same function
/// of the same plugin again fails instead of going round for ever.
fn once(
    plugin: &'static str,
    c: &Contract,
    seat: &Seat,
    function: &str,
    json: &str,
) -> Result<String, Problem> {
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            ASKING.with(|a| a.borrow_mut().pop());
        }
    }
    let this = (plugin, format!("{}.{function}", c.name));
    if ASKING.with(|a| a.borrow().contains(&this)) {
        return Err(Problem::Failed(format!(
            "{} of {plugin} is needed to answer itself",
            this.1
        )));
    }
    ASKING.with(|a| a.borrow_mut().push(this));
    let _done = Done;
    c.run(seat, function, json)
}

/// [`Function::ask`] in JSON, for a host passing it on.
pub fn ask(
    seat: &Seat,
    contract: &str,
    version: &str,
    function: &str,
    json: &str,
) -> Result<String, Problem> {
    if let Some(offers) = crate::offers()
        && let Some((plugin, c)) = offers.contracts.iter().find(|(_, c)| c.serves(contract, version))
    {
        let vault = lorewright_core::visibility::for_reader(seat.vault, seat.reader);
        let seat = Seat {
            vault: &vault,
            ..*seat
        };
        return once(plugin, c, &seat, function, json);
    }
    match OUTSIDE.get() {
        Some(o) => o.ask(contract, version, function, json),
        None => Err(Problem::Unavailable),
    }
}

/// [`Function::ask_all`] in JSON.
pub fn ask_all(
    seat: &Seat,
    contract: &str,
    version: &str,
    function: &str,
    json: &str,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let vault = lorewright_core::visibility::for_reader(seat.vault, seat.reader);
    let cut = Seat {
        vault: &vault,
        ..*seat
    };
    for (plugin, c) in crate::offers().iter().flat_map(|o| &o.contracts) {
        if !c.serves(contract, version) {
            continue;
        }
        match once(plugin, c, &cut, function, json) {
            Ok(answer) => out.push((plugin.to_string(), answer)),
            Err(Problem::Unavailable) => {}
            Err(Problem::Failed(why)) => lorewright_core::hook::note_trouble(contract, plugin, why),
        }
    }
    if let Some(o) = OUTSIDE.get() {
        out.extend(o.ask_all(contract, version, function, json));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Info, Kind, Plugin, Plugins, Settings};

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Of {
        note: String,
        #[serde(default)]
        depth: u32,
    }
    const KIN: Function<Of, Vec<String>> = Function::new("test.kin", "1.0", "of");
    const LATER: Function<Of, Vec<String>> = Function::new("test.kin", "1.0", "later");
    /// The same function, as a plugin that expects another answer has it.
    const MISREAD: Function<Of, u32> = Function::new("test.kin", "1.0", "of");

    struct Provider(&'static str);
    impl Plugin for Provider {
        fn info(&self) -> Info {
            Info {
                id: self.0,
                name: self.0,
                about: "",
                kind: Kind::Tool,
                on_by_default: true,
                experimental: false,
            }
        }
        fn contracts(&self) -> Vec<Contract> {
            let id = self.0;
            vec![
                Contract::new("test.kin", "1.0", "").answer(&KIN, move |seat, of| match of.note.as_str() {
                    "loop" => KIN.ask(seat, &of).map_err(|e| e.to_string()),
                    "crash" => panic!("on purpose"),
                    n => Ok(vec![format!("{id}: {n} at {}", of.depth)]),
                }),
            ]
        }
    }
    static ONE: Provider = Provider("one");
    static TWO: Provider = Provider("two");

    fn of(note: &str) -> Of {
        Of {
            note: note.into(),
            depth: 2,
        }
    }

    #[test]
    fn the_first_provider_that_is_on_answers() {
        let vault = Vault::empty();
        let seat = Seat::new(&vault, None);
        let plugins = Plugins::new(vec![&ONE, &TWO]);
        let ask = |s: &Settings, note: &str| plugins.installed(s, None).with(|| KIN.ask(&seat, &of(note)));
        let mut s = Settings::default();
        assert_eq!(ask(&s, "Edda").unwrap(), ["one: Edda at 2"]);
        plugins.installed(&s, None).with(|| {
            let all = KIN.ask_all(&seat, &of("Edda"));
            assert_eq!(
                all.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(),
                ["one", "two"]
            );
            // Data from before a field was added is still read.
            let old = super::ask(&seat, "test.kin", "1.0", "of", r#"{"note":"Edda"}"#);
            assert_eq!(old.unwrap(), r#"["one: Edda at 0"]"#);
            // Asking for what a provider hasn't got, or misreading its answer, is no crash.
            assert_eq!(LATER.ask(&seat, &of("Edda")), Err(Problem::Unavailable));
            assert!(matches!(MISREAD.ask(&seat, &of("Edda")), Err(Problem::Failed(_))));
        });
        s.set(&ONE.info(), false);
        assert_eq!(ask(&s, "Edda").unwrap(), ["two: Edda at 2"]);
        s.set(&TWO.info(), false);
        assert_eq!(ask(&s, "Edda"), Err(Problem::Unavailable));
    }

    #[test]
    fn a_provider_must_be_new_enough_and_of_the_same_major() {
        let c = Contract::new("test.kin", "2.3", "");
        for (want, will_do) in [
            ("2.0", true),
            ("2.3", true),
            ("2.4", false),
            ("1.0", false),
            ("3.0", false),
        ] {
            assert_eq!(c.serves("test.kin", want), will_do, "{want}");
        }
        assert!(!c.serves("test.other", "2.3"));
    }

    #[test]
    fn the_vault_chooses_its_provider() {
        let vault = Vault::empty();
        let seat = Seat::new(&vault, None);
        let mut s = Settings::default();
        s.contracts.insert("test.kin".into(), "two".into());
        let ask = |s: &Settings| {
            let p = Plugins::new(vec![&ONE, &TWO]);
            p.installed(s, None).with(|| KIN.ask(&seat, &of("Edda")).unwrap())
        };
        assert_eq!(ask(&s), ["two: Edda at 2"]);
        // One that is off, or was never there, leaves it to the others.
        s.set(&TWO.info(), false);
        assert_eq!(ask(&s), ["one: Edda at 2"]);
    }

    #[test]
    fn a_loop_or_a_crash_is_only_a_failed_answer() {
        let vault = Vault::empty();
        let seat = Seat::new(&vault, None);
        Plugins::new(vec![&ONE])
            .installed(&Settings::default(), None)
            .with(|| {
                let why = KIN.ask(&seat, &of("loop")).unwrap_err().to_string();
                assert!(why.contains("needed to answer itself"), "{why}");
                assert!(KIN.ask(&seat, &of("crash")).is_err());
                assert!(KIN.ask(&seat, &of("Edda")).is_ok(), "and nothing is left behind");
            });
    }
}
