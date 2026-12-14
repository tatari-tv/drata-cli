//! clap types for the `document` sub-resource under `user`, `device`, `vendor`
//! and `risk`: list, get, remove, and (user only) upload.

use super::{DeviceDocumentType, ListArgs, VendorDocumentType};
use clap::{Subcommand, ValueEnum};

/// Sub-objects a document read can expand (spec `UserDocumentExpandEnum`,
/// `DeviceDocumentExpandEnum` and `VendorDocumentExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum DocumentExpand {
    DownloadUrl,
}

/// The type a user document is uploaded as (spec `UserDocumentCreateRequestPublicV2Dto.type`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserDocumentType {
    MfaEvidence,
    SecTraining,
    HipaaTrainingEvidence,
    OffboardingEvidence,
    NistAiTrainingEvidence,
}

/// The types a user document list filters by (the `type` param of
/// `GET /users/{userId}/documents`): the upload types plus the device ones.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserDocumentListType {
    SecTraining,
    PasswordManagerEvidence,
    AutoUpdatesEvidence,
    HardDriveEncryptionEvidence,
    AntivirusEvidence,
    LockScreenEvidence,
    MfaEvidence,
    HipaaTrainingEvidence,
    OffboardingEvidence,
    NistAiTrainingEvidence,
}

#[derive(Subcommand, Debug)]
pub enum UserDocumentAction {
    /// List a user's documents
    List {
        /// User ID
        user_id: String,
        /// Only documents with this name
        #[arg(long)]
        name: Option<String>,
        /// Only documents of this type
        #[arg(long = "type", value_enum, ignore_case = true)]
        doc_type: Option<UserDocumentListType>,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DocumentExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one user document
    Get {
        /// User ID
        user_id: String,
        /// Document ID
        document_id: String,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DocumentExpand>,
    },
    /// Upload a user document: --file (multipart) or --file-key (JSON), not both
    Upload {
        /// User ID (required unless --example)
        #[arg(required_unless_present = "example")]
        user_id: Option<String>,
        /// Path to the file to upload (sent multipart)
        #[arg(long, conflicts_with_all = ["file_key", "data"])]
        file: Option<std::path::PathBuf>,
        /// `objectKey` of a file already PUT to an `upload-url` (sent as JSON)
        #[arg(long)]
        file_key: Option<String>,
        /// Document type (required unless --data carries `type`, or --example)
        #[arg(long = "type", value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        doc_type: Option<UserDocumentType>,
        /// When the compliance was completed, RFC 3339 (not in the future for training types)
        #[arg(long)]
        completion_date: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete one user document
    Remove {
        /// User ID
        user_id: String,
        /// Document ID
        document_id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum DeviceDocumentAction {
    /// List a device's documents (one response, no paging)
    List {
        /// Device ID
        device_id: String,
        /// Only documents of this type
        #[arg(long = "type", value_enum, ignore_case = true)]
        doc_type: Option<DeviceDocumentType>,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DocumentExpand>,
    },
    /// Get one device document
    Get {
        /// Device ID
        device_id: String,
        /// Document ID
        document_id: String,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DocumentExpand>,
    },
    /// Delete one device document
    Remove {
        /// Device ID
        device_id: String,
        /// Document ID
        document_id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum VendorDocumentAction {
    /// List a vendor's documents
    List {
        /// Vendor ID
        vendor_id: String,
        /// Only documents of this type
        #[arg(long = "type", value_enum, ignore_case = true)]
        doc_type: Option<VendorDocumentType>,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<DocumentExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one vendor document
    Get {
        /// Vendor ID
        vendor_id: String,
        /// Document ID
        document_id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum RiskDocumentAction {
    /// List a risk's documents
    List {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one risk document
    Get {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Document ID
        document_id: String,
    },
    /// Delete one risk document
    Remove {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Document ID
        document_id: String,
    },
}
