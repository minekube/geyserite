//! Llama variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity/LlamaVariant.java

/// Llama variant types (ordered and named by Java ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum LlamaVariant {
    /// Creamy llama
    Creamy = 0,
    /// White llama
    White = 1,
    /// Brown llama
    Brown = 2,
    /// Gray llama
    Gray = 3,
}

impl LlamaVariant {
    /// Convert from Java variant ID
    pub fn from_java_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Creamy),
            1 => Some(Self::White),
            2 => Some(Self::Brown),
            3 => Some(Self::Gray),
            _ => None,
        }
    }

    /// Get the Java variant ID
    pub fn to_java_id(self) -> i32 {
        self as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_java_id() {
        assert_eq!(LlamaVariant::from_java_id(0), Some(LlamaVariant::Creamy));
        assert_eq!(LlamaVariant::from_java_id(1), Some(LlamaVariant::White));
        assert_eq!(LlamaVariant::from_java_id(2), Some(LlamaVariant::Brown));
        assert_eq!(LlamaVariant::from_java_id(3), Some(LlamaVariant::Gray));
        assert_eq!(LlamaVariant::from_java_id(4), None);
    }

    #[test]
    fn test_to_java_id() {
        assert_eq!(LlamaVariant::Creamy.to_java_id(), 0);
        assert_eq!(LlamaVariant::White.to_java_id(), 1);
        assert_eq!(LlamaVariant::Brown.to_java_id(), 2);
        assert_eq!(LlamaVariant::Gray.to_java_id(), 3);
    }
}
