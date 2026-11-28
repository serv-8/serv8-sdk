// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Catalog
// SPDX-License-Identifier: Apache-2.0

//! # serv8-catalog-contracts
//!
//! The definition plane's vocabulary: the catalogue item, the commitment that
//! attaches to it, the target that carries the time value, the escalation rule
//! set, the calendar, and the deadline request its consumers submit.
//!
//! Two structural rules are encoded here rather than left to callers
//! (design `serv8-catalog/DESIGN.md` §3):
//!
//! 1. A commitment holds no time value. The number lives in a [`ServiceTarget`]
//!    keyed by metric, request type and priority, so one contract can promise
//!    different numbers at different priorities.
//! 2. An escalation level is an offset plus a criteria set plus an action set,
//!    not a threshold column.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A catalogue item was registered.
    pub const ITEM_CREATED: &str = "serv8:catalog:item:created";
    /// Lifecycle, ownership, eligibility or workflow changed.
    pub const ITEM_UPDATED: &str = "serv8:catalog:item:updated";
    /// A service moved to retired.
    pub const ITEM_RETIRED: &str = "serv8:catalog:item:retired";
    /// A contract, its targets or its escalation levels changed.
    pub const SLA_CHANGED: &str = "serv8:catalog:sla:changed";
}

/// The forward-only lifecycle of a catalogue item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    /// Designed but not offered.
    Pipeline,
    /// Offered; may receive new demand.
    Live,
    /// Withdrawn; never revived, a new item is created instead.
    Retired,
}

impl Lifecycle {
    /// The only permitted successor state.
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Pipeline => Some(Self::Live),
            Self::Live => Some(Self::Retired),
            Self::Retired => None,
        }
    }

    /// Whether a move to `target` is a forward move.
    pub fn may_move_to(self, target: Self) -> bool {
        self.next() == Some(target)
    }

    /// Whether the item may receive new demand: only a live item may.
    pub fn is_live(self) -> bool {
        matches!(self, Self::Live)
    }

    /// Whether the item has been withdrawn.
    pub fn is_retired(self) -> bool {
        matches!(self, Self::Retired)
    }
}

/// What kind of agreement a commitment is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitmentKind {
    /// Customer-facing service level agreement.
    Sla,
    /// Internal team operational level agreement.
    Ola,
    /// Supplier underpinning contract.
    Uc,
}

/// The counterparty a commitment kind requires. A UC names a supplier, an SLA
/// a customer group, an OLA an internal team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CounterpartyKind {
    /// A customer group.
    CustomerGroup,
    /// An internal team.
    InternalTeam,
    /// A supplier.
    Supplier,
}

impl CommitmentKind {
    /// The counterparty kind this commitment kind must reference.
    pub fn required_counterparty(self) -> CounterpartyKind {
        match self {
            Self::Sla => CounterpartyKind::CustomerGroup,
            Self::Ola => CounterpartyKind::InternalTeam,
            Self::Uc => CounterpartyKind::Supplier,
        }
    }

    /// Whether the given counterparty kind is admissible.
    pub fn admits(self, counterparty: CounterpartyKind) -> bool {
        self.required_counterparty() == counterparty
    }
}

/// The three independent promises a ticket may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    /// Time to own: how long before a human must acknowledge.
    Tto,
    /// Time to update: how long before the customer hears from us again.
    Ttu,
    /// Time to resolve: how long before the ticket must be fixed.
    Ttr,
}

/// Incident or service request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestType {
    /// An unplanned interruption.
    Incident,
    /// A standard request for something.
    ServiceRequest,
}

/// The unit a target is expressed in. The unit selects the arithmetic: a
/// calendar-relative promise and an elapsed-time promise are different
/// promises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetUnit {
    /// Elapsed working minutes.
    Minute,
    /// Elapsed working minutes, expressed in hours.
    Hour,
    /// Whole working days; the deadline lands at the end of the Nth working day.
    Day,
    /// Whole working months.
    Month,
}

impl TargetUnit {
    /// Whether this unit resolves through whole-working-day arithmetic rather
    /// than an elapsed-minute count.
    pub fn is_working_day_mode(self) -> bool {
        matches!(self, Self::Day | Self::Month)
    }
}

/// A catalogue item. The service family tree is expressed by `parent_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogueItem {
    /// The item.
    pub id: Uuid,
    /// Stable code, unique per environment.
    pub code: String,
    /// Display name.
    pub name: String,
    /// Where the item is in its lifecycle.
    pub lifecycle: Lifecycle,
    /// The group accountable for the service.
    pub owner_group: String,
    /// A policy reference resolved by the authorization engine.
    pub eligibility_rule: Option<String>,
    /// The service family parent, when the item is part of one.
    pub parent_id: Option<Uuid>,
}

/// A named commitment attached to an item. Holds no time value by design.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceLevel {
    /// The commitment.
    pub id: Uuid,
    /// The item it covers.
    pub item_id: Uuid,
    /// SLA, OLA or UC.
    pub kind: CommitmentKind,
    /// Display name.
    pub name: String,
    /// The counterparty kind, which must match `kind`.
    pub counterparty_kind: CounterpartyKind,
    /// The counterparty record.
    pub counterparty_id: Option<Uuid>,
    /// The calendar the commitment operates during, when it has its own.
    pub calendar_id: Option<Uuid>,
    /// The shared policy whose calendar and targets this commitment inherits.
    pub slm_id: Option<Uuid>,
}

/// The time value, keyed by metric, request type and priority. Unique on that
/// tuple so a deadline lookup is single-valued.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceTarget {
    /// The target.
    pub id: Uuid,
    /// The commitment it belongs to.
    pub service_level_id: Uuid,
    /// Which of the three promises.
    pub metric: Metric,
    /// Which request type it covers.
    pub request_type: RequestType,
    /// Priority 1 to 4.
    pub priority: u8,
    /// The magnitude, interpreted by `unit`.
    pub value: i32,
    /// How to interpret `value`.
    pub unit: TargetUnit,
}

/// One condition of an escalation level or a selection rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Criterion {
    /// The ticket or commitment field the condition reads.
    pub field: String,
    /// How the field is compared.
    pub operator: CriterionOperator,
    /// The value compared against.
    pub value: String,
}

/// The declared comparison vocabulary. Closed on purpose: a new operator is a
/// design change, not configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CriterionOperator {
    /// Equality.
    Is,
    /// Inequality.
    IsNot,
    /// Substring present.
    Contains,
    /// Substring absent.
    NotContains,
    /// Prefix match.
    Begins,
    /// Suffix match.
    Ends,
    /// Pattern match.
    Regex,
    /// Pattern does not match.
    NotRegex,
    /// Field present.
    Exists,
    /// Field absent.
    NotExists,
    /// Hierarchy membership: the value is below the operand.
    Under,
    /// Hierarchy membership denied.
    NotUnder,
    /// Empty or unset.
    IsEmpty,
    /// Before the instant.
    Before,
    /// After the instant.
    After,
    /// Same date.
    DateIs,
    /// Different date.
    DateIsNot,
}

/// How conditions combine within one level or rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CriteriaLogic {
    /// Every condition must hold.
    And,
    /// At least one condition must hold.
    Or,
}

/// What an escalation level does when it fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EscalationAction {
    /// Reassign to one person.
    AssignUser,
    /// Reassign to a group.
    AssignGroup,
    /// Reassign to a supplier.
    AssignSupplier,
    /// Add an observer person.
    AddObserverUser,
    /// Add an observer group.
    AddObserverGroup,
    /// Add a requester person.
    AddRequesterUser,
    /// Add a requester group.
    AddRequesterGroup,
    /// Send a notification.
    Notify,
    /// Schedule a repeat reminder.
    Remind,
    /// Set the SLA status field.
    SetSlaStatus,
}

/// An escalation level: an offset applied after the due instant, a criteria set,
/// and an action set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EscalationLevel {
    /// The level.
    pub id: Uuid,
    /// Its commitment.
    pub service_level_id: Uuid,
    /// Gap-free ordering within the commitment.
    pub ordinal: i32,
    /// Minutes after the due instant. Zero fires on the due instant.
    pub offset_minutes: i32,
    /// How the criteria combine.
    pub criteria_logic: CriteriaLogic,
    /// When the level fires. Empty means it fires purely on the offset.
    pub criteria: Vec<Criterion>,
    /// What it does. May be several actions.
    pub actions: Vec<EscalationAction>,
    /// Whether the level participates.
    pub is_active: bool,
}

/// Which commitment applies to a ticket: ordered rules ending in at most one
/// unconditional fallback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionRule {
    /// The rule.
    pub id: Uuid,
    /// Its evaluation order.
    pub ordinal: i32,
    /// The commitment it selects.
    pub service_level_id: Uuid,
    /// How the criteria combine.
    pub criteria_logic: CriteriaLogic,
    /// When the rule matches.
    pub criteria: Vec<Criterion>,
    /// The unconditional rule evaluated last when nothing else matched.
    pub is_fallback: bool,
}

impl SelectionRule {
    /// The invariant check: a fallback carries no criteria.
    pub fn is_valid_fallback(&self) -> bool {
        !self.is_fallback || self.criteria.is_empty()
    }
}

/// One working segment of a calendar day. Several per day express a split shift.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarSegment {
    /// Day of week, 0 (Sunday) to 6 (Saturday).
    pub day_of_week: u8,
    /// Start, as seconds since midnight.
    pub begins_at_secs: u32,
    /// End, as seconds since midnight.
    pub ends_at_secs: u32,
}

/// A holiday belonging to a calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holiday {
    /// Display name.
    pub name: String,
    /// The date it falls on.
    pub begins_on: chrono::NaiveDate,
    /// When it recurs annually on its month and day.
    pub is_perpetual: bool,
}

/// A shared working-time calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calendar {
    /// The calendar.
    pub id: Uuid,
    /// Display name.
    pub name: String,
    /// The zone its wall-clock segments are expressed in.
    pub timezone: String,
    /// Whether it is the environment default.
    pub is_default: bool,
    /// Per-day working segments.
    pub segments: Vec<CalendarSegment>,
    /// Closure days.
    pub holidays: Vec<Holiday>,
}

/// The ticket snapshot the commitment resolution reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitmentQuery {
    /// Incident or service request.
    pub request_type: RequestType,
    /// Priority 1 to 4.
    pub priority: u8,
    /// The catalogue item the ticket was raised against.
    pub item_id: Uuid,
    /// The channel it arrived on.
    pub channel: String,
    /// The requester's group, when known.
    pub requester_group: Option<String>,
}

/// The outcome of a commitment resolution, recorded on the ticket so the choice
/// is auditable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitmentResolution {
    /// The commitment that applies, when one matched.
    pub service_level_id: Option<Uuid>,
    /// The rule that selected it.
    pub rule_id: Option<Uuid>,
    /// Whether the fallback did the selecting.
    pub via_fallback: bool,
}

/// A deadline request: the single business-hours calculation every consumer
/// uses instead of reimplementing calendar arithmetic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadlineQuery {
    /// The commitment whose targets apply.
    pub service_level_id: Uuid,
    /// When the clock started.
    pub from: chrono::DateTime<chrono::Utc>,
    /// Which promise is being measured.
    pub metric: Metric,
    /// Incident or service request.
    pub request_type: RequestType,
    /// Priority 1 to 4.
    pub priority: u8,
    /// Accumulated customer-pending minutes, excluded from the arithmetic.
    pub pending_minutes: i64,
    /// The escalation level to compute the firing instant for, when asked.
    pub level_ordinal: Option<i32>,
}

/// A computed deadline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadlineResult {
    /// The instant the promise is due.
    pub due_at: chrono::DateTime<chrono::Utc>,
    /// The firing instant for the requested level, computed as due, then the
    /// pending shift, then the level offset.
    pub fires_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Whether the span crossed at least one holiday.
    pub crossed_holiday: bool,
    /// The calendar the arithmetic used.
    pub calendar_id: Option<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_is_forward_only() {
        assert!(Lifecycle::Pipeline.may_move_to(Lifecycle::Live));
        assert!(Lifecycle::Live.may_move_to(Lifecycle::Retired));
        assert!(!Lifecycle::Retired.may_move_to(Lifecycle::Live));
        assert!(!Lifecycle::Pipeline.may_move_to(Lifecycle::Retired));
    }

    #[test]
    fn counterparty_kind_must_match_commitment_kind() {
        assert!(CommitmentKind::Uc.admits(CounterpartyKind::Supplier));
        assert!(!CommitmentKind::Uc.admits(CounterpartyKind::CustomerGroup));
        assert!(CommitmentKind::Sla.admits(CounterpartyKind::CustomerGroup));
    }

    #[test]
    fn day_and_month_units_use_working_day_mode() {
        assert!(TargetUnit::Day.is_working_day_mode());
        assert!(TargetUnit::Month.is_working_day_mode());
        assert!(!TargetUnit::Hour.is_working_day_mode());
    }

    #[test]
    fn a_fallback_carries_no_criteria() {
        let rule = SelectionRule {
            id: Uuid::nil(),
            ordinal: 9,
            service_level_id: Uuid::nil(),
            criteria_logic: CriteriaLogic::And,
            criteria: vec![],
            is_fallback: true,
        };
        assert!(rule.is_valid_fallback());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::ITEM_CREATED,
            events::ITEM_UPDATED,
            events::ITEM_RETIRED,
            events::SLA_CHANGED,
        ] {
            assert!(!name.contains('.'));
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
