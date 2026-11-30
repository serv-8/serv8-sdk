// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:SDK
// SPDX-License-Identifier: Apache-2.0

//! # serv8 - Serv8 workspace namespace facade
//!
//! Every serv8 crate is named `serv8::{leaf}` and is imported through this
//! facade; service-scoped crates nest under their service module
//! (`sentin8/design/sentin8-architecture-principles.md` §2.1). A consumer
//! writes `use serv8::ticket::contracts::Ticket`, never a bare leaf import.
//!
//! The facade re-exports contracts only. SDK clients arrive with the service
//! crates that ship them, so this crate stays dependency-light and a consumer
//! can adopt the vertical's vocabulary without the platform stack.
//!
//! ```text
//! use serv8::agent::contracts::AutonomyLevel;
//! use serv8::ticket::contracts::TicketState;
//!
//! assert!(AutonomyLevel::ExecuteGated.may_write());
//! assert!(TicketState::New.is_open());
//! ```

#![deny(missing_docs)]

/// Serv8:Agent - governance: processes, owners, bindings, autonomy, gates.
pub mod agent {
    pub use serv8_agent_contracts as contracts;
}

/// Serv8:Catalog - the service catalogue, commitments, targets, rules and
/// calendars.
pub mod catalog {
    pub use serv8_catalog_contracts as contracts;
}

/// Serv8:Ticket - incident and service request management.
pub mod ticket {
    pub use serv8_ticket_contracts as contracts;
}

/// Serv8:Problem - problem management and the known error database.
pub mod problem {
    pub use serv8_problem_contracts as contracts;
}

/// Serv8:CMDB - configuration items and the dependency graph.
pub mod cmdb {
    pub use serv8_cmdb_contracts as contracts;
}

/// Serv8:Change - change management and release.
pub mod change {
    pub use serv8_change_contracts as contracts;
}

/// Serv8:SecOps - information security incident handling.
pub mod secops {
    pub use serv8_secops_contracts as contracts;
}

/// Serv8:Ops - availability, continuity, capacity and service reporting.
pub mod ops {
    pub use serv8_ops_contracts as contracts;
}

/// Serv8:Supplier - suppliers, contracts and customer relationship.
pub mod supplier {
    pub use serv8_supplier_contracts as contracts;
}

/// Serv8:CSI - continual service improvement.
pub mod csi {
    pub use serv8_csi_contracts as contracts;
}

/// Serv8:MCP - the stateless Model Context Protocol surface.
pub mod mcp {
    pub use serv8_mcp_contracts as contracts;
}

/// The HTTP header that carries the correlation identifier across services.
pub const CORRELATION_ID_HEADER: &str = "x-correlation-id";

/// Generate a correlation identifier for an outbound call.
pub fn generate_correlation_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facade_reexports_every_service_vocabulary() {
        // One assertion per module so a missing re-export fails the build here
        // rather than in a consumer.
        assert!(!agent::contracts::AutonomyLevel::Shadow.may_write());
        assert!(catalog::contracts::Lifecycle::Live.is_live());
        assert!(ticket::contracts::TicketState::New.is_open());
        let _ = problem::contracts::ProblemState::Candidate;
        let _ = cmdb::contracts::CiClass::Server;
        let _ = change::contracts::ChangeType::Standard;
        let _ = secops::contracts::Verdict::FalsePositive;
        let _ = ops::contracts::MetricKind::Availability;
        let _ = supplier::contracts::SupplierState::Active;
        let _ = csi::contracts::ImprovementState::Proposed;
        let _ = mcp::contracts::Exposure::Disabled;
    }

    #[test]
    fn correlation_ids_are_unique_and_non_empty() {
        let a = generate_correlation_id();
        let b = generate_correlation_id();
        assert_ne!(a, b);
        assert_eq!(CORRELATION_ID_HEADER, "x-correlation-id");
    }
}

/// The field-level SDUI admin surface.
///
/// Every service serves `GET /v1/admin/ui/{page}`; this crate builds the page
/// definition the renderer reads, and the row envelope its table loads. Declare
/// a [`admin_ui::Resource`] with the columns an operator needs and the page is
/// correct by construction - a table with no columns, or a row source the loader
/// cannot read, is refused at declaration instead of rendering an empty panel.
pub mod admin_ui {
    pub use serv8_admin_ui::*;
}

/// The form-time validation plane.
///
/// A declarative workflow evaluated against a form's current values, with no side
/// effect. A renderer and a submission path read the same answer, which is the
/// point: a rule enforced on submit but not shown is a trap, and a rule shown but
/// not enforced is decoration.
pub mod validate {
    pub use serv8_validate::*;
}
