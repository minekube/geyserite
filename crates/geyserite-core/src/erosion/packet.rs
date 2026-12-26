//! The packets between us and the Erosion plugin on the Java server
//!
//! No Java counterpart: Geyser gets `Packets` and `ProtocolUtils` from the library org.geysermc.erosion.
//!
//! Link: https://github.com/GeyserMC/Erosion (library, commit cef626d)

use anyhow::{bail, ensure, Result};
use bedrock_protocol_rs::types::{VarIntRead, VarIntWrite};
use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::level::physics::BlockPositionIterator;

/// The channel for plugin messages
pub const PLUGIN_MESSAGE: &str = "erosion:msg";

/// The largest packet we read, as large as NBT in the packets of the game. Java has no limit at all here:
/// Erosion reads NBT with `NbtUtils.createNetworkReader`, whose `MAX_READ_SIZE` is off. Even a book in a
/// lectern, which is what the block entities are for, is far below that.
pub(super) const MAX_SIZE: usize = 2 * 1024 * 1024;

pub type BlockPos = (i32, i32, i32);

/// What we send to the server
#[derive(Debug, Clone, PartialEq)]
pub enum BackendboundPacket {
    /// The first packet, which says who we are
    Initialize { uuid: Uuid, java_protocol_version: i32 },
    /// X and Z of the block entities are relative to the chunk
    BatchBlockEntity { x: i32, z: i32, block_entities: Vec<BlockPos> },
    BatchBlockRequest(BlockPositionIterator),
    BlockEntity(BlockPos),
    BlockRequest { transaction_id: i32, position: BlockPos },
    PickBlock(BlockPos),
}

/// What the server sends to us
#[derive(Debug, Clone, PartialEq)]
pub enum GeyserboundPacket {
    Handshake { version: i32, transport: TransportType, capabilities: Vec<String> },
    BatchBlockId(Vec<i32>),
    /// Already in the format of Bedrock
    BlockEntity(nbtx::Value),
    BlockId { transaction_id: i32, block_id: i32 },
    BlockLookupFail { transaction_id: i32 },
    BlockPlace { position: BlockPos, block_id: i32 },
    /// The data components of the picked item by their ID
    PickBlock(Vec<(i32, Bytes)>),
    PistonEvent(PistonEvent),
}

/// How the other packets will be sent
#[derive(Debug, Clone, PartialEq)]
pub enum TransportType {
    /// Over a Unix socket with this path
    UnixDomain(String),
    /// As plugin messages, in the connection to the server that is already there
    Tcp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PistonEvent {
    pub block_id: i32,
    pub position: BlockPos,
    pub is_extend: bool,
    pub is_sticky: bool,
    pub attached_blocks: Vec<(BlockPos, i32)>,
}

impl BackendboundPacket {
    pub fn encode(&self) -> Bytes {
        let mut buf = BytesMut::new();
        match self {
            Self::Initialize { uuid, java_protocol_version } => {
                buf.write_unsigned_var_int(0);
                buf.put_slice(uuid.as_bytes());
                buf.write_unsigned_var_int(*java_protocol_version as u32);
            }
            Self::BatchBlockEntity { x, z, block_entities } => {
                buf.write_unsigned_var_int(1);
                buf.write_var_int(*x);
                buf.write_var_int(*z);
                for (index, (x, y, z)) in block_entities.iter().enumerate() {
                    let has_next = index + 1 < block_entities.len();
                    buf.put_u8((((x & 15) << 4) | (z & 15)) as u8);
                    buf.put_i16(((y << 1) | i32::from(has_next)) as i16);
                }
            }
            Self::BatchBlockRequest(iterator) => {
                buf.write_unsigned_var_int(2);
                iterator.serialize(&mut buf);
            }
            Self::BlockEntity(position) => {
                buf.write_unsigned_var_int(3);
                write_block_pos(&mut buf, *position);
            }
            Self::BlockRequest { transaction_id, position } => {
                buf.write_unsigned_var_int(4);
                buf.write_unsigned_var_int(*transaction_id as u32);
                write_block_pos(&mut buf, *position);
            }
            Self::PickBlock(position) => {
                buf.write_unsigned_var_int(5);
                write_block_pos(&mut buf, *position);
            }
        }
        buf.freeze()
    }
}

impl GeyserboundPacket {
    /// Whether a task can wait for this packet, or whether it decides who handles the next ones
    pub(super) fn is_answer(mut buf: &[u8]) -> bool {
        const BLOCK_ENTITY: u32 = 2;
        const BLOCK_PLACE: u32 = 5;
        const PISTON_EVENT: u32 = 7;
        !matches!(buf.read_unsigned_var_int(), Ok(BLOCK_ENTITY | BLOCK_PLACE | PISTON_EVENT))
    }

    pub fn decode(mut buf: Bytes) -> Result<Self> {
        ensure!(buf.len() <= MAX_SIZE, "It has {} bytes, which are more than {MAX_SIZE}", buf.len());
        let id = buf.read_unsigned_var_int()?;
        let packet = match id {
            0 => Self::Handshake {
                version: read_id(&mut buf)?,
                transport: match buf.read_u8()? {
                    0 => TransportType::UnixDomain(buf.read_string()?),
                    1 => TransportType::Tcp,
                    other => bail!("Unknown transport type {other}"),
                },
                capabilities: read_list(&mut buf, |buf| Ok(buf.read_string()?))?,
            },
            1 => Self::BatchBlockId(read_list(&mut buf, read_id)?),
            2 => {
                let mut reader = buf.reader();
                let nbt = nbtx::from_net_bytes(&mut reader)?;
                buf = reader.into_inner();
                Self::BlockEntity(nbt)
            }
            3 => Self::BlockId { transaction_id: read_id(&mut buf)?, block_id: read_id(&mut buf)? },
            4 => Self::BlockLookupFail { transaction_id: read_id(&mut buf)? },
            5 => Self::BlockPlace {
                position: read_block_pos(&mut buf)?,
                block_id: read_id(&mut buf)?,
            },
            6 => Self::PickBlock(read_list(&mut buf, |buf| {
                let id = read_id(buf)?;
                let length = buf.read_unsigned_var_int()? as usize;
                ensure!(buf.len() >= length, "The data component {id} is too short");
                Ok((id, buf.split_to(length)))
            })?),
            7 => Self::PistonEvent(PistonEvent::decode(&mut buf)?),
            id => bail!("ID {id} does not exist"),
        };
        ensure!(buf.is_empty(), "There are {} bytes left after the packet {id}", buf.len());
        Ok(packet)
    }
}

impl PistonEvent {
    const IS_EXTEND_FLAG: u8 = 0x01;
    const IS_STICKY_FLAG: u8 = 0x02;

    fn decode(buf: &mut Bytes) -> Result<Self> {
        let block_id = read_id(buf)?;
        let position = read_block_pos(buf)?;
        let flags = buf.read_u8()?;
        let size = (flags >> 2) & 0xF;
        let mut attached_blocks = Vec::with_capacity(size.into());
        for _ in 0..size {
            // Relative to the piston
            let x = position.0 + i32::from(buf.read_i8()?);
            let y = position.1 + i32::from(buf.read_i8()?);
            let z = position.2 + i32::from(buf.read_i8()?);
            attached_blocks.push(((x, y, z), read_id(buf)?));
        }
        Ok(Self {
            block_id,
            position,
            is_extend: flags & Self::IS_EXTEND_FLAG != 0,
            is_sticky: flags & Self::IS_STICKY_FLAG != 0,
            attached_blocks,
        })
    }
}

/// Java writes all its IDs as an unsigned number, but keeps them in an `int`
fn read_id(buf: &mut Bytes) -> Result<i32> {
    Ok(buf.read_unsigned_var_int()? as i32)
}

/// The size comes from the server, so no memory is reserved for it
fn read_list<T>(buf: &mut Bytes, read: impl Fn(&mut Bytes) -> Result<T>) -> Result<Vec<T>> {
    let size = buf.read_unsigned_var_int()?;
    (0..size).map(|_| read(buf)).collect()
}

fn read_block_pos(buf: &mut Bytes) -> Result<BlockPos> {
    ensure!(buf.len() >= 8, "The position is too short");
    let value = buf.get_i64();
    Ok(((value >> 38) as i32, (value << 52 >> 52) as i32, (value << 26 >> 38) as i32))
}

fn write_block_pos(buf: &mut BytesMut, (x, y, z): BlockPos) {
    let (x, y, z) = (i64::from(x) & 0x3FFFFFF, i64::from(y) & 0xFFF, i64::from(z) & 0x3FFFFFF);
    buf.put_i64(x << 38 | z << 12 | y);
}

/// The side of the server, which only the tests need
#[cfg(test)]
pub(crate) mod backend {
    use super::*;

    impl BackendboundPacket {
        pub fn decode(mut buf: Bytes) -> Result<Self> {
            let packet = match buf.read_unsigned_var_int()? {
                0 => Self::Initialize {
                    uuid: Uuid::from_u128(buf.get_u128()),
                    java_protocol_version: read_id(&mut buf)?,
                },
                1 => {
                    let (x, z) = (buf.read_var_int()?, buf.read_var_int()?);
                    let mut block_entities = vec![];
                    loop {
                        let (xz, y) = (i32::from(buf.get_u8()), i32::from(buf.get_i16()));
                        block_entities.push(((xz >> 4) & 15, y >> 1, xz & 15));
                        if y & 1 == 0 {
                            break Self::BatchBlockEntity { x, z, block_entities };
                        }
                    }
                }
                2 => Self::BatchBlockRequest(BlockPositionIterator::deserialize(&mut buf)?),
                3 => Self::BlockEntity(read_block_pos(&mut buf)?),
                4 => Self::BlockRequest {
                    transaction_id: read_id(&mut buf)?,
                    position: read_block_pos(&mut buf)?,
                },
                5 => Self::PickBlock(read_block_pos(&mut buf)?),
                id => bail!("ID {id} does not exist"),
            };
            ensure!(buf.is_empty(), "There are {} bytes left after {packet:?}", buf.len());
            Ok(packet)
        }
    }

    impl GeyserboundPacket {
        pub fn encode(&self) -> Bytes {
            let mut buf = BytesMut::new();
            match self {
                Self::Handshake { version, transport, capabilities } => {
                    buf.write_unsigned_var_int(0);
                    buf.write_unsigned_var_int(*version as u32);
                    match transport {
                        TransportType::UnixDomain(path) => {
                            buf.put_u8(0);
                            buf.write_string(path);
                        }
                        TransportType::Tcp => buf.put_u8(1),
                    }
                    buf.write_unsigned_var_int(capabilities.len() as u32);
                    capabilities.iter().for_each(|it| buf.write_string(it));
                }
                Self::BatchBlockId(blocks) => {
                    buf.write_unsigned_var_int(1);
                    buf.write_unsigned_var_int(blocks.len() as u32);
                    blocks.iter().for_each(|id| buf.write_unsigned_var_int(*id as u32));
                }
                Self::BlockEntity(nbt) => {
                    buf.write_unsigned_var_int(2);
                    buf.put_slice(&nbtx::to_net_bytes(nbt).unwrap());
                }
                Self::BlockId { transaction_id, block_id } => {
                    buf.write_unsigned_var_int(3);
                    buf.write_unsigned_var_int(*transaction_id as u32);
                    buf.write_unsigned_var_int(*block_id as u32);
                }
                Self::BlockLookupFail { transaction_id } => {
                    buf.write_unsigned_var_int(4);
                    buf.write_unsigned_var_int(*transaction_id as u32);
                }
                Self::BlockPlace { position, block_id } => {
                    buf.write_unsigned_var_int(5);
                    write_block_pos(&mut buf, *position);
                    buf.write_unsigned_var_int(*block_id as u32);
                }
                Self::PickBlock(components) => {
                    buf.write_unsigned_var_int(6);
                    buf.write_unsigned_var_int(components.len() as u32);
                    for (id, data) in components {
                        buf.write_unsigned_var_int(*id as u32);
                        buf.write_unsigned_var_int(data.len() as u32);
                        buf.put_slice(data);
                    }
                }
                Self::PistonEvent(event) => {
                    buf.write_unsigned_var_int(7);
                    buf.write_unsigned_var_int(event.block_id as u32);
                    write_block_pos(&mut buf, event.position);
                    let flags = u8::from(event.is_extend) | u8::from(event.is_sticky) << 1;
                    buf.put_u8(flags | (event.attached_blocks.len() as u8) << 2);
                    for ((x, y, z), id) in &event.attached_blocks {
                        buf.put_i8((x - event.position.0) as i8);
                        buf.put_i8((y - event.position.1) as i8);
                        buf.put_i8((z - event.position.2) as i8);
                        buf.write_unsigned_var_int(*id as u32);
                    }
                }
            }
            buf.freeze()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes were worked out by hand from the `serialize` methods of the library
    #[test]
    fn we_send_the_bytes_of_the_library() {
        let position = (-1, -64, 2);
        let position_bytes = [0xFF, 0xFF, 0xFF, 0xC0, 0x00, 0x00, 0x2F, 0xC0];
        let with_position = |id: &[u8]| [id, &position_bytes[..]].concat();
        let uuid = Uuid::from_u128(0x0102030405060708_090A0B0C0D0E0F10);
        let expected: Vec<(BackendboundPacket, Vec<u8>)> = vec![
            (
                BackendboundPacket::Initialize { uuid, java_protocol_version: 776 },
                vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 0x88, 0x06],
            ),
            (
                BackendboundPacket::BatchBlockEntity {
                    x: -1,
                    z: 3,
                    block_entities: vec![(1, 64, 15), (15, -2, 0)],
                },
                vec![1, 1, 6, 0x1F, 0x00, 0x81, 0xF0, 0xFF, 0xFC],
            ),
            (
                BackendboundPacket::BatchBlockRequest(BlockPositionIterator::from_min_max(
                    -2, 64, 3, 0, 65, 6,
                )),
                // -2, 64, 3, 3 blocks in x, 4 blocks in z, 24 in total
                vec![2, 3, 0x80, 0x01, 6, 6, 8, 48],
            ),
            (BackendboundPacket::BlockEntity(position), with_position(&[3])),
            (
                BackendboundPacket::BlockRequest { transaction_id: 300, position },
                with_position(&[4, 0xAC, 0x02]),
            ),
            (BackendboundPacket::PickBlock(position), with_position(&[5])),
        ];
        for (packet, bytes) in expected {
            assert_eq!(packet.encode(), bytes, "{packet:?}");
            assert_eq!(BackendboundPacket::decode(bytes.into()).unwrap(), packet);
        }
    }

    #[test]
    fn we_read_the_bytes_of_the_library() {
        let handshake = |transport, capabilities| GeyserboundPacket::Handshake {
            version: 0,
            transport,
            capabilities,
        };
        let block_entity = nbtx::Value::Compound([("x".to_string(), nbtx::Value::Int(-1))].into());
        let expected: Vec<(Vec<u8>, GeyserboundPacket)> = vec![
            (vec![0, 0, 1, 0], handshake(TransportType::Tcp, vec![])),
            (
                vec![0, 0, 0, 2, b'/', b'a', 1, 1, b'c'],
                handshake(TransportType::UnixDomain("/a".into()), vec!["c".into()]),
            ),
            (vec![1, 3, 0, 1, 0xAC, 0x02], GeyserboundPacket::BatchBlockId(vec![0, 1, 300])),
            // A compound without a name that has an int named "x"
            (vec![2, 10, 0, 3, 1, b'x', 1, 0], GeyserboundPacket::BlockEntity(block_entity)),
            (vec![3, 0, 9], GeyserboundPacket::BlockId { transaction_id: 0, block_id: 9 }),
            (vec![4, 1], GeyserboundPacket::BlockLookupFail { transaction_id: 1 }),
            (
                vec![5, 0xFF, 0xFF, 0xFF, 0xC0, 0x00, 0x00, 0x2F, 0xC0, 1],
                GeyserboundPacket::BlockPlace { position: (-1, -64, 2), block_id: 1 },
            ),
            (
                vec![6, 2, 4, 1, 0xFF, 5, 0],
                GeyserboundPacket::PickBlock(vec![(4, vec![0xFF].into()), (5, Bytes::new())]),
            ),
            (
                vec![7, 3, 0, 0, 0, 0, 0, 0, 0, 0x40, 0b1011, 0xFF, 0, 1, 1, 2, 0, 0, 0xAC, 0x02],
                GeyserboundPacket::PistonEvent(PistonEvent {
                    block_id: 3,
                    position: (0, 64, 0),
                    is_extend: true,
                    is_sticky: true,
                    attached_blocks: vec![((-1, 64, 1), 1), ((2, 64, 0), 300)],
                }),
            ),
        ];
        for (bytes, packet) in expected {
            assert_eq!(GeyserboundPacket::decode(bytes.clone().into()).unwrap(), packet);
            assert_eq!(packet.encode(), bytes, "{packet:?}");
        }
    }

    #[test]
    fn broken_packets_are_errors() {
        let broken: [&[u8]; 9] = [
            &[],
            // There is no packet with this ID, and no transport
            &[8],
            &[0, 0, 2, 0],
            // Something is left
            &[4, 1, 0],
            // Something is missing
            &[1, 2, 0],
            &[5, 0, 0],
            &[6, 1, 4, 2, 0xFF],
            &[7, 3, 0, 0, 0, 0, 0, 0, 0, 0, 4],
            &[1, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F],
        ];
        for bytes in broken {
            assert!(GeyserboundPacket::decode(Bytes::copy_from_slice(bytes)).is_err(), "{bytes:?}");
        }
        // What is in a packet doesn't belong into an error, only which one it is
        let mut long = GeyserboundPacket::BatchBlockId(vec![1; MAX_SIZE / 2]).encode().to_vec();
        long.push(0);
        let error = GeyserboundPacket::decode(long.into()).unwrap_err().to_string();
        assert_eq!(error, "There are 1 bytes left after the packet 1");
        let error = GeyserboundPacket::decode(vec![2; MAX_SIZE + 1].into()).unwrap_err().to_string();
        assert!(error.starts_with("It has 2097153 bytes"), "{error}");
    }
}
