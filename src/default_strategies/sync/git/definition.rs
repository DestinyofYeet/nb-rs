use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

use itertools::Itertools;
use tracing::debug;

use crate::{
    core::{
        models::notebook::Notebook,
        storage_strategy::StorageStrategy,
        sync_strategy::{SyncError, SyncStrategy, meta::SyncMetaInformation, sync_kind::SyncKind},
    },
    default_strategies::sync::git::meta::GitSyncMeta,
};

pub struct GitSync {
    pub(super) meta: GitSyncMeta,
}

struct GitCommand<'a> {
    can_fail: bool,
    cwd: Option<&'a str>,
    args: &'a [&'a str],
}

impl<'a> GitCommand<'a> {
    pub fn new(cwd: impl Into<Option<&'a str>>, args: &'a [&'a str]) -> Self {
        Self {
            can_fail: false,
            cwd: cwd.into(),
            args,
        }
    }

    pub fn set_failable(mut self, can_fail: bool) -> Self {
        self.can_fail = can_fail;
        self
    }
}

impl GitSync {
    pub fn new(meta: GitSyncMeta) -> Self {
        Self { meta }
    }

    fn run_git_command(&self, git_command: GitCommand) -> Result<(), SyncError> {
        let mut command = Command::new("git");

        command
            .args(git_command.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(cwd) = git_command.cwd.as_ref() {
            command.current_dir(cwd);
        }

        debug!("Running git command: {:?}", command.get_args());

        let output = command
            .output()
            .map_err(|e| SyncError::Sync(format!("Failed to get process output: {e}")))?;

        if !output.status.success() && !git_command.can_fail {
            let stdout = String::from_utf8(output.stdout).expect("to parse stdout");
            let stderr = String::from_utf8(output.stderr).expect("to parse stderr");

            return Err(SyncError::Sync(format!(
                "Failed to run git command!\nStdout:\n{stdout}\n\nStderr:\n{stderr}\n\n"
            )));
        }

        Ok(())
    }

    /// Returns the git command of the operation left unfinished in the
    /// repository at `path`, if one is in progress.
    fn unfinished_operation(path: &str) -> Option<&'static str> {
        let git_dir = PathBuf::from(path).join(".git");

        if git_dir.join("MERGE_HEAD").exists() {
            Some("merge")
        } else if git_dir.join("rebase-merge").exists() {
            Some("rebase")
        } else if git_dir.join("rebase-apply").exists() {
            // Used by both `git rebase` and `git am`.
            if git_dir.join("rebase-apply").join("applying").exists() {
                Some("am")
            } else {
                Some("rebase")
            }
        } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
            Some("cherry-pick")
        } else if git_dir.join("REVERT_HEAD").exists() {
            Some("revert")
        } else if git_dir.join("sequencer").exists() {
            // A multi-commit cherry-pick or revert that is partly done. The
            // todo list names the kind of each remaining step.
            let todo = std::fs::read_to_string(git_dir.join("sequencer").join("todo"));
            match todo.as_deref().map(|todo| todo.split_whitespace().next()) {
                Ok(Some("revert")) => Some("revert"),
                _ => Some("cherry-pick"),
            }
        } else {
            None
        }
    }

    /// Whether the index of the repository at `path` has unresolved conflicts,
    /// e.g. from a conflicted `git stash pop`.
    fn has_unmerged_files(path: &str) -> Result<bool, SyncError> {
        let output = Command::new("git")
            .args(["ls-files", "--unmerged"])
            .current_dir(path)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| SyncError::Sync(format!("Failed to get process output: {e}")))?;

        if !output.status.success() {
            return Err(SyncError::Sync(format!(
                "Failed to check for unresolved conflicts:\n{}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        Ok(!output.stdout.is_empty())
    }

    /// Runs `git pull` in the repository at `path`.
    ///
    /// Refuses to pull while a merge or rebase is in progress, so a manual
    /// conflict resolution is never touched. If the pull itself fails with
    /// conflicts, the merge or rebase it started is aborted, so the notebook
    /// stays in its local state without conflict markers.
    fn pull(&self, path: &str) -> Result<(), SyncError> {
        if let Some(operation) = Self::unfinished_operation(path) {
            return Err(SyncError::NeedsIntervention(format!(
                "A git {operation} is in progress in {path}. Finish or abort it first."
            )));
        }

        if Self::has_unmerged_files(path)? {
            return Err(SyncError::NeedsIntervention(format!(
                "There are unresolved conflicts in {path}. Resolve them first."
            )));
        }

        let Err(pull_error) = self.run_git_command(GitCommand::new(path, &["pull"])) else {
            return Ok(());
        };

        let Some(operation) = Self::unfinished_operation(path) else {
            return Err(pull_error);
        };

        debug!("Pull left an unfinished {operation}, aborting it");

        if let Err(abort_error) =
            self.run_git_command(GitCommand::new(path, &[operation, "--abort"]))
        {
            return Err(SyncError::NeedsIntervention(format!(
                "Pulling left an unfinished git {operation} in {path}, and aborting it failed. \
                 Resolve it manually.\n{pull_error}\n{abort_error}"
            )));
        }

        Err(SyncError::Sync(format!(
            "Pulling caused conflicts, so the git {operation} was aborted and the notebook \
             is unchanged. Syncing will fail until it is reconciled with the remote \
             manually, e.g. with git pull in {path}.\n{pull_error}"
        )))
    }

    fn collect_all_files_in_notebook(
        &self,
        notebook: &Notebook,
        storage: &dyn StorageStrategy,
    ) -> Result<Vec<String>, SyncError> {
        let files: Vec<String> = {
            let mut vec = Vec::new();

            for note in storage
                .list_notes(notebook)
                .map_err(|e| SyncError::Sync(format!("Failed to list files: {e}")))?
            {
                vec.push(note.get_file_name().to_string());

                vec.push(
                    storage
                        .get_note_metadata_file(&note)
                        .map_err(|e| SyncError::Sync(format!("Failed to get note metadata: {e}")))?
                        .file_name()
                        .expect("to have filename")
                        .to_string_lossy()
                        .to_string(),
                );

                for attachment in &note.get_metadata().attachments {
                    vec.push(attachment.get_path().to_string());
                }
            }

            let notebook_meta = storage
                .get_notebook_metadata_file(notebook)
                .map_err(|e| SyncError::Sync(format!("Failed to get notebook meta: {e}")))?;

            vec.push(
                notebook_meta
                    .file_name()
                    .expect("to get filename")
                    .to_string_lossy()
                    .to_string(),
            );

            vec
        };

        Ok(files)
    }
}

impl SyncStrategy for GitSync {
    fn setup_sync(
        &self,
        notebook: &crate::core::models::notebook::Notebook,
        storage: &dyn StorageStrategy,
    ) -> Result<SyncMetaInformation, crate::core::sync_strategy::SyncError> {
        let path = notebook.get_path();
        self.run_git_command(GitCommand::new(path, &["init", "-b", &self.meta.branch]))?;
        self.run_git_command(GitCommand::new(
            path,
            &["remote", "add", "origin", &self.meta.repo_url],
        ))?;

        self.run_git_command(GitCommand::new(path, &["switch", "-c", &self.meta.branch]))?;

        let args = {
            let mut vec: Vec<String> = Vec::new();
            let mut files = self.collect_all_files_in_notebook(notebook, storage)?;
            vec.push("add".to_string());
            vec.append(&mut files);

            vec
        };

        self.run_git_command(GitCommand::new(
            path,
            &args.iter().map(|e| e.as_str()).collect_vec(),
        ))?;

        self.run_git_command(
            GitCommand::new(path, &["commit", "-m", "[nb-rs] Init"]).set_failable(true),
        )?;

        // maybe can fail
        self.run_git_command(GitCommand::new(
            path,
            &["push", "--set-upstream", "origin", &self.meta.branch],
        ))?;

        let meta = SyncMetaInformation {
            strategy_name: Self::get_name().to_string(),
            data: serde_json::to_value(&self.meta)
                .map_err(|e| SyncError::Sync(format!("Failed to serialize meta: {e}")))?,
        };

        Ok(meta)
    }

    fn remove_sync(
        &self,
        notebook: &crate::core::models::notebook::Notebook,
        _storage: &dyn StorageStrategy,
    ) -> Result<(), crate::core::sync_strategy::SyncError> {
        let mut path = PathBuf::from(notebook.get_path());
        path.push(".git");
        debug!("Removing .git folder at {path:?}");

        std::fs::remove_dir_all(path)
            .map_err(|e| SyncError::RemoveSync(format!("Failed to delete .git folder: {e}")))?;

        Ok(())
    }

    fn sync_note(
        &self,
        note: &crate::core::models::note::Note,
        storage: &dyn StorageStrategy,
        kind: SyncKind,
    ) -> Result<(), crate::core::sync_strategy::SyncError> {
        let notebook_path = PathBuf::from(note.get_notebook().get_path());
        let notebook_path = notebook_path.to_str().expect("to get path");
        let note_name = note.get_file_name();

        let note_meta = storage
            .get_note_metadata_file(note)
            .map_err(|e| SyncError::Sync(format!("Failed to find metadata: {e}")))?;

        let note_meta_file = note_meta.file_name().expect("to have a base name");
        let note_meta_file_path = note_meta_file.to_string_lossy();

        let notebook_meta = storage
            .get_notebook_metadata_file(note.get_notebook())
            .map_err(|e| SyncError::Sync(format!("Failed to get notebook meta: {e}")))?;

        let notebook_meta_path = notebook_meta
            .file_name()
            .expect("to have a filename")
            .to_string_lossy();

        let mut files = note
            .get_metadata()
            .attachments
            .iter()
            .map(|e| e.get_path())
            .collect_vec();

        let commit_msg = files.iter().join(", ");

        files.push(note_name);
        files.push(&note_meta_file_path);

        if matches!(kind, SyncKind::Create) {
            files.push(&notebook_meta_path);
        }

        let commit_string = match kind {
            SyncKind::Create => "Create",
            SyncKind::Edit => "Edit",
            SyncKind::Delete => "Delete",
        };

        match kind {
            SyncKind::Create | SyncKind::Edit => {
                let args: Vec<&str> = {
                    let mut vec = Vec::new();
                    vec.push("add");

                    vec.append(&mut files);
                    vec
                };

                self.run_git_command(GitCommand::new(notebook_path, &args))?;
            }

            SyncKind::Delete => {
                let args: Vec<&str> = {
                    let mut vec = Vec::new();
                    vec.push("rm");
                    vec.push("--cached");

                    vec.append(&mut files);
                    vec
                };

                self.run_git_command(GitCommand::new(notebook_path, &args))?;
            }
        }

        self.run_git_command(
            GitCommand::new(
                notebook_path,
                &[
                    "commit",
                    "-m",
                    &format!(
                        "[nb-rs] {commit_string}: {}{}{}",
                        note.get_title(),
                        if !commit_msg.is_empty() { " | " } else { "" },
                        commit_msg
                    ),
                ],
            )
            .set_failable(true),
        )?;
        self.run_git_command(GitCommand::new(notebook_path, &["push"]))?;

        Ok(())
    }

    fn from_metadata(
        metadata: &crate::core::sync_strategy::meta::SyncMetaInformation,
        _storage: &dyn StorageStrategy,
    ) -> Self {
        let meta: GitSyncMeta =
            serde_json::from_value(metadata.data.clone()).expect("to read back meta");

        Self { meta }
    }

    fn get_name() -> &'static str {
        "git"
    }

    fn sync_full(
        &self,
        notebook: &crate::core::models::notebook::Notebook,
        storage: &dyn StorageStrategy,
        hint: Option<String>,
    ) -> Result<(), SyncError> {
        let path = notebook.get_path();

        let files = self.collect_all_files_in_notebook(notebook, storage)?;

        debug!("files: {files:?}");

        let args = {
            let mut vec = Vec::new();
            vec.push("add");

            for file in files.iter() {
                vec.push(file);
            }

            vec
        };

        let msg = format!("[nb-rs] {}", hint.unwrap_or("Full sync".to_string()));

        self.pull(path)?;
        self.run_git_command(GitCommand::new(path, &args))?;
        self.run_git_command(GitCommand::new(path, &["commit", "-m", &msg]).set_failable(true))?;
        self.run_git_command(GitCommand::new(path, &["push"]))?;

        Ok(())
    }

    fn sync_pull(
        &self,
        notebook: &crate::core::models::notebook::Notebook,
        _storage: &dyn StorageStrategy,
    ) -> Result<(), SyncError> {
        self.pull(notebook.get_path())
    }

    fn sync_import(
        &self,
        notebook_path: &str,
        _storage: &dyn StorageStrategy,
    ) -> Result<SyncMetaInformation, SyncError> {
        std::fs::remove_dir_all(notebook_path)
            .map_err(|e| SyncError::Import(format!("Failed to remove notebook: {e}")))?;

        self.run_git_command(GitCommand::new(
            None,
            &[
                "clone",
                &self.meta.repo_url,
                "-b",
                &self.meta.branch,
                notebook_path,
            ],
        ))?;

        let meta = SyncMetaInformation {
            strategy_name: Self::get_name().to_string(),
            data: serde_json::to_value(&self.meta)
                .map_err(|e| SyncError::Sync(format!("Failed to serialize meta: {e}")))?,
        };

        Ok(meta)
    }
}
