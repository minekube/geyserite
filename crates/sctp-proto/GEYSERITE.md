# Our copy of sctp-proto

This is release 0.10.9 of <https://github.com/algesten/sctp-proto> (commit
2f930d1071622adce51c592a71c010eb6c619231, MIT or Apache-2.0) as published on crates.io, without what a
build does not need. `[patch.crates-io]` in the workspace makes str0m use it.

Changed here:

- The queues of what is sent give back their room. They kept as much as a join needs until the player left.
- They shrink to 4 entries, and the ones for received messages shrink too.
- After a timeout lost data is sent again as the window allows (RFC 9260, 7.2.1 and 7.2.3), which grows with each
  answer. str0m asks until nothing comes, and each time the whole window was free, so everything went out at once.
- The shortest time until something is sent again is 400 ms instead of 1000, as in `NetherNetNative` of
  Cloudburst Network and in the client.
- `TransportStats` says how an association is doing, with counters for what was sent again and for gaps the peer
  reported. str0m keeps its association to itself, so `observe_timeout` gives the statistics to whoever calls str0m.

It is no member of the workspace. Its tests: `cargo test --manifest-path crates/sctp-proto/Cargo.toml`

It can go once a release has these changes, or an option for them.
