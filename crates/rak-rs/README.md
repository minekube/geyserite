# rak-rs

RakNet for Bedrock clients and servers on Tokio: a port of `transport-raknet` of
[CloudburstMC/Network](https://github.com/CloudburstMC/Network), the library Geyser uses. It began as a
fork of [NetrexMC/RakNet](https://github.com/NetrexMC/RakNet).

- `Listener` serves pings, handshakes and all connections of a server on one socket. `ListenerConfig`
  has its limits: datagrams per address and in total, connections per address, the MTU, cookies against
  spoofed addresses, and PROXY protocol. `ServerHandler` answers pings and turns clients away.
- `Client` finds the largest MTU that gets through and connects to a server.
- `Connection` sends and receives whole messages. A task of its own runs its `Session`, which has all of
  the protocol (reliability, order, splitting, congestion control) and neither a socket nor a clock.
- `proxy_protocol` reads PROXY protocol headers, versions 1 and 2.

The tests in `tests/` run over real UDP sockets.
