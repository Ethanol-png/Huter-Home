#![allow(unsafe_code)] // Calls into Windows. Each block says why it is sound.

use std::path::Path;
use std::sync::OnceLock;

use hu_fix::Problem;
use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_FILE_NOT_FOUND, VARIANT_BOOL};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwMgr, INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_ALLOW, NET_FW_ACTION_BLOCK,
    NET_FW_IP_PROTOCOL_TCP, NET_FW_IP_VERSION_ANY, NET_FW_MODIFY_STATE_GP_OVERRIDE,
    NET_FW_PROFILE_TYPE2, NET_FW_PROFILE2_ALL, NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE,
    NET_FW_PROFILE2_PUBLIC, NET_FW_RULE_DIR_IN, NET_FW_RULE_DIR_OUT, NetFwMgr, NetFwPolicy2,
    NetFwRule,
};
use windows::Win32::Networking::NetworkListManager::{
    INetwork, INetworkListManager, NLM_ENUM_NETWORK_CONNECTED, NLM_NETWORK_CATEGORY,
    NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED, NLM_NETWORK_CATEGORY_PRIVATE,
    NLM_NETWORK_CATEGORY_PUBLIC, NetworkListManager,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage,
};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Variant::{VARIANT, VT_BOOL};
use windows::core::{BSTR, GUID, HRESULT, Interface};

use super::{Kind, Network, Pc, Profiles};
use crate::rule::key_of;
use crate::{Direction, GROUP, Rule, Verdict};

pub(super) struct ThisPc;

fn problem(error: windows::core::Error) -> Problem {
    if error.code() == E_ACCESSDENIED { Problem::NotAllowed } else { Problem::failed(error) }
}

fn use_com() -> Result<(), Problem> {
    static COM: OnceLock<windows::core::Result<()>> = OnceLock::new();
    // SAFETY: keeps COM running for the rest of the process.
    COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.map(drop)).clone().map_err(problem)
}

fn policy() -> Result<INetFwPolicy2, Problem> {
    use_com()?;
    // SAFETY: COM is running.
    unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.map_err(problem)
}

/// Refuses when an organisation's policy would override the change.
fn policy_to_change() -> Result<INetFwPolicy2, Problem> {
    let policy = policy()?;
    // SAFETY: a call on a live object.
    let state = unsafe { policy.LocalPolicyModifyState() }.map_err(problem)?;
    if state == NET_FW_MODIFY_STATE_GP_OVERRIDE { Err(Problem::Managed) } else { Ok(policy) }
}

fn networks() -> Result<INetworkListManager, Problem> {
    use_com()?;
    // SAFETY: COM is running.
    unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }.map_err(problem)
}

/// Every rule in Windows' firewall that `wanted` picks by name and group.
fn find(
    rules: &INetFwRules,
    wanted: impl Fn(&BSTR, &BSTR) -> bool,
) -> windows::core::Result<Vec<INetFwRule>> {
    let mut found = Vec::new();
    // SAFETY: calls on live objects. `item` is written before it is read, and
    // frees itself.
    unsafe {
        let list: IEnumVARIANT = rules._NewEnum()?.cast()?;
        loop {
            let (mut item, mut count) = ([VARIANT::default()], 0);
            list.Next(&mut item, &mut count).ok()?;
            if count == 0 {
                return Ok(found);
            }
            let rule: INetFwRule =
                windows::Win32::System::Com::IDispatch::try_from(&item[0])?.cast()?;
            // Rules without a group give an empty one.
            let group = rule.Grouping().unwrap_or_default();
            if wanted(&rule.Name()?, &group) {
                found.push(rule);
            }
        }
    }
}

fn is_own(name: &BSTR, group: &BSTR) -> bool {
    *group == *GROUP && key_of(&name.to_string()).is_some()
}

fn read(rule: &INetFwRule) -> windows::core::Result<Rule> {
    // SAFETY: calls on a live object.
    unsafe {
        let some = |text: BSTR| Some(text.to_string()).filter(|text| !text.is_empty());
        let addresses = rule.RemoteAddresses()?.to_string();
        Ok(Rule {
            name: rule.Name()?.to_string(),
            description: rule.Description()?.to_string(),
            verdict: if rule.Action()? == NET_FW_ACTION_BLOCK {
                Verdict::Block
            } else {
                Verdict::LetIn
            },
            direction: if rule.Direction()? == NET_FW_RULE_DIR_IN {
                Direction::In
            } else {
                Direction::Out
            },
            app: some(rule.ApplicationName()?),
            addresses: if addresses == "*" { String::new() } else { addresses },
            private_only: rule.Profiles()? == NET_FW_PROFILE2_PRIVATE.0,
        })
    }
}

fn each_profile(
    mut act: impl FnMut(NET_FW_PROFILE_TYPE2) -> windows::core::Result<bool>,
) -> Result<Profiles, Problem> {
    Ok(Profiles {
        public: act(NET_FW_PROFILE2_PUBLIC).map_err(problem)?,
        private: act(NET_FW_PROFILE2_PRIVATE).map_err(problem)?,
        work: act(NET_FW_PROFILE2_DOMAIN).map_err(problem)?,
    })
}

fn network(id: &str) -> Result<Option<INetwork>, Problem> {
    let id = GUID::try_from(id).map_err(|_| Problem::bad_request("this isn't a network"))?;
    // SAFETY: a call on a live object.
    match unsafe { networks()?.GetNetwork(id) } {
        Ok(network) => Ok(Some(network)),
        Err(e) if [HRESULT(1), ERROR_FILE_NOT_FOUND.to_hresult()].contains(&e.code()) => Ok(None),
        // The function's own way to say "nothing" is success without a network.
        Err(e) if e.code().is_ok() => Ok(None),
        Err(e) => Err(problem(e)),
    }
}

fn kind(category: NLM_NETWORK_CATEGORY) -> Kind {
    match category {
        NLM_NETWORK_CATEGORY_PRIVATE => Kind::Private,
        NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED => Kind::Work,
        _ => Kind::Public,
    }
}

impl Pc for ThisPc {
    fn rules(&self) -> Result<Vec<Rule>, Problem> {
        // SAFETY: a call on a live object.
        let all = unsafe { policy()?.Rules() }.map_err(problem)?;
        let own = find(&all, is_own).map_err(problem)?;
        own.iter().map(|rule| read(rule).map_err(problem)).collect()
    }

    fn add(&self, rule: &Rule) -> Result<(), Problem> {
        if key_of(&rule.name).is_none() {
            return Err(Problem::bad_request("this isn't one of Hüter's rules"));
        }
        let policy = policy_to_change()?;
        // SAFETY: calls on live objects.
        unsafe {
            let new: INetFwRule =
                CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER).map_err(problem)?;
            let fill = || -> windows::core::Result<()> {
                new.SetName(&BSTR::from(&rule.name))?;
                new.SetDescription(&BSTR::from(&rule.description))?;
                new.SetGrouping(&BSTR::from(GROUP))?;
                if let Some(app) = &rule.app {
                    new.SetApplicationName(&BSTR::from(app))?;
                }
                new.SetDirection(match rule.direction {
                    Direction::In => NET_FW_RULE_DIR_IN,
                    Direction::Out => NET_FW_RULE_DIR_OUT,
                })?;
                new.SetAction(match rule.verdict {
                    Verdict::Block => NET_FW_ACTION_BLOCK,
                    Verdict::LetIn => NET_FW_ACTION_ALLOW,
                })?;
                if !rule.addresses.is_empty() {
                    new.SetRemoteAddresses(&BSTR::from(&rule.addresses))?;
                }
                let profiles =
                    if rule.private_only { NET_FW_PROFILE2_PRIVATE } else { NET_FW_PROFILE2_ALL };
                new.SetProfiles(profiles.0)?;
                new.SetEnabled(VARIANT_BOOL::from(true))?;
                policy.Rules()?.Add(&new)
            };
            fill().map_err(problem)
        }
    }

    fn remove(&self, name: &str) -> Result<(), Problem> {
        // SAFETY: calls on live objects.
        let all = unsafe { policy_to_change()?.Rules() }.map_err(problem)?;
        let name = BSTR::from(name);
        // Windows removes by name alone. So every rule with this name has to be
        // Hüter's, or nothing is removed.
        let same = find(&all, |other, _| *other == name).map_err(problem)?;
        for rule in &same {
            let group = unsafe { rule.Grouping() }.unwrap_or_default();
            if !is_own(&name, &group) {
                return Err(Problem::bad_request("another program made this rule"));
            }
        }
        for _ in &same {
            unsafe { all.Remove(&name) }.map_err(problem)?;
        }
        Ok(())
    }

    fn refuses_all(&self) -> Result<Profiles, Problem> {
        let policy = policy()?;
        // SAFETY: a call on a live object.
        each_profile(|p| Ok(unsafe { policy.get_BlockAllInboundTraffic(p) }?.as_bool()))
    }

    fn set_refuses_all(&self, on: Profiles) -> Result<(), Problem> {
        let policy = policy_to_change()?;
        each_profile(|p| {
            let on = match p {
                NET_FW_PROFILE2_PUBLIC => on.public,
                NET_FW_PROFILE2_PRIVATE => on.private,
                _ => on.work,
            };
            // SAFETY: calls on a live object.
            unsafe {
                if policy.get_BlockAllInboundTraffic(p)?.as_bool() != on {
                    policy.put_BlockAllInboundTraffic(p, VARIANT_BOOL::from(on))?;
                }
            }
            Ok(on)
        })
        .map(drop)
    }

    fn networks(&self) -> Result<Vec<Network>, Problem> {
        let mut found = Vec::new();
        // SAFETY: calls on live objects. `next` is written before it is read.
        unsafe {
            let list = networks()?.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).map_err(problem)?;
            loop {
                let (mut next, mut count) = ([None], 0);
                list.Next(&mut next, Some(&mut count)).map_err(problem)?;
                let Some(network) = next[0].take().filter(|_| count > 0) else { return Ok(found) };
                let read = || -> windows::core::Result<Network> {
                    Ok(Network {
                        id: format!("{:?}", network.GetNetworkId()?),
                        name: network.GetName()?.to_string(),
                        kind: kind(network.GetCategory()?),
                    })
                };
                found.push(read().map_err(problem)?);
            }
        }
    }

    fn kind(&self, id: &str) -> Result<Option<Kind>, Problem> {
        network(id)?
            // SAFETY: a call on a live object.
            .map(|network| unsafe { network.GetCategory() }.map(kind).map_err(problem))
            .transpose()
    }

    fn set_kind(&self, id: &str, kind: Kind) -> Result<(), Problem> {
        let category = match kind {
            Kind::Public => NLM_NETWORK_CATEGORY_PUBLIC,
            Kind::Private => NLM_NETWORK_CATEGORY_PRIVATE,
            Kind::Work => return Err(Problem::Managed),
        };
        let network = network(id)?.ok_or_else(|| Problem::bad_request("no such network"))?;
        // SAFETY: a call on a live object.
        unsafe { network.SetCategory(category) }.map_err(problem)
    }

    fn lets_in(&self, app: &Path, port: u16) -> Result<Option<bool>, Problem> {
        use_com()?;
        let (mut allowed, mut restricted) = (VARIANT::default(), VARIANT::default());
        // SAFETY: COM is running. The answers are only read as the type they say
        // they hold.
        unsafe {
            let firewall: INetFwMgr =
                CoCreateInstance(&NetFwMgr, None, CLSCTX_INPROC_SERVER).map_err(problem)?;
            firewall
                .IsPortAllowed(
                    &BSTR::from(app.to_string_lossy().as_ref()),
                    NET_FW_IP_VERSION_ANY,
                    port.into(),
                    &BSTR::new(),
                    NET_FW_IP_PROTOCOL_TCP,
                    &mut allowed,
                    &mut restricted,
                )
                .map_err(problem)?;
            let flag = |v: &VARIANT| {
                let v = &v.Anonymous.Anonymous;
                (v.vt == VT_BOOL).then(|| v.Anonymous.boolVal.as_bool())
            };
            // "Restricted" means only some addresses may, which is still a door.
            Ok(flag(&allowed))
        }
    }
}
