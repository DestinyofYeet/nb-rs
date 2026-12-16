use std::path::PathBuf;

use clap::Parser;

use crate::app::args::actions::ActionArgs;

#[derive(Parser, Debug)]
pub struct Args {
    #[arg(short = 'D', help = "The path to the data directory")]
    pub data_dir: Option<PathBuf>,

    #[arg(long = "version", help = "Shows the version and exits")]
    pub version: bool,

    #[arg(short='v', action = clap::ArgAction::Count, help="Sets the verbose level. More v's more output", default_value="0")]
    pub verbose: u8,

    #[arg(short, long, help = "Skip syncing")]
    pub no_sync: bool,

    #[arg(help = "The notebook to operate on")]
    pub notebook: Option<String>,

    #[arg(
        short = 'b',
        long = "notebook",
        value_name = "NOTEBOOK",
        conflicts_with = "notebook",
        help = "The notebook to operate on. Use this if the notebook is named like a command"
    )]
    pub notebook_opt: Option<String>,

    #[command(subcommand)]
    pub action: ActionArgs,
}

impl Args {
    /// The notebook given either positionally or via `-b/--notebook`.
    pub fn get_notebook(&self) -> Option<&String> {
        self.notebook.as_ref().or(self.notebook_opt.as_ref())
    }
}
