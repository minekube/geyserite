//! How a client gets the resource packs of the server
//!
//! Ported from: org/geysermc/geyser/network/bedrock/UpstreamPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/UpstreamPacketHandler.java

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{
    ResourcePackChunkDataPacket, ResourcePackChunkRequestPacket, ResourcePackClientResponsePacket,
    ResourcePackDataInfoPacket, ResourcePackResponse, ResourcePackStackPacket, ResourcePackType,
    ResourcePacksInfoPacket,
};
use geyserite_api::pack::ResourcePackOptionType;
use geyserite_api::AuthType;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::erosion::off_workers;
use crate::event::r#type::SessionLoadResourcePacksEventImpl;
use crate::geyser::Geyser;
use crate::pack::{ResourcePackHolder, CHUNK_SIZE};
use crate::privacy::runtime_detail;
use crate::registry::loader::ResourcePackLoader;
use crate::session::GeyserSession;
use crate::telemetry::{EndReason, LoginStep};
use crate::text::GeyserLocale;

/// The game shows its own text for this
const PACK_ERROR: &str = "disconnectionScreen.resourcePack";

/// Far more than a version ever has. It is held until its chunk is sent.
const MAX_VERSION_LENGTH: usize = 256;
/// How often to look whether the client took what it got
const ROOM_CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// Which chunks of a pack a client asked for, as in Java with a bit for each
#[derive(Default)]
struct Chunks(Vec<u64>);

impl Chunks {
    /// Returns whether it is the first time
    fn insert(&mut self, index: usize) -> bool {
        let (place, bit) = (index / 64, 1 << (index % 64));
        if place >= self.0.len() {
            self.0.resize(place + 1, 0);
        }
        let is_new = self.0[place] & bit == 0;
        self.0[place] |= bit;
        is_new
    }
}

/// The packs a client downloads
pub(super) struct PackTransfer {
    session: Arc<GeyserSession>,
    event: SessionLoadResourcePacksEventImpl,
    /// The packs the client still waits for
    waiting: VecDeque<String>,
    /// Each pack and each chunk is sent only once, or a client could ask for them forever
    requested: HashSet<String>,
    requested_chunks: HashMap<Uuid, Chunks>,
    /// The chunks that still have to be sent
    chunks: VecDeque<ResourcePackChunkRequestPacket>,
    sent_stack: bool,
    /// The client told that it is done
    finished: bool,
}

impl PackTransfer {
    /// Lets extensions choose the packs for the player, and tells the client about them
    ///
    /// Ported from: `UpstreamPacketHandler.sendResourcePacksInfo`
    pub(super) fn offer(session: Arc<GeyserSession>) -> Self {
        let mut event = SessionLoadResourcePacksEventImpl::new(session.clone());
        if let Some(geyser) = Geyser::try_instance() {
            geyser.event_bus().fire_event_else_kick(&mut event, &session);
        }
        let transfer = Self::new(session, event);
        // An extension could have sent the player away
        if !transfer.session.is_closed() {
            transfer.send_packs_info();
            GeyserLocale::load(&transfer.session.locale());
        }
        transfer
    }

    fn new(session: Arc<GeyserSession>, event: SessionLoadResourcePacksEventImpl) -> Self {
        Self {
            session,
            event,
            waiting: VecDeque::new(),
            requested: HashSet::new(),
            requested_chunks: HashMap::new(),
            chunks: VecDeque::new(),
            sent_stack: false,
            finished: false,
        }
    }

    fn send_packs_info(&self) {
        let config = &Geyser::current_config().gameplay;
        let integrated_pack = config.enable_integrated_pack && self.event.integrated_pack_registered();
        self.session.set_integrated_pack_active(integrated_pack);
        self.session.send_packet(&ResourcePacksInfoPacket {
            forced_to_accept: config.force_resource_packs || integrated_pack,
            has_addon_packs: false,
            scripting_enabled: false,
            forcing_server_packs_enabled: false,
            behavior_pack_infos: Vec::new(),
            resource_pack_infos: off_workers(|| self.event.info_packet_entries()),
            world_template_id: Uuid::nil(),
            world_template_version: String::new(),
            vibrant_visuals_force_disabled: !self.session.allow_vibrant_visuals(),
        });
    }

    fn leave(&self, reason: &str) {
        self.session.telemetry().ends_because(EndReason::ResourcePacks);
        self.session.disconnect(reason);
    }

    pub(super) fn handle_response(&mut self, packet: ResourcePackClientResponsePacket) {
        if self.session.is_closed() {
            return;
        }
        if self.finished {
            self.leave("Illegal duplicate resource pack response packet received!");
            return;
        }
        match packet.response {
            ResourcePackResponse::Completed => {
                self.finish();
                self.session.telemetry().reached(LoginStep::ResourcePacks);
                join(&self.session);
                info!(
                    "{}",
                    GeyserLocale::get_locale_string_log_args(
                        "geyser.network.connect",
                        &[&format!(
                            "{} ({})",
                            runtime_detail(&self.session.bedrock_username()),
                            self.session.protocol_version()
                        )]
                    )
                );
            }
            ResourcePackResponse::SendPacks => self.request_packs(packet.pack_ids),
            ResourcePackResponse::HaveAllPacks => self.send_stack(),
            ResourcePackResponse::Refused | ResourcePackResponse::None => self.leave(PACK_ERROR),
        }
    }

    /// The transfer stays as long as the player. After this only packs from a URL can still be asked for, so nothing
    /// has to be known about the others.
    fn finish(&mut self) {
        self.finished = true;
        self.waiting = VecDeque::new();
        self.requested = HashSet::new();
        let packs = self.event.packs();
        self.requested_chunks.retain(|uuid, _| packs.get(uuid).is_some_and(|pack| pack.codec().is_url_codec()));
        self.requested_chunks.shrink_to_fit();
        self.chunks.shrink_to_fit();
    }

    /// Clients can ask for no pack at all, and expect no answer then
    fn request_packs(&mut self, packs: Vec<String>) {
        let mut added = false;
        for pack in packs {
            if self.requested.len() >= self.event.packs().len() {
                // No more can be asked for than were offered
                break;
            }
            if self.requested.insert(pack.clone()) {
                self.waiting.push_back(pack);
                added = true;
            }
        }
        if added {
            self.send_next_pack();
        }
    }

    fn send_stack(&mut self) {
        // Once is enough
        if std::mem::replace(&mut self.sent_stack, true) {
            return;
        }
        self.session.send_packet(&ResourcePackStackPacket {
            // Lets the player choose whether to download them
            forced_to_accept: false,
            resource_packs: self.event.ordered_packs(),
            game_version: "*".to_string(),
            experiments: Vec::new(),
            experiments_previously_toggled: false,
            has_editor_packs: false,
            editor_pack_types: Vec::new(),
        });
    }

    fn send_next_pack(&mut self) {
        if let Some(pack) = self.waiting.pop_front() {
            self.send_pack_info(&pack);
        }
    }

    /// Ported from: `UpstreamPacketHandler.sendPackDataInfo`
    fn send_pack_info(&self, requested: &str) {
        let session = &self.session;
        let mut parts = requested.split('_');
        let holder = parts.next().and_then(|id| Uuid::parse_str(id).ok()).and_then(|id| self.event.packs().get(&id));
        let (Some(holder), Some(version)) = (holder, parts.next()) else {
            debug!("{} requested a pack that wasn't offered", runtime_detail(&session.bedrock_username()));
            self.leave(PACK_ERROR);
            return;
        };
        // Somebody else may just be calculating the hash
        let (size, hash) = off_workers(|| (holder.codec().size(), holder.codec().sha256()));
        session.send_packet(&ResourcePackDataInfoPacket {
            pack_id: holder.uuid().to_string(),
            pack_version: Some(version.to_owned()),
            max_chunk_size: CHUNK_SIZE as u32,
            chunk_count: size.div_ceil(CHUNK_SIZE as u64) as u32,
            compressed_pack_size: size as i64,
            hash,
            premium: false,
            pack_type: ResourcePackType::Resources,
        });
    }

    pub(super) fn handle_chunk_request(&mut self, request: ResourcePackChunkRequestPacket) {
        if self.session.is_closed() {
            return;
        }
        if let Err(reason) = self.request_chunk(request) {
            self.leave(reason);
        }
    }

    /// Ported from: `UpstreamPacketHandler.sendChunk`
    fn request_chunk(&mut self, request: ResourcePackChunkRequestPacket) -> Result<(), &'static str> {
        let session = &self.session;
        if request.pack_version.as_ref().is_some_and(|version| version.len() > MAX_VERSION_LENGTH) {
            return Err(PACK_ERROR);
        }
        let Some(holder) = self.event.packs().get(&request.pack_id) else {
            debug!("{} requested a pack that wasn't offered", runtime_detail(&session.bedrock_username()));
            return Err(PACK_ERROR);
        };
        if let Some(url) = holder.codec().url() {
            // The client should have downloaded it, but couldn't
            ResourcePackLoader::test_remote_pack(session, url, holder);
            if !self.event.value(holder.uuid(), ResourcePackOptionType::Fallback, true) {
                return Err("Unable to provide downloaded resource pack. Contact an administrator!");
            }
        } else if self.finished {
            return Err("Duplicate resource pack packet received!");
        }

        let count = off_workers(|| holder.codec().size()).div_ceil(CHUNK_SIZE as u64);
        let index = usize::try_from(request.chunk_index).ok().filter(|&index| (index as u64) < count);
        if index.is_some_and(|index| self.requested_chunks.entry(request.pack_id).or_default().insert(index)) {
            self.chunks.push_back(request);
        }
        Ok(())
    }

    /// Waits until the next chunk can be sent. Java sends them right away and stops reading what the client asks for
    /// while it is busy with that. Here a client could have all packs in memory at once, so the next chunk is only
    /// read when the transport takes it right away, which it does later if too much waits for all players.
    pub(super) async fn next_chunk_is_due(&self) {
        if self.chunks.is_empty() {
            return std::future::pending().await;
        }
        while !self.session.upstream().read().has_room() {
            tokio::time::sleep(ROOM_CHECK_INTERVAL).await;
        }
    }

    pub(super) fn send_next_chunk(&mut self) {
        let Some(request) = self.chunks.pop_front() else { return };
        if self.session.is_closed() {
            return;
        }
        match self.send_chunk(request) {
            Ok(true) => self.send_next_pack(),
            Ok(false) => {}
            Err(reason) => self.leave(reason),
        }
    }

    /// Returns whether it was the last chunk of the pack
    fn send_chunk(&self, request: ResourcePackChunkRequestPacket) -> Result<bool, &'static str> {
        let holder = self.event.packs().get(&request.pack_id).ok_or(PACK_ERROR)?;
        let offset = request.chunk_index as u64 * CHUNK_SIZE as u64;
        let (chunk, last) = off_workers(|| read_chunk(holder, offset)).map_err(|error| {
            warn!("Failed to read a resource pack: {error}");
            PACK_ERROR
        })?;
        self.session.send_packet_immediately(&ResourcePackChunkDataPacket {
            pack_id: request.pack_id,
            pack_version: request.pack_version,
            chunk_index: request.chunk_index,
            progress: offset as i64,
            data: chunk,
        });
        Ok(last)
    }
}

/// Returns the bytes from the offset on and whether they are the last ones
fn read_chunk(holder: &ResourcePackHolder, offset: u64) -> std::io::Result<(Vec<u8>, bool)> {
    let remaining = holder.codec().size() - offset;
    let mut chunk = vec![0; remaining.min(CHUNK_SIZE as u64) as usize];
    let mut pack = holder.codec().serialize()?;
    pack.seek(SeekFrom::Start(offset))?;
    pack.read_exact(&mut chunk)?;
    Ok((chunk, remaining <= CHUNK_SIZE as u64))
}

/// Joins the Java server, or shows the player how to log in to it
fn join(session: &GeyserSession) {
    if session.remote_server().auth_type != AuthType::Online {
        session.authenticate(&session.bedrock_username());
    } else if !log_in_known_player(session) {
        // The window to log in needs a world to be shown in
        session.connect();
    }
}

/// Uses the Java account the player logged in to before. Returns whether there is one.
///
/// Ported from: `UpstreamPacketHandler.couldLoginUserByName`
fn log_in_known_player(session: &GeyserSession) -> bool {
    let Some(geyser) = Geyser::try_instance() else { return false };
    let name = session.bedrock_username();
    if let Some(chain) = geyser.auth_chain_for(&name) {
        info!(
            "{}",
            GeyserLocale::get_locale_string_log_args(
                "geyser.auth.stored_credentials",
                &[&runtime_detail(&name).to_string()]
            )
        );
        session.authenticate_with_auth_chain(chain);
        return true;
    }
    let pending = session.xuid().and_then(|xuid| geyser.pending_microsoft_authentication().get_task(&xuid));
    pending.is_some_and(|login| login.result().is_some() && session.on_microsoft_login_complete(&login))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use bedrock_protocol_rs::packet::DisconnectPacket;
    use geyserite_api::pack::PackCodec;
    use geyserite_api::pack_codec::ReadSeek;

    use super::*;
    use crate::pack::{GeyserResourcePack, ResourcePacks};

    const FIRST: Uuid = Uuid::from_u128(1);
    const SECOND: Uuid = Uuid::from_u128(2);

    /// A bit more than this many chunks
    struct TestCodec {
        chunks: usize,
        url: Option<&'static str>,
    }

    impl TestCodec {
        fn bytes(&self) -> Vec<u8> {
            (0..self.chunks * CHUNK_SIZE + 5).map(|index| (index ^ (index >> 8)) as u8).collect()
        }
    }

    impl PackCodec for TestCodec {
        fn sha256(&self) -> Vec<u8> {
            vec![0; 32]
        }
        fn size(&self) -> u64 {
            (self.chunks * CHUNK_SIZE) as u64 + 5
        }
        fn serialize(&self) -> std::io::Result<Box<dyn ReadSeek>> {
            Ok(Box::new(Cursor::new(self.bytes())))
        }
        fn is_url_codec(&self) -> bool {
            self.url.is_some()
        }
        fn url(&self) -> Option<&str> {
            self.url
        }
    }

    async fn transfer() -> (Arc<GeyserSession>, PackTransfer) {
        transfer_with_chunks(1).await
    }

    async fn transfer_with_chunks(chunks: usize) -> (Arc<GeyserSession>, PackTransfer) {
        transfer_of([(FIRST, None), (SECOND, None)], chunks).await
    }

    /// With the URL of each pack
    async fn transfer_of(
        packs: [(Uuid, Option<&'static str>); 2],
        chunks: usize,
    ) -> (Arc<GeyserSession>, PackTransfer) {
        let holder = |(uuid, url): (Uuid, _)| {
            let manifest = format!(
                r#"{{"format_version":2,"header":{{"name":"test","description":"test","uuid":"{uuid}","version":[1,0,0],"min_engine_version":[1,0,0]}},"modules":[]}}"#
            );
            let manifest = serde_json::from_str(&manifest).unwrap();
            let codec = Arc::new(TestCodec { chunks, url });
            ResourcePackHolder::of(GeyserResourcePack::new(codec, manifest, String::new()))
        };
        let packs = ResourcePacks::from_iter(packs.map(holder));
        let session = GeyserSession::shared_for_test().await;
        (session.clone(), PackTransfer::new(session, SessionLoadResourcePacksEventImpl::from_packs_for_test(packs)))
    }

    fn respond(transfer: &mut PackTransfer, response: ResourcePackResponse, packs: &[Uuid]) {
        let pack_ids = packs.iter().map(|pack| format!("{pack}_1.0.0")).collect();
        transfer.handle_response(ResourcePackClientResponsePacket { response, pack_ids });
    }

    fn request_chunk(transfer: &mut PackTransfer, pack_id: Uuid, chunk_index: i32) {
        transfer.handle_chunk_request(ResourcePackChunkRequestPacket { pack_id, pack_version: None, chunk_index });
    }

    /// As if the client took each chunk right away
    fn send_chunks(transfer: &mut PackTransfer) {
        while !transfer.chunks.is_empty() {
            transfer.send_next_chunk();
        }
    }

    fn offered(session: &GeyserSession) -> Vec<String> {
        session.take_sent::<ResourcePackDataInfoPacket>().into_iter().map(|info| info.pack_id).collect()
    }

    fn chunks(session: &GeyserSession) -> Vec<(i32, i64, Vec<u8>)> {
        let sent = session.take_sent::<ResourcePackChunkDataPacket>();
        sent.into_iter().map(|chunk| (chunk.chunk_index, chunk.progress, chunk.data)).collect()
    }

    #[tokio::test]
    async fn the_packs_come_one_after_another_without_a_pause() {
        let (session, mut transfer) = transfer().await;
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[FIRST, SECOND]);
        assert_eq!(offered(&session), [FIRST.to_string()]);
        let bytes = TestCodec { chunks: 1, url: None }.bytes();
        request_chunk(&mut transfer, FIRST, 0);
        request_chunk(&mut transfer, FIRST, 1);
        send_chunks(&mut transfer);
        let size = CHUNK_SIZE as i64;
        assert_eq!(chunks(&session), [(0, 0, bytes[..CHUNK_SIZE].to_vec()), (1, size, bytes[CHUNK_SIZE..].to_vec())]);
        assert_eq!(offered(&session), [SECOND.to_string()]);
        assert!(!session.is_closed());
    }

    #[tokio::test]
    async fn everything_is_sent_only_once() {
        let (session, mut transfer) = transfer().await;
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[]);
        assert!(offered(&session).is_empty());
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[FIRST, FIRST]);
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[FIRST]);
        assert_eq!(offered(&session), [FIRST.to_string()]);
        for index in [0, 0, -1, 2, i32::MAX] {
            request_chunk(&mut transfer, FIRST, index);
        }
        send_chunks(&mut transfer);
        assert_eq!(chunks(&session).len(), 1);

        // Not more packs than there are
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[SECOND, Uuid::from_u128(3)]);
        assert_eq!(offered(&session), [SECOND.to_string()]);

        respond(&mut transfer, ResourcePackResponse::HaveAllPacks, &[]);
        respond(&mut transfer, ResourcePackResponse::HaveAllPacks, &[]);
        assert_eq!(session.take_sent::<ResourcePackStackPacket>().len(), 1);
        assert!(!session.is_closed());
    }

    #[tokio::test]
    async fn a_client_that_takes_nothing_gets_no_more_chunks() {
        let (session, mut transfer) = transfer_with_chunks(50).await;
        for index in 0..=50 {
            request_chunk(&mut transfer, FIRST, index);
        }
        // Nobody answers this connection
        while tokio::time::timeout(Duration::from_millis(100), transfer.next_chunk_is_due()).await.is_ok() {
            transfer.send_next_chunk();
        }
        assert_eq!((chunks(&session).len(), transfer.chunks.len()), (1, 50));
        assert!(!session.is_closed());
    }

    #[test]
    fn a_large_pack_needs_a_bit_for_each_chunk() {
        let mut chunks = Chunks::default();
        assert!((0..400).rev().all(|index| chunks.insert(index)));
        assert!(!(0..400).any(|index| chunks.insert(index)));
        assert!(chunks.0.len() <= 7, "{}", chunks.0.len());
    }

    #[tokio::test]
    async fn a_client_that_is_done_can_only_ask_for_packs_from_a_url() {
        // Nobody looks at the URL, as the pack isn't in the registry
        let (session, mut transfer) =
            transfer_of([(FIRST, None), (SECOND, Some("http://127.0.0.1/pack.zip"))], 3).await;
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[FIRST]);
        request_chunk(&mut transfer, FIRST, 0);
        request_chunk(&mut transfer, SECOND, 0);
        send_chunks(&mut transfer);
        transfer.finish();
        assert_eq!(transfer.requested.capacity() + transfer.chunks.capacity(), 0);
        assert!(!transfer.requested_chunks.contains_key(&FIRST));

        // Each chunk still comes only once
        request_chunk(&mut transfer, SECOND, 0);
        request_chunk(&mut transfer, SECOND, 1);
        assert_eq!(transfer.chunks.iter().map(|chunk| chunk.chunk_index).collect::<Vec<_>>(), [1]);
        assert!(!session.is_closed());
        request_chunk(&mut transfer, FIRST, 1);
        assert!(session.is_closed());
    }

    #[tokio::test]
    async fn a_version_can_not_be_endless() {
        let (session, mut transfer) = transfer().await;
        let pack_version = Some("1".repeat(MAX_VERSION_LENGTH + 1));
        transfer.handle_chunk_request(ResourcePackChunkRequestPacket { pack_id: FIRST, pack_version, chunk_index: 0 });
        assert!(session.is_closed());
    }

    #[tokio::test]
    async fn a_pack_that_was_not_offered_ends_the_session() {
        let unknown = Uuid::from_u128(3);
        let (session, mut transfer) = transfer().await;
        respond(&mut transfer, ResourcePackResponse::SendPacks, &[unknown]);
        assert_eq!(session.take_sent::<DisconnectPacket>().len(), 1);

        let (session, mut transfer) = self::transfer().await;
        request_chunk(&mut transfer, unknown, 0);
        assert_eq!(session.take_sent::<DisconnectPacket>().len(), 1);
    }
}
