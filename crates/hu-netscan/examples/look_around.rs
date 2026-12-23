//! Prints what `hu-netscan` sees: `look_around [devices <list.json>]`. With
//! `devices`, it looks only for devices and their open doors, remembers them in
//! the file, and marks new ones.

use std::path::PathBuf;

use hu_netscan::devices::{self, Known};
use hu_netscan::{Home, connections, dns, doors, outages, wifi};
use time::OffsetDateTime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = Home::look()?;
    println!("{home:?}");
    let list = match std::env::args().nth(1).as_deref() {
        Some("devices") => Some(PathBuf::from(std::env::args_os().nth(2).ok_or("name a file")?)),
        Some(other) => return Err(format!("unknown: {other}").into()),
        None => None,
    };
    let mut known = list.as_deref().map(Known::load).transpose()?.unwrap_or_default();
    known.update(&home, &devices::look(&home)?, OffsetDateTime::now_utc());
    if let Some(list) = &list {
        known.save(list)?;
    }
    let devices = known.devices(&home);
    for d in &devices {
        println!(
            "device {} {:?} name={:?} maker={:?} model={:?} kind={:?} online={} new={}",
            d.mac, d.addresses, d.name, d.maker, d.model, d.kind, d.online, d.new
        );
    }
    for door in doors::on_devices(&devices) {
        println!("door {} {} {:?} risky={}", door.address, door.port, door.used_for, door.risky);
    }
    if list.is_some() {
        return Ok(());
    }
    println!("doors on this PC: {:#?}", doors::on_this_pc());
    println!("shares: {:?}", doors::shares());
    println!("apps: {:#?}", connections::look());
    println!("DNS: {:#?}", dns::look(&home));
    println!("Wi-Fi: {:?}", wifi::look().map(|nearby| (nearby.advice(), nearby)));
    println!("online: {:?}", outages::online());
    Ok(())
}
