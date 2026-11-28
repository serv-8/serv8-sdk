// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:CSI
// SPDX-License-Identifier: Apache-2.0

//! # serv8-csi-contracts
//!
//! Continual improvement: a register that refuses orphan ideas, and a weekly
//! scan that produces findings rather than silent automation. The register
//! guard and the "draft is not active" rule are encoded here because both are
//! stated business invariants (design `serv8-csi/DESIGN.md` §5 and §8).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// An improvement entry was accepted into the register.
    pub const IMPROVEMENT_REGISTERED: &str = "serv8:csi:improvement:registered";
    /// An improvement was delivered and measured.
    pub const IMPROVEMENT_COMPLETED: &str = "serv8:csi:improvement:completed";
    /// The weekly scan found a repetitive pattern.
    pub const OPTIMISATION_FOUND: &str = "serv8:csi:optimisation:found";
}

/// Events this service consumes.
pub mod consumed {
    /// A ticket reached closed: the scan input.
    pub const INCIDENT_CLOSED: &str = "serv8:ticket:incident:closed";
    /// A change finished verification.
    pub const CHANGE_COMPLETED: &str = "serv8:change:change:completed";
    /// A report was published.
    pub const REPORT_PUBLISHED: &str = "serv8:ops:report:published";
}

/// Where an improvement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImprovementState {
    /// Suggested, not yet accepted.
    Proposed,
    /// Accepted into the register.
    Accepted,
    /// Being delivered.
    InProgress,
    /// Delivered. Only now may a realised return be recorded.
    Completed,
    /// Not pursued.
    Rejected,
    /// Dropped, with a reason.
    Abandoned,
}

impl ImprovementState {
    /// Whether a realised return may be recorded in this state.
    pub fn admits_realised_return(self) -> bool {
        matches!(self, Self::Completed)
    }
}

/// Where an improvement came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImprovementSource {
    /// Entered by a person.
    Manual,
    /// Promoted from an optimisation finding.
    Optimisation,
}

/// An improvement entry. An entry with no owner or no expected benefit is not
/// accepted into the register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImprovementEntry {
    /// The entry.
    pub id: Uuid,
    /// A summary.
    pub title: String,
    /// Where it is.
    pub state: ImprovementState,
    /// The person accountable for delivering it.
    pub owner_sub: Option<String>,
    /// What the business expects to gain.
    pub expected_benefit: Option<String>,
    /// An expected return, when one can be estimated.
    pub expected_roi: Option<f64>,
    /// The realised return, only once delivered.
    pub realised_roi: Option<f64>,
    /// How the entry came about.
    pub source: ImprovementSource,
}

impl ImprovementEntry {
    /// The register guard: a named owner and an expected benefit are both
    /// required.
    pub fn is_admissible(&self) -> bool {
        self.owner_sub
            .as_deref()
            .map(|o| !o.trim().is_empty())
            .unwrap_or(false)
            && self
                .expected_benefit
                .as_deref()
                .map(|b| !b.trim().is_empty())
                .unwrap_or(false)
    }
}

/// Where a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingState {
    /// Produced by a scan, not yet reviewed.
    New,
    /// Became an improvement entry.
    Promoted,
    /// Judged not worth pursuing. Its signature stays dismissed while further
    /// occurrences keep counting.
    Dismissed,
}

/// A recurring handling pattern the scan found, identified by a stable
/// signature so re-running the scan does not produce a second finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimisationFinding {
    /// The finding.
    pub id: Uuid,
    /// A stable hash of the action pattern.
    pub signature: String,
    /// How many times the pattern occurred.
    pub occurrence_count: i32,
    /// Whether the model judged the work mechanical.
    pub mechanical: bool,
    /// A reference to a drafted runbook or agent skill. A draft is never active.
    pub proposed_skill_ref: Option<String>,
    /// Where it is.
    pub state: FindingState,
}

/// Where the evidence for a finding lives and what kind it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    /// A cluster of tickets sharing the pattern.
    TicketCluster,
    /// A measurement.
    Metric,
    /// The model's own reasoning.
    ModelRationale,
}

/// Supporting evidence for a finding or an entry. Evidence carries signatures
/// and counts, never full ticket bodies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingEvidence {
    /// The evidence.
    pub id: Uuid,
    /// The finding it supports, when it supports one.
    pub finding_id: Option<Uuid>,
    /// The entry it supports, when it supports one.
    pub improvement_id: Option<Uuid>,
    /// What kind of evidence it is.
    pub kind: EvidenceKind,
    /// The bounded payload.
    pub payload: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(owner: Option<&str>, benefit: Option<&str>) -> ImprovementEntry {
        ImprovementEntry {
            id: Uuid::nil(),
            title: "automate password resets".into(),
            state: ImprovementState::Proposed,
            owner_sub: owner.map(str::to_owned),
            expected_benefit: benefit.map(str::to_owned),
            expected_roi: None,
            realised_roi: None,
            source: ImprovementSource::Manual,
        }
    }

    #[test]
    fn register_rejects_orphan_entries() {
        assert!(!entry(None, Some("40 hours a month")).is_admissible());
        assert!(!entry(Some("user-1"), None).is_admissible());
        assert!(!entry(Some("  "), Some("40 hours a month")).is_admissible());
        assert!(entry(Some("user-1"), Some("40 hours a month")).is_admissible());
    }

    #[test]
    fn realised_return_only_after_completion() {
        assert!(!ImprovementState::InProgress.admits_realised_return());
        assert!(ImprovementState::Completed.admits_realised_return());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::IMPROVEMENT_REGISTERED,
            events::IMPROVEMENT_COMPLETED,
            events::OPTIMISATION_FOUND,
            consumed::INCIDENT_CLOSED,
            consumed::REPORT_PUBLISHED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
