//! Runtime privacy policy for Bedrock player diagnostics.

use std::fmt;
use std::net::SocketAddr;
use std::panic;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use once_cell::sync::OnceCell;

/// The intentionally non-identifying replacement for a player's sensitive detail.
pub(crate) const WITHHELD: &str = "<player details withheld>";

/// One nonblocking source of truth for whether player-identifying diagnostics are allowed.
pub(crate) struct PrivacyPolicy {
    log_player_details: AtomicBool,
}

impl PrivacyPolicy {
    pub(crate) fn new(log_player_details: bool) -> Self {
        Self {
            log_player_details: AtomicBool::new(log_player_details),
        }
    }

    pub(crate) fn update(&self, log_player_details: bool) {
        self.log_player_details
            .store(log_player_details, Ordering::Release);
    }

    pub(crate) fn allows_player_details(&self) -> bool {
        self.log_player_details.load(Ordering::Acquire)
    }

    pub(crate) fn address(self: &Arc<Self>, address: SocketAddr) -> PlayerAddress {
        PlayerAddress {
            policy: Arc::clone(self),
            address,
        }
    }

    pub(crate) fn detail<'a, T: fmt::Display + ?Sized>(
        self: &Arc<Self>,
        detail: &'a T,
    ) -> PlayerDetail<'a, T> {
        PlayerDetail {
            policy: Arc::clone(self),
            detail,
        }
    }

}

/// Installs the one process-wide panic hook. The hook consults the atomic policy at panic time,
/// so configuration changes never race with per-session hooks.
pub(crate) fn install_panic_hook(policy: Arc<PrivacyPolicy>) {
    static PANIC_POLICY: OnceCell<Arc<PrivacyPolicy>> = OnceCell::new();

    if PANIC_POLICY.set(policy).is_ok() {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |panic_info| {
            let policy = PANIC_POLICY
                .get()
                .expect("panic policy is installed before hook execution");
            if policy.allows_player_details() {
                previous(panic_info);
            } else {
                // Panic payloads and locations can contain untrusted packet data, including
                // player addresses and identities. Keep this deliberately bounded.
                eprintln!("Geyserite task panicked; player details withheld");
            }
        }));
    }
}

/// A player's address safe for logging under the runtime policy.
pub(crate) struct PlayerAddress {
    policy: Arc<PrivacyPolicy>,
    address: SocketAddr,
}

impl fmt::Display for PlayerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.policy.allows_player_details() {
            self.address.fmt(f)
        } else {
            f.write_str(WITHHELD)
        }
    }
}

/// A potentially identifying player detail safe for logging under the runtime policy.
pub(crate) struct PlayerDetail<'a, T: fmt::Display + ?Sized> {
    policy: Arc<PrivacyPolicy>,
    detail: &'a T,
}

impl<T: fmt::Display + ?Sized> fmt::Display for PlayerDetail<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.policy.allows_player_details() {
            self.detail.fmt(f)
        } else {
            f.write_str(WITHHELD)
        }
    }
}

/// Marker for a value whose display implementation consults a privacy policy at emission time.
/// Keep logging helpers that accept player-controlled details constrained to this type family so
/// a future direct `Display` value cannot bypass the policy by accident.
pub(crate) trait PrivacySafeDisplay: fmt::Display {}

impl<T: fmt::Display + ?Sized> PrivacySafeDisplay for PlayerDetail<'_, T> {}

/// Bound untrusted diagnostic text by Unicode scalar values, never byte offsets.
/// Callers must still pass the result through a deferred privacy formatter before logging.
pub(crate) fn bounded_player_text(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let bounded: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        bounded
    }
}

/// Formats a player-controlled detail using the active Geyser policy at event emission time.
/// Diagnostics outside a live Geyser instance fail closed.
pub(crate) fn runtime_detail<T: fmt::Display + ?Sized>(detail: &T) -> RuntimePlayerDetail<'_, T> {
    runtime_detail_with_policy(
        crate::geyser::Geyser::try_instance()
            .map(|geyser| Arc::clone(geyser.privacy_policy())),
        detail,
    )
}

/// The shared construction path used by [`runtime_detail`]. Keeping policy lookup separate
/// lets tests exercise the exact deferred formatter across a live policy transition.
pub(crate) fn runtime_detail_with_policy<T: fmt::Display + ?Sized>(
    policy: Option<Arc<PrivacyPolicy>>,
    detail: &T,
) -> RuntimePlayerDetail<'_, T> {
    RuntimePlayerDetail { policy, detail }
}

/// Formats a peer address using the active Geyser policy at event emission time.
pub(crate) fn runtime_address(address: SocketAddr) -> RuntimePlayerAddress {
    RuntimePlayerAddress {
        policy: crate::geyser::Geyser::try_instance()
            .map(|geyser| Arc::clone(geyser.privacy_policy())),
        address,
    }
}

fn runtime_allows(policy: &Option<Arc<PrivacyPolicy>>) -> bool {
    policy
        .as_ref()
        .is_some_and(|policy| policy.allows_player_details())
}

pub(crate) struct RuntimePlayerDetail<'a, T: fmt::Display + ?Sized> {
    policy: Option<Arc<PrivacyPolicy>>,
    detail: &'a T,
}

impl<T: fmt::Display + ?Sized> fmt::Display for RuntimePlayerDetail<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if runtime_allows(&self.policy) {
            self.detail.fmt(f)
        } else {
            f.write_str(WITHHELD)
        }
    }
}

impl<T: fmt::Display + ?Sized> PrivacySafeDisplay for RuntimePlayerDetail<'_, T> {}

pub(crate) struct RuntimePlayerAddress {
    policy: Option<Arc<PrivacyPolicy>>,
    address: SocketAddr,
}

impl fmt::Display for RuntimePlayerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if runtime_allows(&self.policy) {
            self.address.fmt(f)
        } else {
            f.write_str(WITHHELD)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Write};
    use std::process::Command;
    use std::sync::Barrier;
    use std::sync::Mutex;
    use tracing_subscriber::fmt::writer::MakeWriter;

    #[derive(Clone)]
    struct LogBuffer(Arc<Mutex<Vec<u8>>>);

    struct LogWriter(Arc<Mutex<Vec<u8>>>);

    impl<'a> MakeWriter<'a> for LogBuffer {
        type Writer = LogWriter;

        fn make_writer(&'a self) -> Self::Writer {
            LogWriter(Arc::clone(&self.0))
        }
    }

    impl Write for LogWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("log buffer lock").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn capture_log(policy: &Arc<PrivacyPolicy>, emit: impl FnOnce(&Arc<PrivacyPolicy>)) -> String {
        let output = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(LogBuffer(Arc::clone(&output)))
            .finish();

        tracing::subscriber::with_default(subscriber, || emit(policy));

        let bytes = output.lock().expect("log buffer lock").clone();
        String::from_utf8(bytes).expect("tracing output is UTF-8")
    }

    fn capture_structured_player_diagnostic(policy: &Arc<PrivacyPolicy>) -> String {
        let ipv4 = "203.0.113.42:19132".parse::<SocketAddr>().unwrap();
        let ipv6 = "[2001:db8::42]:19132".parse::<SocketAddr>().unwrap();
        let disconnect_reason = "Alex xuid=2533274791234567 disconnected from 203.0.113.42";
        let login_hello = "LoginHello Alex uuid=de305d54-75b4-431b-adb2-eb6b9e546014";

        capture_log(policy, |policy| {
            tracing::warn!(
                client_ipv4 = %policy.address(ipv4),
                client_ipv6 = %policy.address(ipv6),
                disconnect = %policy.detail(disconnect_reason),
                login_hello = %policy.detail(login_hello),
                "Bedrock session diagnostic"
            );
        })
    }

    #[test]
    fn policy_redacts_ipv4_ipv6_and_identity_details_until_enabled() {
        let policy = Arc::new(PrivacyPolicy::new(false));
        let ipv4 = "203.0.113.42:19132".parse().unwrap();
        let ipv6 = "[2001:db8::42]:19132".parse().unwrap();
        let identity = "Alex xuid=2533274791234567";

        assert_eq!(policy.address(ipv4).to_string(), WITHHELD);
        assert_eq!(policy.address(ipv6).to_string(), WITHHELD);
        assert_eq!(policy.detail(identity).to_string(), WITHHELD);

        policy.update(true);
        assert_eq!(policy.address(ipv4).to_string(), "203.0.113.42:19132");
        assert_eq!(policy.address(ipv6).to_string(), "[2001:db8::42]:19132");
        assert_eq!(policy.detail(identity).to_string(), identity);
    }

    #[test]
    fn captured_structured_diagnostics_follow_runtime_policy() {
        let policy = Arc::new(PrivacyPolicy::new(false));
        let redacted = capture_structured_player_diagnostic(&policy);
        for secret in [
            "203.0.113.42",
            "2001:db8::42",
            "Alex",
            "2533274791234567",
            "de305d54",
        ] {
            assert!(!redacted.contains(secret), "disabled log leaked {secret}");
        }
        assert!(redacted.contains(WITHHELD));

        policy.update(true);
        let detailed = capture_structured_player_diagnostic(&policy);
        for expected in [
            "203.0.113.42:19132",
            "[2001:db8::42]:19132",
            "Alex xuid=2533274791234567",
            "LoginHello Alex",
        ] {
            assert!(detailed.contains(expected), "enabled log omitted {expected}");
        }
    }

    #[test]
    fn deferred_wrapper_observes_true_to_false_before_log_emission() {
        static XUID: &str = "2533274791234567";
        let policy = Arc::new(PrivacyPolicy::new(true));
        let wrapper = policy.detail(XUID);
        let ready = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let worker_ready = Arc::clone(&ready);
        let worker_release = Arc::clone(&release);

        let emitted = std::thread::spawn(move || {
            worker_ready.wait();
            worker_release.wait();
            wrapper.to_string()
        });

        ready.wait();
        policy.update(false);
        release.wait();
        assert_eq!(emitted.join().expect("logging worker"), WITHHELD);
    }

    #[test]
    fn bounded_player_text_is_unicode_safe() {
        assert_eq!(bounded_player_text("é🦀Alex", 2), "é🦀…");
        assert_eq!(bounded_player_text("é🦀", 2), "é🦀");
    }

    #[test]
    fn production_deferred_formatter_observes_policy_flip_before_emission() {
        static SECRET: &str = "flip-user-203.0.113.99";
        let policy = Arc::new(PrivacyPolicy::new(true));
        let deferred = runtime_detail_with_policy(Some(Arc::clone(&policy)), SECRET);
        let ready = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let updater_policy = Arc::clone(&policy);
        let updater_ready = Arc::clone(&ready);
        let updater_release = Arc::clone(&release);
        let updater = std::thread::spawn(move || {
            updater_ready.wait();
            // This is the same atomic update path used by Geyser::set_config.
            updater_policy.update(false);
            updater_release.wait();
        });

        let output = capture_log(&policy, |_| {
            ready.wait();
            release.wait();
            crate::translator::protocol::java::block_entity_data::log_custom_skull(
                deferred, 0, false, false,
            );
        });
        updater.join().expect("policy update worker");
        assert!(output.contains(WITHHELD));
        assert!(!output.contains(SECRET));
    }

    #[test]
    fn production_log_boundaries_redact_untrusted_values_and_never_preview_packets() {
        let policy = Arc::new(PrivacyPolicy::new(false));
        let proxy_token = "ATTACKER-203.0.113.77-[2001:db8::77]-Eve";
        let remote_text = "Eve xuid=2533274791234567 at 203.0.113.77 [2001:db8::77]";
        let packet_sentinel = "JAVA_PACKET_SENTINEL_BEDROCK_PACKET_SENTINEL";
        let text_sentinel = "TEAM_FORM_CHAT_BOOK_SENTINEL_é🦀";

        let disabled = capture_log(&policy, |policy| {
            crate::network::netty::proxy::proxy_server_handler::log_unknown_protocol(
                policy.detail(proxy_token),
            );
            crate::skin::uploader::log_skin_uploader_remote_error(policy.detail(remote_text));
            crate::skin::uploader::log_skin_uploader_remote_message(1, policy.detail(remote_text));
            crate::skin::uploader::log_skin_upload_result(false, policy.detail("2533274791234567"));
            crate::translator::protocol::java::inventory::container_set_content::log_container_content_overflow(
                policy.detail("Eve"),
                9,
                1,
            );
            crate::translator::protocol::java::scoreboard::set_score::log_score_without_objective(
                policy.detail("Eve"),
                policy.detail("Alex"),
                text_sentinel.len(),
            );
            crate::network::downstream::log_java_send_diagnostic(1, packet_sentinel.len(), packet_sentinel.len());
            crate::network::handler::log_inventory_transaction_decode_failure(776, packet_sentinel.len());
            crate::translator::protocol::java::scoreboard::set_player_team::log_team_packet(
                "update",
                text_sentinel.len(),
                2,
            );
            crate::translator::protocol::java::scoreboard::set_player_team::log_team_lookup_failure(
                "update missing",
                text_sentinel.len(),
            );
            crate::translator::protocol::bedrock::modal_form_response::log_modal_form_response(
                7,
                false,
                text_sentinel.len(),
            );
            crate::session::log_sent_chat_message(text_sentinel.len());
            crate::translator::protocol::bedrock::book_edit::log_book_signed(
                text_sentinel.len(),
                text_sentinel.len(),
            );
            crate::translator::protocol::java::disguised_chat::log_disguised_chat_send(text_sentinel.len());
            crate::translator::protocol::java::system_chat::log_system_chat_send(false, text_sentinel.len());
            crate::session::log_command_delivery(text_sentinel.len(), true);
            crate::session::log_command_delivery(text_sentinel.len(), false);
            crate::session::dialog::log_command_confirmation(text_sentinel.len(), true);
            crate::session::dialog::log_url_form(text_sentinel.len());
            crate::session::dialog::log_dialog_form(
                text_sentinel.len(), crate::session::dialog::DialogType::Notice, 2,
            );
            crate::translator::protocol::bedrock::filter_text::log_anvil_rename(
                text_sentinel.len(), text_sentinel.len(),
            );
            crate::translator::protocol::bedrock::filter_text::log_filter_text_approved(text_sentinel.len());
            crate::translator::protocol::java::show_dialog_game::log_invalid_game_dialog();
            crate::translator::protocol::java::inventory::open_screen::log_open_screen(
                1, 2, text_sentinel.len(),
            );
            crate::translator::level::block::entity::log_skull_profile(text_sentinel.len());
            crate::translator::protocol::java::scoreboard::set_display_objective::log_display_objective(
                "sidebar", text_sentinel.len(), false,
            );
            crate::translator::protocol::java::show_dialogue_configuration::log_invalid_configuration_dialog();
            crate::session::dialog::log_unavailable_dialog_key(text_sentinel.len());
            crate::session::dialog::log_opening_dialog("notice", text_sentinel.len());
            crate::session::dialog::log_inline_dialog_unsupported();
            crate::translator::inventory::base::log_fake_block_inventory((1, 2, 3), text_sentinel.len());
            crate::translator::inventory::chest::single_chest_inventory_translator::log_single_chest_prepare(
                "test", (1, 2, 3), text_sentinel.len(),
            );
            crate::translator::inventory::chest::double_chest_inventory_translator::log_double_chest_prepare(
                "test", (1, 2, 3), Some((4, 5, 6)), text_sentinel.len(),
            );
            crate::translator::protocol::java::inventory::mount_screen_open::log_mount_inventory_opened(
                7, text_sentinel.len(), 8,
            );
            crate::translator::protocol::java::block_entity_data::log_custom_skull(
                policy.detail("Eve"), text_sentinel.len(), true, true,
            );
            crate::translator::protocol::java::tracked_waypoint::log_tracked_waypoint(
                crate::session::cache::WaypointOperation::Track,
                &crate::translator::protocol::java::tracked_waypoint::WaypointData {
                    identity: crate::translator::protocol::java::tracked_waypoint::WaypointIdentity::Id(text_sentinel.to_owned()),
                    icon: Default::default(),
                    payload: Some(crate::translator::protocol::java::tracked_waypoint::WaypointPayload::Vec3i {
                        x: 9_999_991,
                        y: -9_999_992,
                        z: 9_999_993,
                    }),
                },
            );
            crate::translator::protocol::java::scoreboard::set_objective::log_duplicate_objective(text_sentinel.len());
            crate::translator::protocol::java::scoreboard::set_objective::log_objective_packet(
                "add", text_sentinel.len(), text_sentinel.len(),
            );
            crate::translator::protocol::java::scoreboard::set_score::log_score_set(
                policy.detail("Eve"), 1, text_sentinel.len(), text_sentinel.len(),
            );
            crate::translator::protocol::java::scoreboard::reset_score::log_reset_without_objective(
                policy.detail("Eve"), policy.detail("Alex"), text_sentinel.len(),
            );
            crate::translator::protocol::java::scoreboard::reset_score::log_score_reset(
                policy.detail("Eve"), text_sentinel.len(),
            );
        });
        for secret in ["203.0.113.77", "2001:db8::77", "Eve", "2533274791234567", packet_sentinel, text_sentinel, "9999991", "9999992", "9999993"] {
            assert!(!disabled.contains(secret), "disabled production log leaked {secret}");
        }
        assert!(disabled.contains(WITHHELD));
        assert!(disabled.contains("Payload=redacted"));
        assert!(disabled.contains("payload=redacted"));

        policy.update(true);
        let enabled = capture_log(&policy, |policy| {
            crate::network::netty::proxy::proxy_server_handler::log_unknown_protocol(
                policy.detail(proxy_token),
            );
            crate::skin::uploader::log_skin_uploader_remote_error(policy.detail(remote_text));
            crate::skin::uploader::log_skin_uploader_remote_message(1, policy.detail(remote_text));
            crate::skin::uploader::log_skin_upload_result(true, policy.detail("2533274791234567"));
            crate::translator::protocol::java::inventory::container_set_content::log_container_content_overflow(
                policy.detail("Eve"),
                9,
                1,
            );
            crate::translator::protocol::java::scoreboard::set_score::log_score_without_objective(
                policy.detail("Eve"),
                policy.detail("Alex"),
                text_sentinel.len(),
            );
            crate::network::downstream::log_java_send_diagnostic(1, packet_sentinel.len(), packet_sentinel.len());
            crate::network::handler::log_inventory_transaction_decode_failure(776, packet_sentinel.len());
            crate::translator::protocol::java::scoreboard::set_player_team::log_team_packet(
                "update",
                text_sentinel.len(),
                2,
            );
            crate::translator::protocol::java::scoreboard::set_player_team::log_team_lookup_failure(
                "update missing",
                text_sentinel.len(),
            );
            crate::translator::protocol::bedrock::modal_form_response::log_modal_form_response(
                7,
                false,
                text_sentinel.len(),
            );
            crate::session::log_sent_chat_message(text_sentinel.len());
            crate::translator::protocol::bedrock::book_edit::log_book_signed(
                text_sentinel.len(),
                text_sentinel.len(),
            );
            crate::translator::protocol::java::disguised_chat::log_disguised_chat_send(text_sentinel.len());
            crate::translator::protocol::java::system_chat::log_system_chat_send(false, text_sentinel.len());
            crate::session::log_command_delivery(text_sentinel.len(), true);
            crate::session::log_command_delivery(text_sentinel.len(), false);
            crate::session::dialog::log_command_confirmation(text_sentinel.len(), true);
            crate::session::dialog::log_url_form(text_sentinel.len());
            crate::session::dialog::log_dialog_form(
                text_sentinel.len(), crate::session::dialog::DialogType::Notice, 2,
            );
            crate::translator::protocol::bedrock::filter_text::log_anvil_rename(
                text_sentinel.len(), text_sentinel.len(),
            );
            crate::translator::protocol::bedrock::filter_text::log_filter_text_approved(text_sentinel.len());
            crate::translator::protocol::java::show_dialog_game::log_invalid_game_dialog();
            crate::translator::protocol::java::inventory::open_screen::log_open_screen(
                1, 2, text_sentinel.len(),
            );
            crate::translator::level::block::entity::log_skull_profile(text_sentinel.len());
            crate::translator::protocol::java::scoreboard::set_display_objective::log_display_objective(
                "sidebar", text_sentinel.len(), false,
            );
            crate::translator::protocol::java::show_dialogue_configuration::log_invalid_configuration_dialog();
            crate::session::dialog::log_unavailable_dialog_key(text_sentinel.len());
            crate::session::dialog::log_opening_dialog("notice", text_sentinel.len());
            crate::session::dialog::log_inline_dialog_unsupported();
            crate::translator::inventory::base::log_fake_block_inventory((1, 2, 3), text_sentinel.len());
            crate::translator::inventory::chest::single_chest_inventory_translator::log_single_chest_prepare(
                "test", (1, 2, 3), text_sentinel.len(),
            );
            crate::translator::inventory::chest::double_chest_inventory_translator::log_double_chest_prepare(
                "test", (1, 2, 3), Some((4, 5, 6)), text_sentinel.len(),
            );
            crate::translator::protocol::java::inventory::mount_screen_open::log_mount_inventory_opened(
                7, text_sentinel.len(), 8,
            );
            crate::translator::protocol::java::block_entity_data::log_custom_skull(
                policy.detail("Eve"), text_sentinel.len(), true, true,
            );
            crate::translator::protocol::java::tracked_waypoint::log_tracked_waypoint(
                crate::session::cache::WaypointOperation::Track,
                &crate::translator::protocol::java::tracked_waypoint::WaypointData {
                    identity: crate::translator::protocol::java::tracked_waypoint::WaypointIdentity::Id(text_sentinel.to_owned()),
                    icon: Default::default(),
                    payload: Some(crate::translator::protocol::java::tracked_waypoint::WaypointPayload::Vec3i {
                        x: 9_999_991,
                        y: -9_999_992,
                        z: 9_999_993,
                    }),
                },
            );
            crate::translator::protocol::java::scoreboard::set_objective::log_duplicate_objective(text_sentinel.len());
            crate::translator::protocol::java::scoreboard::set_objective::log_objective_packet(
                "add", text_sentinel.len(), text_sentinel.len(),
            );
            crate::translator::protocol::java::scoreboard::set_score::log_score_set(
                policy.detail("Eve"), 1, text_sentinel.len(), text_sentinel.len(),
            );
            crate::translator::protocol::java::scoreboard::reset_score::log_reset_without_objective(
                policy.detail("Eve"), policy.detail("Alex"), text_sentinel.len(),
            );
            crate::translator::protocol::java::scoreboard::reset_score::log_score_reset(
                policy.detail("Eve"), text_sentinel.len(),
            );
        });
        for secret in [proxy_token, remote_text, "2533274791234567", "Eve", "Alex"] {
            assert!(enabled.contains(secret), "enabled production log omitted {secret}");
        }
        assert!(!enabled.contains(packet_sentinel), "packet payload escaped when enabled");
        assert!(!enabled.contains(text_sentinel), "text content escaped when enabled");
        assert!(!enabled.contains("9999991"), "waypoint coordinate escaped when enabled");
        assert!(!enabled.contains("9999992"), "waypoint coordinate escaped when enabled");
        assert!(!enabled.contains("9999993"), "waypoint coordinate escaped when enabled");
        assert!(enabled.contains("Payload=redacted"));
        assert!(enabled.contains("payload=redacted"));
    }

    #[test]
    fn active_bedrock_path_has_no_raw_identity_or_lower_listener_bypass() {
        let handler_source = include_str!("network/connection_handler.rs");
        let handler = handler_source
            .split("#[cfg(test)]")
            .next()
            .expect("connection handler has production source");
        let listener = include_str!("../../bedrock-protocol-rs/src/network/listener.rs");
        let proxy = include_str!("network/netty/proxy/proxy_server_handler.rs");
        let java_login = include_str!("network/java_login_handler.rs");
        let geyser = include_str!("geyser.rs");
        let pending_auth = include_str!("session/pending_auth.rs");
        let uploader = include_str!("skin/uploader.rs");
        let skin_manager = include_str!("skin/manager.rs");
        let downstream = include_str!("network/downstream.rs");
        let java_client = include_str!("../../geyserite-protocol-java/src/client.rs");
        let java_disconnect = include_str!("translator/protocol/java/disconnect.rs");
        let violation = include_str!("translator/protocol/bedrock/packet_violation_warning.rs");
        let player_update = include_str!("translator/protocol/java/player_info_update.rs");
        let player_remove = include_str!("translator/protocol/java/player_info_remove.rs");
        let animate = include_str!("translator/protocol/bedrock/animate.rs");

        assert!(handler.contains("privacy_policy.address(addr)"));
        assert!(include_str!("network/handler.rs").contains("log_inventory_transaction_decode_failure"));
        assert!(!listener.contains("Accepted connection from {}"));
        assert!(proxy.contains("runtime_address(self.proxy_address.expect"));
        assert!(proxy.contains("runtime_detail(parts[2])"));
        assert!(proxy.contains("log_unknown_protocol(crate::privacy::runtime_detail(other))"));
        assert!(java_login.contains("privacy_policy.detail(&pkt.reason)"));
        assert!(java_login.contains("privacy_policy.detail(&pkt.username)"));
        assert!(geyser.contains("self.privacy_policy.detail(bedrock_username)"));
        assert!(pending_auth.contains("self.privacy_policy.detail(user_key)"));
        assert!(uploader.contains("runtime_detail(&response.xuid)"));
        assert!(!uploader.contains("detail(&response.xuid).to_string()"));
        assert!(skin_manager.contains("runtime_detail(&skin.skin_id)"));
        assert!(downstream.contains("Payload=redacted"));
        assert!(!downstream.contains("runtime_debug"));
        assert!(include_str!("network/handler.rs").contains("payload=redacted"));
        assert!(java_client.contains("payload=redacted"));
        assert!(java_disconnect.contains("runtime_detail(&packet.reason)"));
        assert!(violation.contains("runtime_detail(&packet.context)"));
        assert!(player_update.contains("runtime_detail(&uuid)"));
        assert!(player_remove.contains("runtime_detail(uuid)"));
        assert!(animate.contains("privacy_policy().detail(&session.username())"));
        assert!(geyser.contains("self.privacy_policy.update(config.log_player_ip_addresses)"));
        assert!(include_str!("privacy.rs").contains("panic::set_hook"));
    }

    #[test]
    fn production_log_argument_audit_closes_player_controlled_content_paths() {
        // This is deliberately a narrow, deterministic source audit over the production
        // logging boundaries that have historically accepted packet fields.  Captured-log
        // tests above exercise the helpers; these assertions make a new direct interpolation
        // of a packet title/name/NBT/JSON value, identity, address, or payload fail review.
        let audit = [
            (
                "skull profile",
                include_str!("translator/level/block/entity/skull.rs"),
                "log_skull_profile(name.len())",
                "Skull profile name: {}",
            ),
            (
                "display objective",
                include_str!("translator/protocol/java/scoreboard/set_display_objective.rs"),
                "log_display_objective(position, packet.name.len(), packet.name.is_empty())",
                "packet.name)",
            ),
            (
                "configuration dialog NBT",
                include_str!("translator/protocol/java/show_dialogue_configuration.rs"),
                "log_invalid_configuration_dialog()",
                "Failed to parse ShowDialogConfiguration dialog:",
            ),
            (
                "dialog manager title",
                include_str!("session/dialog/manager.rs"),
                "log_opening_dialog(dialog.dialog_type, dialog.title.len())",
                "Opening dialog: {:?}",
            ),
            (
                "inline dialog JSON",
                include_str!("session/dialog/action.rs"),
                "log_inline_dialog_unsupported()",
                "Inline dialog not yet supported: {:?}",
            ),
            (
                "base inventory title",
                include_str!("translator/inventory/base.rs"),
                "log_fake_block_inventory(position, inventory.title().len())",
                "for {}",
            ),
            (
                "single chest title",
                include_str!("translator/inventory/chest/single_chest_inventory_translator.rs"),
                "inventory.title().len()",
                "with title {}",
            ),
            (
                "double chest title",
                include_str!("translator/inventory/chest/double_chest_inventory_translator.rs"),
                "inventory.title().len()",
                "with title {}",
            ),
            (
                "mount inventory nametag",
                include_str!("translator/protocol/java/inventory/mount_screen_open.rs"),
                "log_mount_inventory_opened(packet.entity_id, nametag.len(), slot_count)",
                "nametag {}",
            ),
        ];

        for (name, source, required_safe_boundary, forbidden_raw_interpolation) in audit {
            let production = source
                .split("#[cfg(test)]")
                .next()
                .expect("source split is always present");
            assert!(
                production.contains(required_safe_boundary),
                "{name} no longer uses its reviewed metadata-only boundary"
            );
            assert!(
                !production.contains(forbidden_raw_interpolation),
                "{name} reintroduced a raw player-controlled log interpolation"
            );
        }

        // Consolidated allowlisted scanner for the remaining active Bedrock-session
        // boundaries. A sensitive token in a tracing invocation is acceptable only when it
        // has been deferred to the runtime policy or reduced to fixed metadata/length. This
        // intentionally covers packet string/NBT/JSON values, player lists/identities, and
        // addresses rather than non-player server bind/backend configuration diagnostics.
        fn tracing_invocations(source: &str) -> Vec<&str> {
            let mut invocations = Vec::new();
            let mut offset = 0;
            while let Some(start) = source[offset..].find("tracing::") {
                let start = offset + start;
                let macro_start = start + "tracing::".len();
                let Some(open) = source[macro_start..].find("!(") else { break };
                let open = macro_start + open;
                if !source[macro_start..open]
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_')
                {
                    offset = macro_start;
                    continue;
                }
                let open = open + 1;
                let bytes = source.as_bytes();
                let mut depth = 0usize;
                let mut quoted = false;
                let mut escaped = false;
                let mut end = bytes.len();
                for index in open..bytes.len() {
                    let byte = bytes[index];
                    if quoted {
                        if escaped {
                            escaped = false;
                        } else if byte == b'\\' {
                            escaped = true;
                        } else if byte == b'\"' {
                            quoted = false;
                        }
                        continue;
                    }
                    match byte {
                        b'\"' => quoted = true,
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                end = index + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                invocations.push(&source[start..end]);
                offset = end;
            }
            invocations
        }

        fn without_string_literals(invocation: &str) -> String {
            let mut result = String::with_capacity(invocation.len());
            let mut quoted = false;
            let mut escaped = false;
            for character in invocation.chars() {
                if quoted {
                    if escaped {
                        escaped = false;
                    } else if character == '\\' {
                        escaped = true;
                    } else if character == '"' {
                        quoted = false;
                    }
                } else if character == '"' {
                    quoted = true;
                } else {
                    result.push(character);
                }
            }
            result
        }

        let sensitive_tokens = [
            "packet.name", "packet.title", "packet.message", "packet.command", "packet.form",
            "packet.players", "packet.reason", "serde_json", "nbt", "NBT", "dialog.title",
            "inventory.title()", "nametag", "inline", ".username()", "bedrock_username",
            "uuid", "UUID", "xuid", "XUID", "SocketAddr", "addr", "address",
        ];
        let allowlisted_reductions = [
            "runtime_detail", "runtime_address", "privacy_policy.address", "policy.address",
            "Payload=redacted", "payload=redacted", "content=redacted", "_len", "_count",
        ];
        let classified_sources = [
            ("connection address", include_str!("network/connection_handler.rs")),
            ("HAProxy address", include_str!("network/netty/proxy/proxy_server_handler.rs")),
            ("downstream packet", include_str!("network/downstream.rs")),
            ("Java login identity", include_str!("network/java_login_handler.rs")),
            ("skin uploader identity", include_str!("skin/uploader.rs")),
            ("skin manager identity", include_str!("skin/manager.rs")),
            ("player update identity", include_str!("translator/protocol/java/player_info_update.rs")),
            ("player removal identity", include_str!("translator/protocol/java/player_info_remove.rs")),
        ];
        for (name, source) in classified_sources {
            let production = source.split("#[cfg(test)]").next().unwrap();
            for invocation in tracing_invocations(production) {
                let arguments = without_string_literals(invocation);
                if sensitive_tokens.iter().any(|token| arguments.contains(token)) {
                    let constrained_helper = name == "skin uploader identity"
                        && production.contains("PrivacySafeDisplay");
                    assert!(
                        constrained_helper
                            || allowlisted_reductions.iter().any(|safe| arguments.contains(safe)),
                        "{name} has a sensitive tracing argument outside the privacy allowlist: {invocation}"
                    );
                }
            }
        }
    }

    #[test]
    fn panic_hook_child_case() {
        if let Some(mode) = std::env::var_os("GEYSERITE_PRIVACY_PANIC_CHILD") {
            install_panic_hook(Arc::new(PrivacyPolicy::new(mode == "enabled")));
            panic!("203.0.113.42:19132 Alex xuid=2533274791234567");
        }
    }

    fn panic_child_stderr(mode: &str) -> String {
        let output = Command::new(std::env::current_exe().expect("test executable path"))
            .args(["privacy::tests::panic_hook_child_case", "--exact", "--nocapture"])
            .env("GEYSERITE_PRIVACY_PANIC_CHILD", mode)
            .output()
            .expect("spawn child test process");
        assert!(!output.status.success(), "child must panic");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    #[test]
    fn panic_hook_redacts_child_stderr() {
        let stderr = panic_child_stderr("disabled");

        assert!(stderr.contains("player details withheld"));
        assert!(!stderr.contains("203.0.113.42"));
        assert!(!stderr.contains("2533274791234567"));
        assert!(!stderr.contains("Alex"));
    }

    #[test]
    fn panic_hook_preserves_detail_when_enabled() {
        let stderr = panic_child_stderr("enabled");

        assert!(stderr.contains("203.0.113.42:19132"));
        assert!(stderr.contains("2533274791234567"));
        assert!(stderr.contains("Alex"));
    }
}
