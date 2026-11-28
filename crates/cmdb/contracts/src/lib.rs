// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:CMDB
// SPDX-License-Identifier: Apache-2.0

//! # serv8-cmdb-contracts
//!
//! Configuration items and the graph they form. A dependency path reports
//! three independent properties, because a bounded answer, an answer with a
//! known hole, and an answer that under-counts fan-out are three different
//! risks to weigh (design `serv8-cmdb/DESIGN.md` §2).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A configuration item was recorded.
    pub const CI_CREATED: &str = "serv8:cmdb:ci:created";
    /// A configuration item's recorded state changed.
    pub const CI_UPDATED: &str = "serv8:cmdb:ci:updated";
    /// A configuration item was retired.
    pub const CI_RETIRED: &str = "serv8:cmdb:ci:retired";
    /// A dependency edge changed: stored blast radii are now stale.
    pub const EDGE_CHANGED: &str = "serv8:cmdb:edge:changed";
    /// Recorded and observed state diverged.
    pub const DRIFT_DETECTED: &str = "serv8:cmdb:drift:detected";
}

/// Events this service consumes.
pub mod consumed {
    /// A deployment was recorded.
    pub const RELEASE_DEPLOYED: &str = "serv8:change:release:deployed";
    /// An incident was resolved against a CI.
    pub const INCIDENT_RESOLVED: &str = "serv8:ticket:incident:resolved";
}

/// The declared configuration item classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CiClass {
    /// A physical or virtual machine.
    Server,
    /// A running application.
    Application,
    /// A programming interface.
    Api,
    /// A data store.
    Database,
    /// A network device or segment.
    Network,
    /// A service as the customer experiences it.
    Service,
    /// A managed endpoint.
    Endpoint,
}

/// A configuration item's lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CiLifecycle {
    /// Designed, not yet running.
    Planned,
    /// In service.
    Live,
    /// Withdrawn.
    Retired,
}

impl CiLifecycle {
    /// Whether a new dependency edge may attach to this item.
    pub fn admits_new_edges(self) -> bool {
        !matches!(self, Self::Retired)
    }
}

/// The declared dependency relationship kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// The source needs the target.
    DependsOn,
    /// The source runs on the target.
    Hosts,
    /// The source forwards to the target.
    RoutesTo,
    /// The source replicates into the target.
    ReplicatesTo,
    /// The source authenticates through the target.
    AuthenticatesVia,
}

/// One end of a multi-position edge. A single-position edge has no ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeEnd {
    /// The first position.
    A,
    /// The second position.
    B,
}

/// A typed, directed dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CiEdge {
    /// The edge.
    pub id: Uuid,
    /// Where it starts.
    pub from_ci: Uuid,
    /// Where it ends.
    pub to_ci: Uuid,
    /// The relationship.
    pub kind: EdgeKind,
    /// The start position, for a multi-position edge.
    pub from_end: Option<EdgeEnd>,
    /// The end position, for a multi-position edge.
    pub to_end: Option<EdgeEnd>,
    /// Whether the hop is transparent in path reporting while remaining a real
    /// item in its own right.
    pub pass_through: bool,
    /// Whether this is a breakout: one target reaches several.
    pub is_positional: bool,
    /// Where the evidence for the dependency lives.
    pub evidence_ref: Option<String>,
}

impl CiEdge {
    /// A positional edge carries ends on both sides or on neither; a mixed edge
    /// is a defect.
    pub fn ends_are_consistent(&self) -> bool {
        self.from_end.is_some() == self.to_end.is_some()
    }

    /// A dependency cannot point at itself.
    pub fn is_self_edge(&self) -> bool {
        self.from_ci == self.to_ci
    }
}

/// A configuration item's recorded state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ci {
    /// The item.
    pub id: Uuid,
    /// What kind of thing it is.
    pub class: CiClass,
    /// Display name.
    pub name: String,
    /// The identifier the discovery source uses for it.
    pub external_ref: Option<String>,
    /// Where it is in its lifecycle.
    pub lifecycle: CiLifecycle,
    /// The service it realises.
    pub catalogue_item_id: Option<Uuid>,
    /// Increments on every recorded-state change; a stored blast radius stamps
    /// against it.
    pub revision: i64,
    /// Whether it collapses in path reporting.
    pub pass_through: bool,
}

/// Which direction a traversal walks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraversalDirection {
    /// Who does this depend on.
    Downstream,
    /// Who depends on this.
    Upstream,
    /// Both.
    Both,
}

/// A bounded traversal request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraversalQuery {
    /// The starting items.
    pub ci_ids: Vec<Uuid>,
    /// Which way to walk.
    pub direction: TraversalDirection,
    /// How far to walk. Capped; an unbounded walk on a read path is refused.
    pub depth: u8,
}

/// The traversal's answer. Three independent facts, never one flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraversalResult {
    /// The affected items.
    pub affected: Vec<Uuid>,
    /// The CMDB revision the answer was computed at.
    pub revision: i64,
    /// The depth cap stopped the walk, so the set may be larger than reported.
    pub truncated: bool,
    /// Every path terminated at a real endpoint, so there is no unconnected end.
    pub is_complete: bool,
    /// A path crossed a breakout, so one target affects several.
    pub is_split: bool,
}

/// What a discovery run found wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftKind {
    /// Observed with no recorded counterpart.
    Unauthorised,
    /// Changed outside an approved change.
    ChangedOutsideChange,
    /// Recorded but no longer observed.
    Missing,
    /// Present in both, with differing attributes.
    AttributeDrift,
}

/// Where a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftState {
    /// Awaiting a human decision.
    Open,
    /// The observed state was adopted.
    Accepted,
    /// The observation was judged wrong.
    Rejected,
}

/// A divergence between recorded and observed state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftFinding {
    /// The finding.
    pub id: Uuid,
    /// The run that produced it.
    pub run_id: Uuid,
    /// The item it concerns, when the item is recorded.
    pub ci_id: Option<Uuid>,
    /// What kind of divergence.
    pub kind: DriftKind,
    /// What was seen.
    pub detail: String,
    /// Where it is.
    pub state: DriftState,
    /// The human who decided it.
    pub decided_by: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(from: Uuid, to: Uuid) -> CiEdge {
        CiEdge {
            id: Uuid::nil(),
            from_ci: from,
            to_ci: to,
            kind: EdgeKind::DependsOn,
            from_end: None,
            to_end: None,
            pass_through: false,
            is_positional: false,
            evidence_ref: None,
        }
    }

    #[test]
    fn self_edges_are_detected() {
        let id = Uuid::new_v4();
        assert!(edge(id, id).is_self_edge());
        assert!(!edge(Uuid::new_v4(), Uuid::new_v4()).is_self_edge());
    }

    #[test]
    fn mixed_positional_ends_are_inconsistent() {
        let mut e = edge(Uuid::new_v4(), Uuid::new_v4());
        assert!(e.ends_are_consistent());
        e.from_end = Some(EdgeEnd::A);
        assert!(!e.ends_are_consistent());
    }

    #[test]
    fn retired_items_take_no_new_edges() {
        assert!(!CiLifecycle::Retired.admits_new_edges());
        assert!(CiLifecycle::Live.admits_new_edges());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::CI_CREATED,
            events::EDGE_CHANGED,
            events::DRIFT_DETECTED,
            consumed::RELEASE_DEPLOYED,
            consumed::INCIDENT_RESOLVED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
