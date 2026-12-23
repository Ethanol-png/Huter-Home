use std::collections::BTreeMap;
use std::sync::Arc;

use hu_core::{ActionGroup, Needs, Risk, TextRef, UndoSupport};
use hu_fix::{About, Action, Approval, Problem, Reach};
use serde::{Deserialize, Serialize};

use crate::rule::key_of;
use crate::{Kind, Pc, Profiles, Rule, Target, Verdict};

/// A change that could be used against the person, such as cutting off another
/// security program. Windows always asks for it.
fn careful(risk: Risk, done: TextRef) -> About {
    About {
        group: ActionGroup::Settings,
        risk,
        undo: UndoSupport::Full,
        needs: Needs::default(),
        approval: Approval::Always,
        done,
    }
}

fn rules_with(pc: &dyn Pc, key: &str) -> Result<Vec<Rule>, Problem> {
    let mut rules = pc.rules()?;
    rules.retain(|rule| key_of(&rule.name) == Some(key));
    rules.sort_unstable();
    Ok(rules)
}

/// Makes the rules with this key exactly these.
fn set_rules(pc: &dyn Pc, key: &str, wanted: &[Rule]) -> Result<(), Problem> {
    let now = rules_with(pc, key)?;
    for rule in now.iter().filter(|rule| !wanted.contains(rule)) {
        pc.remove(&rule.name)?;
    }
    // Removing goes by name, so look again rather than guess what is left.
    let now = rules_with(pc, key)?;
    wanted.iter().filter(|rule| !now.contains(rule)).try_for_each(|rule| pc.add(rule))
}

/// Whether the rules do what is wanted. Windows writes addresses in its own
/// way, so those are only compared as "some" and "none".
fn same_effect(now: &[Rule], wanted: &[Rule]) -> bool {
    let effect = |rules: &[Rule]| {
        let mut effect: Vec<_> = rules
            .iter()
            .map(|r| {
                let app = r.app.as_ref().map(|app| app.to_lowercase());
                (
                    r.name.to_lowercase(),
                    r.verdict,
                    r.direction,
                    app,
                    r.addresses.is_empty(),
                    r.private_only,
                )
            })
            .collect();
        effect.sort_unstable();
        effect
    };
    effect(now) == effect(wanted)
}

/// Stops an app, a country or a list of addresses, both ways.
pub struct Block(pub Arc<dyn Pc>);

impl Action for Block {
    const NAME: &'static str = "firewall.block";
    const REACH: Reach = Reach::Pc;
    type Params = Target;
    type State = Vec<Rule>;

    fn about(&self, target: &Target) -> Result<About, Problem> {
        target.check()?;
        let id = match target {
            Target::App { .. } => "firewall.done.block-app",
            Target::Country { .. } => "firewall.done.block-country",
            Target::Addresses { .. } => "firewall.done.block-list",
        };
        Ok(careful(Risk::Medium, TextRef::new(id).with("name", target.label())))
    }

    fn read(&self, target: &Target) -> Result<Vec<Rule>, Problem> {
        rules_with(&*self.0, &target.key(Verdict::Block))
    }

    fn is_done(&self, target: &Target, now: &Vec<Rule>) -> bool {
        target.rules(Verdict::Block).is_ok_and(|wanted| same_effect(now, &wanted))
    }

    fn apply(&self, target: &Target, _: &Vec<Rule>) -> Result<(), Problem> {
        set_rules(&*self.0, &target.key(Verdict::Block), &target.rules(Verdict::Block)?)
    }

    fn restore(&self, target: &Target, before: &Vec<Rule>) -> Result<(), Problem> {
        set_rules(&*self.0, &target.key(Verdict::Block), before)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub path: String,
}

impl App {
    fn target(&self) -> Target {
        Target::App { path: self.path.clone() }
    }
}

/// Lets other devices connect to an app, on private networks.
pub struct LetIn(pub Arc<dyn Pc>);

impl Action for LetIn {
    const NAME: &'static str = "firewall.let-in";
    const REACH: Reach = Reach::Pc;
    type Params = App;
    type State = Vec<Rule>;

    fn about(&self, app: &App) -> Result<About, Problem> {
        let target = app.target();
        target.check()?;
        let done = TextRef::new("firewall.done.let-in").with("name", target.label());
        Ok(careful(Risk::Medium, done))
    }

    fn read(&self, app: &App) -> Result<Vec<Rule>, Problem> {
        rules_with(&*self.0, &app.target().key(Verdict::LetIn))
    }

    fn is_done(&self, app: &App, now: &Vec<Rule>) -> bool {
        app.target().rules(Verdict::LetIn).is_ok_and(|wanted| same_effect(now, &wanted))
    }

    fn apply(&self, app: &App, _: &Vec<Rule>) -> Result<(), Problem> {
        let target = app.target();
        set_rules(&*self.0, &target.key(Verdict::LetIn), &target.rules(Verdict::LetIn)?)
    }

    fn restore(&self, app: &App, before: &Vec<Rule>) -> Result<(), Problem> {
        set_rules(&*self.0, &app.target().key(Verdict::LetIn), before)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichRule {
    /// From [`crate::OwnRule`].
    pub key: String,
}

/// Removes one of Hüter's rules, also when its entry in the undo history is
/// gone.
pub struct RemoveRule(pub Arc<dyn Pc>);

impl Action for RemoveRule {
    const NAME: &'static str = "firewall.remove-rule";
    const REACH: Reach = Reach::Pc;
    type Params = WhichRule;
    type State = Vec<Rule>;

    fn about(&self, which: &WhichRule) -> Result<About, Problem> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
        if which.key.is_empty() || which.key.len() > 64 || !which.key.chars().all(plain) {
            return Err(Problem::bad_request("this isn't one of Hüter's rules"));
        }
        Ok(careful(Risk::Medium, TextRef::new("firewall.done.remove-rule")))
    }

    fn read(&self, which: &WhichRule) -> Result<Vec<Rule>, Problem> {
        rules_with(&*self.0, &which.key)
    }

    fn is_done(&self, _: &WhichRule, now: &Vec<Rule>) -> bool {
        now.is_empty()
    }

    fn apply(&self, which: &WhichRule, _: &Vec<Rule>) -> Result<(), Problem> {
        set_rules(&*self.0, &which.key, &[])
    }

    fn restore(&self, which: &WhichRule, before: &Vec<Rule>) -> Result<(), Problem> {
        set_rules(&*self.0, &which.key, before)
    }
}

/// Refuses every connection from outside, on every kind of network. Browsing
/// and everything else that starts on this PC still works.
pub struct LockDown(pub Arc<dyn Pc>);

impl Action for LockDown {
    const NAME: &'static str = "firewall.lock-down";
    const REACH: Reach = Reach::Pc;
    type Params = ();
    type State = Profiles;

    fn about(&self, (): &()) -> Result<About, Problem> {
        Ok(About { risk: Risk::Medium, ..About::protective("firewall.done.lock-down") })
    }

    fn read(&self, (): &()) -> Result<Profiles, Problem> {
        self.0.refuses_all()
    }

    fn is_done(&self, (): &(), now: &Profiles) -> bool {
        now.public && now.private && now.work
    }

    fn apply(&self, (): &(), _: &Profiles) -> Result<(), Problem> {
        self.0.set_refuses_all(Profiles { public: true, private: true, work: true })
    }

    fn restore(&self, (): &(), before: &Profiles) -> Result<(), Problem> {
        self.0.set_refuses_all(*before)
    }
}

/// Windows' ids are 36 characters: 32 hexadecimal digits and four dashes.
fn check_network(id: &str) -> Result<(), Problem> {
    let good = id.len() == 36
        && id.char_indices().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() }
        });
    if good { Ok(()) } else { Err(Problem::bad_request("this isn't a network")) }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhichKind {
    /// From [`crate::Network`].
    pub network: String,
    pub kind: Kind,
}

/// Treats a network as public or private.
pub struct SetKind(pub Arc<dyn Pc>);

impl Action for SetKind {
    const NAME: &'static str = "network.set-kind";
    const REACH: Reach = Reach::Pc;
    type Params = WhichKind;
    type State = Option<Kind>;

    fn about(&self, which: &WhichKind) -> Result<About, Problem> {
        check_network(&which.network)?;
        match which.kind {
            Kind::Public => Ok(About::protective("firewall.done.public")),
            Kind::Private => Ok(careful(Risk::Medium, TextRef::new("firewall.done.private"))),
            Kind::Work => Err(Problem::bad_request("only an organisation can set that")),
        }
    }

    fn read(&self, which: &WhichKind) -> Result<Option<Kind>, Problem> {
        self.0.kind(&which.network)
    }

    fn is_done(&self, which: &WhichKind, now: &Option<Kind>) -> bool {
        *now == Some(which.kind)
    }

    fn apply(&self, which: &WhichKind, before: &Option<Kind>) -> Result<(), Problem> {
        if *before == Some(Kind::Work) {
            return Err(Problem::Managed);
        }
        self.0.set_kind(&which.network, which.kind)
    }

    fn restore(&self, which: &WhichKind, before: &Option<Kind>) -> Result<(), Problem> {
        match before {
            Some(kind) => self.0.set_kind(&which.network, *kind),
            None => Ok(()),
        }
    }
}

/// The networks this PC is on when travel mode is turned on. They are part of
/// the request, so that going home in the meantime doesn't stop the way back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Networks {
    pub networks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Travelling {
    refuses_all: bool,
    /// Networks that Windows has forgotten have no kind.
    networks: BTreeMap<String, Option<Kind>>,
}

/// Treats these networks as public, and refuses every incoming connection on
/// public networks. Networks joined later are public unless the person says
/// otherwise, so they are covered too. A home network stays as it is.
pub struct TravelMode(pub Arc<dyn Pc>);

impl Action for TravelMode {
    const NAME: &'static str = "travel.turn-on";
    const REACH: Reach = Reach::Pc;
    type Params = Networks;
    type State = Travelling;

    fn about(&self, params: &Networks) -> Result<About, Problem> {
        if params.networks.len() > 16 {
            return Err(Problem::bad_request("too many networks"));
        }
        params.networks.iter().try_for_each(|id| check_network(id))?;
        Ok(About::protective("firewall.done.travel"))
    }

    fn read(&self, params: &Networks) -> Result<Travelling, Problem> {
        let kind = |id: &String| Ok((id.clone(), self.0.kind(id)?));
        Ok(Travelling {
            refuses_all: self.0.refuses_all()?.public,
            networks: params.networks.iter().map(kind).collect::<Result<_, Problem>>()?,
        })
    }

    fn is_done(&self, _: &Networks, now: &Travelling) -> bool {
        now.refuses_all && now.networks.values().all(|kind| *kind != Some(Kind::Private))
    }

    fn apply(&self, _: &Networks, before: &Travelling) -> Result<(), Problem> {
        // First the part that protects at once.
        self.set_refuses_all(true)?;
        for (id, _) in before.networks.iter().filter(|(_, kind)| **kind == Some(Kind::Private)) {
            self.0.set_kind(id, Kind::Public)?;
        }
        Ok(())
    }

    fn restore(&self, _: &Networks, before: &Travelling) -> Result<(), Problem> {
        for (id, kind) in &before.networks {
            // A network that is gone has nothing to go back to.
            if let (Some(before), Some(now)) = (kind, self.0.kind(id)?)
                && *before != now
            {
                self.0.set_kind(id, *before)?;
            }
        }
        self.set_refuses_all(before.refuses_all)
    }
}

impl TravelMode {
    fn set_refuses_all(&self, on: bool) -> Result<(), Problem> {
        self.0.set_refuses_all(Profiles { public: on, ..self.0.refuses_all()? })
    }
}
