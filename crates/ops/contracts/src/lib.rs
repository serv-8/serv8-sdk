// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Ops
// SPDX-License-Identifier: Apache-2.0

//! # serv8-ops-contracts
//!
//! Availability and continuity, capacity, the per-commitment breach watch, and
//! reports. Two properties are encoded here because they are easy to lose:
//! a breach risk is scored **per commitment** (one combined score hides that a
//! ticket can be comfortably inside its resolution target while already in
//! breach of its response target), and a report's **numbers are computed by
//! code** while only its narrative is model-written
//! (design `serv8-ops/DESIGN.md` §2 and §8).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A commitment's breach probability crossed the threshold.
    pub const BREACH_RISK_RAISED: &str = "serv8:ops:sla:breach_risk:raised";
    /// Availability fell below its target.
    pub const AVAILABILITY_TARGET_MISSED: &str = "serv8:ops:availability:target_missed";
    /// Utilisation crossed a declared threshold.
    pub const CAPACITY_THRESHOLD_REACHED: &str = "serv8:ops:capacity:threshold_reached";
    /// A standard report was published.
    pub const REPORT_PUBLISHED: &str = "serv8:ops:report:published";
}

/// Events this service consumes.
pub mod consumed {
    /// A ticket was created.
    pub const INCIDENT_CREATED: &str = "serv8:ticket:incident:created";
    /// A ticket was resolved.
    pub const INCIDENT_RESOLVED: &str = "serv8:ticket:incident:resolved";
    /// A ticket reached closed: a volume and duration fact.
    pub const INCIDENT_CLOSED: &str = "serv8:ticket:incident:closed";
    /// A deployment was recorded.
    pub const RELEASE_DEPLOYED: &str = "serv8:change:release:deployed";
    /// A configuration item changed.
    pub const CI_UPDATED: &str = "serv8:cmdb:ci:updated";
}

/// Which service fact a target or metric concerns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricKind {
    /// The proportion of time the service was usable.
    Availability,
    /// Compute.
    Compute,
    /// Storage.
    Storage,
    /// A licensed capability.
    Licence,
    /// An API quota.
    ApiQuota,
}

/// How critical a service is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceTier {
    /// Carries the business.
    Critical,
    /// Important but tolerable for a while.
    Standard,
}

/// A declared availability, recovery time and recovery point promise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AvailabilityTarget {
    /// The target.
    pub id: Uuid,
    /// The service it covers.
    pub item_id: Uuid,
    /// The promised proportion of usable time, 0 to 100.
    pub target_pct: f64,
    /// The recovery time objective, in minutes.
    pub rto_minutes: i32,
    /// The recovery point objective, in minutes.
    pub rpo_minutes: i32,
    /// How critical the service is.
    pub tier: ServiceTier,
}

/// A recovery test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrTestKind {
    /// Restore from backup.
    Restore,
    /// Fail over to the standby.
    Failover,
}

/// Where a recovery test is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrTestState {
    /// Planned.
    Scheduled,
    /// Running.
    Running,
    /// Passed, with evidence.
    Passed,
    /// Failed.
    Failed,
}

/// A recovery test record. A test counts as passed only when a restore was
/// verified and the evidence is recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrTest {
    /// The test.
    pub id: Uuid,
    /// The target it exercises.
    pub target_id: Uuid,
    /// Restore or failover.
    pub kind: DrTestKind,
    /// Where it is.
    pub state: DrTestState,
    /// Where the verification evidence lives. Required for `Passed`.
    pub evidence_ref: Option<String>,
    /// The person who verified it.
    pub verified_by: Option<String>,
}

impl DrTest {
    /// Whether this record may be marked passed. Evidence is the condition.
    pub fn may_pass(&self) -> bool {
        self.evidence_ref.is_some() && self.verified_by.is_some()
    }
}

/// One capacity observation against a declared threshold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapacityMetric {
    /// What is measured.
    pub resource_kind: MetricKind,
    /// Which resource.
    pub resource_ref: String,
    /// How much is used.
    pub used: f64,
    /// How much exists.
    pub capacity: f64,
    /// The proportion at which a finding is raised, 0 to 100.
    pub threshold_pct: f64,
}

impl CapacityMetric {
    /// Utilisation as a proportion, 0 to 100. A zero capacity is reported as
    /// fully utilised rather than dividing by zero.
    pub fn utilisation_pct(&self) -> f64 {
        if self.capacity <= 0.0 {
            return 100.0;
        }
        (self.used / self.capacity) * 100.0
    }

    /// Whether utilisation has crossed the declared threshold.
    pub fn crosses_threshold(&self) -> bool {
        self.utilisation_pct() >= self.threshold_pct
    }
}

/// The breach risk for one commitment of one ticket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BreachRisk {
    /// The ticket.
    pub ticket_id: Uuid,
    /// Which promise is at risk.
    pub metric: serv8_catalog_contracts::Metric,
    /// The commitment that promise came from.
    pub service_level_id: Uuid,
    /// The probability of breaching before the deadline, 0 to 1.
    pub probability: f64,
    /// Why the figure is what it is.
    pub reason: String,
    /// When it was computed.
    pub computed_at: chrono::DateTime<chrono::Utc>,
}

impl BreachRisk {
    /// Whether this risk is at or above the escalation threshold.
    pub fn is_at_risk(&self, threshold: f64) -> bool {
        self.probability >= threshold
    }
}

/// The period a report covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportPeriod {
    /// A week.
    Weekly,
    /// A month.
    Monthly,
}

/// Where a report is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    /// Metrics gathered, prose pending.
    Draft,
    /// Available to readers.
    Published,
}

/// A standard report. `metrics` is computed by code and is the source of
/// truth; `narrative` is the model's prose over those metrics and is optional.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// The report.
    pub id: Uuid,
    /// The cadence.
    pub period: ReportPeriod,
    /// The first day covered.
    pub period_start: chrono::NaiveDate,
    /// The last day covered.
    pub period_end: chrono::NaiveDate,
    /// The computed figures.
    pub metrics: serde_json::Value,
    /// The plain-language summary, when the model was available.
    pub narrative: Option<String>,
    /// Where it is.
    pub state: ReportState,
}

impl Report {
    /// A report whose numbers are present remains valid without prose.
    pub fn is_readable(&self) -> bool {
        !self.metrics.is_null()
    }
}

/// A raw inbound signal, retained for audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signal {
    /// Who sent it, stamped from the authenticated client.
    pub source: String,
    /// The measurements.
    pub payload: serde_json::Value,
    /// When it arrived.
    pub received_at: chrono::DateTime<chrono::Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dr_test_cannot_pass_without_evidence() {
        let mut test = DrTest {
            id: Uuid::nil(),
            target_id: Uuid::nil(),
            kind: DrTestKind::Restore,
            state: DrTestState::Running,
            evidence_ref: None,
            verified_by: None,
        };
        assert!(!test.may_pass());
        test.evidence_ref = Some("storage://evidence/1".into());
        assert!(!test.may_pass());
        test.verified_by = Some("user-1".into());
        assert!(test.may_pass());
    }

    #[test]
    fn utilisation_handles_zero_capacity() {
        let metric = CapacityMetric {
            resource_kind: MetricKind::Storage,
            resource_ref: "disk-1".into(),
            used: 10.0,
            capacity: 0.0,
            threshold_pct: 80.0,
        };
        assert_eq!(metric.utilisation_pct(), 100.0);
        assert!(metric.crosses_threshold());
    }

    #[test]
    fn threshold_crossing_is_inclusive() {
        let metric = CapacityMetric {
            resource_kind: MetricKind::Compute,
            resource_ref: "cpu".into(),
            used: 80.0,
            capacity: 100.0,
            threshold_pct: 80.0,
        };
        assert!(metric.crosses_threshold());
    }

    #[test]
    fn risk_scores_are_per_commitment() {
        let risk = BreachRisk {
            ticket_id: Uuid::nil(),
            metric: serv8_catalog_contracts::Metric::Tto,
            service_level_id: Uuid::nil(),
            probability: 0.91,
            reason: "82 percent of the response window elapsed".into(),
            computed_at: chrono::Utc::now(),
        };
        assert!(risk.is_at_risk(0.8));
        assert!(!risk.is_at_risk(0.95));
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::BREACH_RISK_RAISED,
            events::AVAILABILITY_TARGET_MISSED,
            events::CAPACITY_THRESHOLD_REACHED,
            events::REPORT_PUBLISHED,
            consumed::INCIDENT_CLOSED,
            consumed::RELEASE_DEPLOYED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
