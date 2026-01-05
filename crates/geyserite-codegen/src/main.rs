//! Protocol code generator
//!
//! Generates Rust packet structs from Mojang's bedrock-protocol-docs JSON schemas.
//! This enables automated protocol updates when Mojang releases new Bedrock versions.
//!
//! Usage:
//!   geyserite-codegen generate --input ../mojang-protocol-docs-eval/json --output ./generated

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "geyserite-codegen")]
#[command(about = "Generate Rust code from Mojang's Bedrock protocol JSON schemas")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate Rust packet structs from JSON schemas
    Generate {
        /// Path to the JSON schema directory
        #[arg(short, long)]
        input: PathBuf,

        /// Output directory for generated Rust files
        #[arg(short, long)]
        output: PathBuf,
    },

    /// List all available packet types in the JSON schemas
    List {
        /// Path to the JSON schema directory
        #[arg(short, long)]
        input: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Generate { input, output } => {
            println!("Generating Rust code from: {}", input.display());
            println!("Output directory: {}", output.display());
            // TODO: Implement generation
            generator::generate(&input, &output)?;
        }
        Commands::List { input } => {
            println!("Listing packets from: {}", input.display());
            // TODO: Implement listing
            generator::list_packets(&input)?;
        }
    }

    Ok(())
}

mod generator {
    use std::path::Path;
    use anyhow::Result;

    pub fn generate(_input: &Path, _output: &Path) -> Result<()> {
        // TODO: Implement code generation
        // 1. Read all JSON files from input directory
        // 2. Parse JSON Schema format
        // 3. Generate Rust structs with serde derives
        // 4. Write to output directory
        println!("Code generation not yet implemented");
        Ok(())
    }

    pub fn list_packets(input: &Path) -> Result<()> {
        // List all JSON files
        for entry in std::fs::read_dir(input)? {
            let entry = entry?;
            if entry.path().extension().map(|e| e == "json").unwrap_or(false) {
                println!("  {}", entry.file_name().to_string_lossy());
            }
        }
        Ok(())
    }
}
