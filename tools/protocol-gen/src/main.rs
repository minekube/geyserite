//! Protocol generation tool wrapper
//!
//! This is a convenience wrapper around geyserite-codegen.

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(name = "protocol-gen")]
#[command(about = "Protocol generation tool for Geyserite")]
struct Cli {
    /// Run the code generator
    #[arg(long)]
    generate: bool,
}

fn main() -> Result<()> {
    let _cli = Cli::parse();
    println!("Use geyserite-codegen directly for now");
    Ok(())
}
