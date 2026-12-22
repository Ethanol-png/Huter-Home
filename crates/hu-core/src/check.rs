use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::{Area, Finding, Module, Status, TextRef};

/// Something Hüter looks at. A check only reads. Anything that changes the PC
/// is a [`crate::Fix`], and runs only after the person approves it.
pub trait Check: Send + Sync {
    /// Stable name, and the `id` of the finding it returns.
    fn id(&self) -> &str;
    fn module(&self) -> Module;
    fn area(&self) -> Area;
    /// Looks, and says what it saw. If a setting can't be read, return
    /// [`Status::Unknown`], never [`Status::Good`].
    fn run(&self) -> Finding;
}

/// Runs every check in order. A check that panics becomes an
/// [`Status::Unknown`] finding, so one broken check can't hide the others or
/// pass for a good result.
pub fn run_checks(checks: &[Box<dyn Check>]) -> Vec<Finding> {
    checks
        .iter()
        .map(|check| {
            catch_unwind(AssertUnwindSafe(|| check.run())).unwrap_or_else(|_| {
                Finding::new(
                    check.id(),
                    check.module(),
                    check.area(),
                    Status::Unknown,
                    TextRef::new("core.check-failed"),
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str, bool);

    impl Check for Fake {
        fn id(&self) -> &str {
            self.0
        }
        fn module(&self) -> Module {
            Module::Protect
        }
        fn area(&self) -> Area {
            Area::Protection
        }
        fn run(&self) -> Finding {
            assert!(!self.1, "broken on purpose");
            Finding::new(self.0, self.module(), self.area(), Status::Good, "x.good")
        }
    }

    #[test]
    fn a_broken_check_is_unknown_and_the_rest_still_run() {
        let checks: Vec<Box<dyn Check>> =
            vec![Box::new(Fake("a", true)), Box::new(Fake("b", false))];
        let findings = run_checks(&checks);
        assert_eq!(findings.len(), 2);
        assert_eq!((findings[0].id.as_str(), findings[0].status), ("a", Status::Unknown));
        assert_eq!(findings[1].status, Status::Good);
    }
}
