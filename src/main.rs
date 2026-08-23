#![warn(clippy::pedantic)]

mod cli;
mod commands;
mod hash;
mod index;
mod objects;
mod refs;
mod repo;
mod table;
mod tree;

use clap::Parser;

use cli::{Cli, Command};

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Init => commands::init::run(),
        Command::Add { paths } => commands::add::run(&paths),
        Command::Commit { message } => commands::commit::run(message),
        Command::Log => commands::log::run(),
        Command::Checkout { target } => commands::checkout::run(&target),
    };

    if let Err(err) = result {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}
