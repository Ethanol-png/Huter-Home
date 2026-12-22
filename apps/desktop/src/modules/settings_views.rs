//! What the Microsoft Defender and safe DNS panels show. Reading these needs
//! administrator rights, so the service does it.

use hu_core::{Catalog, PlainWords, TextRef};
use hu_defender::{Protection, Rule};
use hu_dns::Provider;
use hu_ipc::Client;
use serde::Serialize;
use serde_json::Value;

use super::fixes::Trouble;
use crate::jobs::background;

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct ProtectionView {
    pub protection: Protection,
    pub on: bool,
    pub words: PlainWords,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct RuleView {
    pub rule: Rule,
    pub on: bool,
    pub recommended: bool,
    pub words: PlainWords,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct DefenderView {
    pub in_use: bool,
    pub protections: Vec<ProtectionView>,
    pub rules: Vec<RuleView>,
    pub definitions_age: u32,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct ProviderView {
    pub provider: Provider,
    pub words: PlainWords,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[cfg_attr(feature = "bindings", ts(export, export_to = "fixes/"))]
pub struct DnsView {
    /// `None` if the PC uses servers that aren't on the list, or a mix.
    pub current: Option<Provider>,
    pub other_servers: Vec<String>,
    pub can_encrypt: bool,
    pub providers: Vec<ProviderView>,
}

/// The id of a value in the copy files, such as `defender.rule.usb-programs`.
fn words<T: Serialize>(catalog: &Catalog, prefix: &str, value: &T) -> PlainWords {
    let name = serde_json::to_value(value).ok();
    let name = name.as_ref().and_then(Value::as_str).unwrap_or_default();
    catalog.words(&TextRef::new(format!("{prefix}.{name}")))
}

#[tauri::command]
pub async fn defender_overview(language: String) -> Result<DefenderView, Trouble> {
    let work = move || {
        let catalog = Catalog::load(&language).map_err(|error| error.to_string())?;
        Ok(Client
            .look::<hu_defender::State>("defender.overview", Value::Null)
            .map(|state| DefenderView {
                in_use: state.in_use,
                protections: state
                    .protections
                    .iter()
                    .map(|p| ProtectionView {
                        protection: p.protection,
                        on: p.on,
                        words: words(&catalog, "defender.protection", &p.protection),
                    })
                    .collect(),
                rules: state
                    .rules
                    .iter()
                    .map(|r| RuleView {
                        rule: r.rule,
                        on: r.on,
                        recommended: r.recommended,
                        words: words(&catalog, "defender.rule", &r.rule),
                    })
                    .collect(),
                definitions_age: state.definitions_age,
            })
            .map_err(|problem| Trouble::new(&problem, &catalog)))
    };
    background(work).await?
}

#[tauri::command]
pub async fn dns_overview(language: String) -> Result<DnsView, Trouble> {
    let work = move || {
        let catalog = Catalog::load(&language).map_err(|error| error.to_string())?;
        Ok(Client
            .look::<hu_dns::State>("dns.overview", Value::Null)
            .map(|state| DnsView {
                current: state.provider,
                other_servers: state.other_servers,
                can_encrypt: state.can_encrypt,
                providers: [
                    Provider::Quad9,
                    Provider::CloudflareSecurity,
                    Provider::CloudflareFamily,
                    Provider::Cloudflare,
                    Provider::Automatic,
                ]
                .into_iter()
                .map(|provider| ProviderView {
                    provider,
                    words: words(&catalog, "dns.provider", &provider),
                })
                .collect(),
            })
            .map_err(|problem| Trouble::new(&problem, &catalog)))
    };
    background(work).await?
}
