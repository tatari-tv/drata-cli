//! Custom Connection resource attribute path. Pure.

use crate::path;
use eyre::Result;

/// `/workspaces/{w}/custom-connections/{c}/resources/{r}/attributes`, each id
/// one encoded segment: `connection_id` and `resource_id` may be
/// `name:<clientAlias or resource name>`, and a name can hold a space or slash.
pub fn attributes_path(workspace_id: &str, connection_id: &str, resource_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/custom-connections/{connectionId}/resources/{resourceId}/attributes",
        &[&workspace_id, &connection_id, &resource_id],
    )
}

#[cfg(test)]
mod tests;
