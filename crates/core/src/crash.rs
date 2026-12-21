//! Keeping one plugin's crash to itself. Everything a plugin runs (a checker rule, a hook, a
//! command, an action...) is called through [`catch`], so a panic in it becomes an ordinary error
//! and the rest of the run carries on.
//!
//! The web build can't catch a panic (WebAssembly aborts); there this only calls through.

/// Run `f`; a panic in it is `Err` with the panic's message.
///
/// Whatever `f` was changing may be half-changed after a crash: the caller drops it or puts it
/// back (an open change goes back to its [`mark`](crate::ops::Ops::mark)).
pub fn catch<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| {
        e.downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| e.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic".into())
    })
}

/// [`catch`] for something that can already fail: a crash becomes one more error, naming `what`
/// crashed (`the command 'kin'`).
pub fn caught<R>(what: &str, f: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    catch(f).unwrap_or_else(|why| Err(format!("{what} crashed ({why})")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_an_error_with_its_message() {
        assert_eq!(catch(|| 1), Ok(1));
        assert_eq!(catch(|| -> () { panic!("plain") }), Err("plain".into()));
        let n = 3;
        assert_eq!(
            caught("the thing", || -> Result<(), String> { panic!("no {n}") }),
            Err("the thing crashed (no 3)".into())
        );
        assert_eq!(
            caught("the thing", || Err::<(), _>("said no".into())),
            Err("said no".into())
        );
    }
}
