//! Tests for large packet handling and fragmentation
//!
//! These tests verify that rak-rs correctly handles large packets that
//! need to be split into multiple fragments. This is critical for
//! Minecraft Bedrock where the Login packet can be ~500KB+.
//!
//! Test-Driven Development (TDD) for the LostConnection issue.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rak_rs::client::Client;
use rak_rs::mcpe::motd::{Gamemode, Motd};
use rak_rs::protocol::reliability::Reliability;
use rak_rs::server::Listener;

/// Test that large packets are correctly fragmented and sent
#[tokio::test]
async fn test_send_large_packet() {
    let port = 19200;
    let server_addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

    // Start the server
    let mut server = Listener::bind(server_addr)
        .await
        .expect("Failed to bind server");

    server.motd = Motd {
        edition: "MCPE".to_string(),
        name: "Large Packet Test".to_string(),
        sub_name: "Fragment Test".to_string(),
        player_count: 0,
        player_max: 10,
        protocol: 671,
        version: "1.21.0".to_string(),
        gamemode: Gamemode::Survival,
        server_guid: 12345,
        port: Some(port.to_string()),
        ipv6_port: None,
        nintendo_limited: None,
    };

    server.start().await.expect("Failed to start server");

    let packet_received = Arc::new(AtomicBool::new(false));
    let packet_received_server = packet_received.clone();
    let received_size = Arc::new(AtomicUsize::new(0));
    let received_size_server = received_size.clone();
    let client_done = Arc::new(AtomicBool::new(false));
    let client_done_server = client_done.clone();

    // Server task to receive the large packet
    let server_handle = tokio::spawn(async move {
        match tokio::time::timeout(Duration::from_secs(30), server.accept()).await {
            Ok(Ok(mut conn)) => {
                // Try to receive the large packet
                while !client_done_server.load(Ordering::SeqCst) {
                    match tokio::time::timeout(Duration::from_millis(500), conn.recv()).await {
                        Ok(Ok(packet)) => {
                            received_size_server.store(packet.len(), Ordering::SeqCst);
                            packet_received_server.store(true, Ordering::SeqCst);
                        }
                        Ok(Err(_)) => break,
                        Err(_) => continue,
                    }
                }
                true
            }
            _ => false,
        }
    });

    tokio::time::sleep(Duration::from_millis(100)).await;

    // Create and connect client
    let mut client = Client::new(11, 1492); // Larger MTU for efficiency

    client
        .connect(server_addr)
        .await
        .expect("Failed to connect");

    // Create a large packet similar to Login packet size
    let large_packet_size = 100_000; // 100KB, larger than MTU
    let large_packet = vec![0xFE_u8; large_packet_size];

    // Send the large packet
    let send_result = client.send(&large_packet, Reliability::ReliableOrd, 0).await;
    assert!(send_result.is_ok(), "Failed to send large packet: {:?}", send_result);

    // Wait for server to receive
    tokio::time::sleep(Duration::from_secs(2)).await;

    // Signal done
    client_done.store(true, Ordering::SeqCst);

    // Check results
    let received = packet_received.load(Ordering::SeqCst);
    let size = received_size.load(Ordering::SeqCst);

    client.close().await;
    let _ = server_handle.await;

    assert!(received, "Server should have received the large packet");
    assert_eq!(
        size, large_packet_size,
        "Received packet size should match sent size"
    );
}

/// Test sending multiple large packets in sequence
#[tokio::test]
async fn test_send_multiple_large_packets() {
    let port = 19201;
    let server_addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

    let mut server = Listener::bind(server_addr)
        .await
        .expect("Failed to bind server");

    server.motd = Motd {
        edition: "MCPE".to_string(),
        name: "Multi-Packet Test".to_string(),
        sub_name: "".to_string(),
        player_count: 0,
        player_max: 10,
        protocol: 671,
        version: "1.21.0".to_string(),
        gamemode: Gamemode::Survival,
        server_guid: 12345,
        port: Some(port.to_string()),
        ipv6_port: None,
        nintendo_limited: None,
    };

    server.start().await.expect("Failed to start server");

    let packets_received = Arc::new(AtomicUsize::new(0));
    let packets_received_server = packets_received.clone();
    let client_done = Arc::new(AtomicBool::new(false));
    let client_done_server = client_done.clone();

    let server_handle = tokio::spawn(async move {
        match tokio::time::timeout(Duration::from_secs(30), server.accept()).await {
            Ok(Ok(mut conn)) => {
                while !client_done_server.load(Ordering::SeqCst) {
                    match tokio::time::timeout(Duration::from_millis(500), conn.recv()).await {
                        Ok(Ok(_)) => {
                            packets_received_server.fetch_add(1, Ordering::SeqCst);
                        }
                        Ok(Err(_)) => break,
                        Err(_) => continue,
                    }
                }
            }
            _ => {}
        }
    });

    tokio::time::sleep(Duration::from_millis(100)).await;

    let mut client = Client::new(11, 1492);
    client
        .connect(server_addr)
        .await
        .expect("Failed to connect");

    // Send 5 large packets
    let num_packets = 5;
    let packet_size = 50_000;

    for i in 0..num_packets {
        let packet = vec![(i as u8).wrapping_add(0x10); packet_size];
        let send_result = client.send(&packet, Reliability::ReliableOrd, 0).await;
        assert!(
            send_result.is_ok(),
            "Failed to send packet {}: {:?}",
            i,
            send_result
        );
        // Small delay between packets
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // Wait for server to receive all
    tokio::time::sleep(Duration::from_secs(3)).await;

    client_done.store(true, Ordering::SeqCst);
    client.close().await;
    let _ = server_handle.await;

    let received = packets_received.load(Ordering::SeqCst);
    assert!(
        received >= num_packets,
        "Should have received at least {} packets, got {}",
        num_packets, received
    );
}

/// Test that connection stays alive after receiving large packets
#[tokio::test]
async fn test_connection_survives_large_packet_exchange() {
    let port = 19202;
    let server_addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

    let mut server = Listener::bind(server_addr)
        .await
        .expect("Failed to bind server");

    server.motd = Motd {
        edition: "MCPE".to_string(),
        name: "Connection Survival Test".to_string(),
        sub_name: "".to_string(),
        player_count: 0,
        player_max: 10,
        protocol: 671,
        version: "1.21.0".to_string(),
        gamemode: Gamemode::Survival,
        server_guid: 12345,
        port: Some(port.to_string()),
        ipv6_port: None,
        nintendo_limited: None,
    };

    server.start().await.expect("Failed to start server");

    let connection_alive = Arc::new(AtomicBool::new(false));
    let connection_alive_server = connection_alive.clone();
    let client_done = Arc::new(AtomicBool::new(false));
    let client_done_server = client_done.clone();

    let server_handle = tokio::spawn(async move {
        match tokio::time::timeout(Duration::from_secs(30), server.accept()).await {
            Ok(Ok(mut conn)) => {
                // Receive the large packet first
                match tokio::time::timeout(Duration::from_secs(5), conn.recv()).await {
                    Ok(Ok(_)) => {
                        // Large packet received, now send a small response
                        let response = vec![0x01, 0x02, 0x03, 0x04];
                        if conn.send(&response, true).await.is_ok() {
                            connection_alive_server.store(true, Ordering::SeqCst);
                        }
                    }
                    _ => {}
                }

                // Keep connection alive
                while !client_done_server.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
            _ => {}
        }
    });

    tokio::time::sleep(Duration::from_millis(100)).await;

    let mut client = Client::new(11, 1492);
    client
        .connect(server_addr)
        .await
        .expect("Failed to connect");

    // Send large packet (simulating Login)
    let large_packet = vec![0xFE; 100_000];
    client
        .send(&large_packet, Reliability::ReliableOrd, 0)
        .await
        .expect("Failed to send large packet");

    // Try to receive response
    let response_received = match tokio::time::timeout(Duration::from_secs(5), client.recv()).await
    {
        Ok(Ok(response)) => response.len() > 0,
        _ => false,
    };

    // Verify connection state
    let state = client.get_state().await;
    let is_connected = state.is_connected();

    client_done.store(true, Ordering::SeqCst);
    client.close().await;
    let _ = server_handle.await;

    assert!(
        connection_alive.load(Ordering::SeqCst),
        "Server should have been able to send response after receiving large packet"
    );
    assert!(
        response_received || is_connected,
        "Client should either receive response or still be connected"
    );
}

/// Simulate the Minecraft login flow with large Login packet
#[tokio::test]
async fn test_minecraft_login_simulation() {
    let port = 19203;
    let server_addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

    let mut server = Listener::bind(server_addr)
        .await
        .expect("Failed to bind server");

    server.motd = Motd {
        edition: "MCPE".to_string(),
        name: "MC Login Simulation".to_string(),
        sub_name: "".to_string(),
        player_count: 0,
        player_max: 10,
        protocol: 671,
        version: "1.21.0".to_string(),
        gamemode: Gamemode::Survival,
        server_guid: 12345,
        port: Some(port.to_string()),
        ipv6_port: None,
        nintendo_limited: None,
    };

    server.start().await.expect("Failed to start server");

    let packets_exchanged = Arc::new(AtomicUsize::new(0));
    let packets_exchanged_server = packets_exchanged.clone();
    let client_done = Arc::new(AtomicBool::new(false));
    let client_done_server = client_done.clone();

    // Server simulates Geyserite behavior
    let server_handle = tokio::spawn(async move {
        match tokio::time::timeout(Duration::from_secs(30), server.accept()).await {
            Ok(Ok(mut conn)) => {
                while !client_done_server.load(Ordering::SeqCst) {
                    match tokio::time::timeout(Duration::from_millis(500), conn.recv()).await {
                        Ok(Ok(packet)) => {
                            packets_exchanged_server.fetch_add(1, Ordering::SeqCst);

                            // Echo back a response for each received packet
                            // This simulates PlayStatus, ResourcePacksInfo, etc.
                            let response = vec![packet[0]; 100];
                            let _ = conn.send(&response, true).await;
                        }
                        Ok(Err(_)) => break,
                        Err(_) => continue,
                    }
                }
            }
            _ => {}
        }
    });

    tokio::time::sleep(Duration::from_millis(100)).await;

    let mut client = Client::new(11, 1492);
    client
        .connect(server_addr)
        .await
        .expect("Failed to connect");

    // Step 1: Send RequestNetworkSettings (small packet)
    let request_network_settings = vec![0xFE, 0x06, 0xC1, 0x01, 0x00, 0x00, 0x03, 0x82];
    client
        .send(&request_network_settings, Reliability::ReliableOrd, 0)
        .await
        .expect("Failed to send RequestNetworkSettings");

    // Step 2: Receive NetworkSettings response
    let response = tokio::time::timeout(Duration::from_secs(2), client.recv()).await;
    assert!(
        response.is_ok(),
        "Should receive NetworkSettings response"
    );

    // Step 3: Send Login (large packet, ~30KB compressed)
    let login_packet = vec![0x01_u8; 30_000];
    client
        .send(&login_packet, Reliability::ReliableOrd, 0)
        .await
        .expect("Failed to send Login packet");

    // Step 4: Try to receive responses (PlayStatus, etc.)
    let mut responses_received = 0;
    for _ in 0..5 {
        match tokio::time::timeout(Duration::from_secs(1), client.recv()).await {
            Ok(Ok(_)) => responses_received += 1,
            _ => break,
        }
    }

    // Step 5: Check connection is still alive
    let state = client.get_state().await;
    let is_connected = state.is_connected();

    client_done.store(true, Ordering::SeqCst);
    client.close().await;
    let _ = server_handle.await;

    let total_exchanged = packets_exchanged.load(Ordering::SeqCst);

    assert!(
        total_exchanged >= 2,
        "Should have exchanged at least 2 packets (RequestNetworkSettings + Login), got {}",
        total_exchanged
    );
    assert!(
        responses_received >= 1,
        "Should have received at least 1 response after Login, got {}",
        responses_received
    );
    assert!(is_connected, "Connection should still be alive after login flow");
}
