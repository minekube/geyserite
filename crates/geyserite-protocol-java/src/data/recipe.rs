//! Recipe displays, which tell the recipe book what to show for a recipe
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/recipe/display/RecipeDisplayType.java
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/recipe/display/slot/RecipeSlotType.java

use bytes::{BufMut, Bytes, BytesMut};

use super::component::TrimPatternHolder;
use super::component_codec::{
    read_item_stack_template, read_trim_pattern_holder, write_item_stack_template,
    write_trim_pattern_holder,
};
use super::{HolderSet, ItemStackTemplate};
use crate::error::{JavaProtocolError, Result};
use crate::{memory, nesting};
use crate::packet::{
    read_list, read_varint, write_list, write_varint,
};

/// What the recipe book shows for a recipe
#[derive(Debug, Clone, PartialEq)]
pub enum RecipeDisplayData {
    Shapeless {
        ingredients: Vec<SlotDisplayData>,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    Shaped {
        width: i32,
        height: i32,
        ingredients: Vec<SlotDisplayData>,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    Furnace {
        ingredient: SlotDisplayData,
        fuel: SlotDisplayData,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
        duration: i32,
        experience: f32,
    },
    Stonecutter {
        input: SlotDisplayData,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
    Smithing {
        template: SlotDisplayData,
        base: SlotDisplayData,
        addition: SlotDisplayData,
        result: SlotDisplayData,
        crafting_station: SlotDisplayData,
    },
}

impl RecipeDisplayData {
    /// The display as a server sends it, the same for the same display
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = BytesMut::new();
        self.write(&mut buf);
        buf.to_vec()
    }

    /// Reads what [`to_bytes`](Self::to_bytes) gives
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::read(&mut Bytes::copy_from_slice(bytes))
    }

    /// Ported from: `MinecraftTypes.readRecipeDisplay`
    pub(crate) fn read(buf: &mut Bytes) -> Result<Self> {
        let slot = SlotDisplayData::read;
        Ok(match read_varint(buf)? {
            0 => Self::Shapeless {
                ingredients: read_list(buf, slot)?,
                result: slot(buf)?,
                crafting_station: slot(buf)?,
            },
            1 => Self::Shaped {
                width: read_varint(buf)?,
                height: read_varint(buf)?,
                ingredients: read_list(buf, slot)?,
                result: slot(buf)?,
                crafting_station: slot(buf)?,
            },
            2 => Self::Furnace {
                ingredient: slot(buf)?,
                fuel: slot(buf)?,
                result: slot(buf)?,
                crafting_station: slot(buf)?,
                duration: read_varint(buf)?,
                experience: bytes::Buf::try_get_f32(buf)?,
            },
            3 => Self::Stonecutter {
                input: slot(buf)?,
                result: slot(buf)?,
                crafting_station: slot(buf)?,
            },
            4 => Self::Smithing {
                template: slot(buf)?,
                base: slot(buf)?,
                addition: slot(buf)?,
                result: slot(buf)?,
                crafting_station: slot(buf)?,
            },
            id => {
                return Err(JavaProtocolError::Decoding(format!(
                    "Unknown recipe display {id}"
                )))
            }
        })
    }

    /// Ported from: `MinecraftTypes.writeRecipeDisplay`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        let write_all = |buf: &mut BytesMut, slots: &[&SlotDisplayData]| {
            for slot in slots {
                slot.write(buf);
            }
        };
        match self {
            Self::Shapeless {
                ingredients,
                result,
                crafting_station,
            } => {
                write_varint(buf, 0);
                write_list(buf, ingredients, |buf, slot| slot.write(buf));
                write_all(buf, &[result, crafting_station]);
            }
            Self::Shaped {
                width,
                height,
                ingredients,
                result,
                crafting_station,
            } => {
                write_varint(buf, 1);
                write_varint(buf, *width);
                write_varint(buf, *height);
                write_list(buf, ingredients, |buf, slot| slot.write(buf));
                write_all(buf, &[result, crafting_station]);
            }
            Self::Furnace {
                ingredient,
                fuel,
                result,
                crafting_station,
                duration,
                experience,
            } => {
                write_varint(buf, 2);
                write_all(buf, &[ingredient, fuel, result, crafting_station]);
                write_varint(buf, *duration);
                buf.put_f32(*experience);
            }
            Self::Stonecutter {
                input,
                result,
                crafting_station,
            } => {
                write_varint(buf, 3);
                write_all(buf, &[input, result, crafting_station]);
            }
            Self::Smithing {
                template,
                base,
                addition,
                result,
                crafting_station,
            } => {
                write_varint(buf, 4);
                write_all(buf, &[template, base, addition, result, crafting_station]);
            }
        }
    }
}

/// What the recipe book shows in one slot
#[derive(Debug, Clone, PartialEq)]
pub enum SlotDisplayData {
    Empty,
    AnyFuel,
    /// The display's item with any potion
    WithAnyPotion(Box<SlotDisplayData>),
    /// Those items of the display that have the component
    OnlyWithComponent {
        source: Box<SlotDisplayData>,
        component_id: i32,
    },
    Item(i32),
    ItemStack(ItemStackTemplate),
    Tag(HolderSet),
    Dyed {
        dye: Box<SlotDisplayData>,
        target: Box<SlotDisplayData>,
    },
    SmithingTrim {
        base: Box<SlotDisplayData>,
        material: Box<SlotDisplayData>,
        pattern: TrimPatternHolder,
    },
    WithRemainder {
        input: Box<SlotDisplayData>,
        remainder: Box<SlotDisplayData>,
    },
    Composite(Vec<SlotDisplayData>),
}

impl SlotDisplayData {
    /// How many bytes it has in a packet
    pub fn written_len(&self) -> usize {
        let mut buf = BytesMut::new();
        self.write(&mut buf);
        buf.len()
    }

    /// Ported from: `MinecraftTypes.readSlotDisplay`
    pub(crate) fn read(buf: &mut Bytes) -> Result<Self> {
        let _level = nesting::enter()?;
        let slot = |buf: &mut Bytes| {
            memory::spend(size_of::<Self>())?;
            Self::read(buf).map(Box::new)
        };
        Ok(match read_varint(buf)? {
            0 => Self::Empty,
            1 => Self::AnyFuel,
            2 => Self::WithAnyPotion(slot(buf)?),
            3 => Self::OnlyWithComponent {
                source: slot(buf)?,
                component_id: crate::packet::read_enum(buf, "component", |id| {
                    super::DataComponentType::from_id(id).map(|_| id)
                })?,
            },
            4 => Self::Item(read_varint(buf)?),
            5 => Self::ItemStack(read_item_stack_template(buf)?),
            6 => Self::Tag(HolderSet::read(buf)?),
            7 => Self::Dyed {
                dye: slot(buf)?,
                target: slot(buf)?,
            },
            8 => Self::SmithingTrim {
                base: slot(buf)?,
                material: slot(buf)?,
                pattern: read_trim_pattern_holder(buf)?,
            },
            9 => Self::WithRemainder {
                input: slot(buf)?,
                remainder: slot(buf)?,
            },
            10 => Self::Composite(read_list(buf, Self::read)?),
            id => {
                return Err(JavaProtocolError::Decoding(format!(
                    "Unknown slot display {id}"
                )))
            }
        })
    }

    /// Ported from: `MinecraftTypes.writeSlotDisplay`
    pub(crate) fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::Empty => write_varint(buf, 0),
            Self::AnyFuel => write_varint(buf, 1),
            Self::WithAnyPotion(display) => {
                write_varint(buf, 2);
                display.write(buf);
            }
            Self::OnlyWithComponent {
                source,
                component_id,
            } => {
                write_varint(buf, 3);
                source.write(buf);
                write_varint(buf, *component_id);
            }
            Self::Item(id) => {
                write_varint(buf, 4);
                write_varint(buf, *id);
            }
            Self::ItemStack(stack) => {
                write_varint(buf, 5);
                write_item_stack_template(buf, stack);
            }
            Self::Tag(tag) => {
                write_varint(buf, 6);
                tag.write(buf);
            }
            Self::Dyed { dye, target } => {
                write_varint(buf, 7);
                dye.write(buf);
                target.write(buf);
            }
            Self::SmithingTrim {
                base,
                material,
                pattern,
            } => {
                write_varint(buf, 8);
                base.write(buf);
                material.write(buf);
                write_trim_pattern_holder(buf, pattern);
            }
            Self::WithRemainder { input, remainder } => {
                write_varint(buf, 9);
                input.write(buf);
                remainder.write(buf);
            }
            Self::Composite(contents) => {
                write_varint(buf, 10);
                write_list(buf, contents, |buf, display| display.write(buf));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Result<RecipeDisplayData> {
        let mut buf = Bytes::copy_from_slice(bytes);
        let display = RecipeDisplayData::read(&mut buf)?;
        assert!(buf.is_empty(), "{} bytes are left", buf.len());
        let mut written = BytesMut::new();
        display.write(&mut written);
        assert_eq!(written.as_ref(), bytes);
        Ok(display)
    }

    #[test]
    fn displays_have_the_format_of_java() {
        use SlotDisplayData as Slot;

        // Shapeless with [item 5, tag "a:b"], result item 6 x2, station empty
        let display = read(&[0, 2, 4, 5, 6, 0, 3, b'a', b':', b'b', 5, 6, 2, 0, 0, 0]).unwrap();
        let RecipeDisplayData::Shapeless {
            ingredients,
            result,
            crafting_station,
        } = display
        else {
            panic!("{display:?}");
        };
        assert_eq!(ingredients, [Slot::Item(5), Slot::Tag(HolderSet::Tag("a:b".to_string()))]);
        assert!(matches!(result, Slot::ItemStack(stack) if (stack.item_id, stack.count) == (6, 2)));
        assert_eq!(crafting_station, Slot::Empty);

        assert_eq!(
            read(&[1, 1, 2, 1, 1, 0, 0]).unwrap(),
            RecipeDisplayData::Shaped {
                width: 1,
                height: 2,
                ingredients: vec![Slot::AnyFuel],
                result: Slot::Empty,
                crafting_station: Slot::Empty,
            }
        );
        // The furnace has its duration and experience at the end
        let mut furnace = vec![2, 4, 1, 1, 4, 2, 0, 0xC8, 1];
        furnace.extend(0.5_f32.to_be_bytes());
        assert_eq!(
            read(&furnace).unwrap(),
            RecipeDisplayData::Furnace {
                ingredient: Slot::Item(1),
                fuel: Slot::AnyFuel,
                result: Slot::Item(2),
                crafting_station: Slot::Empty,
                duration: 200,
                experience: 0.5,
            }
        );
        assert_eq!(
            read(&[3, 2, 4, 1, 10, 1, 4, 9, 9, 4, 1, 0]).unwrap(),
            RecipeDisplayData::Stonecutter {
                input: Slot::WithAnyPotion(Box::new(Slot::Item(1))),
                result: Slot::Composite(vec![Slot::Item(9)]),
                crafting_station: Slot::WithRemainder {
                    input: Box::new(Slot::Item(1)),
                    remainder: Box::new(Slot::Empty),
                },
            }
        );
        // A trim with the pattern 3 from the registry, a dyed item, one with the component 2
        let display = read(&[4, 8, 0, 0, 4, 7, 4, 1, 4, 2, 3, 0, 2, 0, 0]).unwrap();
        let RecipeDisplayData::Smithing {
            template,
            base,
            addition,
            ..
        } = display
        else {
            panic!("{display:?}");
        };
        assert!(matches!(
            template,
            Slot::SmithingTrim {
                pattern: TrimPatternHolder::RegistryId(3),
                ..
            }
        ));
        assert_eq!(
            base,
            Slot::Dyed {
                dye: Box::new(Slot::Item(1)),
                target: Box::new(Slot::Item(2))
            }
        );
        assert_eq!(
            addition,
            Slot::OnlyWithComponent {
                source: Box::new(Slot::Empty),
                component_id: 2
            }
        );

        // A pattern in place: "m:a", the text "b", decal
        read(&[4, 8, 0, 0, 0, 3, b'm', b':', b'a', 8, 0, 1, b'b', 1, 0, 0, 0, 0]).unwrap();
    }

    #[test]
    fn malformed_displays_are_refused() {
        assert!(read(&[5]).is_err());
        assert!(read(&[3, 11, 0, 0]).is_err());
        assert!(read(&[3, 3, 0, 0xFF, 1, 0, 0]).is_err());
        assert!(read(&[3, 0, 0]).is_err());
        // Displays that contain each other endlessly
        assert!(read(&[[3].as_slice(), &[2; 100_000]].concat()).is_err());
    }
}
