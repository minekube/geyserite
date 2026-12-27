//! Paths the camera can follow
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CameraSplinePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CameraSplinePacket.java

use super::CameraSplineInstruction;
use crate::wire::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct CameraSplineDefinition {
    pub name: String,
    #[wire(super::camera_instruction::NamedSpline)]
    pub instruction: CameraSplineInstruction,
}

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 338, internal = true)]
pub struct CameraSplinePacket {
    pub splines: Vec<CameraSplineDefinition>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::{CameraEase, CameraSplineType, SplineRotationOption, VersionedPacket};
    use bytes::BytesMut;

    #[test]
    fn every_version_has_the_bytes_of_cloudburst() {
        let ease = [&[6][..], b"spring"].concat();
        for (version, before_ease, end) in [(924, &[][..], &[][..]), (944, &[], &[1, b'i', 1]), (2225, &[1], &[])] {
            let source = version == 944;
            let packet = CameraSplinePacket {
                splines: vec![CameraSplineDefinition {
                    name: "n".into(),
                    instruction: CameraSplineInstruction {
                        spline_type: CameraSplineType::Linear,
                        rotation_options: vec![SplineRotationOption {
                            ease: Some(CameraEase::Spring),
                            ..Default::default()
                        }],
                        spline_identifier: if source { "i".into() } else { String::new() },
                        load_from_json: source,
                        ..Default::default()
                    },
                }],
            };
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let start = [&[1, 1, b'n', 0, 0, 0, 0, 6][..], b"linear", &[0, 0, 1], &[0; 16]].concat();
            assert_eq!(&buf[..], [&start[..], before_ease, &ease, end].concat(), "{version}");
            assert_eq!(CameraSplinePacket::deserialize(&mut buf.freeze(), version).unwrap(), packet);
        }
    }
}
