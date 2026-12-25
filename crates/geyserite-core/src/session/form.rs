//! Windows with buttons or fields that a player can fill in
//!
//! Java Geyser uses the library Cumulus for these. This has the parts of it that Geyser uses.

use std::sync::Arc;

use geyserite_protocol_java::ProtocolState;
use serde_json::{json, Value};

use crate::session::GeyserSession;
use crate::util::inventory_utils;

type Translate = fn(&str, &str) -> String;
type Handler = Box<dyn FnOnce(&Arc<GeyserSession>, &Value, &str) + Send + Sync>;

/// Every handler gets `None` if the player closed the form or the answer was invalid
pub struct Form {
    json: Value,
    translator: Option<(Translate, String)>,
    handler: Option<Handler>,
}

impl Form {
    /// A text with buttons below it
    pub fn simple(title: &str) -> Self {
        Self::new(json!({ "type": "form", "title": title, "content": "", "buttons": [] }))
    }

    /// A question with two answers
    pub fn modal(title: &str, content: &str, button1: &str, button2: &str) -> Self {
        Self::new(json!({
            "type": "modal", "title": title, "content": content, "button1": button1, "button2": button2,
        }))
    }

    /// A list of fields
    pub fn custom(title: &str) -> Self {
        Self::new(json!({ "type": "custom_form", "title": title, "content": [] }))
    }

    /// A form that somebody else made, `kind` is the place of the type in Cumulus' `FormType`
    pub fn from_json(kind: u8, data: &str) -> Option<Self> {
        let mut json: Value = serde_json::from_str(data).ok()?;
        let form = json.as_object_mut()?;
        let (kind, texts, list) = match kind {
            0 => ("form", &["title", "content"][..], Some("buttons")),
            1 => ("modal", &["title", "content", "button1", "button2"][..], None),
            2 => ("custom_form", &["title"][..], Some("content")),
            _ => return None,
        };
        if !texts.iter().all(|key| form.get(*key).is_some_and(Value::is_string))
            || !list.is_none_or(|key| form.get(key).is_some_and(Value::is_array))
        {
            return None;
        }
        form.insert("type".to_string(), json!(kind));
        Some(Self::new(json))
    }

    fn new(json: Value) -> Self {
        Self { json, translator: None, handler: None }
    }

    /// Translates the title and all texts that are added later
    pub fn translated(mut self, translate: Translate, locale: &str) -> Self {
        self.translator = Some((translate, locale.to_string()));
        self.json["title"] = json!(self.text(self.json["title"].as_str().unwrap_or_default()));
        self
    }

    fn text(&self, text: &str) -> String {
        match &self.translator {
            Some((translate, locale)) if !text.is_empty() => translate(text, locale),
            _ => text.to_string(),
        }
    }

    // Simple forms

    pub fn content(mut self, content: &str) -> Self {
        self.json["content"] = json!(self.text(content));
        self
    }

    pub fn button(self, text: &str) -> Self {
        let button = json!({ "text": self.text(text) });
        self.add("buttons", button)
    }

    /// A button with an image of the game
    pub fn image_button(self, text: &str, path: &str) -> Self {
        let button = json!({ "text": self.text(text), "image": { "type": "path", "data": path } });
        self.add("buttons", button)
    }

    // Modal forms

    pub fn buttons(mut self, button1: &str, button2: &str) -> Self {
        self.json["button1"] = json!(self.text(button1));
        self.json["button2"] = json!(self.text(button2));
        self
    }

    // Custom forms

    pub fn icon_path(mut self, path: &str) -> Self {
        self.json["icon"] = json!({ "type": "path", "data": path });
        self
    }

    pub fn label(self, text: &str) -> Self {
        let label = json!({ "type": "label", "text": self.text(text) });
        self.add("content", label)
    }

    pub fn toggle(self, text: &str, default: bool) -> Self {
        let toggle = json!({ "type": "toggle", "text": self.text(text), "default": default });
        self.add("content", toggle)
    }

    pub fn input(self, text: &str, placeholder: &str, default: &str) -> Self {
        let input = json!({
            "type": "input",
            "text": self.text(text),
            "placeholder": self.text(placeholder),
            "default": self.text(default),
        });
        self.add("content", input)
    }

    pub fn dropdown<T: AsRef<str>>(self, text: &str, options: &[T], default: usize) -> Self {
        let translated: Vec<_> = options.iter().map(|option| self.text(option.as_ref())).collect();
        let default = if default < options.len() { default } else { 0 };
        let dropdown =
            json!({ "type": "dropdown", "text": self.text(text), "options": translated, "default": default });
        self.add("content", dropdown)
    }

    pub fn slider(self, text: &str, min: f32, max: f32, step: f32, default: f32) -> Self {
        let slider = json!({
            "type": "slider",
            "text": self.text(text),
            "min": number(min),
            "max": number(max),
            "step": number(step),
            "default": number(default),
        });
        self.add("content", slider)
    }

    fn add(mut self, list: &str, item: Value) -> Self {
        self.json[list].as_array_mut().expect("a list of this kind of form").push(item);
        self
    }

    // Answers

    /// Gets the answer as the client sent it. It is empty if the form was closed.
    pub fn on_raw_response(self, handle: impl FnOnce(&Arc<GeyserSession>, &str) + Send + Sync + 'static) -> Self {
        self.handler(move |session, _, response| handle(session, response))
    }

    /// Gets the number of the button of a simple form
    pub fn on_button(self, handle: impl FnOnce(&Arc<GeyserSession>, Option<usize>) + Send + Sync + 'static) -> Self {
        self.handler(move |session, form, response| {
            let count = form["buttons"].as_array().map_or(0, Vec::len);
            handle(session, response.trim().parse().ok().filter(|button| *button < count));
        })
    }

    /// Gets whether the first button of a modal form was clicked
    pub fn on_choice(self, handle: impl FnOnce(&Arc<GeyserSession>, Option<bool>) + Send + Sync + 'static) -> Self {
        self.handler(move |session, _, response| handle(session, response.trim().parse().ok()))
    }

    /// Gets the values of the fields of a custom form
    pub fn on_values(
        self,
        handle: impl FnOnce(&Arc<GeyserSession>, Option<FormValues>) + Send + Sync + 'static,
    ) -> Self {
        self.handler(move |session, form, response| handle(session, FormValues::read(form, response)))
    }

    fn handler(mut self, handle: impl FnOnce(&Arc<GeyserSession>, &Value, &str) + Send + Sync + 'static) -> Self {
        self.handler = Some(Box::new(handle));
        self
    }

    /// The form as the client gets it
    pub fn json(&self) -> String {
        self.json.to_string()
    }

    /// Whether this is a simple form, only their buttons can have images
    pub fn is_simple(&self) -> bool {
        self.json["type"] == "form"
    }

    /// Passes on what the player did, an empty response if they closed the form
    pub fn respond(self, session: &Arc<GeyserSession>, response: &str) {
        if let Some(handler) = self.handler {
            handler(session, &self.json, response);
        }
    }
}

impl GeyserSession {
    /// Shows a form to the player, which closes everything else that is open
    ///
    /// Ported from: `GeyserSession.sendForm`
    pub fn send_form(&self, form: Form) {
        if self.java_state() == Some(ProtocolState::Configuration) {
            self.prepare_for_configuration_form();
        }
        // This doesn't run the action that a dialog has for being closed
        self.dialog_manager().close(self);
        self.send_dialog_form(form);
    }

    /// Shows a form without closing the open dialog, which is only for dialogs
    pub fn send_dialog_form(&self, form: Form) {
        self.close_form();
        self.form_cache().add_form(form);

        // The form would not show up behind an inventory
        if let Some(holder) = self.current_inventory() {
            inventory_utils::send_java_container_close(self, &holder);
            inventory_utils::close_inventory(self, Some(&holder), true);
        }
        // The client is too busy for a form until it confirmed that the inventory is closed. The
        // form is sent then.
        if !self.is_closing_inventory() && self.is_upstream_initialized() {
            self.form_cache().resend_all_forms(self);
        }
    }

    pub fn close_form(&self) {
        self.form_cache().close_forms(self);
    }

    pub fn has_form_open(&self) -> bool {
        self.form_cache().has_form_open()
    }

    /// Puts a player who isn't on the server yet into a world, a form can't be shown without one
    pub fn prepare_for_configuration_form(&self) {
        if !self.sent_spawn_packet() {
            self.connect();
        }
        // The time stands still until the server sends the right one
        self.world_cache().reset_time_parameters(self);
    }
}

/// The number with only the digits that a float has, like Java
fn number(value: f32) -> Value {
    json!(value.to_string().parse::<f64>().unwrap_or_default())
}

/// What a player filled in, in the order of the fields and without the labels
pub struct FormValues(std::vec::IntoIter<Value>);

impl FormValues {
    fn read(form: &Value, response: &str) -> Option<Self> {
        let fields = form["content"].as_array()?;
        let values: Vec<Value> = serde_json::from_str(response).ok()?;
        let valid = |(field, value): (&Value, &Value)| match field["type"].as_str() {
            Some("label") => value.is_null(),
            Some("input") => value.is_string(),
            Some("toggle") => value.is_boolean(),
            Some("slider" | "step_slider" | "dropdown") => value.is_number(),
            _ => false,
        };
        if fields.len() != values.len() || !fields.iter().zip(&values).all(valid) {
            return None;
        }
        let values: Vec<_> = values.into_iter().filter(|value| !value.is_null()).collect();
        Some(Self(values.into_iter()))
    }

    fn next(&mut self) -> Value {
        self.0.next().unwrap_or_default()
    }

    pub fn next_toggle(&mut self) -> bool {
        self.next().as_bool().unwrap_or_default()
    }

    /// The number of the chosen option of a dropdown
    pub fn next_index(&mut self) -> usize {
        self.next().as_f64().unwrap_or_default() as usize
    }

    pub fn next_text(&mut self) -> String {
        self.next().as_str().unwrap_or_default().to_string()
    }

    pub fn next_number(&mut self) -> f32 {
        self.next().as_f64().unwrap_or_default() as f32
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::ModalFormRequestPacket;
    use parking_lot::Mutex;

    use super::*;

    /// What the handler got for a response
    async fn answer<T: Send + Sync + 'static>(build: impl FnOnce(Arc<Mutex<Option<T>>>) -> Form, response: &str) -> T {
        let session = GeyserSession::shared_for_test().await;
        let got = Arc::new(Mutex::new(None));
        build(got.clone()).respond(&session, response);
        let value = got.lock().take();
        value.expect("the handler wasn't called")
    }

    #[test]
    fn a_form_is_written_like_cumulus_does() {
        let simple = Form::simple("Title").content("Text").button("One").image_button("Two", "textures/items/apple");
        let expected = json!({
            "type": "form", "title": "Title", "content": "Text",
            "buttons": [
                { "text": "One" },
                { "text": "Two", "image": { "type": "path", "data": "textures/items/apple" } },
            ],
        });
        assert_eq!(simple.json, expected);

        let custom = Form::custom("Title")
            .icon_path("textures/ui/icon")
            .label("Label")
            .toggle("Toggle", true)
            .input("Input", "Hint", "Text")
            .dropdown("Dropdown", &["a", "b"], 7)
            .slider("Slider", 0.0, 1.0, 0.1, 0.5);
        let expected = json!({
            "type": "custom_form", "title": "Title", "icon": { "type": "path", "data": "textures/ui/icon" },
            "content": [
                { "type": "label", "text": "Label" },
                { "type": "toggle", "text": "Toggle", "default": true },
                { "type": "input", "text": "Input", "placeholder": "Hint", "default": "Text" },
                { "type": "dropdown", "text": "Dropdown", "options": ["a", "b"], "default": 0 },
                { "type": "slider", "text": "Slider", "min": 0.0, "max": 1.0, "step": 0.1, "default": 0.5 },
            ],
        });
        assert_eq!(custom.json, expected);
    }

    #[test]
    fn texts_after_the_translator_and_the_title_are_translated() {
        let translate: Translate = |text, locale| format!("{text} in {locale}");
        let form = Form::simple("Title").button("before").translated(translate, "en_US").button("after").button("");
        assert_eq!(form.json["title"], "Title in en_US");
        assert_eq!(form.json["buttons"], json!([{ "text": "before" }, { "text": "after in en_US" }, { "text": "" }]));
    }

    #[tokio::test]
    async fn a_form_waits_until_the_client_can_show_it() {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(false);
        session.send_form(Form::simple("first"));
        assert!(session.has_form_open());
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        session.set_upstream_initialized(true);
        session.set_closing_inventory(true);
        session.send_form(Form::simple("second"));
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        session.set_closing_inventory(false);
        session.send_form(Form::simple("third"));
        let sent = session.take_sent::<ModalFormRequestPacket>();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].form_data.contains("third"));
    }

    #[test]
    fn a_form_of_another_plugin_has_to_be_complete() {
        let form = Form::from_json(1, r#"{"title":"a","content":"b","button1":"c","button2":"d"}"#).unwrap();
        assert_eq!(form.json["type"], "modal");
        assert!(Form::from_json(0, r#"{"title":"a","content":"b","buttons":[]}"#).unwrap().is_simple());
        assert!(Form::from_json(2, r#"{"title":"a","content":[]}"#).is_some());
        assert!(Form::from_json(1, r#"{"title":"a","content":"b"}"#).is_none());
        assert!(Form::from_json(2, r#"{"title":"a","content":"b"}"#).is_none());
        assert!(Form::from_json(3, r#"{"title":"a"}"#).is_none());
        assert!(Form::from_json(0, "no json").is_none());
    }

    #[tokio::test]
    async fn a_click_has_to_be_on_a_button_that_exists() {
        let click = |response| {
            answer(|got| Form::simple("").button("a").button("b").on_button(move |_, button| *got.lock() = Some(button)), response)
        };
        assert_eq!(click("1\n").await, Some(1));
        for response in ["", "null", "2", "-1", "true"] {
            assert_eq!(click(response).await, None, "{response}");
        }
        let choose = |response| {
            answer(|got| Form::modal("", "", "", "").on_choice(move |_, choice| *got.lock() = Some(choice)), response)
        };
        assert_eq!(choose("true\n").await, Some(true));
        assert_eq!(choose("false").await, Some(false));
        assert_eq!(choose("1").await, None);
        assert_eq!(choose("").await, None);
    }

    #[tokio::test]
    async fn fields_only_accept_their_own_kind_of_value() {
        let fill = |response| {
            answer(
                |got| {
                    let form = Form::custom("").label("").toggle("", false).input("", "", "");
                    form.dropdown("", &["a", "b"], 0).slider("", 0.0, 1.0, 0.5, 0.0).on_values(move |_, values| {
                        let read = |mut values: FormValues| {
                            (values.next_toggle(), values.next_text(), values.next_index(), values.next_number())
                        };
                        *got.lock() = Some(values.map(read));
                    })
                },
                response,
            )
        };
        assert_eq!(fill(r#"[null,true,"x",1,0.5]"#).await, Some((true, "x".to_string(), 1, 0.5)));
        for response in [
            "",
            "null",
            r#"[null,true,"x",1]"#,
            r#"[null,true,"x",1,0.5,1]"#,
            r#"["",true,"x",1,0.5]"#,
            r#"[null,1,"x",1,0.5]"#,
            r#"[null,true,2,1,0.5]"#,
            r#"[null,true,"x","1",0.5]"#,
            r#"[null,true,"x",1,null]"#,
        ] {
            assert_eq!(fill(response).await, None, "{response}");
        }
    }
}
