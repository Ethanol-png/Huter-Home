use std::sync::{Arc, Mutex, PoisonError};

use hu_core::{ActionGroup, Needs, Risk, TextRef, UndoSupport};
use hu_fix::{About, Action, Approval, Problem, Reach, Tell};
use time::OffsetDateTime;

use crate::{FileCheck, Found, Maintenance, RECENT_SECONDS};

/// A task that ran this recently isn't run again.
const JUST_DONE_SECONDS: i64 = 60 * 60;

fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

/// None of these can be taken back, and none may be called an undo for anything.
fn task(group: ActionGroup, risk: Risk, approval: Approval, done: &str) -> About {
    About {
        group,
        risk,
        undo: UndoSupport::None,
        needs: Needs::default(),
        approval,
        done: TextRef::new(done),
    }
}

/// Windows' tools for its own files can't work while a restart is pending.
fn restart_first() -> Problem {
    Problem::failed(
        "Windows is waiting for a restart to finish an earlier change. Restart the PC, then try again",
    )
}

/// When this run of the service last did a task. Windows doesn't say afterwards
/// whether a clean-up happened.
#[derive(Default)]
struct LastRun(Mutex<Option<i64>>);

impl LastRun {
    fn read(&self) -> Option<i64> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn note(&self, done: Result<(), Problem>) -> Result<(), Problem> {
        if done.is_ok() {
            *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(now());
        }
        done
    }
}

fn just_done(at: &Option<i64>) -> bool {
    at.is_some_and(|at| now() - at < JUST_DONE_SECONDS)
}

/// Makes a restore point, unless Windows has one from the last day.
pub struct MakeRestorePoint(pub Arc<dyn Maintenance>);

impl Action for MakeRestorePoint {
    const NAME: &'static str = "windows.make-restore-point";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Option<i64>;

    fn about(&self, (): &()) -> Result<About, Problem> {
        // Only ever adds one, and at most one a day.
        Ok(task(
            ActionGroup::Settings,
            Risk::Low,
            Approval::Never,
            "maintenance.restore-point.done",
        ))
    }

    fn read(&self, (): &()) -> Result<Option<i64>, Problem> {
        self.0.newest_restore_point()
    }

    fn is_done(&self, (): &(), newest: &Option<i64>) -> bool {
        newest.is_some_and(|made| now() - made < RECENT_SECONDS)
    }

    fn apply(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        self.0.make_restore_point()
    }

    fn restore(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }
}

/// Windows' component clean-up. It can't be taken back, so Windows asks an
/// administrator every time.
pub struct CleanComponents {
    windows: Arc<dyn Maintenance>,
    last: LastRun,
}

impl CleanComponents {
    pub fn new(windows: Arc<dyn Maintenance>) -> Self {
        Self { windows, last: LastRun::default() }
    }
}

impl Action for CleanComponents {
    const NAME: &'static str = "windows.clean-components";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Option<i64>;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(task(
            ActionGroup::Cleanup,
            Risk::Medium,
            Approval::Always,
            "maintenance.components.done",
        ))
    }

    fn read(&self, (): &()) -> Result<Option<i64>, Problem> {
        Ok(self.last.read())
    }

    fn is_done(&self, (): &(), last: &Option<i64>) -> bool {
        just_done(last)
    }

    fn apply(&self, params: &(), before: &Option<i64>) -> Result<(), Problem> {
        self.apply_telling(params, before, &|_| ())
    }

    fn apply_telling(&self, (): &(), _: &Option<i64>, tell: Tell<'_>) -> Result<(), Problem> {
        if self.windows.restart_pending()? {
            return Err(restart_first());
        }
        self.last.note(self.windows.clean_components(tell))
    }

    fn restore(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }

    fn interrupted(&self, (): &()) -> Option<TextRef> {
        Some(TextRef::new("maintenance.components.cut-off"))
    }
}

/// Empties the downloaded updates that Windows keeps to share. It fills again by
/// itself.
pub struct ClearDownloads {
    windows: Arc<dyn Maintenance>,
    last: LastRun,
}

impl ClearDownloads {
    pub fn new(windows: Arc<dyn Maintenance>) -> Self {
        Self { windows, last: LastRun::default() }
    }
}

impl Action for ClearDownloads {
    const NAME: &'static str = "windows.clear-update-downloads";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Option<i64>;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(task(ActionGroup::Cleanup, Risk::Low, Approval::Never, "maintenance.downloads.done"))
    }

    fn read(&self, (): &()) -> Result<Option<i64>, Problem> {
        Ok(self.last.read())
    }

    fn is_done(&self, (): &(), last: &Option<i64>) -> bool {
        just_done(last)
    }

    fn apply(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        self.last.note(self.windows.clear_downloads())
    }

    fn restore(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }

    fn interrupted(&self, (): &()) -> Option<TextRef> {
        Some(TextRef::new("maintenance.downloads.cut-off"))
    }
}

/// Has Windows check its own files and replace the damaged ones.
pub struct CheckFiles {
    windows: Arc<dyn Maintenance>,
    last: LastRun,
    found: Found,
}

impl CheckFiles {
    pub fn new(windows: Arc<dyn Maintenance>, found: Found) -> Self {
        Self { windows, last: LastRun::default(), found }
    }

    fn keep(&self, result: Option<FileCheck>) {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = result;
    }
}

impl Action for CheckFiles {
    const NAME: &'static str = "windows.check-files";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Option<i64>;

    fn about(&self, (): &()) -> Result<About, Problem> {
        // Only ever puts back the files Windows was installed or updated with.
        Ok(task(ActionGroup::Cleanup, Risk::Low, Approval::Never, "maintenance.files.done"))
    }

    fn read(&self, (): &()) -> Result<Option<i64>, Problem> {
        Ok(self.last.read())
    }

    fn is_done(&self, (): &(), last: &Option<i64>) -> bool {
        just_done(last)
    }

    fn apply(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        if self.windows.restart_pending()? {
            return Err(restart_first());
        }
        // A check that fails leaves no earlier result behind.
        self.keep(None);
        self.last.note(self.windows.check_files().map(|result| self.keep(Some(result))))
    }

    fn restore(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }

    fn interrupted(&self, (): &()) -> Option<TextRef> {
        Some(TextRef::new("maintenance.files.cut-off"))
    }
}

/// Windows' own drive optimisation.
pub struct OptimizeDrives {
    windows: Arc<dyn Maintenance>,
    last: LastRun,
}

impl OptimizeDrives {
    pub fn new(windows: Arc<dyn Maintenance>) -> Self {
        Self { windows, last: LastRun::default() }
    }
}

impl Action for OptimizeDrives {
    const NAME: &'static str = "windows.optimize-drives";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Option<i64>;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(task(ActionGroup::Cleanup, Risk::Low, Approval::Never, "maintenance.drives.done"))
    }

    fn read(&self, (): &()) -> Result<Option<i64>, Problem> {
        Ok(self.last.read())
    }

    fn is_done(&self, (): &(), last: &Option<i64>) -> bool {
        just_done(last)
    }

    fn apply(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        self.last.note(self.windows.optimize_drives())
    }

    fn restore(&self, (): &(), _: &Option<i64>) -> Result<(), Problem> {
        Err(Problem::TooLate)
    }

    fn interrupted(&self, (): &()) -> Option<TextRef> {
        Some(TextRef::new("maintenance.drives.cut-off"))
    }
}
