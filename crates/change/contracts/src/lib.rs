// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Change
// SPDX-License-Identifier: Apache-2.0

//! # serv8-change-contracts
//!
//! Change and release: the three change types, the one narrow conjunction that
//! permits automatic approval, the stored blast radius, and the deployment that
//! cannot exist without an approved change (design `serv8-change/DESIGN.md`
//! §2 and §8).
//!
//! ```text
//! use serv8_change_contracts::{ChangeType, RiskLevel, may_auto_approve};
//!
//! assert!(may_auto_approve(ChangeType::Standard, RiskLevel::Low));
//! assert!(!may_auto_approve(ChangeType::Standard, RiskLevel::High));
//! assert!(!may_auto_approve(ChangeType::Normal, RiskLevel::Low));
//! ```

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A change entered assessment.
    pub const CHANGE_SUBMITTED: &str = "serv8:change:change:submitted";
    /// An approval decision landed, human or narrow automatic.
    pub const CHANGE_APPROVED: &str = "serv8:change:change:approved";
    /// A change finished verification successfully.
    pub const CHANGE_COMPLETED: &str = "serv8:change:change:completed";
    /// Verification failed and rollback ran.
    pub const CHANGE_ROLLED_BACK: &str = "serv8:change:change:rolled_back";
    /// A deployment was recorded.
    pub const RELEASE_DEPLOYED: &str = "serv8:change:release:deployed";
}

/// Events this service consumes.
pub mod consumed {
    /// A dependency edge changed: every stored blast radius is stale.
    pub const EDGE_CHANGED: &str = "serv8:cmdb:edge:changed";
    /// A configuration item changed.
    pub const CI_UPDATED: &str = "serv8:cmdb:ci:updated";
}

/// Standard, normal or emergency. These are types sharing one state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeType {
    /// Pre-approved by policy; may be automatically approved when low risk.
    Standard,
    /// Requires assessment and a human decision.
    Normal,
    /// Requires assessment and a human decision, expedited.
    Emergency,
}

/// The computed risk of implementing a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    /// Bounded and understood.
    Low,
    /// Requires a reviewer's judgement.
    Medium,
    /// Reaches beyond the intended target set.
    High,
}

/// Whether this combination permits automatic approval. The predicate is a
/// conjunction and lives here so there is exactly one implementation of it.
pub fn may_auto_approve(change_type: ChangeType, risk: RiskLevel) -> bool {
    matches!(change_type, ChangeType::Standard) && matches!(risk, RiskLevel::Low)
}

/// Where a change is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeState {
    /// Being written.
    Draft,
    /// Submitted for assessment.
    Submitted,
    /// Risk computed.
    Assessed,
    /// Waiting for the CAB.
    CabReview,
    /// Permitted to proceed.
    Approved,
    /// Refused.
    Rejected,
    /// A window was assigned.
    Scheduled,
    /// Deployment under way.
    Implementing,
    /// Deployment done, verification running.
    Verifying,
    /// Verified.
    Completed,
    /// Verification failed and rollback ran.
    RolledBack,
}

/// Who made an approval decision. The distinction keeps an automatic approval
/// auditable separately from a human one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeciderKind {
    /// A human CAB member.
    Human,
    /// The narrow standard-plus-low-risk rule.
    AgentAuto,
}

/// How a change may move.
pub fn change_may_move_to(from: ChangeState, to: ChangeState) -> bool {
    use ChangeState::*;
    matches!(
        (from, to),
        (Draft, Submitted)
            | (Submitted, Assessed)
            | (Assessed, CabReview)
            | (Assessed, Approved)
            | (CabReview, Approved)
            | (CabReview, Rejected)
            | (Approved, Scheduled)
            | (Scheduled, Implementing)
            | (Implementing, Verifying)
            | (Verifying, Completed)
            | (Verifying, RolledBack)
    )
}

/// A recorded approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeApproval {
    /// The approval.
    pub id: Uuid,
    /// The change it permits.
    pub change_id: Uuid,
    /// Whether it permits or refuses.
    pub approved: bool,
    /// The person who decided it, when a human did.
    pub decided_by: Option<String>,
    /// Whether the decidier was a human or the narrow automatic rule.
    pub decider_kind: DeciderKind,
    /// The evidence the decision rested on.
    pub evidence_ref: Option<String>,
}

/// The stored blast radius. It records the CMDB revision it was computed
/// against, so an answer that outlived its graph is visibly stale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlastRadius {
    /// The record.
    pub id: Uuid,
    /// The change it belongs to.
    pub change_id: Uuid,
    /// The CMDB revision it was computed at.
    pub cmdb_revision: i64,
    /// The affected items.
    pub affected_cis: Vec<Uuid>,
    /// How far the walk went.
    pub max_depth: u8,
    /// The depth cap stopped the walk.
    pub truncated: bool,
    /// Whether an intervening edge change invalidated it.
    pub stale: bool,
}

impl BlastRadius {
    /// Whether this radius may support an approval decision.
    pub fn supports_approval(&self) -> bool {
        !self.stale
    }
}

/// Where a deployment is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentState {
    /// In flight.
    Deploying,
    /// Done, being verified.
    Verifying,
    /// Verified.
    Completed,
    /// Verification failed and rollback ran.
    RolledBack,
    /// Failed outright.
    Failed,
}

/// The verdict of one declared health check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthVerdict {
    /// The check passed.
    Pass,
    /// The check failed.
    Fail,
    /// No verdict was obtainable. Never treated as a pass.
    Unknown,
}

/// Whether a set of check verdicts permits completing the change. A single
/// unknown is not a pass, and no checks at all cannot complete a change.
pub fn checks_permit_completion(verdicts: &[HealthVerdict]) -> bool {
    !verdicts.is_empty() && verdicts.iter().all(|v| matches!(v, HealthVerdict::Pass))
}

/// A deployment record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deployment {
    /// The deployment.
    pub id: Uuid,
    /// The release it delivers.
    pub release_id: Uuid,
    /// The approved change that authorises it.
    pub change_id: Uuid,
    /// Where it is.
    pub state: DeploymentState,
    /// The pipeline's own reference, used to dedupe a redelivered callback.
    pub pipeline_ref: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_standard_and_low_may_auto_approve() {
        assert!(may_auto_approve(ChangeType::Standard, RiskLevel::Low));
        assert!(!may_auto_approve(ChangeType::Standard, RiskLevel::Medium));
        assert!(!may_auto_approve(ChangeType::Normal, RiskLevel::Low));
        assert!(!may_auto_approve(ChangeType::Emergency, RiskLevel::Low));
    }

    #[test]
    fn unknown_verdict_never_completes_a_change() {
        assert!(!checks_permit_completion(&[]));
        assert!(!checks_permit_completion(&[HealthVerdict::Unknown]));
        assert!(!checks_permit_completion(&[
            HealthVerdict::Pass,
            HealthVerdict::Fail
        ]));
        assert!(checks_permit_completion(&[
            HealthVerdict::Pass,
            HealthVerdict::Pass
        ]));
    }

    #[test]
    fn a_stale_radius_does_not_support_approval() {
        let mut radius = BlastRadius {
            id: Uuid::nil(),
            change_id: Uuid::nil(),
            cmdb_revision: 7,
            affected_cis: vec![],
            max_depth: 6,
            truncated: false,
            stale: false,
        };
        assert!(radius.supports_approval());
        radius.stale = true;
        assert!(!radius.supports_approval());
    }

    #[test]
    fn a_change_cannot_skip_assessment() {
        assert!(!change_may_move_to(
            ChangeState::Draft,
            ChangeState::Approved
        ));
        assert!(change_may_move_to(
            ChangeState::Submitted,
            ChangeState::Assessed
        ));
        assert!(change_may_move_to(
            ChangeState::Assessed,
            ChangeState::Approved
        ));
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::CHANGE_SUBMITTED,
            events::CHANGE_APPROVED,
            events::CHANGE_COMPLETED,
            events::CHANGE_ROLLED_BACK,
            events::RELEASE_DEPLOYED,
            consumed::EDGE_CHANGED,
            consumed::CI_UPDATED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
