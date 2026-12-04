mod camera;
mod capture;
mod cli;
mod config;
mod flashlight;
mod instance;
mod renderer;
mod shaders;
mod wayland;

use anyhow::Result;
use capture::{CaptureError, CaptureOptions, capture_screen};
use clap::Parser;
use cli::Cli;
use config::Config;
use instance::{AcquireResult, SingleInstance};
use std::process::ExitCode;
use wayland::WaylandOptions;

fn run_app(cli: Cli) -> Result<ExitCode> {
    if cli.new_config {
        let path = cli.config.unwrap_or_else(Config::default_path);
        Config::write_default(&path)?;
        println!("Generated default config at {}", path.display());
        return Ok(ExitCode::SUCCESS);
    }

    let instance = if cli.allow_multiple {
        None
    } else {
        match SingleInstance::acquire()? {
            AcquireResult::Primary(inst) => Some(inst),
            AcquireResult::SignaledExisting => {
                if cli.verbose {
                    eprintln!("Signaled existing goomer instance to exit.");
                }
                return Ok(ExitCode::SUCCESS);
            }
        }
    };

    let (cfg, cfg_path) = Config::load_or_default(cli.config.as_deref())?;
    if cli.verbose {
        eprintln!("Loaded config from {}", cfg_path.display());
    }

    let capture_flash = cli.effective_capture_flash(&cfg);
    let window_animation = cli.effective_window_animation(&cfg);

    let capture_opts = CaptureOptions {
        backend: cli.backend,
        interactive: cli.interactive,
        capture_flash,
        window_animation,
        delay_ms: cli.delay,
        image_path: cli.image,
        keep_screenshot: cli.keep_screenshot,
        verbose: cli.verbose,
    };

    let image = match capture_screen(&capture_opts) {
        Ok(img) => img,
        Err(CaptureError::Cancelled) => {
            if cli.verbose {
                eprintln!("Screenshot cancelled by user.");
            }
            return Ok(ExitCode::SUCCESS);
        }
        Err(err) => return Err(err.into()),
    };

    if instance.as_ref().is_some_and(|i| i.poll_quit_requested()) {
        if cli.verbose {
            eprintln!("Toggle-quit requested during capture; exiting.");
        }
        return Ok(ExitCode::SUCCESS);
    }

    if cli.verbose {
        eprintln!("Captured image: {}x{}", image.width, image.height);
    }

    wayland::run(
        image,
        WaylandOptions {
            config: cfg,
            config_path: cfg_path,
            custom_shader: cli.shader,
            output_name: cli.output,
            windowed: cli.windowed,
            verbose: cli.verbose,
        },
        instance,
    )?;

    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run_app(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("goomer error: {err:#}");
            ExitCode::FAILURE
        }
    }
}
