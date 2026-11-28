// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:Supplier
// SPDX-License-Identifier: Apache-2.0

//! # serv8-supplier-contracts
//!
//! Suppliers, the contracts that bind them to a service, the vendor ticket that
//! tracks a third-party dependency, the customer register, and post-ticket
//! feedback. Two rules are encoded here: a supplier credential is a **reference**
//! and never a value, and a communication preference cannot exist without a
//! lawful basis (design `serv8-supplier/DESIGN.md` §8).

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Events this service emits.
pub mod events {
    /// A contract changed.
    pub const CONTRACT_CHANGED: &str = "serv8:supplier:contract:changed";
    /// A vendor ticket was raised.
    pub const VENDOR_TICKET_OPENED: &str = "serv8:supplier:vendor_ticket:opened";
    /// Post-ticket sentiment was recorded.
    pub const FEEDBACK_RECEIVED: &str = "serv8:supplier:feedback:received";
}

/// Events this service consumes.
pub mod consumed {
    /// An incident was logged: the vendor-caused correlation input.
    pub const INCIDENT_CREATED: &str = "serv8:ticket:incident:created";
    /// A ticket reached closed: the feedback input.
    pub const INCIDENT_CLOSED: &str = "serv8:ticket:incident:closed";
}

/// Where a supplier relationship is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplierState {
    /// In use.
    Active,
    /// Temporarily not to be used.
    Suspended,
    /// No longer used.
    Retired,
}

impl SupplierState {
    /// Whether a new contract may attach to this supplier.
    pub fn admits_new_contracts(self) -> bool {
        matches!(self, Self::Active)
    }
}

/// How a supplier is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportChannel {
    /// A support API with a scoped credential.
    Api,
    /// Electronic mail to a support address.
    Email,
    /// A supplier portal.
    Portal,
}

/// How a commitment with a supplier is documented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplierContractKind {
    /// The underpinning contract behind an SLA.
    Uc,
    /// A master service agreement.
    Msa,
    /// A statement of work.
    Sow,
}

/// A supplier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplier {
    /// The supplier.
    pub id: Uuid,
    /// Display name.
    pub name: String,
    /// Where the relationship is.
    pub state: SupplierState,
    /// How it is reached.
    pub support_channel: SupportChannel,
    /// The support address or API base.
    pub support_ref: String,
    /// A reference into the secret plane. Never the credential itself.
    pub credential_ref: Option<String>,
}

/// The link between a supplier and the service it underpins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplierContract {
    /// The contract.
    pub id: Uuid,
    /// The supplier.
    pub supplier_id: Uuid,
    /// What kind of document it is.
    pub kind: SupplierContractKind,
    /// The document's own reference.
    pub reference: String,
    /// The service it underpins. A UC names both a supplier and a service.
    pub catalogue_item_id: Uuid,
    /// When it starts.
    pub effective_from: chrono::NaiveDate,
    /// When it ends, if it does.
    pub effective_to: Option<chrono::NaiveDate>,
}

/// Where a vendor ticket is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorTicketState {
    /// Drafted, not yet sent.
    Proposed,
    /// Raised at the supplier.
    Opened,
    /// Updated by either side.
    Updated,
    /// Concluded.
    Closed,
}

/// A ticket tracked at a supplier, linked to the internal incident that caused
/// it. One per `(supplier, incident)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VendorTicket {
    /// The record.
    pub id: Uuid,
    /// The supplier.
    pub supplier_id: Uuid,
    /// The internal incident it tracks.
    pub incident_id: Uuid,
    /// The supplier's own identifier.
    pub external_ref: Option<String>,
    /// Where it is.
    pub state: VendorTicketState,
    /// A summary.
    pub subject: String,
    /// Where the message body lives.
    pub body_ref: Option<String>,
}

/// Whether a customer group is our own people or a paying customer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomerGroupKind {
    /// An internal team.
    Internal,
    /// A customer.
    External,
}

/// A customer group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomerGroup {
    /// The group.
    pub id: Uuid,
    /// Display name.
    pub name: String,
    /// Internal or external.
    pub kind: CustomerGroupKind,
}

/// A customer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Customer {
    /// The customer.
    pub id: Uuid,
    /// The group they belong to.
    pub group_id: Uuid,
    /// Display name.
    pub display_name: String,
    /// The identity subject, when known.
    pub contact_sub: Option<String>,
    /// The contact address, or a reference to it.
    pub contact_email_ref: Option<String>,
    /// Whether they are still a customer.
    pub active: bool,
}

/// A communication preference. The lawful basis is mandatory: marketing consent
/// is never inferred from a support interaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunicationPreference {
    /// The customer.
    pub customer_id: Uuid,
    /// The channel.
    pub channel: String,
    /// Whether they opted in.
    pub opted_in: bool,
    /// Why we may contact them on this channel.
    pub lawful_basis: String,
}

impl CommunicationPreference {
    /// Whether this preference may be stored at all.
    pub fn is_lawful(&self) -> bool {
        !self.lawful_basis.trim().is_empty()
    }
}

/// How a customer felt about the outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sentiment {
    /// Pleased.
    Positive,
    /// Neither way.
    Neutral,
    /// Unhappy. Flagged to the responsible manager, never silently closed.
    Negative,
}

impl Sentiment {
    /// Whether this outcome must be escalated to a manager.
    pub fn requires_escalation(self) -> bool {
        matches!(self, Self::Negative)
    }
}

/// One piece of post-ticket feedback. One per ticket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feedback {
    /// The record.
    pub id: Uuid,
    /// The ticket it concerns.
    pub ticket_id: Uuid,
    /// The customer who gave it.
    pub customer_id: Option<Uuid>,
    /// A numeric score, when one exists.
    pub sentiment: f64,
    /// How it reads.
    pub reads_as: Sentiment,
    /// Supporting signals.
    pub signals: serde_json::Value,
    /// Whether it was flagged to a manager.
    pub escalated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_suppliers_take_new_contracts() {
        assert!(SupplierState::Active.admits_new_contracts());
        assert!(!SupplierState::Suspended.admits_new_contracts());
        assert!(!SupplierState::Retired.admits_new_contracts());
    }

    #[test]
    fn a_preference_without_a_lawful_basis_is_refused() {
        let mut pref = CommunicationPreference {
            customer_id: Uuid::nil(),
            channel: "email".into(),
            opted_in: true,
            lawful_basis: "  ".into(),
        };
        assert!(!pref.is_lawful());
        pref.lawful_basis = "contractual necessity".into();
        assert!(pref.is_lawful());
    }

    #[test]
    fn negative_feedback_escalates() {
        assert!(Sentiment::Negative.requires_escalation());
        assert!(!Sentiment::Positive.requires_escalation());
    }

    #[test]
    fn event_names_use_colon_segments() {
        for name in [
            events::CONTRACT_CHANGED,
            events::VENDOR_TICKET_OPENED,
            events::FEEDBACK_RECEIVED,
            consumed::INCIDENT_CREATED,
            consumed::INCIDENT_CLOSED,
        ] {
            assert!(!name.contains('.'), "{name}");
            assert!(name.split(':').count() >= 4, "{name}");
        }
    }
}
