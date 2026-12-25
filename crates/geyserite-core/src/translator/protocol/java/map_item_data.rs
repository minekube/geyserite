//! Java map item data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaMapItemDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaMapItemDataTranslator.java

use bedrock_protocol_rs::packet::{self as bedrock, MapDecoration, MapOrigin, MapTrackedObject};
use geyserite_protocol_java::packets::ClientboundMapItemDataPacket;

use crate::level::{bedrock_map_icon, map_color_to_abgr};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Draws the pixels and icons of a map
pub struct JavaMapItemDataTranslator;

impl PacketTranslator<ClientboundMapItemDataPacket> for JavaMapItemDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMapItemDataPacket) {
        let map_id = i64::from(packet.map_id);
        let mut map = bedrock::ClientboundMapItemDataPacket::new(map_id);
        map.dimension_id = session.dimension_type().map_or(0, |it| it.bedrock_id as u8);
        map.locked = packet.locked;
        map.origin = MapOrigin::default(); // Required since 1.19.20
        map.scale = packet.scale as u8;
        // Required as of 1.19.50
        map.tracked_entity_ids = vec![map_id];

        if let Some(data) = packet.data {
            map.x_offset = data.x.into();
            map.y_offset = data.y.into();
            map.width = data.columns.into();
            map.height = data.rows.into();
            map.colors = data.data.into_iter().map(map_color_to_abgr).collect();
        }

        // Bedrock needs an entity id to display an icon
        for (id, icon) in packet.icons.into_iter().enumerate() {
            let (image, color) = bedrock_map_icon(icon.icon_type);
            map.tracked_objects.push(MapTrackedObject::Entity { entity_id: id as i64 });
            map.decorations.push(MapDecoration {
                image,
                rotation: icon.rotation as u8,
                x_offset: icon.x,
                y_offset: icon.z,
                label: String::new(),
                color,
            });
        }

        // Client will ignore if sent too early
        session.queue_post_start_game_packet(&map);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::packets::{MapData, MapIcon, MapIconType};

    #[tokio::test]
    async fn pixels_and_icons_are_drawn() {
        let session = GeyserSession::for_test().await;
        session.set_sent_spawn_packet(true);
        let icon = |icon_type| MapIcon {
            x: -5,
            z: 7,
            icon_type,
            rotation: 3,
            display_name: Some(r#""Home""#.to_string()),
        };
        let packet = ClientboundMapItemDataPacket {
            map_id: 9,
            scale: 2,
            locked: true,
            icons: vec![icon(MapIconType::GreenArrow), icon(MapIconType::RedBanner), icon(MapIconType::WhiteCross)],
            data: Some(MapData { columns: 2, rows: 1, x: 200, y: 4, data: vec![0, 34] }),
        };
        JavaMapItemDataTranslator.translate(&session, packet);

        let map = session.take_sent::<bedrock::ClientboundMapItemDataPacket>().remove(0);
        assert_eq!((map.unique_map_id, map.scale, map.locked), (9, 2, true));
        assert_eq!(map.tracked_entity_ids, [9]);
        assert_eq!([map.x_offset, map.y_offset, map.width, map.height], [200, 4, 2, 1]);
        assert_eq!(map.colors, [0x00FF_FFFF, 0xFFFF_FFFF]);
        let icons: Vec<_> = map.decorations.iter().map(|icon| (icon.image, icon.color)).collect();
        assert_eq!(icons, [(7, 0xFFFF_FFFF), (13, 0xFFB0_2E26), (4, 0xFF00_0000)]);
        let icon = &map.decorations[0];
        assert_eq!((icon.x_offset, icon.y_offset, icon.rotation, icon.label.as_str()), (-5, 7, 3, ""));
        assert_eq!(map.tracked_objects.len(), 3);
    }
}
