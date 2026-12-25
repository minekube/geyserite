package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

func TestScenarioResultIsBoundedAndCurrentProtocol(t *testing.T) {
	// The probe is an independent, real Bedrock protocol proof, not merely a
	// self-consistent fixture. Keep its pinned gophertunnel dependency on the
	// negotiated Geyserite protocol and Minecraft release.
	if protocol.CurrentProtocol != 2169 || protocol.CurrentVersion != "1.26.45" {
		t.Fatalf("unexpected gophertunnel protocol: got %d (%s), want 2169 (1.26.45)", protocol.CurrentProtocol, protocol.CurrentVersion)
	}

	path := filepath.Join(t.TempDir(), "result.json")
	r := NewScenarioResult(scenarioBasicActions)
	r.Pass("spawn_contract")
	r.Pass("basic_actions")
	r.Action("marker_command")
	r.Fail("example_failure")
	if err := r.Write(path); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var decoded ScenarioResult
	if err := json.Unmarshal(b, &decoded); err != nil {
		t.Fatal(err)
	}
	if decoded.Protocol != protocol.CurrentProtocol || decoded.Schema != "geyserite.e2e-result-v1" {
		t.Fatal("result contract changed")
	}

	// Scenario results are CI artifacts, so their JSON shape is a privacy
	// boundary. Assert both the emitted object and all serialisable struct
	// fields exactly: adding a player identity, address, coordinates or raw
	// error field must fail this test rather than silently appearing in output.
	want := map[string]struct{}{
		"schema": {}, "v": {}, "bedrock_protocol": {}, "scenario": {},
		"actions": {}, "passed": {}, "failed": {},
	}
	var object map[string]json.RawMessage
	if err := json.Unmarshal(b, &object); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(keys(object), want) {
		t.Fatalf("unexpected result JSON keys: got %v, want %v", keys(object), want)
	}

	serialisable := make(map[string]struct{})
	typeOfResult := reflect.TypeOf(ScenarioResult{})
	for i := 0; i < typeOfResult.NumField(); i++ {
		tag := strings.Split(typeOfResult.Field(i).Tag.Get("json"), ",")[0]
		if tag != "" && tag != "-" {
			serialisable[tag] = struct{}{}
		}
	}
	if !reflect.DeepEqual(serialisable, want) {
		t.Fatalf("ScenarioResult has an unreviewed serialisable field: got %v, want %v", serialisable, want)
	}
}

func keys(object map[string]json.RawMessage) map[string]struct{} {
	result := make(map[string]struct{}, len(object))
	for key := range object {
		result[key] = struct{}{}
	}
	return result
}

func TestSpawnContractRequiresEveryCurrentProtocolMilestone(t *testing.T) {
	r := &Recorder{internal: []minecraft.InternalPacket{
		{Sequence: 1, Name: "StartGame"}, {Sequence: 2, Name: "ChunkRadiusUpdated"}, {Sequence: 3, Name: "LevelChunk"},
	}}
	if err := assertSpawnContract(r); err != nil {
		t.Fatal(err)
	}
	r.internal = r.internal[:2]
	if err := assertSpawnContract(r); err == nil {
		t.Fatal("accepted incomplete spawn contract")
	}
	r.internal = []minecraft.InternalPacket{
		{Sequence: 1, Name: "StartGame"}, {Sequence: 2, Name: "LevelChunk"}, {Sequence: 3, Name: "ChunkRadiusUpdated"},
	}
	if err := assertSpawnContract(r); err == nil {
		t.Fatal("accepted out-of-order spawn contract")
	}
}

func TestMarkerCommandNonceIsBounded(t *testing.T) {
	command, nonce, err := markerCommandWithNonce("run-123")
	if err != nil || command != markerCommand || nonce != "run-123" {
		t.Fatalf("unexpected marker command: %q / %q / %v", command, nonce, err)
	}
	if _, _, err := markerCommandWithNonce("contains space"); err == nil {
		t.Fatal("accepted unsafe marker nonce")
	}
}

// Without the answer Geyserite never confirms a teleport to the Java server.
func TestLatencyPacketsAreAnsweredOnce(t *testing.T) {
	answer := answerTo(&packet.NetworkStackLatency{Timestamp: 7, NeedsResponse: true})
	if want := (&packet.NetworkStackLatency{Timestamp: 7}); !reflect.DeepEqual(answer, want) {
		t.Fatalf("got the answer %+v, want %+v", answer, want)
	}
	for _, pk := range []packet.Packet{&packet.NetworkStackLatency{Timestamp: 7}, &packet.Text{}} {
		if answer := answerTo(pk); answer != nil {
			t.Fatalf("%T needs no answer, but got %+v", pk, answer)
		}
	}
}
