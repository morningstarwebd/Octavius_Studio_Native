mod config;
mod health;
mod install;
mod launcher;

use anyhow::Result;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "trimora-bootstrap")]
#[command(about = "Trimora Native Runtime Launcher")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    Install,
    Start,
    Health,
    Stop,
    Status,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Install => install::run(),
        Command::Start => launcher::run(),
        Command::Health => health::run(),
        Command::Stop => launcher::stop(),
        Command::Status => health::status(),
    }
}
