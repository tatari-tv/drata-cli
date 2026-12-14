//! clap types for `drata upload-url`.

use clap::{Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Subcommand, Debug)]
pub enum UploadUrlAction {
    /// Request a presigned upload URL. With --file, upload the file through it
    /// and print the objectKey to pass to --file-key. `createEvidence` (an
    /// object) rides --data
    Create {
        /// What the uploaded file will be attached to (required unless --data carries `purpose`)
        #[arg(long, value_enum, ignore_case = true, required_unless_present = "data")]
        purpose: Option<UploadPurpose>,
        /// Workspace ID (required for workspace-scoped purposes: evidence)
        #[arg(long)]
        workspace: Option<u64>,
        /// File to upload; its name and MIME type go into the URL request
        #[arg(long)]
        file: Option<PathBuf>,
        /// Also return a `webUploadUrl`: a short-lived browser page that
        /// uploads through the presigned URL
        #[arg(long)]
        include_web_upload_url: bool,
        /// Browser flow: the upload replaces this artifact's file (new version,
        /// same artifact). Needs --include-web-upload-url
        #[arg(long, conflicts_with_all = ["add_to_evidence_id", "multi_artifact"])]
        existing_artifact_id: Option<u64>,
        /// Browser flow: the upload adds a new artifact to this evidence. Needs
        /// --include-web-upload-url
        #[arg(long)]
        add_to_evidence_id: Option<u64>,
        /// Browser flow: the multi-file page. Needs --include-web-upload-url and
        /// --add-to-evidence-id, or `createEvidence` in --data
        #[arg(long)]
        multi_artifact: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
}

/// Upload purpose (spec `UploadPurposeEnum`).
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
#[clap(rename_all = "lowercase")]
pub enum UploadPurpose {
    Evidence,
}

impl UploadPurpose {
    /// True when the spec requires `workspaceId` for this purpose.
    pub fn workspace_scoped(self) -> bool {
        match self {
            UploadPurpose::Evidence => true,
        }
    }
}
