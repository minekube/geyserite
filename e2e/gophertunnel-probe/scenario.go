package main

// This file contains the deliberately small, deterministic post-spawn action
// scenario used by the local Paper proof.  It does not emulate a mobile UI or
// assert Xbox behaviour.  Its value is that gophertunnel's current Bedrock
// codec drives the actual Geyserite/Paper boundary past login and into a few
// translated client actions.

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"time"

	"github.com/go-gl/mathgl/mgl32"
	"github.com/google/uuid"
	"github.com/sandertv/gophertunnel/minecraft"
	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

const (
	scenarioJoin         = "join"
	scenarioBasicActions = "basic-actions"
	markerCommand        = "/geyseritee2e marker-v1"
)

// ScenarioResult is intentionally identity-free: it may be retained as a CI
// artifact.  Player identity, addresses, coordinates, raw errors and packet
// payloads belong neither here nor in the Paper observer output.
type ScenarioResult struct {
	Schema   string   `json:"schema"`
	Version  int      `json:"v"`
	Protocol int      `json:"bedrock_protocol"`
	Scenario string   `json:"scenario"`
	Actions  []string `json:"actions,omitempty"`
	Passed   []string `json:"passed"`
	Failed   []string `json:"failed,omitempty"`
}

func NewScenarioResult(scenario string) *ScenarioResult {
	return &ScenarioResult{Schema: "geyserite.e2e-result-v1", Version: 1, Protocol: protocol.CurrentProtocol, Scenario: scenario}
}

func (r *ScenarioResult) Pass(assertion string) { r.Passed = append(r.Passed, assertion) }
func (r *ScenarioResult) Fail(assertion string) { r.Failed = append(r.Failed, assertion) }
func (r *ScenarioResult) Action(action string)  { r.Actions = append(r.Actions, action) }

func (r *ScenarioResult) Write(path string) error {
	if path == "" {
		return nil
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return errors.New("create scenario result directory failed; path redacted")
	}
	b, err := json.Marshal(r)
	if err != nil {
		return errors.New("marshal scenario result failed")
	}
	if err := scanForSecrets(b); err != nil {
		return err
	}
	return os.WriteFile(path, append(b, '\n'), 0o600)
}

// assertSpawnContract checks the observable current-protocol spawn sequence.
// DoSpawnContext emits the request/initialised packets; Geyserite must reply
// with a bounded radius and at least one concrete chunk for Paper to be useful.
func assertSpawnContract(rec *Recorder) error {
	sequence := rec.InternalPackets()
	positions := make(map[string]uint64, 3)
	for _, event := range sequence {
		if _, wanted := positions[event.Name]; wanted {
			continue
		}
		switch event.Name {
		case "StartGame", "LevelChunk", "ChunkRadiusUpdated":
			positions[event.Name] = event.Sequence
		}
	}
	for _, name := range []string{"StartGame", "LevelChunk", "ChunkRadiusUpdated"} {
		if positions[name] == 0 {
			return errors.New("spawn contract missing internally consumed packet")
		}
	}
	// Current gophertunnel/Paper dispatch establishes the spawn radius before
	// the first concrete chunk becomes readable. Keep that actual sequence
	// strict, rather than merely checking that all three packet types occurred.
	if !(positions["StartGame"] < positions["ChunkRadiusUpdated"] && positions["ChunkRadiusUpdated"] < positions["LevelChunk"]) {
		return fmt.Errorf("spawn contract packet order invalid: StartGame=%d LevelChunk=%d ChunkRadiusUpdated=%d", positions["StartGame"], positions["LevelChunk"], positions["ChunkRadiusUpdated"])
	}
	return nil
}

func drainSpawnPackets(conn *minecraft.Conn, rec *Recorder, timeout time.Duration) error {
	deadline := time.Now().Add(timeout)
	for time.Now().Before(deadline) {
		if rec.InternalCount("ChunkRadiusUpdated") > 0 && rec.InternalCount("LevelChunk") > 0 {
			return nil
		}
		_ = conn.SetReadDeadline(deadline)
		if _, err := conn.ReadPacket(); err != nil {
			if time.Now().Before(deadline) {
				return errors.New("connection ended before current-protocol spawn packets")
			}
			break
		}
	}
	if rec.InternalCount("ChunkRadiusUpdated") == 0 || rec.InternalCount("LevelChunk") == 0 {
		return errors.New("timed out waiting for current-protocol spawn packets")
	}
	return nil
}

// runBasicActions uses only stable packet shapes: three monotone movement
// ticks, a normal arm swing, an OpenInventory interaction and a fixed plugin
// marker command.  The observer validates arrival on Paper without recording
// player-identifying data.  Position is taken from StartGame and is never
// written into an artifact.
func runBasicActions(conn *minecraft.Conn, nonce string) error {
	command, markerNonce, err := markerCommandWithNonce(nonce)
	if err != nil {
		return err
	}
	game := conn.GameData()
	baseTick := uint64(time.Now().UnixMilli())
	for offset := uint64(0); offset != 3; offset++ {
		input := &packet.PlayerAuthInput{
			Pitch: game.Pitch, Yaw: game.Yaw, HeadYaw: game.Yaw,
			Position: game.PlayerPosition, Tick: baseTick + offset,
			InputMode: packet.InputModeMouse, PlayMode: packet.PlayModeNormal,
			InteractionModel: packet.InteractionModelCrosshair,
			MoveVector:       mgl32.Vec2{}, AnalogueMoveVector: mgl32.Vec2{},
		}
		if err := conn.WritePacket(input); err != nil {
			return errors.New("write monotone player input failed")
		}
	}
	// The result is a bounded action manifest, not a packet dump.
	if err := conn.WritePacket(&packet.Animate{
		ActionType: packet.AnimateActionSwingArm, EntityRuntimeID: game.EntityRuntimeID,
		SwingSource: packet.AnimateSwingSourceInteract,
	}); err != nil {
		return errors.New("write animation action failed")
	}
	if err := conn.WritePacket(&packet.Interact{ActionType: packet.InteractActionOpenInventory}); err != nil {
		return errors.New("write interaction action failed")
	}
	if err := conn.WritePacket(&packet.CommandRequest{
		CommandLine: command,
		// The request ID mirrors the bounded synthetic nonce at the Bedrock
		// boundary. Paper receives the same nonce as its local test configuration
		// and records it only after handling the fixed marker command.
		CommandOrigin: protocol.CommandOrigin{
			Origin:    protocol.CommandOriginPlayer,
			UUID:      uuid.NewSHA1(uuid.NameSpaceOID, []byte(command)),
			RequestID: markerNonce,
		},
	}); err != nil {
		return errors.New("write marker command failed")
	}
	if err := conn.Flush(); err != nil {
		return errors.New("flush action scenario failed")
	}
	return nil
}

func markerCommandWithNonce(nonce string) (command, markerNonce string, err error) {
	if nonce == "" {
		return markerCommand, "", nil
	}
	if len(nonce) > 32 || strings.Trim(nonce, "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-") != "" {
		return "", "", errors.New("marker nonce must be at most 32 ASCII alphanumeric or hyphen characters")
	}
	return markerCommand, nonce, nil
}
