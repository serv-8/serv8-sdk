// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Agent
// SPDX-License-Identifier: Apache-2.0

//! # serv8-agent-contracts
//!
//! The governance vocabulary every other serv8 service speaks: the autonomy
//! ladder, the risk-class codes, the binding resolution a caller caches, and
//! the gate evaluation request and verdict.
//!
//! The gate is the vertical's enforcement point, so this contract is the most
//! load-bearing in the vertical: a verdict that cannot be evaluated must carry
//! a park or a deny, never an allow (design `serv8-agent/DESIGN.md` §8
//! invariant 9).
//!
//! ```text
//! use serv8_agent_contracts::{AutonomyLevel, GateVerdict, ParkReason};
//!
//! let level = AutonomyLevel::ExecuteGated;
//! assert_eq!(level.next_up(), Some(AutonomyLevel::ExecuteAuto));
//! assert!(GateVerdict::park(ParkReason::Confidence).blocks_write());
//! ```

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits (`vertical:service:resource:operation`).
pub mod events {
    /// A binding was created, changed or suspended.
    pub const BINDING_CHANGED: &str = "serv8:agent:binding:changed";
    /// An owner promoted or demoted a binding.
    pub const AUTONOMY_CHANGED: &str = "serv8:agent:autonomy:changed";
    /// A gate parked an action and a human decision is required.
    pub const GATE_TRIPPED: &str = "serv8:agent:gate:tripped";
}

/// The declared autonomy ladder. Promotion moves exactly one step; demotion
/// may move any number of steps downward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyLevel {
    /// Read-only: recommendations are recorded, no write scope is granted.
    Shadow,
    /// Read-only plus visible advice; still no write scope.
    Advise,
    /// Writes are permitted only behind a recorded human approval.
    ExecuteGated,
    /// Writes are permitted without a per-action approval.
    ExecuteAuto,
}

impl AutonomyLevel {
    /// The level one step up the ladder, or `None` at the top.
    pub fn next_up(self) -> Option<Self> {
        match self {
            Self::Shadow => Some(Self::Advise),
            Self::Advise => Some(Self::ExecuteGated),
            Self::ExecuteGated => Some(Self::ExecuteAuto),
            Self::ExecuteAuto => None,
        }
    }

    /// Whether this level is permitted to write at all.
    pub fn may_write(self) -> bool {
        matches!(self, Self::ExecuteGated | Self::ExecuteAuto)
    }

    /// Whether a write at this level still needs a per-action approval.
    pub fn requires_gate(self) -> bool {
        matches!(self, Self::ExecuteGated)
    }
}

/// The binding's runtime state. `Suspended` blocks every write from the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingState {
    /// The binding is in force.
    Enabled,
    /// Every write is refused until reinstated at `shadow`.
    Suspended,
}

/// The seeded risk-class codes. Gating is expressed against these.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskClass {
    /// Reading a record.
    Read,
    /// Writing a record.
    Write,
    /// Moving money or committing spend.
    Financial,
    /// Touching a production environment.
    Production,
    /// Creating, changing or disabling an identity.
    Identity,
    /// Acting inside a security case.
    Security,
    /// Seeded rows may be extended by an environment; this carries one.
    Other(String),
}

/// Why a gate parked or denied an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParkReason {
    /// The run carried no confidence score: fail closed.
    Confidence,
    /// The committed spend crossed the binding threshold.
    Spend,
    /// The action's risk class is in the binding's gated set.
    RiskClass,
}

/// Why a gate denied an action outright.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DenyReason {
    /// No binding exists for the agent in this environment.
    NoBinding,
    /// The bound process has no resolvable human owner.
    NoOwner,
    /// The binding is suspended.
    Suspended,
    /// The autonomy level does not permit a write.
    AutonomyTooLow,
}

/// A gate verdict. A verdict that could not be evaluated is never `Allow`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "result")]
pub enum GateVerdict {
    /// The action may proceed.
    Allow,
    /// The action must wait for a recorded human decision.
    Park {
        /// Which bound tripped.
        reason: ParkReason,
        /// The decision record the approval will apply to.
        gate_decision_id: Uuid,
    },
    /// The action is refused.
    Deny {
        /// Why it was refused.
        reason: DenyReason,
    },
}

impl GateVerdict {
    /// Construct a park verdict.
    pub fn park(reason: ParkReason, gate_decision_id: Uuid) -> Self {
        Self::Park {
            reason,
            gate_decision_id,
        }
    }

    /// Whether this verdict forbids the write entirely.
    pub fn blocks_write(&self) -> bool {
        matches!(self, Self::Park { .. } | Self::Deny { .. })
    }

    /// Whether the write may proceed now.
    pub fn allows(&self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// The binding facts a caller caches. Refreshed on [`events::BINDING_CHANGED`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindingResolution {
    /// The process the agent is bound to.
    pub process_code: String,
    /// The named human owner of that process.
    pub owner_sub: String,
    /// The current autonomy level.
    pub autonomy: AutonomyLevel,
    /// Whether the binding is in force.
    pub state: BindingState,
    /// Risk classes that always park.
    pub gated_risk_classes: Vec<RiskClass>,
    /// Confidence threshold in basis points (0-10000). A run below this parks.
    pub confidence_threshold_bp: Option<u16>,
    /// Spend threshold in the environment's currency. Above this parks.
    pub spend_threshold: Option<String>,
}

impl BindingResolution {
    /// The decision the domain must take if the binding itself forbids writing,
    /// before any per-action evaluation happens.
    pub fn structural_denial(&self) -> Option<DenyReason> {
        if self.state == BindingState::Suspended {
            return Some(DenyReason::Suspended);
        }
        if !self.autonomy.may_write() {
            return Some(DenyReason::AutonomyTooLow);
        }
        None
    }
}

/// The gate evaluation request. Every field the decision needs is present, so
/// the evaluation is one read and one write with no cross-service call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateRequest {
    /// The agent asking.
    pub agent_name: String,
    /// The domain action, for the ledger.
    pub action: String,
    /// The risk class the owning service assigned to the action.
    pub risk_class: RiskClass,
    /// The run's recorded confidence in basis points, when the platform
    /// supplies one. `None` parks.
    pub confidence_bp: Option<u16>,
    /// The spend this action commits, when it commits any.
    pub spend_amount: Option<String>,
    /// The record the action targets, for correlation.
    pub record_ref: String,
    /// Idempotency key, derived from `(run_id, tool_call_id)`.
    pub idempotency_key: String,
}

/// A recorded gate decision as the ledger exposes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateDecision {
    /// The decision record.
    pub id: Uuid,
    /// The agent the decision concerns.
    pub agent_name: String,
    /// The risk class of the action.
    pub risk_class: RiskClass,
    /// The inputs the decision rested on.
    pub confidence_bp: Option<u16>,
    /// The spend the action committed.
    pub spend_amount: Option<String>,
    /// The verdict.
    pub verdict: GateVerdict,
    /// The record the action targets.
    pub record_ref: String,
    /// The group offered the decision when it parked.
    pub candidate_group: Option<String>,
    /// The person who claimed it.
    pub claimed_by: Option<String>,
    /// The person who decided it.
    pub decided_by: Option<String>,
    /// The decision deadline for its risk class.
    pub due_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_moves_one_step_at_a_time() {
        assert_eq!(AutonomyLevel::Shadow.next_up(), Some(AutonomyLevel::Advise));
        assert_eq!(
            AutonomyLevel::Advise.next_up(),
            Some(AutonomyLevel::ExecuteGated)
        );
        assert_eq!(
            AutonomyLevel::ExecuteGated.next_up(),
            Some(AutonomyLevel::ExecuteAuto)
        );
        assert_eq!(AutonomyLevel::ExecuteAuto.next_up(), None);
    }

    #[test]
    fn shadow_never_writes() {
        assert!(!AutonomyLevel::Shadow.may_write());
        assert!(!AutonomyLevel::Advise.may_write());
        assert!(AutonomyLevel::ExecuteGated.may_write());
        assert!(AutonomyLevel::ExecuteGated.requires_gate());
        assert!(!AutonomyLevel::ExecuteAuto.requires_gate());
    }

    #[test]
    fn park_and_deny_block_the_write() {
        assert!(GateVerdict::park(ParkReason::Confidence, Uuid::nil()).blocks_write());
        assert!(GateVerdict::Deny {
            reason: DenyReason::NoOwner
        }
        .blocks_write());
        assert!(GateVerdict::Allow.allows());
    }

    #[test]
    fn suspended_binding_denies_structurally() {
        let binding = BindingResolution {
            process_code: "ISRM".into(),
            owner_sub: "user-1".into(),
            autonomy: AutonomyLevel::ExecuteAuto,
            state: BindingState::Suspended,
            gated_risk_classes: vec![],
            confidence_threshold_bp: None,
            spend_threshold: None,
        };
        assert_eq!(binding.structural_denial(), Some(DenyReason::Suspended));
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::BINDING_CHANGED,
            events::AUTONOMY_CHANGED,
            events::GATE_TRIPPED,
        ] {
            assert!(!name.contains('.'), "event name must not contain a dot");
            assert!(name.split(':').count() >= 4, "four colon segments: {name}");
            assert!(name.starts_with("serv8:agent:"));
        }
    }
}
