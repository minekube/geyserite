# Packet Capture Performance Fix

## Problem

User's Bedrock client got stuck on loading screen and eventually timed out. Analysis identified packet capture system as the most likely cause of interference.

## Root Cause

The packet capture system had several performance issues:

1. **Excessive INFO logging** - Logged every packet operation at INFO level
   - `recorder.rs`: Logged every packet capture with full details
   - `writer.rs`: Logged every writer task operation (waiting, receiving, serializing, writing)
   - `handler.rs`: Logged before every packet capture hook
   - This created significant I/O overhead, especially with hundreds of packets

2. **Per-packet disk flush** - Flushed to disk after EVERY packet write
   - `writer.rs:134`: Called `writer.flush()` after each packet
   - Very inefficient for high packet rates (710+ packets in first second)
   - Could cause disk I/O bottleneck

3. **Missing tokio feature** - `io-util` feature not enabled in Cargo.toml
   - Required for `AsyncWriteExt` and `BufWriter`

## Changes Made

### 1. Disabled Packet Capture (config-rust.yml)

```yaml
advanced:
  packet-capture:
    enabled: false  # Changed from true
```

This allows user to test immediately without packet capture interference.

### 2. Fixed Performance Issues

**crates/geyserite-debug/src/recorder.rs:**
- Removed INFO log for every packet capture
- Removed counter logging (just increment atomically)

**crates/geyserite-debug/src/writer.rs:**
- Removed all excessive INFO logging from writer task
- Changed from per-packet flush to periodic flush (every 100 packets)
- Kept DEBUG logs for task lifecycle events
- Kept ERROR logs for actual failures

**crates/geyserite-core/src/network/handler.rs:**
- Removed INFO log before packet capture hook
- Removed WARN log for missing recorder

**crates/geyserite-debug/Cargo.toml:**
- Added `io-util` feature to tokio dependency

## Testing Instructions

### Step 1: Test Without Packet Capture

1. Restart Geyserite with the updated config:
   ```bash
   cargo run -p geyserite-standalone -- --config config-rust.yml
   ```

2. Connect from iOS client

3. **Expected result:**
   - Client should load past "Creating world" screen
   - Client should enter game world
   - Client should send `SetLocalPlayerAsInitialized` packet
   - Client can move and interact

4. **If still broken:**
   - Issue is NOT packet capture interference
   - Proceed to deeper protocol analysis (see plan Step 2-4)

5. **If it works:**
   - Packet capture was the problem
   - Proceed to Step 2

### Step 2: Test With Fixed Packet Capture

1. Re-enable packet capture in `config-rust.yml`:
   ```yaml
   advanced:
     packet-capture:
       enabled: true
   ```

2. Restart Geyserite

3. Connect from iOS client

4. **Expected result:**
   - Should still work (no interference from optimized capture)
   - Packets captured to `captures/` directory
   - Much less logging noise

5. **If broken again:**
   - Capture system still has issues
   - May need further optimization or different approach

## Performance Improvements

**Before:**
- INFO log for EVERY packet operation (capture, wait, receive, serialize, write)
- Disk flush after EVERY packet write
- For 710 packets in first second: ~3550 log lines + 710 disk flushes

**After:**
- No INFO logs for normal packet operations
- Disk flush every 100 packets
- For 710 packets: ~7 disk flushes, minimal logging

**Estimated overhead reduction:** ~90%

## Next Steps

### If Test Passes (Client Connects Successfully)

✅ Problem solved! The packet capture interference was blocking the connection.

Close this issue and document that packet capture should use the optimized version.

### If Test Fails (Client Still Stuck)

The issue is deeper in the protocol implementation. Investigate:

1. **Packet order issues** (plan Step 2)
   - Compare full packet sequence with Java Geyser
   - Look for `ChangeDimension`, `Respawn` timing
   - Check chunk sending order

2. **Malformed packet data** (plan Step 3)
   - Deep packet inspection
   - Compare field values with Java Geyser
   - Check coordinates, dimension IDs, NBT data

3. **Missing critical packet** (plan Step 4)
   - Identify what client is waiting for
   - Check against Java Geyser's sequence

## Files Modified

- `config-rust.yml` - Disabled packet capture for testing
- `crates/geyserite-debug/src/recorder.rs` - Removed excessive logging
- `crates/geyserite-debug/src/writer.rs` - Batch flushing, reduced logging
- `crates/geyserite-core/src/network/handler.rs` - Removed capture hook logging
- `crates/geyserite-debug/Cargo.toml` - Added io-util feature

## Verification

Compilation check passed:
```bash
cargo check --workspace
# Result: Success with only pre-existing warnings
```
