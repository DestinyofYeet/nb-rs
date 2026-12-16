use clap::Subcommand;
use nb_rs::default_strategies::sync::AvailableDefaultSyncStrategies;

#[derive(Debug, Subcommand)]
pub enum SyncArgs {
    #[command(
        about = "Setup sync",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> sync setup <KIND>"
    )]
    Setup {
        #[arg(help = "The kind of tracking")]
        kind: AvailableDefaultSyncStrategies,
    },

    #[command(
        about = "Remove sync",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> sync rm"
    )]
    Rm {},

    #[command(
        about = "Full sync",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> sync full"
    )]
    Full {},

    #[command(
        about = "Pull remote changes without pushing local ones",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> sync pull"
    )]
    Pull {},

    #[command(
        about = "Import remote notebook",
        override_usage = "nb-rs [OPTIONS] <NOTEBOOK> sync import <KIND>"
    )]
    Import {
        #[arg(help = "The kind of tracking")]
        kind: AvailableDefaultSyncStrategies,
    },
}
