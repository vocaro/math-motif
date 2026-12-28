//! Prints each public item of a crate on a line of its own, from the JSON file that rustdoc wrote.

use std::{env, error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let json = PathBuf::from(env::args_os().nth(1).ok_or("usage: math-motif-public-api RUSTDOC_JSON")?);
    // Without the implementations that the standard library gives every type.
    let api = public_api::Builder::from_rustdoc_json(json).omit_blanket_impls(true).build()?;
    for item in api.items() {
        println!("{item}");
    }
    Ok(())
}
