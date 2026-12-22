//! Who may ask the service for what.

use hu_fix::Approval;

/// What Windows says about the program on the other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caller {
    pub rights: Rights,
    /// Whether it runs as the person who is signed in to the screen it runs on.
    /// This is false for a program started as another user, a scheduled task of
    /// someone who isn't there, or a service.
    pub signed_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rights {
    /// An account that isn't an administrator.
    Standard,
    /// An administrator's program that runs without administrator rights, which
    /// is how programs normally run.
    Administrator,
    /// It has administrator rights already. It could change everything without
    /// Hüter.
    Elevated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Apply,
    Undo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    /// Allow it once an administrator has said yes to Windows' prompt.
    Ask,
    Refuse,
}

impl Caller {
    /// Whether the service answers it at all.
    pub fn is_welcome(self) -> bool {
        self.signed_in || self.rights == Rights::Elevated
    }

    pub fn may_change(self, approval: Approval, way: Way) -> Verdict {
        if !self.is_welcome() {
            return Verdict::Refuse;
        }
        match (self.rights, approval, way) {
            (Rights::Elevated, _, _) => Verdict::Allow,
            // The settings belong to everyone who uses the PC.
            (Rights::Standard, _, _) => Verdict::Ask,
            (Rights::Administrator, Approval::Never, _)
            | (Rights::Administrator, Approval::ToUndo, Way::Apply) => Verdict::Allow,
            (Rights::Administrator, Approval::ToUndo, Way::Undo)
            | (Rights::Administrator, Approval::Always, _) => Verdict::Ask,
        }
    }

    /// Whether it can approve the request of another program.
    pub fn may_approve(self) -> bool {
        self.rights == Rights::Elevated
    }
}
