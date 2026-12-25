//! Java map item data translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaMapItemDataTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaMapItemDataTranslator.java

use bedrock_protocol_rs::packet::{self as bedrock, MapDecoration, MapTrackedObject};
use geyserite_protocol_java::packets::{ClientboundMapItemDataPacket, MapIcon};

use crate::level::{map_color_to_abgr, BedrockMapIcon};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Draws the pixels and icons of a map
pub struct JavaMapItemDataTranslator;

impl PacketTranslator<ClientboundMapItemDataPacket> for JavaMapItemDataTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMapItemDataPacket) {
        let map_id = i64::from(packet.map_id);
        let mut map = bedrock::ClientboundMapItemDataPacket {
            unique_map_id: map_id,
            dimension_id: session.dimension_type().map_or(0, |it| it.bedrock_id as u8),
            locked: packet.locked,
            scale: Some(packet.scale as u8),
            // Required as of 1.19.50
            tracked_entity_ids: Some(vec![map_id]),
            ..Default::default()
        };

        if let Some(data) = packet.data {
            map.x_offset = Some(data.x.into());
            map.y_offset = Some(data.y.into());
            map.width = Some(data.columns.into());
            map.height = Some(data.rows.into());
            map.colors = Some(data.data.into_iter().map(map_color_to_abgr).collect());
        }

        // Bedrock needs an entity id to display an icon
        if !packet.icons.is_empty() {
            let decorations: Vec<_> = packet.icons.iter().filter_map(map_decoration).collect();
            let objects = (0..decorations.len()).map(|id| MapTrackedObject::Entity { entity_id: id as i64 });
            map.tracked_objects = Some(objects.collect());
            map.decorations = Some(decorations);
        }

        // Client will ignore if sent too early
        session.queue_post_start_game_packet(&map);
    }
}

fn map_decoration(icon: &MapIcon) -> Option<MapDecoration> {
    let Some(bedrock) = BedrockMapIcon::of(icon.icon_type) else {
        tracing::debug!("Missed map icon: {:?} because no mapping for it exists", icon.icon_type);
        return None;
    };
    Some(MapDecoration {
        image: bedrock.id,
        rotation: icon.rotation as u8,
        x_offset: icon.x,
        y_offset: icon.z,
        label: String::new(),
        color: bedrock.argb(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::packets::{MapData, MapIconType};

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
            icons: vec![icon(MapIconType::Frame), icon(MapIconType::BannerRed), icon(MapIconType::TargetX)],
            data: Some(MapData { columns: 2, rows: 1, x: 200, y: 4, data: vec![0, 34] }),
        };
        JavaMapItemDataTranslator.translate(&session, packet);

        let map = session.take_sent::<bedrock::ClientboundMapItemDataPacket>().remove(0);
        assert_eq!((map.unique_map_id, map.scale, map.locked), (9, Some(2), true));
        assert_eq!(map.tracked_entity_ids, Some(vec![9]));
        assert_eq!([map.x_offset, map.y_offset, map.width, map.height], [Some(200), Some(4), Some(2), Some(1)]);
        assert_eq!(map.colors, Some(vec![0x00FF_FFFF, 0xFFFF_FFFF]));
        let decorations = map.decorations.unwrap();
        let icons: Vec<_> = decorations.iter().map(|icon| (icon.image, icon.color)).collect();
        assert_eq!(icons, [(7, 0xFFFF_FFFF), (13, 0xFFB0_2E26), (4, 0xFF00_0000)]);
        let icon = &decorations[0];
        assert_eq!((icon.x_offset, icon.y_offset, icon.rotation, icon.label.as_str()), (-5, 7, 3, ""));
        assert_eq!(map.tracked_objects.unwrap().len(), 3);
    }
}
