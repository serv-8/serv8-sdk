// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:SecOps
// SPDX-License-Identifier: Apache-2.0

//! # serv8-secops-contracts
//!
//! A security case answers two different questions, and this vocabulary keeps
//! them apart: where the case is ([`CaseState`]) and what it turned out to be
//! ([`Verdict`]). A case closed as a false positive is a valid, countable
//! outcome, because the false-positive rate is what tunes detection
//! (design `serv8-secops/DESIGN.md` §3).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A human analyst confirmed a suspected case.
    pub const INCIDENT_CONFIRMED: &str = "serv8:secops:incident:confirmed";
    /// A case was concluded.
    pub const INCIDENT_RESOLVED: &str = "serv8:secops:incident:resolved";
    /// An approved containment action was executed.
    pub const CONTAINMENT_APPLIED: &str = "serv8:secops:containment:applied";
}

/// Where a case is. Independent of what it turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseState {
    /// Still being worked.
    Open,
    /// Concluded.
    Resolved,
    /// Merged into another case.
    Duplicated,
}

/// What a case turned out to be. Only settable on conclusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Inconclusive.
    Indeterminate,
    /// The detection was real.
    TruePositive,
    /// The detection was wrong: a valid outcome, not a failure.
    FalsePositive,
    /// Something else entirely.
    Other,
    /// The same thing as another case.
    Duplicated,
}

impl Verdict {
    /// Whether setting this verdict requires a link to the case it duplicates.
    pub fn requires_duplicate_link(self) -> bool {
        matches!(self, Self::Duplicated)
    }

    /// Whether the verdict counts as a detection that proved correct.
    pub fn is_detection_confirmed(self) -> bool {
        matches!(self, Self::TruePositive)
    }
}

/// Whether a transition out of a state is permitted. A resolved case cannot
/// return to open; a reopening creates a new linked case, so the
/// false-positive rate stays countable per detection.
pub fn case_may_move_to(from: CaseState, to: CaseState) -> bool {
    matches!(
        (from, to),
        (CaseState::Open, CaseState::Resolved) | (CaseState::Open, CaseState::Duplicated)
    )
}

/// Where one work item of a case is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    /// Not started.
    Waiting,
    /// Being worked.
    InProgress,
    /// Done.
    Completed,
    /// No longer needed.
    Cancel,
}

/// An assignable work item. A case is progressed by completing these, and
/// completing all of them does not by itself resolve the case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityTask {
    /// The task.
    pub id: Uuid,
    /// The case it belongs to.
    pub incident_id: Uuid,
    /// What to do.
    pub title: String,
    /// Where it is.
    pub state: TaskState,
    /// Who owns it.
    pub assignee_sub: Option<String>,
    /// Its order within the case.
    pub order_no: i32,
    /// When it falls due.
    pub due_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// The declared containment actions. Every one of them is gated, with no
/// autonomy level permitting automatic application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainmentKind {
    /// Revoke a token at the identity plane.
    TokenRevoke,
    /// Disable an account.
    AccountDisable,
    /// Isolate an endpoint.
    EndpointIsolate,
    /// Rotate a credential.
    CredentialRotate,
}

/// Where a containment action is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainmentState {
    /// Proposed, awaiting a decision.
    Proposed,
    /// Approved, not yet executed.
    Approved,
    /// Executed.
    Applied,
    /// Execution failed and a person was notified.
    Failed,
}

impl ContainmentState {
    /// Whether the action may execute. Only an approval permits it.
    pub fn may_execute(self) -> bool {
        matches!(self, Self::Approved)
    }
}

/// A proposed, approved or applied containment action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainmentAction {
    /// The action.
    pub id: Uuid,
    /// The case it belongs to.
    pub incident_id: Uuid,
    /// What it does.
    pub kind: ContainmentKind,
    /// What it acts on.
    pub target: serde_json::Value,
    /// Where it is.
    pub state: ContainmentState,
    /// The analyst who approved it.
    pub approved_by: Option<String>,
    /// What happened when it ran.
    pub result_detail: Option<String>,
}

/// A security case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityIncident {
    /// The case.
    pub id: Uuid,
    /// A summary.
    pub title: String,
    /// Where it is.
    pub state: CaseState,
    /// What it turned out to be, only once concluded.
    pub verdict: Option<Verdict>,
    /// How bad it is.
    pub severity: String,
    /// The affected configuration items.
    pub affected_cis: Vec<Uuid>,
    /// The affected identities.
    pub affected_subjects: Vec<String>,
    /// Where the evidence lives.
    pub evidence_ref: Option<String>,
    /// The analyst accountable for it.
    pub analyst_sub: Option<String>,
    /// The case it duplicates, when the verdict is duplicated.
    pub duplicates_case_id: Option<Uuid>,
}

impl SecurityIncident {
    /// The two invariants that keep state and verdict honest: a case is never
    /// resolved without a verdict, and a verdict is never set before
    /// resolution.
    pub fn state_and_verdict_agree(&self) -> bool {
        let concluded = matches!(self.state, CaseState::Resolved | CaseState::Duplicated);
        concluded == self.verdict.is_some()
    }
}

/// A revocation, recorded by reference to the identity plane. Never a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revocation {
    /// The record.
    pub id: Uuid,
    /// The case it belongs to.
    pub incident_id: Uuid,
    /// User, client or token.
    pub subject_kind: String,
    /// What was revoked.
    pub subject_ref: String,
    /// The identity plane's own reference to the revocation.
    pub auth_ref: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_never_returns_to_open() {
        assert!(!case_may_move_to(CaseState::Resolved, CaseState::Open));
        assert!(case_may_move_to(CaseState::Open, CaseState::Resolved));
    }

    #[test]
    fn duplicated_verdict_requires_a_link() {
        assert!(Verdict::Duplicated.requires_duplicate_link());
        assert!(!Verdict::FalsePositive.requires_duplicate_link());
    }

    #[test]
    fn containment_never_executes_before_approval() {
        assert!(!ContainmentState::Proposed.may_execute());
        assert!(ContainmentState::Approved.may_execute());
        assert!(!ContainmentState::Applied.may_execute());
    }

    #[test]
    fn state_and_verdict_must_agree() {
        let mut case = SecurityIncident {
            id: Uuid::nil(),
            title: "suspicious login".into(),
            state: CaseState::Open,
            verdict: None,
            severity: "high".into(),
            affected_cis: vec![],
            affected_subjects: vec![],
            evidence_ref: None,
            analyst_sub: None,
            duplicates_case_id: None,
        };
        assert!(case.state_and_verdict_agree());
        case.state = CaseState::Resolved;
        assert!(!case.state_and_verdict_agree());
        case.verdict = Some(Verdict::FalsePositive);
        assert!(case.state_and_verdict_agree());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::INCIDENT_CONFIRMED,
            events::INCIDENT_RESOLVED,
            events::CONTAINMENT_APPLIED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
