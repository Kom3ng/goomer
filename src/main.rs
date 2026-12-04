mod camera;
mod capture;
mod cli;
mod config;
mod flashlight;
mod renderer;
mod shaders;

use anyhow::Result;
use clap::Parser;
use cli::Cli;
use config::Config;

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.new_config {
        let path = cli.config.unwrap_or_else(Config::default_path);
        Config::write_default(&path)?;
        println!("Generated default config at {}", path.display());
        return Ok(());
    }

    let (cfg, cfg_path) = Config::load_or_default(cli.config.as_deref())?;
    if cli.verbose {
        eprintln!("Loaded config from {} ({cfg:?})", cfg_path.display());
    }

    Ok(())
}
