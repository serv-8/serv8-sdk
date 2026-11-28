// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:MCP
// SPDX-License-Identifier: Apache-2.0

//! # serv8-mcp-contracts
//!
//! The stateless adapter's vocabulary: a declared tool entry, the exposure
//! rules that keep the surface closed until an administrator opens it, and the
//! protocol error mapping. The adapter holds no state, so this crate carries no
//! storage types at all - that is the design, not an omission
//! (design `serv8-mcp/DESIGN.md` §3 and §8).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};

/// Whether the MCP listener answers at all. Off until an environment
/// administrator enables it, whatever token a request carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exposure {
    /// Refuses every request.
    Disabled,
    /// Answers at the declared hostnames only.
    Enabled,
}

impl Exposure {
    /// Whether a request may be considered at all.
    pub fn admits_requests(self) -> bool {
        matches!(self, Self::Enabled)
    }
}

/// Whether a tool reads or writes. A write tool is not a privilege escalation:
/// the owning service still applies the caller's autonomy gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// A read of the owning service.
    Read,
    /// A write on the owning service, subject to its gate.
    Write,
}

/// One declared tool. The registry is configuration, never discovered at
/// runtime, so the exposed surface cannot drift silently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDeclaration {
    /// The MCP tool name.
    pub name: String,
    /// The owning service.
    pub service_type: String,
    /// The method the adapter calls.
    pub method: String,
    /// The path the adapter calls.
    pub path: String,
    /// The scope the owning service will decide against.
    pub required_scope: String,
    /// Read or write.
    pub kind: ToolKind,
    /// The JSON Schema the arguments are validated against.
    pub input_schema: serde_json::Value,
}

impl ToolDeclaration {
    /// The declaration is complete: every field a dispatch needs is present and
    /// the schema is an object.
    pub fn is_dispatchable(&self) -> bool {
        !self.name.is_empty()
            && !self.path.is_empty()
            && !self.required_scope.is_empty()
            && self
                .input_schema
                .get("type")
                .and_then(|t| t.as_str())
                .map(|t| t == "object")
                .unwrap_or(false)
    }

    /// A write tool must state that the owning service's gate applies, so a
    /// caller is not surprised by a parked result.
    pub fn is_write(&self) -> bool {
        matches!(self.kind, ToolKind::Write)
    }
}

/// The JSON-RPC error codes the adapter emits. The mapping is fixed so a caller
/// can branch on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolError {
    /// The tool is not in the registry.
    MethodNotFound,
    /// The arguments failed schema validation.
    InvalidParams,
    /// The caller is not permitted.
    Forbidden,
    /// The owning service could not be reached or failed.
    InternalError,
}

impl ProtocolError {
    /// The JSON-RPC 2.0 code for this error.
    pub fn code(self) -> i32 {
        match self {
            Self::MethodNotFound => -32601,
            Self::InvalidParams => -32602,
            Self::Forbidden => -32001,
            Self::InternalError => -32603,
        }
    }

    /// A short message suitable for the error object.
    pub fn message(self) -> &'static str {
        match self {
            Self::MethodNotFound => "method not found",
            Self::InvalidParams => "invalid params",
            Self::Forbidden => "forbidden",
            Self::InternalError => "internal error",
        }
    }

    /// Map the owning service's HTTP status onto a protocol error.
    pub fn from_http_status(status: u16) -> Self {
        match status {
            400 | 422 => Self::InvalidParams,
            401 | 403 => Self::Forbidden,
            404 => Self::MethodNotFound,
            _ => Self::InternalError,
        }
    }
}

/// The credential classes the adapter accepts. A broader class is refused
/// before dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialClass {
    /// A certificate-bound machine workload token.
    WorkloadM2m,
    /// A user personal access token.
    UserPersonalAccess,
    /// An OAuth authorization-code token. Refused.
    AuthorizationCode,
    /// A delegated token acting for another user. Refused.
    Delegated,
}

impl CredentialClass {
    /// Whether the adapter accepts this class.
    pub fn is_accepted(self) -> bool {
        matches!(self, Self::WorkloadM2m | Self::UserPersonalAccess)
    }
}

/// The declared tool set an environment exposes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolRegistry {
    /// Whether the listener answers.
    pub exposure: Exposure,
    /// The hostnames the listener answers at.
    pub allowed_hosts: Vec<String>,
    /// The declared tools.
    pub tools: Vec<ToolDeclaration>,
}

impl ToolRegistry {
    /// The tool with this name, if declared.
    pub fn find(&self, name: &str) -> Option<&ToolDeclaration> {
        self.tools.iter().find(|t| t.name == name)
    }

    /// Whether a tool call may be considered at all.
    pub fn may_serve(&self) -> bool {
        self.exposure.admits_requests()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_listener_admits_nothing() {
        assert!(!Exposure::Disabled.admits_requests());
        assert!(Exposure::Enabled.admits_requests());
    }

    #[test]
    fn only_two_credential_classes_are_accepted() {
        assert!(CredentialClass::WorkloadM2m.is_accepted());
        assert!(CredentialClass::UserPersonalAccess.is_accepted());
        assert!(!CredentialClass::AuthorizationCode.is_accepted());
        assert!(!CredentialClass::Delegated.is_accepted());
    }

    #[test]
    fn protocol_codes_match_json_rpc() {
        assert_eq!(ProtocolError::MethodNotFound.code(), -32601);
        assert_eq!(ProtocolError::InvalidParams.code(), -32602);
        assert_eq!(ProtocolError::Forbidden.code(), -32001);
        assert_eq!(ProtocolError::InternalError.code(), -32603);
        assert_eq!(
            ProtocolError::from_http_status(403),
            ProtocolError::Forbidden
        );
        assert_eq!(
            ProtocolError::from_http_status(422),
            ProtocolError::InvalidParams
        );
    }

    #[test]
    fn a_tool_without_an_object_schema_is_not_dispatchable() {
        let mut tool = ToolDeclaration {
            name: "serv8_get_incident".into(),
            service_type: "serv8:ticket".into(),
            method: "GET".into(),
            path: "/v1/incidents/{id}".into(),
            required_scope: "serv8:ticket:incident:read".into(),
            kind: ToolKind::Read,
            input_schema: serde_json::json!({"type": "object"}),
        };
        assert!(tool.is_dispatchable());
        tool.input_schema = serde_json::json!("not a schema");
        assert!(!tool.is_dispatchable());
    }
}
