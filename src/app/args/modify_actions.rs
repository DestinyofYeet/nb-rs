use clap::Subcommand;

#[derive(Subcommand, Debug)]
pub enum ModifyArgs {
    #[command(
        about = "Modify the title",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> modify title [NOTE]"
    )]
    Title {
        #[arg(help = "The note to modify. Renames the notebook if omitted")]
        note: Option<String>,
    },

    #[command(
        about = "Modify the tags",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> modify tags <NOTE>"
    )]
    Tags {
        #[arg(help = "The filename of the note to modify")]
        note: String,
    },
}
