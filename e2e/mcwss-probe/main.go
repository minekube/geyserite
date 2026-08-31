// mcwss-probe is a real-device diagnostic tool for Geyserite: it runs a
// Minecraft Bedrock Edition websocket server (github.com/sandertv/mcwss,
// implementing the same client-side `/connect`/`/wsserver` protocol used by
// Code Connection/MakeCode) and logs every event the connected client sends,
// with a focus on movement/fall telemetry.
//
// Unlike e2e/gophertunnel-probe (a synthetic protocol client that verifies
// Geyserite's own wire-format correctness), this tool observes a REAL
// Minecraft client - including a real phone - live, without any screen
// automation or virtual machine. It cannot send working commands to a
// Geyserite/Paper-backed session (command execution over this protocol
// requires cheats enabled on the world the player is currently in, which a
// Bedrock client connected through Geyserite generally isn't), but per the
// protocol's own documented behavior, *events* keep flowing after joining a
// server even when commands stop working - which is exactly what this tool
// needs: PlayerTravelled events carry a TravelMethodType (walking, falling,
// swimming, etc.) and per-event average position/distance-travelled data,
// pushed automatically by the client with no server-side permission needed.
//
// Usage:
//  1. On the real device, start (or already be in) a single-player world
//     with cheats enabled, and run:
//     /connect <this-machine's-LAN-IP>:8000/ws
//     (or /wsserver <ip>:8000/ws - same effect)
//  2. The websocket connection persists across leaving that world and
//     joining a Geyserite/Paper server - so now join the real Geyserite
//     server as usual.
//  3. This tool prints every event live to stderr, and a structured JSONL
//     event log to the run directory, so a "TravelFalling" event (or a
//     wide health/position jump) right after spawn is easy to spot.
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"log"
	"os"
	"time"

	"github.com/sandertv/mcwss"
	"github.com/sandertv/mcwss/protocol/event"
)

func main() {
	addr := flag.String("addr", ":8000", "address to listen for the Bedrock client's /connect on")
	logPath := flag.String("log", "", "path to write a JSONL event log (default: stderr only)")
	flag.Parse()

	var logFile *os.File
	if *logPath != "" {
		f, err := os.Create(*logPath)
		if err != nil {
			log.Fatalf("open log file: %v", err)
		}
		logFile = f
		defer logFile.Close()
	}

	start := time.Now()
	writeEvent := func(kind string, data interface{}) {
		elapsed := time.Since(start).Round(time.Millisecond)
		payload, _ := json.Marshal(data)
		fmt.Printf("[%s] %s %s\n", elapsed, kind, string(payload))
		if logFile != nil {
			rec := map[string]interface{}{
				"t":    elapsed.String(),
				"kind": kind,
				"data": data,
			}
			b, _ := json.Marshal(rec)
			logFile.Write(b)
			logFile.Write([]byte("\n"))
		}
	}

	fmt.Printf("mcwss-probe listening on %s - on the real device run:\n", *addr)
	fmt.Printf("  /connect <this-machine-LAN-IP>%s/ws\n", *addr)
	fmt.Printf("(needs a single-player world with cheats on to issue the command;\n")
	fmt.Printf(" the connection then persists when you join the Geyserite server)\n\n")

	server := mcwss.NewServer(&mcwss.Config{Address: *addr, HandlerPattern: "/ws"})

	server.OnConnection(func(player *mcwss.Player) {
		writeEvent("connected", map[string]string{"player": player.Name()})

		player.OnWorldLoaded(func(e *event.WorldLoaded) {
			writeEvent("world_loaded", e)
		})
		player.OnStartWorld(func(e *event.StartWorld) {
			writeEvent("start_world", e)
		})
		player.OnTeleported(func(e *event.PlayerTeleported) {
			writeEvent("teleported", e)
		})
		player.OnTransform(func(e *event.PlayerTransform) {
			writeEvent("transform", e)
		})
		player.OnTravelled(func(e *event.PlayerTravelled) {
			kind := "travelled"
			if e.TravelMethodType == event.TravelFalling {
				kind = "travelled_FALLING"
			}
			writeEvent(kind, map[string]interface{}{
				"travel_method":     e.TravelMethodType,
				"has_relevant_buff": e.HasRelevantBuff,
				"is_underwater":     e.IsUnderwater,
				"measurements":      e.Measurements(),
			})
		})
		player.OnPlayerMessage(func(e *event.PlayerMessage) {
			writeEvent("player_message", e)
		})
		player.OnVehicleExited(func(e *event.VehicleExited) {
			writeEvent("vehicle_exited", e)
		})
		player.OnMobKilled(func(e *event.MobKilled) {
			writeEvent("mob_killed", e)
		})
	})

	server.OnDisconnection(func(player *mcwss.Player) {
		writeEvent("disconnected", map[string]string{"player": player.Name()})
	})

	if err := server.Run(); err != nil {
		log.Fatal(err)
	}
}
