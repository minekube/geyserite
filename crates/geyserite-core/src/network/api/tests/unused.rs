//! What the hooks cost while no extension handles packets, which is always for most servers

use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::ProtocolState;
use tokio::net::TcpListener;

use super::*;
use crate::network::DownstreamSession;
use crate::test_allocator::allocations;

#[tokio::test]
async fn packets_pass_without_an_allocation_or_a_lock() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
    let session = GeyserSession::shared_for_test().await;
    // Plugin messages are no packets, so they change nothing
    define_xuid(&session).clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();
    assert!(!session.network().has_packet_handlers());

    let data = Bytes::from(vec![5; 100]);
    let is_same = |other: &Bytes| other.as_ptr() == data.as_ptr() && other.len() == data.len();
    let all_hooks = || {
        assert!(is_same(&session.before_bedrock_send(data.clone()).unwrap().unwrap()));
        assert!(is_same(&session.bedrock_packet_received(1, data.clone()).unwrap().1));
        assert!(is_same(
            &session.before_java_send(ProtocolState::Game, RawPacket::new(1, data.clone())).unwrap().unwrap().data
        ));
        assert!(is_same(&session.java_packet_received(&downstream, RawPacket::new(1, data.clone())).unwrap().data));
    };
    drop(data.clone()); // The first clone of these bytes allocates

    // The hooks would wait forever if they needed one of these
    let _registrations = session.network().lock_for_test();
    let _upstream = session.upstream().write();
    let _downstream = session.downstream().write();
    assert_eq!(allocations(|| drop(std::hint::black_box(Box::new(1)))), 1, "the allocator counts");
    assert_eq!(allocations(all_hooks), 0);
}
