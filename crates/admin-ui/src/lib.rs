// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:SDK
// SPDX-License-Identifier: Apache-2.0

//! # The field-level SDUI admin surface
//!
//! Every serv8 service serves `GET /v1/admin/ui/{page}`. That page is the
//! **field-level** admin view of the service's own records: the place an
//! operator goes to see what actually exists in an environment, as opposed to
//! the role-level apps (Desk, Portal, Admin, Board, Approvals) which compose
//! cross-record work for a person.
//!
//! ## Why this crate exists
//!
//! Eleven services were hand-writing the same page: a title, one card, one
//! sentence, and a "Policy" link. That shape cannot show a record, and a page
//! that cannot show a record is not an admin surface - it is a placeholder that
//! looks like one. It also drifted: the declaration promised a table and the
//! renderer drew an empty card, so nothing caught the difference.
//!
//! Here a service declares **what it has** - its pages, its list resources, the
//! fields each row carries - and this crate builds the definition the renderer
//! actually understands:
//!
//! ```text
//! Resource::new("incidents", "Incidents", "/v1/incidents")
//!     .column("title", "Subject", 320.0)
//!     .column("state", "State", 120.0)
//!     .column("priority", "Priority", 100.0)
//!     .column_format("opened_at", "Opened", "datetime", 180.0)
//!     .detail("/v1/incidents/{row.id}", "Open")
//!     .empty("No incidents", "Nothing has been reported in this environment.")
//! ```
//!
//! ## The wire contract the renderer expects
//!
//! A [`WidgetDataTable`] row source is fetched by the Flutter renderer from
//! `data_endpoint`, and it accepts exactly three shapes:
//!
//! ```text
//! { "data":    [ {...}, ... ] }   preferred
//! { "<key>":   [ {...}, ... ] }   resource-keyed envelope
//! [ {...}, ... ]                  a single bare object is wrapped into one row
//! ```
//!
//! A bare top-level **array is not one of them** - the renderer falls through to
//! `[data]` and renders one row whose columns are all empty. serv8's service
//! routes answer `Json<Vec<T>>`, so a page that pointed a table straight at one
//! would render an empty table that looked like an empty environment. Pointing a
//! table at a service route is therefore refused here, at declaration time, with
//! an explanation - not discovered on screen.
//!
//! ## Every page renders something
//!
//! A page whose resource is empty still renders, with the empty state the service
//! declared. An admin screen that returns a blank panel - or an error - because a
//! tenant has not configured something is a screen that looks broken, and the
//! empty state is the most-read state in any admin console, because it is the one
//! every environment starts in.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};

pub mod page;

pub use page::{
    AdminPage, AdminUiAction, AdminUiActionType, AdminUiPage, AdminUiResponse, ButtonType,
    ContainerDirection, SduiWidget, TextAlign, WidgetButton, WidgetCard, WidgetContainer,
    WidgetDataTable, WidgetDataTableColumn, WidgetText, WidgetTextType,
};

/// One list resource a service exposes on its admin surface.
///
/// A resource is the unit an admin page shows: the rows of one endpoint, with
/// the columns an operator needs and the action that opens a row.
#[derive(Debug, Clone)]
pub struct Resource {
    /// The route fragment this resource answers to, e.g. `"incidents"`.
    pub key: String,
    /// The heading shown above the table.
    pub title: String,
    /// Where the renderer fetches rows. MUST answer the envelope documented on
    /// this crate; [`Resource::validate`] refuses a shape that cannot.
    pub data_endpoint: String,
    /// The columns, in display order.
    pub columns: Vec<Column>,
    /// Sentence shown when the resource has no rows.
    pub empty_title: String,
    /// Explanation under [`Resource::empty_title`] - what to do about it.
    pub empty_body: String,
    /// Optional per-row action, e.g. opening the record.
    pub row_action: Option<Button>,
    /// Whether the table offers client-side sorting. An admin list of a few
    /// hundred rows does not need a server sort, and a client sort cannot lie.
    pub sortable: bool,
    /// Whether the table offers client-side filtering, for the same reason.
    pub filterable: bool,
}

impl Resource {
    /// Start a resource: its key, heading, and row source.
    ///
    /// @param key - Route fragment, e.g. `"incidents"`.
    /// @param title - Heading shown above the table.
    /// @param data_endpoint - Absolute path the renderer fetches rows from.
    /// @returns A resource with no columns and a generic empty state.
    pub fn new(key: &str, title: &str, data_endpoint: &str) -> Self {
        Self {
            key: key.to_string(),
            title: title.to_string(),
            data_endpoint: data_endpoint.to_string(),
            columns: Vec::new(),
            empty_title: format!("No {title}"),
            empty_body: "Nothing has been recorded in this environment yet.".to_string(),
            row_action: None,
            sortable: true,
            filterable: true,
        }
    }

    /// Add a column.
    ///
    /// @param key - Row-data key this column reads.
    /// @param label - Column header.
    /// @param width - Logical pixel width, or 0.0 for the renderer default.
    /// @returns The resource, for chaining.
    pub fn column(mut self, key: &str, label: &str, width: f64) -> Self {
        self.columns.push(Column::new(key, label, width));
        self
    }

    /// Add a column with a formatter hint.
    ///
    /// @param key - Row-data key this column reads.
    /// @param label - Column header.
    /// @param format - Renderer hint, e.g. `datetime`, `currency`, `uuid`.
    /// @param width - Logical pixel width, or 0.0 for the renderer default.
    /// @returns The resource, for chaining.
    pub fn column_format(
        mut self,
        key: &str,
        label: &str,
        format: &str,
        width: f64,
    ) -> Self {
        self.columns
            .push(Column::new(key, label, width).format(format));
        self
    }

    /// Give the resource a real empty state.
    ///
    /// @param title - Headline shown when there are no rows.
    /// @param body - Explanation: what this list would hold, and why it is empty.
    /// @returns The resource, for chaining.
    pub fn empty(mut self, title: &str, body: &str) -> Self {
        self.empty_title = title.to_string();
        self.empty_body = body.to_string();
        self
    }

    /// Add the action that opens a row.
    ///
    /// @param endpoint - Row endpoint with `{row.id}` substitution.
    /// @param label - Button label.
    /// @returns The resource, for chaining.
    pub fn detail(mut self, endpoint: &str, label: &str) -> Self {
        self.row_action = Some(Button::new(label).endpoint(endpoint));
        self
    }

    /// Disable client-side sorting (a table of three fixed rows does not need it).
    ///
    /// @returns The resource, for chaining.
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }

    /// Disable client-side filtering.
    ///
    /// @returns The resource, for chaining.
    pub fn unfiltered(mut self) -> Self {
        self.filterable = false;
        self
    }

    /// Check the declaration against the renderer's contract.
    ///
    /// Catches the two mistakes that render an empty screen with no error:
    /// a table with no columns, and a row source the row loader cannot read.
    ///
    /// @returns `Ok(())` when the declaration can render, else the reason.
    pub fn validate(&self) -> Result<(), String> {
        if self.columns.is_empty() {
            return Err(format!(
                "admin resource '{}' declares no columns - a table with no columns \
                 renders as an empty panel",
                self.key
            ));
        }
        if self.data_endpoint.trim().is_empty() {
            return Err(format!(
                "admin resource '{}' declares no data_endpoint",
                self.key
            ));
        }
        if !self.data_endpoint.starts_with('/') {
            return Err(format!(
                "admin resource '{}' data_endpoint '{}' must be an absolute path",
                self.key, self.data_endpoint
            ));
        }
        // The row loader understands `{data:[…]}` and a resource-keyed envelope;
        // for anything else it falls back to `[data]`, so a bare array from a
        // service route would render one blank row. Refuse it at declaration.
        if !self.data_endpoint.starts_with("/v1/admin/") {
            return Err(format!(
                "admin resource '{}' points at '{}'. A service route answers a bare \
                 JSON array, which the SDUI row loader cannot read - it would render \
                 one row of empty cells. Expose the list under `/v1/admin/...` \
                 wrapped as `{{ \"data\": [...] }}`.",
                self.key, self.data_endpoint
            ));
        }
        Ok(())
    }
}

/// One column of a resource table.
#[derive(Debug, Clone)]
pub struct Column {
    /// Row-data key.
    pub key: String,
    /// Column header.
    pub label: String,
    /// Logical pixel width, or 0.0 for the renderer default.
    pub width: f64,
    /// Renderer formatter hint.
    pub format: Option<String>,
    /// Whether the column sorts.
    pub sortable: bool,
}

impl Column {
    /// Build a column.
    ///
    /// @param key - Row-data key.
    /// @param label - Column header.
    /// @param width - Logical pixel width, or 0.0 for the renderer default.
    /// @returns The column.
    pub fn new(key: &str, label: &str, width: f64) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            width,
            format: None,
            sortable: true,
        }
    }

    /// Attach a formatter hint.
    ///
    /// @param format - Hint understood by the renderer, e.g. `datetime`.
    /// @returns The column, for chaining.
    pub fn format(mut self, format: &str) -> Self {
        self.format = Some(format.to_string());
        self
    }

    /// Render without a formatter hint.
    ///
    /// @returns The column, for chaining.
    pub fn plain(mut self) -> Self {
        self.format = None;
        self
    }

    /// Make the column non-sortable.
    ///
    /// @returns The column, for chaining.
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }
}

/// One header action on an admin page.
#[derive(Debug, Clone)]
pub struct Action {
    /// Button label.
    pub label: String,
    /// What the button does.
    pub action_type: AdminUiActionType,
    /// Route opened by a link action.
    pub route: Option<String>,
    /// Endpoint posted by a submit action.
    pub endpoint: Option<String>,
    /// Material Icons code point, as a hex string.
    pub icon: Option<String>,
}

impl Action {
    /// A header action that navigates.
    ///
    /// @param label - Button label.
    /// @param route - Page route to open.
    /// @returns The action.
    pub fn link(label: &str, route: &str) -> Self {
        Self {
            label: label.to_string(),
            action_type: AdminUiActionType::Link,
            route: Some(route.to_string()),
            endpoint: None,
            icon: Some("0xe5c8".to_string()), // chevron_right
        }
    }
}

/// A per-row button.
#[derive(Debug, Clone)]
pub struct Button {
    /// Button label.
    pub label: String,
    /// Endpoint the button posts to, with `{row.id}` substitution.
    pub endpoint: Option<String>,
    /// Route the button navigates to.
    pub route: Option<String>,
    /// Visual weight.
    pub button_type: ButtonType,
    /// Material Icons code point, as a hex string.
    pub icon: Option<String>,
}

impl Button {
    /// Build a button.
    ///
    /// @param label - Button label.
    /// @returns The button.
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            endpoint: None,
            route: None,
            button_type: ButtonType::Primary,
            icon: None,
        }
    }

    /// Post to an endpoint, with `{row.id}` substitution.
    ///
    /// @param endpoint - Endpoint path.
    /// @returns The button, for chaining.
    pub fn endpoint(mut self, endpoint: &str) -> Self {
        self.endpoint = Some(endpoint.to_string());
        self
    }

    /// Navigate to a route, with `{row.id}` substitution.
    ///
    /// @param route - Route path.
    /// @returns The button, for chaining.
    pub fn route(mut self, route: &str) -> Self {
        self.route = Some(route.to_string());
        self
    }

    /// Render with the danger weight.
    ///
    /// @returns The button, for chaining.
    pub fn danger(mut self) -> Self {
        self.button_type = ButtonType::Danger;
        self
    }

    /// Attach an icon.
    ///
    /// @param icon - Material Icons code point, as a hex string.
    /// @returns The button, for chaining.
    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = Some(icon.to_string());
        self
    }

    /// Serialise to the wire shape the renderer reads.
    ///
    /// @returns The `WidgetButton` JSON object.
    pub fn to_widget(&self) -> WidgetButton {
        WidgetButton {
            label: self.label.clone(),
            button_type: self.button_type.clone(),
            route: self.route.clone(),
            endpoint: self.endpoint.clone(),
            icon: self.icon.clone(),
        }
    }
}

/// A row source for a resource this service exposes.
///
/// The admin surface shows records; a page that cannot read them is decoration.
/// A service implements this once per resource, and [`page::AdminPage::resource`]
/// turns it into the table definition.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rows {
    /// The rows, as JSON objects keyed by column key.
    pub data: Vec<serde_json::Value>,
}

impl Rows {
    /// Wrap a list of rows in the envelope the renderer reads.
    ///
    /// @param data - Row objects.
    /// @returns The envelope.
    pub fn new(data: Vec<serde_json::Value>) -> Self {
        Self { data }
    }

    /// An empty row set.
    ///
    /// @returns The envelope with no rows.
    pub fn empty() -> Self {
        Self { data: Vec::new() }
    }
}
