// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Serv8:SDK
// SPDX-License-Identifier: Apache-2.0

//! # The form-time validation plane
//!
//! A declarative workflow describes what a screen offers and what it refuses: a
//! set of criteria over the current field values, and a set of field effects that
//! apply while those criteria hold. This crate evaluates that description.
//!
//! ```text
//! use serv8::validate::{Effect, FieldEffect, Rule, Value, Workflow};
//!
//! let workflow = Workflow::new(vec![Rule {
//!     criteria: vec![("priority".into(), "1".into())],
//!     effects: vec![FieldEffect::new("impact", Effect::Required)],
//! }]);
//!
//! let outcome = workflow.evaluate(&[("priority".into(), Value::Text("1".into()))]);
//! assert!(outcome.is_required("impact"));
//! ```
//!
//! # Why a projection rather than a generator
//!
//! The plane answers "given these values, which fields are required, which are
//! visible, which are fixed, which are suggested". A renderer turns that answer
//! into a screen; a submission path turns it into a check. Both read the same
//! answer, which is the point: a rule that is enforced on submit but not shown on
//! the screen is a trap, and a rule shown but not enforced is decoration.
//!
//! # The plane has no side effect
//!
//! Evaluation reads the values it is given and writes nothing. That is what makes
//! it safe to call on every keystroke from a form, and it is why the submission
//! path must call it again rather than trusting that a caller validated: a client
//! that skips validation has skipped the check, not the rule.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};

/// A field value as a form holds it.
///
/// Strings rather than typed values: a form's state is text until it is submitted,
/// the criteria language compares text, and typing the boundary would force every
/// renderer to convert before it could ask a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", untagged)]
pub enum Value {
    /// A text value.
    Text(String),
    /// A list of text values.
    List(Vec<String>),
}

impl Value {
    /// The value as text, for comparison. A list joins on commas, which is how a
    /// multi-select submits.
    pub fn as_text(&self) -> String {
        match self {
            Self::Text(s) => s.clone(),
            Self::List(items) => items.join(","),
        }
    }

    /// Whether the value is empty.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Text(s) => s.trim().is_empty(),
            Self::List(items) => items.iter().all(|i| i.trim().is_empty()),
        }
    }
}

/// What a field effect asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// The field must carry a value to submit.
    Required,
    /// The field is shown.
    Visible,
    /// The field is shown and cannot be edited.
    ReadOnly,
    /// The field is not shown and carries no weight on submit.
    Hidden,
    /// The field carries a suggested value. A suggestion is never a constraint.
    Suggested,
    /// The field's option set is narrowed to the workflow's list.
    RestrictOptions,
}

/// One field effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldEffect {
    /// The field the effect names.
    pub field: String,
    /// What the effect asks for.
    pub effect: Effect,
    /// The value a `Suggested` effect proposes, or the options a
    /// `RestrictOptions` effect permits.
    #[serde(default)]
    pub value: Option<Value>,
}

impl FieldEffect {
    /// An effect with no attached value.
    pub fn new(field: impl Into<String>, effect: Effect) -> Self {
        Self {
            field: field.into(),
            effect,
            value: None,
        }
    }

    /// An effect carrying a value.
    pub fn with_value(field: impl Into<String>, effect: Effect, value: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            effect,
            value: Some(Value::Text(value.into())),
        }
    }
}

/// One rule: criteria over the current values, and the effects they imply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// The criteria, all of which must hold.
    ///
    /// All rather than any, and no nesting: a rule set that can express arbitrary
    /// boolean logic cannot be explained to the person configuring it, and a rule
    /// nobody can explain is a rule nobody trusts. Complex conditions are written
    /// as several rules.
    #[serde(default)]
    pub criteria: Vec<(String, String)>,
    /// The effects that apply while the criteria hold.
    #[serde(default)]
    pub effects: Vec<FieldEffect>,
}

impl Rule {
    /// Whether every criterion holds against the given values.
    pub fn matches(&self, values: &[(String, Value)]) -> bool {
        self.criteria.iter().all(|(field, expected)| {
            values
                .iter()
                .find(|(name, _)| name == field)
                .is_some_and(|(_, actual)| {
                    // A criterion naming a list matches when any member equals the
                    // expectation, because a multi-select answers many questions at
                    // once and "priority is 1" should hold for `[1, 2]`.
                    match actual {
                        Value::Text(text) => text == expected,
                        Value::List(items) => items.iter().any(|i| i == expected),
                    }
                })
        })
    }
}

/// A declarative workflow.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    /// The rules, evaluated in order.
    #[serde(default)]
    pub rules: Vec<Rule>,
}

impl Workflow {
    /// A workflow from its rules.
    pub fn new(rules: Vec<Rule>) -> Self {
        Self { rules }
    }

    /// Evaluate the workflow against the current values.
    ///
    /// Later rules win on a field, which is what lets a workflow state the common
    /// case first and the exception after it - the way a person would explain it.
    pub fn evaluate(&self, values: &[(String, Value)]) -> Outcome {
        let mut requirements = std::collections::HashMap::new();
        let mut visibility = std::collections::HashMap::new();
        let mut read_only = std::collections::HashMap::new();
        let mut suggestions = std::collections::HashMap::new();
        let mut restrictions: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();

        for rule in &self.rules {
            if !rule.matches(values) {
                continue;
            }
            for effect in &rule.effects {
                match effect.effect {
                    Effect::Required => {
                        requirements.insert(effect.field.clone(), true);
                    }
                    Effect::Visible => {
                        visibility.insert(effect.field.clone(), true);
                    }
                    Effect::Hidden => {
                        visibility.insert(effect.field.clone(), false);
                        // A hidden field is not required: asking for a value nobody
                        // can type is a form that cannot be submitted.
                        requirements.insert(effect.field.clone(), false);
                    }
                    Effect::ReadOnly => {
                        read_only.insert(effect.field.clone(), true);
                    }
                    Effect::Suggested => {
                        if let Some(value) = &effect.value {
                            suggestions.insert(effect.field.clone(), value.as_text());
                        }
                    }
                    Effect::RestrictOptions => {
                        if let Some(value) = &effect.value {
                            restrictions
                                .entry(effect.field.clone())
                                .or_default()
                                .extend(
                                    value
                                        .as_text()
                                        .split(',')
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty()),
                                );
                        }
                    }
                }
            }
        }

        Outcome {
            requirements,
            visibility,
            read_only,
            suggestions,
            restrictions,
        }
    }
}

/// The projection a renderer or a submission path reads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// Whether each named field is required.
    pub requirements: std::collections::HashMap<String, bool>,
    /// Whether each named field is visible.
    pub visibility: std::collections::HashMap<String, bool>,
    /// Whether each named field is read-only.
    pub read_only: std::collections::HashMap<String, bool>,
    /// The suggested value for each named field.
    pub suggestions: std::collections::HashMap<String, String>,
    /// The permitted options for each restricted field.
    pub restrictions: std::collections::HashMap<String, Vec<String>>,
}

impl Outcome {
    /// Whether a field is required.
    ///
    /// An unnamed field is not required: a workflow constrains what it names, and
    /// silence is not a constraint.
    pub fn is_required(&self, field: &str) -> bool {
        self.requirements.get(field).copied().unwrap_or(false)
    }

    /// Whether a field is visible.
    ///
    /// An unnamed field is visible, so a workflow that says nothing about a field
    /// does not hide it.
    pub fn is_visible(&self, field: &str) -> bool {
        self.visibility.get(field).copied().unwrap_or(true)
    }

    /// Whether a field cannot be edited.
    pub fn is_read_only(&self, field: &str) -> bool {
        self.read_only.get(field).copied().unwrap_or(false)
    }

    /// The suggested value for a field.
    pub fn suggestion(&self, field: &str) -> Option<&str> {
        self.suggestions.get(field).map(String::as_str)
    }

    /// The permitted options for a field.
    pub fn restriction(&self, field: &str) -> Option<&[String]> {
        self.restrictions.get(field).map(Vec::as_slice)
    }

    /// Check a submission against the projection.
    ///
    /// Returns every violation rather than the first, because a form that reports
    /// one error at a time makes a person submit repeatedly to discover what a
    /// single pass could have told them.
    pub fn violations(&self, values: &[(String, Value)]) -> Vec<Violation> {
        let mut out = Vec::new();

        for (field, required) in &self.requirements {
            if !*required {
                continue;
            }
            let present = values
                .iter()
                .find(|(name, _)| name == field)
                .is_some_and(|(_, value)| !value.is_empty());
            if !present {
                out.push(Violation {
                    field: field.clone(),
                    reason: "a value is required".into(),
                });
                continue;
            }
            // A required field that carries a value but is restricted may still be
            // wrong, and that is a different violation from a missing one.
            if let Some(allowed) = self.restrictions.get(field) {
                if let Some((_, value)) = values.iter().find(|(name, _)| name == field) {
                    let actual = value.as_text();
                    let ok = match value {
                        Value::Text(_) => allowed.contains(&actual),
                        Value::List(items) => items.iter().all(|i| allowed.contains(i)),
                    };
                    if !ok {
                        out.push(Violation {
                            field: field.clone(),
                            reason: format!("one of {} is expected", allowed.join(", ")),
                        });
                    }
                }
            }
        }

        out
    }
}

/// One reason a submission was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Violation {
    /// The field at fault.
    pub field: String,
    /// Why.
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The common incident workflow: a priority-1 ticket always needs an impact.
    fn incident() -> Workflow {
        Workflow::new(vec![
            Rule {
                criteria: vec![("priority".into(), "1".into())],
                effects: vec![
                    FieldEffect::new("impact", Effect::Required),
                    FieldEffect::new("workaround", Effect::Visible),
                ],
            },
            Rule {
                criteria: vec![("priority".into(), "4".into())],
                effects: vec![FieldEffect::new("impact", Effect::Hidden)],
            },
        ])
    }

    #[test]
    fn a_rule_fires_only_when_every_criterion_holds() {
        // A rule set that can express arbitrary boolean logic cannot be explained
        // to the person configuring it, so criteria are all-of by definition.
        let rule = Rule {
            criteria: vec![
                ("priority".into(), "1".into()),
                ("channel".into(), "phone".into()),
            ],
            effects: vec![FieldEffect::new("impact", Effect::Required)],
        };
        assert!(rule.matches(&[
            ("priority".into(), Value::Text("1".into())),
            ("channel".into(), Value::Text("phone".into())),
        ]));
        assert!(!rule.matches(&[
            ("priority".into(), Value::Text("1".into())),
            ("channel".into(), Value::Text("email".into())),
        ]));
        // A criterion naming a field that was not supplied cannot hold: absence is
        // not a match.
        assert!(!rule.matches(&[("priority".into(), Value::Text("1".into()))]));
    }

    #[test]
    fn a_priority_one_incident_requires_an_impact() {
        let outcome = incident().evaluate(&[("priority".into(), Value::Text("1".into()))]);
        assert!(outcome.is_required("impact"));
        assert!(outcome.is_visible("workaround"));
    }

    #[test]
    fn a_priority_four_incident_hides_the_impact_and_stops_requiring_it() {
        // Hidden and required together is a form that cannot be submitted.
        let outcome = incident().evaluate(&[("priority".into(), Value::Text("4".into()))]);
        assert!(!outcome.is_visible("impact"));
        assert!(!outcome.is_required("impact"));
    }

    #[test]
    fn an_unnamed_field_is_visible_and_optional() {
        // A workflow constrains what it names; silence is not a constraint.
        let outcome = incident().evaluate(&[("priority".into(), Value::Text("2".into()))]);
        assert!(outcome.is_visible("anything"));
        assert!(!outcome.is_required("anything"));
        assert!(!outcome.is_read_only("anything"));
    }

    #[test]
    fn a_multi_select_matches_when_any_member_equals_the_criterion() {
        // A multi-select answers many questions at once, so "priority is 1" must
        // hold for `[1, 2]`.
        let rule = Rule {
            criteria: vec![("priority".into(), "1".into())],
            effects: vec![FieldEffect::new("impact", Effect::Required)],
        };
        assert!(rule.matches(&[("priority".into(), Value::List(vec!["1".into(), "2".into()]))]));
    }

    #[test]
    fn a_later_rule_overrides_an_earlier_one_on_the_same_field() {
        // The common case is stated first and the exception after it, the way a
        // person would explain it.
        let workflow = Workflow::new(vec![
            Rule {
                criteria: vec![],
                effects: vec![FieldEffect::new("note", Effect::Required)],
            },
            Rule {
                criteria: vec![("urgent".into(), "yes".into())],
                effects: vec![FieldEffect::new("note", Effect::Hidden)],
            },
        ]);
        assert!(workflow
            .evaluate(&[("urgent".into(), Value::Text("no".into()))])
            .is_required("note"));
        let urgent = workflow.evaluate(&[("urgent".into(), Value::Text("yes".into()))]);
        assert!(!urgent.is_required("note"));
    }

    #[test]
    fn an_empty_rule_set_returns_no_constraints() {
        let outcome = Workflow::default().evaluate(&[]);
        assert!(outcome.requirements.is_empty());
        assert!(outcome.is_visible("anything"));
    }

    #[test]
    fn a_missing_required_value_is_a_violation() {
        let outcome = incident().evaluate(&[("priority".into(), Value::Text("1".into()))]);
        let violations = outcome.violations(&[("priority".into(), Value::Text("1".into()))]);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].field, "impact");
    }

    #[test]
    fn a_blank_required_value_is_a_violation_not_a_present_one() {
        // A field that was focused and left empty is empty, and a form that treats
        // whitespace as a value lets every required field through.
        let outcome = incident().evaluate(&[("priority".into(), Value::Text("1".into()))]);
        let violations = outcome.violations(&[
            ("priority".into(), Value::Text("1".into())),
            ("impact".into(), Value::Text("   ".into())),
        ]);
        assert_eq!(violations.len(), 1);
    }

    #[test]
    fn a_restricted_value_outside_the_list_is_a_violation() {
        let outcome = Workflow::new(vec![Rule {
            criteria: vec![],
            effects: vec![
                FieldEffect::new("team", Effect::Required),
                FieldEffect::with_value("team", Effect::RestrictOptions, "network,database"),
            ],
        }])
        .evaluate(&[]);

        assert!(outcome
            .violations(&[("team".into(), Value::Text("database".into()))])
            .is_empty());
        let refused = outcome.violations(&[("team".into(), Value::Text("payroll".into()))]);
        assert_eq!(refused.len(), 1);
        assert!(refused[0].reason.contains("network"));
    }

    #[test]
    fn every_violation_is_reported_rather_than_the_first() {
        // A form that reports one error at a time makes a person submit repeatedly
        // to discover what one pass could have told them.
        let outcome = Workflow::new(vec![Rule {
            criteria: vec![],
            effects: vec![
                FieldEffect::new("impact", Effect::Required),
                FieldEffect::new("team", Effect::Required),
                FieldEffect::new("summary", Effect::Required),
            ],
        }])
        .evaluate(&[]);
        assert_eq!(outcome.violations(&[]).len(), 3);
    }

    #[test]
    fn a_suggestion_is_never_a_constraint() {
        // A suggested value the requester overrides is not a violation.
        let outcome = Workflow::new(vec![Rule {
            criteria: vec![],
            effects: vec![FieldEffect::with_value(
                "team",
                Effect::Suggested,
                "network",
            )],
        }])
        .evaluate(&[]);

        assert_eq!(outcome.suggestion("team"), Some("network"));
        assert!(outcome
            .violations(&[("team".into(), Value::Text("database".into()))])
            .is_empty());
    }

    #[test]
    fn evaluation_has_no_side_effect() {
        // The plane is safe to call on every keystroke, and calling it twice with
        // the same values must produce the same answer.
        let workflow = incident();
        let values = vec![("priority".into(), Value::Text("1".into()))];
        assert_eq!(workflow.evaluate(&values), workflow.evaluate(&values));
    }
}
