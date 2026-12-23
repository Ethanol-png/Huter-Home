//! `speed ws://host:port` tests against a server of your own and prints the
//! result as JSON.

use hu_netspeed::{Server, Stop, run};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = std::env::args().nth(1).ok_or("give the address of an ndt7 server")?;
    let measured = run(&Server::at(&server)?, &Stop::default(), &|progress| {
        eprintln!("{progress:?}");
    })?;
    println!("{}", serde_json::to_string_pretty(&measured)?);
    Ok(())
}
