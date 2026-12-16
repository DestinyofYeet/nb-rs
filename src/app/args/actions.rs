use clap::Subcommand;

use crate::app::args::{ModifyArgs, SyncArgs};

#[derive(Debug, Subcommand)]
pub enum ActionArgs {
    #[command(about = "Create a notebook or a note", visible_aliases=["c"], override_usage = "nb-rs [OPTIONS] <NOTEBOOK> create [NOTE]")]
    Create {
        #[arg(help = "The note to create. Creates the notebook if omitted")]
        note: Option<String>,
    },

    #[command(about = "Open a note", visible_aliases=["e", "edit"], override_usage = "nb-rs [OPTIONS] <NOTEBOOK> open <NOTE>")]
    Open {
        #[arg(help = "The filename or title of the note")]
        note: String,
    },

    #[command(about = "List all notes in a notebook or all notebooks if no notebook is given", visible_aliases=["ls"], override_usage = "nb-rs [OPTIONS] [NOTEBOOK] list")]
    List {},

    #[command(about = "Delete a note or notebook", visible_aliases=["del", "rm"], override_usage = "nb-rs [OPTIONS] <NOTEBOOK> delete [NOTE]")]
    Delete {
        #[arg(help = "The filename or title of the note. Deletes the notebook if omitted")]
        note: Option<String>,
    },

    #[command(
        about = "Setup syncing",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> sync <COMMAND>"
    )]
    Sync {
        #[command(subcommand)]
        action: SyncArgs,
    },

    #[command(
        about = "Modify notes or notebook",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> modify <COMMAND>"
    )]
    Modify {
        #[command(subcommand)]
        action: ModifyArgs,
    },

    #[command(
        about = "Search a note in a notebook",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> search [OPTIONS]"
    )]
    Search {
        #[arg(long, help = "The title of the note", group = "name")]
        title: Option<String>,

        #[arg(long, help = "The filename of the note", group = "name")]
        filename: Option<String>,

        #[arg(long, help = "The content of the note", num_args = 1..,)]
        content: Vec<String>,

        #[arg(long, short, help = "Tags to filter", num_args = 1.., )]
        tags: Vec<String>,
    },
}
