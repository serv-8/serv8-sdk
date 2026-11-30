// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:SDK
// SPDX-License-Identifier: Apache-2.0

//! The wire types of the SDUI contract, and the builder that emits them.
//!
//! These mirror `sentin8::sdui` field for field, so a service can build its
//! pages from [`crate::Resource`] without depending on the platform stack just
//! to name a widget. A service that already links the SDK may convert through
//! [`AdminUiPage::to_json`] - the JSON is the contract, not the Rust type.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{Action, Resource};

/// A complete admin UI page, as `GET /v1/admin/ui/{page}` returns it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdminUiPage {
    /// Page title, shown in the header and breadcrumb.
    pub title: String,
    /// The root widget tree.
    pub widgets: Vec<SduiWidget>,
    /// Header actions.
    #[serde(default)]
    pub actions: Vec<AdminUiAction>,
}

impl AdminUiPage {
    /// Start a page.
    ///
    /// @param title - Page title.
    /// @returns An empty page.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            widgets: Vec::new(),
            actions: Vec::new(),
        }
    }

    /// Add a widget to the page body.
    ///
    /// @param widget - The widget.
    /// @returns The page, for chaining.
    pub fn widget(mut self, widget: SduiWidget) -> Self {
        self.widgets.push(widget);
        self
    }

    /// Add a header action.
    ///
    /// @param action - The action.
    /// @returns The page, for chaining.
    pub fn action(mut self, action: Action) -> Self {
        self.actions.push(AdminUiAction {
            label: action.label,
            action_type: action.action_type,
            route: action.route,
            endpoint: action.endpoint,
            icon: action.icon,
        });
        self
    }

    /// Add a resource as a titled card holding a live data table.
    ///
    /// This is the whole point of the crate: the table carries the columns an
    /// operator needs, the endpoint the renderer fetches rows from, and the empty
    /// state to draw when there are none. The declaration is validated here, so a
    /// page that could not render never reaches a screen.
    ///
    /// # Errors
    ///
    /// Returns the reason when the resource declares no columns or a row source
    /// the renderer cannot read. A service should surface this as a 500 at
    /// declaration time rather than serve a page that renders empty.
    ///
    /// @param resource - The resource to render.
    /// @returns The page, for chaining.
    pub fn resource(self, resource: Resource) -> Result<Self, String> {
        resource.validate()?;
        let columns: Vec<WidgetDataTableColumn> = resource
            .columns
            .iter()
            .map(|c| WidgetDataTableColumn {
                key: c.key.clone(),
                label: c.label.clone(),
                sortable: c.sortable && resource.sortable,
                width: if c.width > 0.0 { Some(c.width) } else { None },
                format: c.format.clone(),
            })
            .collect();
        let row_actions: Vec<WidgetButton> = resource
            .row_action
            .iter()
            .map(|b| b.to_widget())
            .collect();
        let table = SduiWidget::DataTable(WidgetDataTable {
            columns,
            data_endpoint: resource.data_endpoint.clone(),
            sortable: resource.sortable,
            filterable: resource.filterable,
            page_size: 25,
            empty_message: Some(resource.empty_body.clone()),
            row_link: None,
            row_actions,
        });
        let card = SduiWidget::Card(WidgetCard {
            title: Some(resource.title.clone()),
            subtitle: Some(resource.empty_title.clone()),
            children: vec![table],
        });
        Ok(self.widget(SduiWidget::Container(WidgetContainer {
            direction: ContainerDirection::Vertical,
            spacing: 16.0,
            padding: 0.0,
            children: vec![card],
        })))
    }

    /// Add a plain sentence, for the page's own explanation.
    ///
    /// @param text - The sentence.
    /// @returns The page, for chaining.
    pub fn paragraph(self, text: &str) -> Self {
        self.widget(SduiWidget::Text(WidgetText {
            text: text.to_string(),
            text_type: WidgetTextType::Body,
            align: TextAlign::Left,
            max_lines: None,
        }))
    }

    /// Add a heading.
    ///
    /// @param text - The heading.
    /// @returns The page, for chaining.
    pub fn heading(self, text: &str) -> Self {
        self.widget(SduiWidget::Text(WidgetText {
            text: text.to_string(),
            text_type: WidgetTextType::Heading,
            align: TextAlign::Left,
            max_lines: None,
        }))
    }

    /// Serialise to the JSON the renderer reads.
    ///
    /// @returns The page as JSON.
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }
}

/// A page definition wrapped in the response envelope.
///
/// The renderer switches on `response_type`; a service must answer `"page"` for a
/// definition and `"error"` with a message for a refusal it wants displayed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "response_type", rename_all = "snake_case")]
pub enum AdminUiResponse {
    /// A page definition.
    Page {
        /// The page.
        page: AdminUiPage,
    },
    /// A refusal or failure to display.
    Error {
        /// The sentence shown to the operator.
        message: String,
    },
}

/// One header action.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct AdminUiAction {
    /// Button label.
    pub label: String,
    /// What the button does.
    pub action_type: AdminUiActionType,
    /// Route opened by a link action.
    #[serde(default)]
    pub route: Option<String>,
    /// Endpoint posted by a submit action.
    #[serde(default)]
    pub endpoint: Option<String>,
    /// Material Icons code point, as a hex string.
    #[serde(default)]
    pub icon: Option<String>,
}

/// The kind of a header action.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AdminUiActionType {
    /// Navigate to a route.
    #[default]
    Link,
    /// POST to an endpoint.
    Submit,
    /// Open a dialog.
    Dialog,
}

/// A widget in the page tree.
///
/// **Flat, not nested.** The renderer reads `type` and treats every remaining
/// key as a property of that widget:
///
/// ```text
/// { "type": "card", "title": "Incidents", "children": [ ... ] }
/// ```
///
/// A `{"Card": {...}}` shape would leave the renderer with a `Card` property and
/// no children, which draws an empty panel - the failure this crate exists to
/// remove. Types are the variant names in PascalCase (`Container`, `Text`,
/// `DataTable`, `Card`, `Button`), which is what the renderer dispatches on.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum SduiWidget {
    /// A layout container.
    Container(WidgetContainer),
    /// A text label.
    Text(WidgetText),
    /// A data table.
    DataTable(WidgetDataTable),
    /// A card panel.
    Card(WidgetCard),
    /// A button.
    Button(WidgetButton),
}

/// A layout container.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WidgetContainer {
    /// Layout direction.
    #[serde(default)]
    pub direction: ContainerDirection,
    /// Gap between children.
    #[serde(default)]
    pub spacing: f64,
    /// Outer padding.
    #[serde(default)]
    pub padding: f64,
    /// Children.
    pub children: Vec<SduiWidget>,
}

/// Layout direction for a container's children.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ContainerDirection {
    /// Stack children vertically.
    #[default]
    Vertical,
    /// Lay children out horizontally.
    Horizontal,
}

/// A text label.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WidgetText {
    /// The text.
    pub text: String,
    /// Style variant.
    #[serde(default)]
    pub text_type: WidgetTextType,
    /// Alignment.
    #[serde(default)]
    pub align: TextAlign,
    /// Maximum lines before ellipsis.
    #[serde(default)]
    pub max_lines: Option<u32>,
}

/// Text style variant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WidgetTextType {
    /// A heading.
    Heading,
    /// A sub-heading.
    Subheading,
    /// Body copy (default).
    #[default]
    Body,
    /// A caption.
    Caption,
    /// A code span.
    Code,
}

/// Text alignment.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    /// Left aligned (default).
    #[default]
    Left,
    /// Centred.
    Center,
    /// Right aligned.
    Right,
}

/// A data table.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WidgetDataTable {
    /// Column definitions.
    pub columns: Vec<WidgetDataTableColumn>,
    /// Where the renderer fetches rows.
    pub data_endpoint: String,
    /// Whether columns sort.
    #[serde(default)]
    pub sortable: bool,
    /// Whether the table filters.
    #[serde(default)]
    pub filterable: bool,
    /// Rows per page; 0 means the renderer default.
    #[serde(default)]
    pub page_size: u32,
    /// Message shown when there are no rows.
    #[serde(default)]
    pub empty_message: Option<String>,
    /// Row click destination, with `{row.id}` substitution.
    #[serde(default)]
    pub row_link: Option<String>,
    /// Per-row action buttons.
    #[serde(default)]
    pub row_actions: Vec<WidgetButton>,
}

/// One column of a [`WidgetDataTable`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WidgetDataTableColumn {
    /// Row-data key.
    pub key: String,
    /// Column header.
    pub label: String,
    /// Whether the column sorts.
    #[serde(default)]
    pub sortable: bool,
    /// Logical pixel width.
    #[serde(default)]
    pub width: Option<f64>,
    /// Renderer formatter hint.
    #[serde(default)]
    pub format: Option<String>,
}

/// A card panel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WidgetCard {
    /// Card heading.
    #[serde(default)]
    pub title: Option<String>,
    /// Caption under the heading.
    #[serde(default)]
    pub subtitle: Option<String>,
    /// Card body.
    pub children: Vec<SduiWidget>,
}

/// A button.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WidgetButton {
    /// Button label.
    pub label: String,
    /// Visual weight.
    #[serde(default)]
    pub button_type: ButtonType,
    /// Navigation route.
    #[serde(default)]
    pub route: Option<String>,
    /// POST endpoint.
    #[serde(default)]
    pub endpoint: Option<String>,
    /// Material Icons code point, as a hex string.
    #[serde(default)]
    pub icon: Option<String>,
}

/// A button's visual weight.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ButtonType {
    /// The primary action (default).
    #[default]
    Primary,
    /// A secondary action.
    Secondary,
    /// A destructive action.
    Danger,
    /// A plain text button.
    Text,
}

/// A page, or a sentence explaining why there is none.
pub type AdminPage = AdminUiPage;

#[cfg(test)]
mod tests {
    use super::*;

    fn incidents() -> Resource {
        Resource::new("incidents", "Incidents", "/v1/admin/incidents")
            .column("title", "Subject", 320.0)
            .column("state", "State", 120.0)
            .column_format("opened_at", "Opened", "datetime", 180.0)
            .detail("/v1/admin/incidents/{row.id}", "Open")
            .empty("No incidents", "Nothing has been reported in this environment.")
    }

    #[test]
    fn a_resource_becomes_a_table_with_its_columns() {
        let page = AdminUiPage::new("Tickets").resource(incidents()).unwrap();
        let json = page.to_json();
        // Flat, PascalCase, exactly what the renderer dispatches on.
        assert_eq!(json["widgets"][0]["type"], "Container");
        assert_eq!(json["widgets"][0]["children"][0]["type"], "Card");
        let table = &json["widgets"][0]["children"][0]["children"][0];
        assert_eq!(table["type"], "DataTable");
        assert_eq!(table["data_endpoint"], "/v1/admin/incidents");
        assert_eq!(table["columns"][0]["key"], "title");
        assert_eq!(table["columns"][2]["format"], "datetime");
        assert_eq!(table["row_actions"][0]["label"], "Open");
        assert_eq!(
            table["row_actions"][0]["endpoint"],
            "/v1/admin/incidents/{row.id}"
        );
    }

    #[test]
    fn the_empty_state_reaches_the_renderer() {
        let page = AdminUiPage::new("Tickets").resource(incidents()).unwrap();
        let table = &page.to_json()["widgets"][0]["children"][0]["children"][0];
        assert_eq!(
            table["empty_message"],
            "Nothing has been reported in this environment."
        );
        // The card carries the heading an operator reads above the table.
        assert_eq!(
            page.to_json()["widgets"][0]["children"][0]["title"],
            "Incidents"
        );
    }

    #[test]
    fn every_widget_type_is_the_name_the_renderer_switches_on() {
        // A wrong case ("container") leaves the renderer on its
        // "Unknown widget type" branch, which draws red text instead of a page.
        let page = AdminUiPage::new("X")
            .heading("H")
            .resource(incidents())
            .unwrap();
        let json = page.to_json();
        let known = ["Container", "Text", "DataTable", "Card", "Button"];
        let mut seen = Vec::new();
        fn walk(v: &serde_json::Value, known: &[&str], seen: &mut Vec<String>) {
            if let Some(t) = v.get("type").and_then(|t| t.as_str()) {
                assert!(known.contains(&t), "renderer cannot draw type '{t}'");
                seen.push(t.to_string());
            }
            if let Some(children) = v.get("children").and_then(|c| c.as_array()) {
                for child in children {
                    walk(child, known, seen);
                }
            }
        }
        for w in json["widgets"].as_array().expect("widgets") {
            walk(w, &known, &mut seen);
        }
        assert!(seen.contains(&"Text".to_string()));
        assert!(seen.contains(&"DataTable".to_string()));
    }

    #[test]
    fn a_table_without_columns_is_refused() {
        let bare = Resource::new("x", "X", "/v1/admin/x");
        let err = AdminUiPage::new("X").resource(bare).unwrap_err();
        assert!(err.contains("no columns"), "{err}");
    }

    #[test]
    fn a_row_source_the_loader_cannot_read_is_refused() {
        // A service route answers a bare array, which the loader renders as one
        // row of empty cells. Refusing here is the difference between a build
        // error and an empty-looking environment.
        let wrong = Resource::new("incidents", "Incidents", "/v1/incidents")
            .column("title", "Subject", 320.0);
        let err = AdminUiPage::new("Tickets").resource(wrong).unwrap_err();
        assert!(err.contains("/v1/admin/"), "{err}");
        assert!(err.contains("bare JSON array"), "{err}");
    }

    #[test]
    fn a_relative_endpoint_is_refused() {
        let wrong = Resource::new("x", "X", "admin/x").column("a", "A", 0.0);
        let err = AdminUiPage::new("X").resource(wrong).unwrap_err();
        assert!(err.contains("absolute path"), "{err}");
    }

    #[test]
    fn header_actions_serialise_with_a_route_and_an_icon() {
        let page = AdminUiPage::new("Tickets").action(Action::link("Policy", "policy-sets"));
        let json = page.to_json();
        assert_eq!(json["actions"][0]["label"], "Policy");
        assert_eq!(json["actions"][0]["action_type"], "link");
        assert_eq!(json["actions"][0]["route"], "policy-sets");
        assert!(json["actions"][0]["icon"].is_string());
    }

    #[test]
    fn the_response_envelope_tags_itself() {
        let page = AdminUiPage::new("Tickets");
        let envelope = AdminUiResponse::Page { page };
        let json = serde_json::to_value(&envelope).unwrap();
        assert_eq!(json["response_type"], "page");
        assert_eq!(json["page"]["title"], "Tickets");

        let err = AdminUiResponse::Error {
            message: "no such page".into(),
        };
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["response_type"], "error");
        assert_eq!(json["message"], "no such page");
    }

    #[test]
    fn rows_wrap_in_the_envelope_the_loader_reads() {
        let rows = crate::Rows::new(vec![json!({"title": "Laptop will not boot"})]);
        let json = serde_json::to_value(&rows).unwrap();
        assert!(json["data"].is_array());
        assert_eq!(json["data"][0]["title"], "Laptop will not boot");
    }

    #[test]
    fn a_page_keeps_several_resources_in_order() {
        let page = AdminUiPage::new("Tickets")
            .heading("Everything reported")
            .resource(incidents())
            .unwrap()
            .resource(
                Resource::new("requests", "Requests", "/v1/admin/requests")
                    .column("title", "Subject", 320.0),
            )
            .unwrap();
        assert_eq!(page.widgets.len(), 3);
        assert!(matches!(page.widgets[0], SduiWidget::Text(_)));
    }
}
