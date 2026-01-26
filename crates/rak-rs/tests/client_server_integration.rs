//! Integration test to verify rak-rs client can connect to rak-rs server
//!
//! This test ensures the basic client-server handshake works with tokio.
//! It validates the fix for the "Socket is already connected" (error 56) issue
//! on macOS/BSD where send_to() fails on connected UDP sockets.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rak_rs::client::Client;
use rak_rs::mcpe::motd::{Gamemode, Motd};
use rak_rs::server::Listener;

/// Test that a rak-rs client can successfully connect to a rak-rs server
#[tokio::test]
async fn test_client_connects_to_server() {
    // Use a fixed port (high enough to avoid common conflicts)
    let port = 19199;
    let server_addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

    // Start the server
    let mut server = Listener::bind(server_addr)
        .await
        .expect("Failed to bind server");

    // Configure server MOTD
    server.motd = Motd {
        edition: "MCPE".to_string(),
        name: "Test Server".to_string(),
        sub_name: "Integration Test".to_string(),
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

    // Start the server
    server.start().await.expect("Failed to start server");

    // Shared state to coordinate client/server
    let client_done = Arc::new(AtomicBool::new(false));
    let client_done_server = client_done.clone();
    let server_accepted = Arc::new(AtomicBool::new(false));
    let server_accepted_client = server_accepted.clone();

    // Spawn a task to accept the connection and keep it alive
    let accept_handle = tokio::spawn(async move {
        let result = tokio::time::timeout(Duration::from_secs(30), server.accept()).await;
        match result {
            Ok(Ok(mut conn)) => {
                server_accepted_client.store(true, Ordering::SeqCst);

                // Keep connection alive until client is done
                while !client_done_server.load(Ordering::SeqCst) {
                    // Try to receive, ignore result - just keep connection alive
                    match tokio::time::timeout(Duration::from_millis(100), conn.recv()).await {
                        Ok(Ok(_packet)) => {
                            // Got a packet, connection is alive
                        }
                        _ => {
                            // Timeout or error, check if client done
                            tokio::time::sleep(Duration::from_millis(50)).await;
                        }
                    }
                }
                true
            }
            Ok(Err(_)) => false,
            Err(_) => false,
        }
    });

    // Give the server a moment to start accepting
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Create and connect client
    // RakNet version 11 is standard for MCPE, MTU 576 is minimum safe value
    let mut client = Client::new(11, 576);

    let connect_result =
        tokio::time::timeout(Duration::from_secs(30), client.connect(server_addr)).await;

    match connect_result {
        Ok(Ok(())) => {
            // Verify we can get state
            let state = client.get_state().await;
            assert!(
                state.is_connected(),
                "Client should be in connected state, got: {:?}",
                state
            );

            // Verify server accepted
            assert!(
                server_accepted.load(Ordering::SeqCst),
                "Server should have accepted the connection"
            );

            // Signal done and close client
            client_done.store(true, Ordering::SeqCst);
            client.close().await;
        }
        Ok(Err(e)) => {
            client_done.store(true, Ordering::SeqCst);
            panic!("Client connection failed: {:?}", e);
        }
        Err(_) => {
            client_done.store(true, Ordering::SeqCst);
            panic!("Client connection timeout");
        }
    }

    // Wait for server accept task
    let server_task_result = tokio::time::timeout(Duration::from_secs(5), accept_handle)
        .await
        .expect("Server task timeout")
        .expect("Server task panicked");

    assert!(
        server_task_result,
        "Server should have accepted the connection"
    );
}
