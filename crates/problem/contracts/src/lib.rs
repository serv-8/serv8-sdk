// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Problem
// SPDX-License-Identifier: Apache-2.0

//! # serv8-problem-contracts
//!
//! Recurring incidents and the workarounds that end them. A cluster is a
//! working set, a problem is a decision about one, and a known error is a
//! published workaround - three distinct things that this vocabulary keeps
//! distinct (design `serv8-problem/DESIGN.md` §2 and §5).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A recurrence cluster became a problem.
    pub const PROBLEM_CREATED: &str = "serv8:problem:problem:created";
    /// A problem was concluded.
    pub const PROBLEM_RESOLVED: &str = "serv8:problem:problem:resolved";
    /// A workaround became available to triage.
    pub const KNOWN_ERROR_PUBLISHED: &str = "serv8:problem:known_error:published";
}

/// Events this service consumes.
pub mod consumed {
    /// A ticket reached closed: the clustering input.
    pub const INCIDENT_CLOSED: &str = "serv8:ticket:incident:closed";
    /// A major incident was declared.
    pub const INCIDENT_MAJOR_DECLARED: &str = "serv8:ticket:incident:major_declared";
}

/// Where a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemState {
    /// Agent-produced, awaiting investigation.
    Candidate,
    /// A problem manager accepted it as a real problem.
    Confirmed,
    /// The cause was removed.
    Resolved,
    /// Concluded.
    Closed,
}

/// Where a known error is. Only `Published` is matched by triage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnownErrorState {
    /// Drafted, not offered. An agent may produce a draft.
    Draft,
    /// Available to triage. Publishing is a human decision.
    Published,
    /// Withdrawn from service.
    Retired,
}

impl KnownErrorState {
    /// Whether triage may match this record.
    pub fn is_matchable(self) -> bool {
        matches!(self, Self::Published)
    }
}

/// A cluster's working state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClusterState {
    /// Accumulating incidents.
    Open,
    /// Became a problem.
    Promoted,
    /// Judged to be noise.
    Dismissed,
}

/// A recurring-incident group. It does not become a problem without a
/// promotion decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cluster {
    /// The cluster.
    pub id: Uuid,
    /// A human-readable label.
    pub label: String,
    /// How many incidents it holds.
    pub size: i32,
    /// How tightly the members resemble each other, 0 to 1.
    pub cohesion: f64,
    /// Where it is.
    pub state: ClusterState,
}

/// A problem record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// The problem.
    pub id: Uuid,
    /// A summary.
    pub title: String,
    /// Where it is.
    pub state: ProblemState,
    /// The identified cause, once known.
    pub root_cause: Option<String>,
    /// The service it concerns.
    pub item_id: Option<Uuid>,
    /// How many distinct incidents it explains.
    pub occurrence_count: i32,
    /// The manager accountable for it.
    pub problem_manager_sub: Option<String>,
}

/// A published workaround. Triage may apply it automatically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownError {
    /// The record.
    pub id: Uuid,
    /// The problem it belongs to.
    pub problem_id: Uuid,
    /// What the user sees.
    pub symptom: String,
    /// What to do about it.
    pub workaround: String,
    /// Where it is.
    pub state: KnownErrorState,
    /// Who published it. Never an agent.
    pub published_by: Option<String>,
}

/// The triage lookup request. Bounded and read-only, so it is safe on the
/// intake path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownErrorLookup {
    /// The similarity threshold a match must clear. A weaker match returns
    /// nothing rather than a poor suggestion.
    pub min_similarity: f32,
    /// The service the incoming incident concerns, when known.
    pub item_id: Option<Uuid>,
}

/// The lookup answer: at most one match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownErrorMatch {
    /// The record.
    pub known_error_id: Uuid,
    /// The workaround to offer.
    pub workaround: String,
    /// How closely it matched.
    pub similarity: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_published_known_errors_are_matchable() {
        assert!(KnownErrorState::Published.is_matchable());
        assert!(!KnownErrorState::Draft.is_matchable());
        assert!(!KnownErrorState::Retired.is_matchable());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::PROBLEM_CREATED,
            events::PROBLEM_RESOLVED,
            events::KNOWN_ERROR_PUBLISHED,
            consumed::INCIDENT_CLOSED,
            consumed::INCIDENT_MAJOR_DECLARED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
