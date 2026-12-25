//! Reading NBT the way Java's `NbtMap` does
//!
//! Numbers are converted to the type that is asked for, and what is missing or has another type
//! gives the default.
//!
//! No Java counterpart: Geyser gets `NbtMap` from the library org.cloudburstmc.nbt.

use std::collections::HashMap;

use nbtx::Value;

pub type Compound = HashMap<String, Value>;

/// The getters of `NbtMap`
pub trait NbtMapExt {
    fn number(&self, key: &str) -> Option<f64>;
    fn long_or_none(&self, key: &str) -> Option<i64>;
    fn string_or_none(&self, key: &str) -> Option<&str>;
    fn compound(&self, key: &str) -> Option<&Compound>;
    fn list(&self, key: &str) -> &[Value];

    fn long(&self, key: &str) -> i64 {
        self.long_or_none(key).unwrap_or_default()
    }

    fn int(&self, key: &str) -> i32 {
        self.long(key) as i32
    }

    fn byte(&self, key: &str) -> i8 {
        self.long(key) as i8
    }

    fn string(&self, key: &str) -> &str {
        self.string_or_none(key).unwrap_or_default()
    }

    /// Ported from: `NbtMap.getBoolean(String, boolean)`
    fn bool_or(&self, key: &str, default: bool) -> bool;

    fn compounds<'a>(&'a self, key: &str) -> impl Iterator<Item = &'a Compound>
    where
        Self: 'a,
    {
        self.list(key).iter().filter_map(as_compound)
    }
}

impl NbtMapExt for Compound {
    fn number(&self, key: &str) -> Option<f64> {
        match self.get(key)? {
            Value::Float(value) => Some(f64::from(*value)),
            Value::Double(value) => Some(*value),
            _ => self.long_or_none(key).map(|value| value as f64),
        }
    }

    fn long_or_none(&self, key: &str) -> Option<i64> {
        match self.get(key)? {
            Value::Byte(value) => Some(i64::from(*value)),
            Value::Short(value) => Some(i64::from(*value)),
            Value::Int(value) => Some(i64::from(*value)),
            Value::Long(value) => Some(*value),
            Value::Float(value) => Some(*value as i64),
            Value::Double(value) => Some(*value as i64),
            _ => None,
        }
    }

    fn string_or_none(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::String(value) => Some(value),
            _ => None,
        }
    }

    fn bool_or(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some(Value::Byte(value)) => *value != 0,
            _ => default,
        }
    }

    fn compound(&self, key: &str) -> Option<&Compound> {
        as_compound(self.get(key)?)
    }

    fn list(&self, key: &str) -> &[Value] {
        match self.get(key) {
            Some(Value::List(values)) => values,
            _ => &[],
        }
    }
}

pub fn as_compound(value: &Value) -> Option<&Compound> {
    match value {
        Value::Compound(compound) => Some(compound),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_converted_or_the_default() {
        let map = Compound::from([
            ("byte".into(), Value::Byte(-1)),
            ("double".into(), Value::Double(4.5)),
            ("text".into(), Value::String("a".into())),
            ("list".into(), Value::List(vec![Value::Compound(Compound::new()), Value::Byte(1)])),
        ]);
        assert_eq!(map.int("byte"), -1);
        assert_eq!(map.int("double"), 4);
        assert_eq!(map.number("double"), Some(4.5));
        assert_eq!(map.int("text"), 0);
        assert!(map.bool_or("byte", false));
        assert!(map.bool_or("text", true));
        assert_eq!(map.string("text"), "a");
        assert_eq!(map.string("missing"), "");
        assert_eq!(map.compounds("list").count(), 1);
        assert!(map.compound("text").is_none());
        assert!(map.list("missing").is_empty());
    }
}
