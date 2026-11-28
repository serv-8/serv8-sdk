// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Ticket
// SPDX-License-Identifier: Apache-2.0

//! # serv8-ticket-contracts
//!
//! Demand entering the organisation: one record shape for every channel, the
//! closed lifecycle, the three independent clocks, and the major incident.
//!
//! The clock arithmetic is modelled as a method rather than left to callers,
//! because getting it wrong is the difference between a fair SLA metric and one
//! that measures the customer's own delay (design `serv8-ticket/DESIGN.md` §3
//! "Three clocks, and the one that resets").
//!
//! ```text
//! use serv8_ticket_contracts::ClockState;
//!
//! let paused = ClockState::paused(120);
//! assert_eq!(paused.effective_elapsed_secs(3_600), 3_480);
//! ```

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// An incident or request was logged on any channel.
    pub const INCIDENT_CREATED: &str = "serv8:ticket:incident:created";
    /// Classification, assignment, priority or state changed.
    pub const INCIDENT_UPDATED: &str = "serv8:ticket:incident:updated";
    /// A resolution was applied.
    pub const INCIDENT_RESOLVED: &str = "serv8:ticket:incident:resolved";
    /// A ticket reached closed.
    pub const INCIDENT_CLOSED: &str = "serv8:ticket:incident:closed";
    /// A major incident was declared.
    pub const INCIDENT_MAJOR_DECLARED: &str = "serv8:ticket:incident:major_declared";
    /// A standard request completed.
    pub const REQUEST_FULFILLED: &str = "serv8:ticket:request:fulfilled";
}

/// Events this service consumes.
pub mod consumed {
    /// A workaround became available for triage.
    pub const KNOWN_ERROR_PUBLISHED: &str = "serv8:problem:known_error:published";
    /// A commitment's breach probability crossed the threshold.
    pub const BREACH_RISK_RAISED: &str = "serv8:ops:sla:breach_risk:raised";
    /// A change finished verification.
    pub const CHANGE_COMPLETED: &str = "serv8:change:change:completed";
    /// An environment gained or lost a service.
    pub const SERVICE_UPDATED: &str = "sentin8:sys:service:updated";
}

/// The channel a ticket arrived on. The channel is a declared value; its
/// semantics are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// Chat workspace.
    Slack,
    /// Chat workspace.
    Teams,
    /// Electronic mail.
    Email,
    /// Telephone, recorded by a desk agent.
    Phone,
    /// The customer portal.
    Portal,
    /// A direct API call.
    Api,
    /// Anything else, described in the free detail field.
    Other,
}

/// Where a ticket is in its closed lifecycle. Escalation is a derived layer on
/// top of this, never a state in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketState {
    /// Logged, not yet classified.
    New,
    /// Classified and routed.
    Triaged,
    /// Work under way.
    InProgress,
    /// Blocked on the requester.
    AwaitingCustomer,
    /// A change must land first.
    PendingChange,
    /// A fix is applied, awaiting confirmation.
    Resolved,
    /// Concluded.
    Closed,
    /// Not a service request.
    Rejected,
    /// Aggregated under a major incident.
    Major,
    /// A gated write is waiting for a recorded decision. Never applies a change
    /// on its own.
    AwaitingApproval,
}

impl TicketState {
    /// The closed transition set. Anything unlisted is refused, not coerced.
    pub fn may_move_to(self, target: Self) -> bool {
        use TicketState::*;
        matches!(
            (self, target),
            (New, Triaged)
                | (New, Rejected)
                | (New, AwaitingApproval)
                | (Triaged, InProgress)
                | (Triaged, AwaitingCustomer)
                | (Triaged, AwaitingApproval)
                | (AwaitingCustomer, InProgress)
                | (InProgress, PendingChange)
                | (InProgress, Resolved)
                | (InProgress, AwaitingApproval)
                | (InProgress, Major)
                | (PendingChange, InProgress)
                | (Resolved, Closed)
                | (Resolved, InProgress)
                | (Major, InProgress)
                | (AwaitingApproval, InProgress)
                | (AwaitingApproval, Resolved)
        )
    }

    /// Whether this state pauses the SLA clock: the clock runs if and only if
    /// the ticket is waiting on the requester.
    pub fn pauses_clock(self) -> bool {
        matches!(self, Self::AwaitingCustomer)
    }

    /// Whether the ticket is still live for breach purposes.
    pub fn is_open(self) -> bool {
        !matches!(self, Self::Closed | Self::Rejected)
    }
}

/// The three independent promises, and whether each has been missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ClockFlags {
    /// The first-response promise was missed.
    pub tto_passed: bool,
    /// The update promise was missed.
    pub ttu_passed: bool,
    /// The resolution promise was missed.
    pub ttr_passed: bool,
}

/// The accumulated customer-pending accounting. Elapsed time is always wall
/// time minus the pending accumulation, minus the currently open pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ClockState {
    /// Minutes the customer has held the ticket, already folded in.
    pub pending_total_minutes: i64,
    /// Seconds since the current pause began, while paused.
    pub pending_since_secs: Option<i64>,
}

impl ClockState {
    /// A running clock with accumulated pending time and no open pause.
    pub fn running(pending_total_minutes: i64) -> Self {
        Self {
            pending_total_minutes,
            pending_since_secs: None,
        }
    }

    /// A clock paused this many seconds ago.
    pub fn paused(elapsed_in_pause_secs: i64) -> Self {
        Self {
            pending_total_minutes: 0,
            pending_since_secs: Some(elapsed_in_pause_secs),
        }
    }

    /// Effective elapsed seconds, with customer-held time excluded.
    pub fn effective_elapsed_secs(&self, wall_clock_secs: i64) -> i64 {
        let folded = self.pending_total_minutes * 60;
        wall_clock_secs - folded - self.pending_since_secs.unwrap_or(0)
    }

    /// Whether the clock is currently stopped.
    pub fn is_paused(&self) -> bool {
        self.pending_since_secs.is_some()
    }
}

/// The requester's contact address. One person has many addresses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequesterAddress {
    /// The address.
    pub id: Uuid,
    /// The person it belongs to.
    pub subject: String,
    /// The address itself.
    pub address: String,
    /// Email, phone or chat handle.
    pub address_kind: String,
    /// Whether it is the preferred address.
    pub is_primary: bool,
    /// Whether it has been confirmed.
    pub is_verified: bool,
}

/// A ticket as the API exposes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    /// The ticket.
    pub id: Uuid,
    /// Incident or request.
    pub ticket_type: String,
    /// Where it is.
    pub state: TicketState,
    /// A short summary.
    pub title: String,
    /// The opening message.
    pub body: String,
    /// The person who raised it.
    pub requester_sub: String,
    /// The address it arrived on, so a second address is recognised.
    pub requester_address_id: Option<Uuid>,
    /// The catalogue item it belongs to.
    pub item_id: Option<Uuid>,
    /// The commitment that applies, once resolved.
    pub service_level_id: Option<Uuid>,
    /// The rule that selected it.
    pub commitment_rule_id: Option<Uuid>,
    /// Priority 1 to 4.
    pub priority: Option<u8>,
    /// How it arrived.
    pub channel: Channel,
    /// Free detail about how it arrived.
    pub channel_detail: Option<String>,
    /// The human assignee.
    pub assigned_sub: Option<String>,
    /// Whether a run is currently working the ticket.
    pub agent_in_flight: bool,
    /// The three missed-promise flags.
    pub passed: ClockFlags,
    /// The customer-pending accounting.
    pub clock: ClockState,
    /// When it opened.
    pub opened_at: chrono::DateTime<chrono::Utc>,
    /// The instant the most recent baseline began, after a reopen.
    pub reopened_at: Option<chrono::DateTime<chrono::Utc>>,
    /// When an agent last contacted the customer. The update clock's anchor.
    pub last_agent_contact_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// An intake message from any channel, before normalisation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntakeRequest {
    /// The channel adapter's own identifier for the message. Intake dedupes on
    /// `(channel, external_id)` so a redelivered webhook opens no second ticket.
    pub external_id: String,
    /// Who sent it, as the channel knows them.
    pub sender: String,
    /// The subject line, when the channel has one.
    pub subject: Option<String>,
    /// The message body.
    pub body: String,
}

/// The major incident declaration. One open declaration per service at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MajorIncident {
    /// The declaration.
    pub id: Uuid,
    /// A summary for the war room.
    pub title: String,
    /// Declared, stabilised or closed.
    pub state: String,
    /// The service affected.
    pub item_id: Uuid,
    /// The person who declared it.
    pub declarer_sub: String,
    /// The war-room channel reference, when the channel was reachable.
    pub war_room_ref: Option<String>,
    /// The customer-facing status text, published only after approval.
    pub status_text: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_machine_refuses_unlisted_transitions() {
        assert!(TicketState::New.may_move_to(TicketState::Triaged));
        assert!(!TicketState::New.may_move_to(TicketState::Closed));
        assert!(!TicketState::Closed.may_move_to(TicketState::InProgress));
        assert!(TicketState::Resolved.may_move_to(TicketState::InProgress));
    }

    #[test]
    fn only_awaiting_customer_pauses_the_clock() {
        assert!(TicketState::AwaitingCustomer.pauses_clock());
        for state in [
            TicketState::New,
            TicketState::Triaged,
            TicketState::InProgress,
            TicketState::Resolved,
            TicketState::Closed,
        ] {
            assert!(!state.pauses_clock(), "{state:?}");
        }
    }

    #[test]
    fn pending_time_is_excluded_from_elapsed() {
        // one hour wall clock, 12 minutes already folded in
        assert_eq!(ClockState::running(12).effective_elapsed_secs(3_600), 2_880);
        // same hour, but 120 seconds into an open pause
        assert_eq!(ClockState::paused(120).effective_elapsed_secs(3_600), 3_480);
    }

    #[test]
    fn accumulated_and_open_pause_both_apply() {
        let clock = ClockState {
            pending_total_minutes: 10,
            pending_since_secs: Some(300),
        };
        assert_eq!(clock.effective_elapsed_secs(3_600), 3_600 - 600 - 300);
        assert!(clock.is_paused());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::INCIDENT_CREATED,
            events::INCIDENT_CLOSED,
            events::INCIDENT_MAJOR_DECLARED,
            events::REQUEST_FULFILLED,
            consumed::KNOWN_ERROR_PUBLISHED,
            consumed::BREACH_RISK_RAISED,
            consumed::CHANGE_COMPLETED,
            consumed::SERVICE_UPDATED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
