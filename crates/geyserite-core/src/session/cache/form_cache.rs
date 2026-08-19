//! Form cache - manages forms and their response handlers
//!
//! Ported from: org/geysermc/geyser/session/cache/FormCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/FormCache.java
//!
//! The FormCache stores pending forms and their response handlers. When a form
//! response comes in, the corresponding handler is called.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use parking_lot::RwLock;

/// The type of form
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormType {
    /// Simple form with buttons
    Simple,
    /// Custom form with inputs (labels, toggles, sliders, etc.)
    Custom,
    /// Modal form with two buttons (yes/no style)
    Modal,
}

/// Response data from a form
#[derive(Debug, Clone)]
pub enum FormResponse {
    /// Form was cancelled by the user
    Cancelled,
    /// Simple form response - index of the clicked button
    SimpleButton(i32),
    /// Custom form response - JSON array of values
    CustomData(Vec<FormValue>),
    /// Modal form response - true = first button, false = second button
    ModalChoice(bool),
}

/// Individual value in a custom form response
#[derive(Debug, Clone)]
pub enum FormValue {
    /// Null value (for labels)
    Null,
    /// Boolean value (for toggles)
    Bool(bool),
    /// String value (for input fields)
    String(String),
    /// Number value (for sliders)
    Number(f64),
    /// Index value (for dropdowns)
    Index(i32),
}

/// A form response handler callback
///
/// Takes the form response and returns true if handled successfully
pub type FormResponseHandler = Box<dyn Fn(FormResponse) + Send + Sync>;

/// Internal form data
struct FormData {
    /// Form type
    form_type: FormType,
    /// JSON data for the form (used for resending)
    json_data: Option<String>,
    /// Response handler
    handler: Option<FormResponseHandler>,
}

/// Cache for managing forms and their response handlers
///
/// Based on Java's FormCache class.
/// Updated in 15a7df7ea to remove sent_form_ids tracking and simplify has_form_open().
pub struct FormCache {
    /// Counter for generating form IDs
    form_id_counter: AtomicU32,
    /// Map of form ID -> form data
    forms: RwLock<HashMap<u32, FormData>>,
}

impl FormCache {
    /// Create a new empty form cache
    pub fn new() -> Self {
        Self {
            form_id_counter: AtomicU32::new(1), // Start at 1
            forms: RwLock::new(HashMap::new()),
        }
    }

    /// Add a form to the cache and return its ID
    pub fn add_form(&self, form_type: FormType, handler: Option<FormResponseHandler>) -> u32 {
        self.add_form_with_data(form_type, None, handler)
    }

    /// Add a form with JSON data to the cache and return its ID
    ///
    /// The JSON data is stored so the form can be resent after player initialization.
    pub fn add_form_with_data(
        &self,
        form_type: FormType,
        json_data: Option<String>,
        handler: Option<FormResponseHandler>,
    ) -> u32 {
        let form_id = self.form_id_counter.fetch_add(1, Ordering::AcqRel);
        let form_data = FormData {
            form_type,
            json_data,
            handler,
        };
        self.forms.write().insert(form_id, form_data);
        form_id
    }

    /// Set the JSON data for an existing form (for resending)
    pub fn set_form_data(&self, form_id: u32, json_data: String) {
        if let Some(form) = self.forms.write().get_mut(&form_id) {
            form.json_data = Some(json_data);
        }
    }

    /// Mark a form as sent
    ///
    /// Note: sent_form_ids tracking was removed in 15a7df7ea.
    /// This method is kept for API compatibility but is now a no-op.
    pub fn mark_sent(&self, _form_id: u32) {
        // No-op: sent_form_ids tracking removed in 15a7df7ea
    }

    /// Check if there's a form open
    ///
    /// Simplified in 15a7df7ea to just check if forms map is non-empty.
    pub fn has_form_open(&self) -> bool {
        !self.forms.read().is_empty()
    }

    /// Get all forms that should be resent
    ///
    /// Returns a list of (form_id, json_data) for all forms that have stored JSON data.
    /// Based on Java's FormCache.resendAllForms() which iterates through all forms.
    pub fn get_forms_to_resend(&self) -> Vec<(u32, String)> {
        let forms = self.forms.read();
        forms
            .iter()
            .filter_map(|(&id, data)| data.json_data.as_ref().map(|json| (id, json.clone())))
            .collect()
    }

    /// Get all forms in the cache
    ///
    /// Returns a list of (form_id, json_data) for all forms that have stored JSON data.
    /// Updated in 15a7df7ea — sent_form_ids tracking was removed.
    pub fn get_all_forms(&self) -> Vec<(u32, String)> {
        let forms = self.forms.read();
        forms
            .iter()
            .filter_map(|(&id, data)| data.json_data.as_ref().map(|json| (id, json.clone())))
            .collect()
    }

    /// Handle a form response
    ///
    /// Returns true if the form was found and handled
    pub fn handle_response(&self, form_id: u32, response_data: Option<&str>) -> bool {
        // Remove the form from the cache
        let form_data = self.forms.write().remove(&form_id);

        let form_data = match form_data {
            Some(data) => data,
            None => {
                tracing::debug!("Form {} not found in cache", form_id);
                return false;
            }
        };

        // Parse the response based on form type
        let response = match response_data {
            None => FormResponse::Cancelled,
            Some(data) if data.is_empty() || data == "null" => FormResponse::Cancelled,
            Some(data) => Self::parse_response(form_data.form_type, data),
        };

        // Call the handler if present
        if let Some(handler) = form_data.handler {
            handler(response);
        }

        true
    }

    /// Parse response data based on form type
    fn parse_response(form_type: FormType, data: &str) -> FormResponse {
        match form_type {
            FormType::Simple => {
                // Simple form returns button index as a number
                data.parse::<i32>()
                    .map(FormResponse::SimpleButton)
                    .unwrap_or(FormResponse::Cancelled)
            }
            FormType::Modal => {
                // Modal form returns true/false
                match data.to_lowercase().as_str() {
                    "true" => FormResponse::ModalChoice(true),
                    "false" => FormResponse::ModalChoice(false),
                    _ => FormResponse::Cancelled,
                }
            }
            FormType::Custom => {
                // Custom form returns JSON array
                Self::parse_custom_response(data)
            }
        }
    }

    /// Parse a custom form response (JSON array)
    fn parse_custom_response(data: &str) -> FormResponse {
        // Parse as JSON array
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(data);

        match parsed {
            Ok(serde_json::Value::Array(arr)) => {
                let values: Vec<FormValue> = arr
                    .into_iter()
                    .map(|v| match v {
                        serde_json::Value::Null => FormValue::Null,
                        serde_json::Value::Bool(b) => FormValue::Bool(b),
                        serde_json::Value::String(s) => FormValue::String(s),
                        serde_json::Value::Number(n) => {
                            FormValue::Number(n.as_f64().unwrap_or(0.0))
                        }
                        _ => FormValue::Null,
                    })
                    .collect();
                FormResponse::CustomData(values)
            }
            _ => {
                tracing::warn!("Failed to parse custom form response: {}", data);
                FormResponse::Cancelled
            }
        }
    }

    /// Close all forms by draining them and calling handlers with empty response
    ///
    /// Ported from: FormCache.closeForms() updated in 15a7df7ea.
    /// Copies forms, clears the map, then calls each handler with cancelled response.
    pub fn close_all_forms(&self) {
        // Copy and clear atomically to avoid race conditions
        let forms: HashMap<u32, FormData> = {
            let mut lock = self.forms.write();
            std::mem::take(&mut *lock)
        };

        // Call each handler with cancelled response
        for (_id, form_data) in forms {
            if let Some(handler) = form_data.handler {
                handler(FormResponse::Cancelled);
            }
        }
    }

    /// Clear all forms (e.g., on disconnect)
    pub fn clear(&self) {
        self.forms.write().clear();
    }

    /// Get the number of pending forms
    pub fn pending_count(&self) -> usize {
        self.forms.read().len()
    }
}

impl Default for FormCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    #[test]
    fn test_simple_form_response() {
        let cache = FormCache::new();
        let handled = Arc::new(AtomicBool::new(false));
        let handled_clone = handled.clone();

        let form_id = cache.add_form(
            FormType::Simple,
            Some(Box::new(move |response| {
                if let FormResponse::SimpleButton(idx) = response {
                    assert_eq!(idx, 1);
                    handled_clone.store(true, Ordering::Release);
                }
            })),
        );

        cache.mark_sent(form_id);
        assert!(cache.has_form_open());

        let result = cache.handle_response(form_id, Some("1"));
        assert!(result);
        assert!(handled.load(Ordering::Acquire));
        assert!(!cache.has_form_open());
    }

    #[test]
    fn test_custom_form_response() {
        let cache = FormCache::new();
        let handled = Arc::new(AtomicBool::new(false));
        let handled_clone = handled.clone();

        let form_id = cache.add_form(
            FormType::Custom,
            Some(Box::new(move |response| {
                if let FormResponse::CustomData(values) = response {
                    assert_eq!(values.len(), 3);
                    handled_clone.store(true, Ordering::Release);
                }
            })),
        );

        cache.mark_sent(form_id);
        let result = cache.handle_response(form_id, Some("[null, true, \"test\"]"));
        assert!(result);
        assert!(handled.load(Ordering::Acquire));
    }

    #[test]
    fn test_cancelled_form() {
        let cache = FormCache::new();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_clone = cancelled.clone();

        let form_id = cache.add_form(
            FormType::Simple,
            Some(Box::new(move |response| {
                if matches!(response, FormResponse::Cancelled) {
                    cancelled_clone.store(true, Ordering::Release);
                }
            })),
        );

        cache.mark_sent(form_id);
        let result = cache.handle_response(form_id, None);
        assert!(result);
        assert!(cancelled.load(Ordering::Acquire));
    }
}
