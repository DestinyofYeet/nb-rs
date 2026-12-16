use thiserror::Error;

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("Sync error: {0}")]
    SyncError(String),

    #[error("Failed to setup sync: {0}")]
    SetupSync(String),

    #[error("Failed to remove sync: {0}")]
    RemoveSync(String),

    #[error("Failed to sync: {0}")]
    Sync(String),

    /// The notebook is in a state that needs manual intervention, e.g. an
    /// unfinished merge. Working on the notebook must not continue.
    #[error("Sync needs manual intervention: {0}")]
    NeedsIntervention(String),

    #[error("Failed to import: {0}")]
    Import(String),
}
