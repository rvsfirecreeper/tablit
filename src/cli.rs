use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "tablit", about = "A git alternative built on blobs and tables")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create a new tablit repository in the current directory.
    Init,
    /// Stage file(s) or directories for the next commit.
    Add { paths: Vec<PathBuf> },
    /// Record a commit from the currently staged changes.
    Commit {
        #[arg(short = 'm', long = "message")]
        message: String,
    },
    /// Show the commit history starting at HEAD.
    Log,
    /// Switch the working directory to a branch or commit hash.
    Checkout { target: String },
}
