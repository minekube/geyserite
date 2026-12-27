//! Windows with buttons or fields that a player can fill in
//!
//! No Java counterpart: Java Geyser and its extensions use the library Cumulus for these.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::GeyserConnection;

type Translate = fn(&str, &str) -> String;
type Handler<C> = Box<dyn FnOnce(&C, &Value, &str) + Send + Sync>;

/// Handlers get the connection first, and `None` if the player closed the form or the answer was
/// invalid.
///
/// ```
/// use geyserite_api::{Form, GeyserConnection};
///
/// fn ask(connection: &dyn GeyserConnection) {
///     let form = Form::modal("Spawn", "Do you want to go to the spawn?", "Yes", "No");
///     connection.send_form(form.on_choice(|connection, choice| {
///         if choice == Some(true) {
///             connection.send_command("spawn");
///         }
///     }));
/// }
/// ```
pub struct FormFor<C> {
    json: Value,
    translator: Option<(Translate, String)>,
    handler: Option<Handler<C>>,
}

/// A form of an extension
pub type Form = FormFor<Arc<dyn GeyserConnection>>;

impl<C: 'static> FormFor<C> {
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

    /// A button with an image from the internet
    pub fn image_url_button(self, text: &str, url: &str) -> Self {
        let button = json!({ "text": self.text(text), "image": { "type": "url", "data": url } });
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

    pub fn icon_url(mut self, url: &str) -> Self {
        self.json["icon"] = json!({ "type": "url", "data": url });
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

    /// A slider that only stops at the given texts, `default` is the number of one of them
    pub fn step_slider<T: AsRef<str>>(self, text: &str, steps: &[T], default: usize) -> Self {
        let translated: Vec<_> = steps.iter().map(|step| self.text(step.as_ref())).collect();
        let default = if default < steps.len() { default } else { 0 };
        let slider = json!({ "type": "step_slider", "text": self.text(text), "steps": translated, "default": default });
        self.add("content", slider)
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
    pub fn on_raw_response(self, handle: impl FnOnce(&C, &str) + Send + Sync + 'static) -> Self {
        self.handler(move |context, _, response| handle(context, response))
    }

    /// Gets the number of the button of a simple form
    pub fn on_button(self, handle: impl FnOnce(&C, Option<usize>) + Send + Sync + 'static) -> Self {
        self.handler(move |context, form, response| {
            let count = form["buttons"].as_array().map_or(0, Vec::len);
            handle(context, response.trim().parse().ok().filter(|button| *button < count));
        })
    }

    /// Gets whether the first button of a modal form was clicked
    pub fn on_choice(self, handle: impl FnOnce(&C, Option<bool>) + Send + Sync + 'static) -> Self {
        self.handler(move |context, _, response| handle(context, response.trim().parse().ok()))
    }

    /// Gets the values of the fields of a custom form
    pub fn on_values(self, handle: impl FnOnce(&C, Option<FormValues>) + Send + Sync + 'static) -> Self {
        self.handler(move |context, form, response| handle(context, FormValues::read(form, response)))
    }

    fn handler(mut self, handle: impl FnOnce(&C, &Value, &str) + Send + Sync + 'static) -> Self {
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

    /// The same form for a sender that knows the player by something else.
    pub fn for_context<D: 'static>(self, context: impl FnOnce(&D) -> C + Send + Sync + 'static) -> FormFor<D> {
        let handler = self.handler.map(|handler| -> Handler<D> {
            Box::new(move |sender, form, response| handler(&context(sender), form, response))
        });
        FormFor { json: self.json, translator: self.translator, handler }
    }

    /// Passes on what the player did, an empty response if they closed the form
    pub fn respond(self, context: &C, response: &str) {
        if let Some(handler) = self.handler {
            handler(context, &self.json, response);
        }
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

    /// The number of the chosen option of a dropdown or step slider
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
    use parking_lot::Mutex;

    use super::*;

    /// What the handler got for a response
    fn answer<T: Send + Sync + 'static>(build: impl FnOnce(Arc<Mutex<Option<T>>>) -> FormFor<()>, response: &str) -> T {
        let got = Arc::new(Mutex::new(None));
        build(got.clone()).respond(&(), response);
        let value = got.lock().take();
        value.expect("the handler wasn't called")
    }

    #[test]
    fn a_form_is_written_like_cumulus_does() {
        let simple =
            FormFor::<()>::simple("Title").content("Text").button("One").image_button("Two", "textures/items/apple");
        let expected = json!({
            "type": "form", "title": "Title", "content": "Text",
            "buttons": [
                { "text": "One" },
                { "text": "Two", "image": { "type": "path", "data": "textures/items/apple" } },
            ],
        });
        assert_eq!(simple.json, expected);

        let custom = FormFor::<()>::custom("Title")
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
        let form =
            FormFor::<()>::simple("Title").button("before").translated(translate, "en_US").button("after").button("");
        assert_eq!(form.json["title"], "Title in en_US");
        assert_eq!(form.json["buttons"], json!([{ "text": "before" }, { "text": "after in en_US" }, { "text": "" }]));
    }

    #[test]
    fn a_form_of_another_plugin_has_to_be_complete() {
        let form = FormFor::<()>::from_json(1, r#"{"title":"a","content":"b","button1":"c","button2":"d"}"#).unwrap();
        assert_eq!(form.json["type"], "modal");
        assert!(FormFor::<()>::from_json(0, r#"{"title":"a","content":"b","buttons":[]}"#).unwrap().is_simple());
        assert!(FormFor::<()>::from_json(2, r#"{"title":"a","content":[]}"#).is_some());
        assert!(FormFor::<()>::from_json(1, r#"{"title":"a","content":"b"}"#).is_none());
        assert!(FormFor::<()>::from_json(2, r#"{"title":"a","content":"b"}"#).is_none());
        assert!(FormFor::<()>::from_json(3, r#"{"title":"a"}"#).is_none());
        assert!(FormFor::<()>::from_json(0, "no json").is_none());
    }

    #[test]
    fn a_click_has_to_be_on_a_button_that_exists() {
        let click = |response| {
            answer(
                |got| {
                    FormFor::simple("").button("a").button("b").on_button(move |(), button| *got.lock() = Some(button))
                },
                response,
            )
        };
        assert_eq!(click("1\n"), Some(1));
        for response in ["", "null", "2", "-1", "true"] {
            assert_eq!(click(response), None, "{response}");
        }
        let choose = |response| {
            answer(
                |got| FormFor::modal("", "", "", "").on_choice(move |(), choice| *got.lock() = Some(choice)),
                response,
            )
        };
        assert_eq!(choose("true\n"), Some(true));
        assert_eq!(choose("false"), Some(false));
        assert_eq!(choose("1"), None);
        assert_eq!(choose(""), None);
    }

    #[test]
    fn fields_only_accept_their_own_kind_of_value() {
        let fill = |response| {
            answer(
                |got| {
                    let form = FormFor::custom("").label("").toggle("", false).input("", "", "");
                    form.dropdown("", &["a", "b"], 0).slider("", 0.0, 1.0, 0.5, 0.0).on_values(move |(), values| {
                        let read = |mut values: FormValues| {
                            (values.next_toggle(), values.next_text(), values.next_index(), values.next_number())
                        };
                        *got.lock() = Some(values.map(read));
                    })
                },
                response,
            )
        };
        assert_eq!(fill(r#"[null,true,"x",1,0.5]"#), Some((true, "x".to_string(), 1, 0.5)));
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
            assert_eq!(fill(response), None, "{response}");
        }
    }

    #[test]
    fn a_step_slider_answers_with_the_number_of_a_step() {
        let form = FormFor::<Arc<Mutex<Option<usize>>>>::custom("")
            .icon_url("https://example.com/icon.png")
            .step_slider("Size", &["small", "big"], 1);
        assert_eq!(form.json["icon"], json!({ "type": "url", "data": "https://example.com/icon.png" }));
        let slider = json!({ "type": "step_slider", "text": "Size", "steps": ["small", "big"], "default": 1 });
        assert_eq!(form.json["content"], json!([slider]));

        let got = Arc::new(Mutex::new(None));
        form.on_values(|got, values| *got.lock() = values.map(|mut it| it.next_index())).respond(&got, "[1]");
        assert_eq!(*got.lock(), Some(1));
    }

    #[test]
    fn the_context_of_a_form_can_be_made_of_another_one() {
        let got = Arc::new(Mutex::new(None));
        let form = FormFor::<usize>::simple("a").image_url_button("b", "https://example.com/b.png").on_button({
            let got = got.clone();
            move |context, button| *got.lock() = Some((*context, button))
        });
        let form = form.for_context(|name: &String| name.len());
        assert_eq!(form.json["buttons"][0]["image"], json!({ "type": "url", "data": "https://example.com/b.png" }));
        form.respond(&"four".to_string(), "0");
        assert_eq!(*got.lock(), Some((4, Some(0))));
    }
}
