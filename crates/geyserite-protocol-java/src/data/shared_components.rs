//! Items that are equal share their components
//!
//! Many players see the same menus, and the same equipment on many entities.
//!
//! No Java counterpart: Java keeps the components of every stack that it reads.

use std::sync::LazyLock;

use super::component::{DataComponents, Entry};
use crate::interner::{Interned, Interner};

static COMPONENTS: LazyLock<Interner<Vec<Entry>>> = LazyLock::new(Interner::default);

impl DataComponents {
    /// Takes the components of another item instead of these if they are equal. `bytes` is what they
    /// were read from.
    pub(super) fn shared(self, bytes: &[u8]) -> Self {
        let Some(mut own) = self.entries else { return self };
        // Nobody else has them yet, so this copies nothing
        let own = std::mem::take(Interned::make_mut(&mut own));
        Self { entries: Some(COMPONENTS.share(bytes, own, Vec::eq)) }
    }
}

#[cfg(test)]
mod tests {
    use bytes::{Bytes, BytesMut};

    use super::*;
    use crate::data::{
        read_data_component_patch, write_data_component_patch, DataComponentType, DataComponentValue,
    };

    fn read(damage: i32) -> DataComponents {
        let mut patch = DataComponents::new();
        patch.set_damage(damage);
        patch.put(DataComponentType::Lore, DataComponentValue::StringList(vec![r#""a line""#.to_string()]));
        patch.mark_removed(DataComponentType::Unbreakable);
        let mut buf = BytesMut::new();
        write_data_component_patch(&mut buf, &patch, false);
        buf.extend([1, 2, 3]);
        let mut buf = buf.freeze();
        let components = read_data_component_patch(&mut buf).unwrap();
        assert_eq!(buf, Bytes::from_static(&[1, 2, 3]));
        assert_eq!(components, patch);
        components
    }

    fn is_same(one: &DataComponents, other: &DataComponents) -> bool {
        Interned::ptr_eq(one.entries.as_ref().unwrap(), other.entries.as_ref().unwrap())
    }

    #[test]
    fn equal_items_share_their_components_until_one_changes() {
        let (one, mut other) = (read(-5), read(-5));
        assert!(is_same(&one, &other));
        assert!(!is_same(&one, &read(-6)));

        other.set_damage(-7);
        assert_eq!(one.get_int(DataComponentType::Damage), Some(-5));
        assert!(is_same(&one, &read(-5)));
        assert_eq!(read(-7), other);
    }
}
