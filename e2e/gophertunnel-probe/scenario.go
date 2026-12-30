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

const (
	diagnosticSchema = "geyserite.probe-diagnostic-v1"

	diagnosticOutcomePass = "pass"
	diagnosticOutcomeFail = "fail"

	diagnosticStageDialDeadline   = "dial_deadline"
	diagnosticStageDialError      = "dial_error"
	diagnosticStageSpawnDeadline  = "spawn_deadline"
	diagnosticStageSpawnError     = "spawn_error"
	diagnosticStageSpawnPackets   = "spawn_packets"
	diagnosticStageSpawnContract  = "spawn_contract"
	diagnosticStageActions        = "actions"
	diagnosticStageHoldDisconnect = "hold_disconnect"
	diagnosticStageWireViolation  = "wire_violation"
	diagnosticStageResultWrite    = "result_write"
	diagnosticStageTraceError     = "trace_error"
	diagnosticStagePass           = "pass"

	diagnosticScenarioJoin         = scenarioJoin
	diagnosticScenarioBasicActions = scenarioBasicActions
	diagnosticScenarioInvalid      = "invalid"
)

// ProbeDiagnostic is a schema-locked, identity-free result for automation.
// It captures progress through fixed protocol stages and fixed allowlisted
// observer milestones. It must never gain an address, timestamp, error,
// packet name/ID, payload, identity, or caller-controlled string field.
type ProbeDiagnostic struct {
	Schema     string                    `json:"schema"`
	Version    int                       `json:"v"`
	Protocol   int                       `json:"bedrock_protocol"`
	Scenario   string                    `json:"scenario"`
	Outcome    string                    `json:"outcome"`
	Stage      string                    `json:"stage"`
	Stages     ProbeDiagnosticStages     `json:"stages"`
	Counters   ProbeDiagnosticCounters   `json:"counters"`
	Milestones ProbeDiagnosticMilestones `json:"milestones"`
}

// ProbeDiagnosticStages represents completed phases, never durations or raw
// errors. A failed phase remains false, making a timeout location clear while
// keeping the artifact non-sensitive.
type ProbeDiagnosticStages struct {
	DialCompleted       bool `json:"dial_completed"`
	SpawnCompleted      bool `json:"spawn_completed"`
	SpawnPacketsPassed  bool `json:"spawn_packets_passed"`
	SpawnContractPassed bool `json:"spawn_contract_passed"`
	ActionsPassed       bool `json:"actions_passed"`
	HoldCompleted       bool `json:"hold_completed"`
	WireClean           bool `json:"wire_clean"`
}

// ProbeDiagnosticCounters are aggregate counts only. Individual packet
// metadata is intentionally unavailable from this contract.
type ProbeDiagnosticCounters struct {
	PacketsTotal      int `json:"packets_total"`
	PacketsClientToSV int `json:"packets_client_to_server"`
	PacketsServerToCL int `json:"packets_server_to_client"`
	InternalTotal     int `json:"internal_packets_total"`
	WireViolations    int `json:"wire_violations"`
}

// ProbeDiagnosticMilestones are fixed 0/1 protocol observations. They are
// intentionally not a map: an unreviewed milestone cannot silently appear in
// CI output.
type ProbeDiagnosticMilestones struct {
	NetworkSettingsSeen    uint8 `json:"network_settings_seen"`
	ServerHandshakeSeen    uint8 `json:"server_handshake_seen"`
	PlayStatusLoginSeen    uint8 `json:"play_status_login_seen"`
	ResourcePacksInfoSeen  uint8 `json:"resource_packs_info_seen"`
	ResourcePackStackSeen  uint8 `json:"resource_pack_stack_seen"`
	StartGameSeen          uint8 `json:"start_game_seen"`
	ChunkRadiusUpdatedSeen uint8 `json:"chunk_radius_updated_seen"`
	LevelChunkSeen         uint8 `json:"level_chunk_seen"`
}

func NewProbeDiagnostic(scenario string) *ProbeDiagnostic {
	boundedScenario := diagnosticScenarioInvalid
	switch scenario {
	case diagnosticScenarioJoin, diagnosticScenarioBasicActions:
		boundedScenario = scenario
	}
	return &ProbeDiagnostic{
		Schema: diagnosticSchema, Version: 1, Protocol: protocol.CurrentProtocol,
		Scenario: boundedScenario, Outcome: diagnosticOutcomeFail,
	}
}

func (d *ProbeDiagnostic) Fail(stage string) {
	d.Outcome = diagnosticOutcomeFail
	d.Stage = stage
}

func (d *ProbeDiagnostic) Pass() {
	d.Outcome = diagnosticOutcomePass
	d.Stage = diagnosticStagePass
}

// Capture refreshes the bounded counters and milestones immediately before
// persistence. It cannot serialise a packet's dynamic name, ID or fields.
func (d *ProbeDiagnostic) Capture(rec *Recorder) {
	if rec == nil {
		return
	}
	snapshot := rec.DiagnosticSnapshot()
	d.Counters = ProbeDiagnosticCounters{
		PacketsTotal: snapshot.PacketsTotal, PacketsClientToSV: snapshot.PacketsClientToSV,
		PacketsServerToCL: snapshot.PacketsServerToCL, InternalTotal: snapshot.InternalTotal,
		WireViolations: snapshot.WireViolations,
	}
	d.Milestones = ProbeDiagnosticMilestones{
		NetworkSettingsSeen: snapshot.NetworkSettingsSeen, ServerHandshakeSeen: snapshot.ServerHandshakeSeen,
		PlayStatusLoginSeen: snapshot.PlayStatusLoginSeen, ResourcePacksInfoSeen: snapshot.ResourcePacksInfoSeen,
		ResourcePackStackSeen: snapshot.ResourcePackStackSeen, StartGameSeen: snapshot.StartGameSeen,
		ChunkRadiusUpdatedSeen: snapshot.ChunkRadiusUpdatedSeen, LevelChunkSeen: snapshot.LevelChunkSeen,
	}
}

func (d *ProbeDiagnostic) Write(path string) error {
	if path == "" {
		return nil
	}
	if err := validateProbeDiagnostic(*d); err != nil {
		return errors.New("invalid bounded probe diagnostic")
	}
	return writeJSON0600(path, d, "probe diagnostic")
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
	return writeJSON0600(path, r, "scenario result")
}

// writeJSON0600 creates a private parent directory only when it is missing,
// leaves any caller-owned existing directory mode unchanged, and never exposes
// a partial JSON object to a concurrent CI collector.
func writeJSON0600(path string, value any, kind string) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return fmt.Errorf("create %s directory failed; path redacted", kind)
	}
	b, err := json.Marshal(value)
	if err != nil {
		return fmt.Errorf("marshal %s failed", kind)
	}
	if err := scanForSecrets(b); err != nil {
		return err
	}
	f, err := os.CreateTemp(filepath.Dir(path), ".geyserite-result-*")
	if err != nil {
		return fmt.Errorf("create %s temporary file failed; path redacted", kind)
	}
	temporaryPath := f.Name()
	defer func() { _ = os.Remove(temporaryPath) }()
	if err := f.Chmod(0o600); err != nil {
		_ = f.Close()
		return fmt.Errorf("set %s mode failed; path redacted", kind)
	}
	if _, err := f.Write(append(b, '\n')); err != nil {
		_ = f.Close()
		return fmt.Errorf("write %s failed; path redacted", kind)
	}
	if err := f.Sync(); err != nil {
		_ = f.Close()
		return fmt.Errorf("sync %s failed; path redacted", kind)
	}
	if err := f.Close(); err != nil {
		return fmt.Errorf("close %s failed; path redacted", kind)
	}
	if err := os.Rename(temporaryPath, path); err != nil {
		return fmt.Errorf("commit %s failed; path redacted", kind)
	}
	return nil
}

// resultPathsConflict resolves existing path components (including symlinked
// directories) before comparing paths. Both values are optional, so an omitted
// scenario result cannot conflict with a diagnostic result.
func resultPathsConflict(resultPath, diagnosticPath string) (bool, error) {
	if resultPath == "" || diagnosticPath == "" {
		return false, nil
	}
	resultResolved, err := resolveOutputPath(resultPath)
	if err != nil {
		return false, err
	}
	diagnosticResolved, err := resolveOutputPath(diagnosticPath)
	if err != nil {
		return false, err
	}
	return resultResolved == diagnosticResolved, nil
}

func resolveOutputPath(path string) (string, error) {
	abs, err := filepath.Abs(filepath.Clean(path))
	if err != nil {
		return "", err
	}
	for existing := abs; ; existing = filepath.Dir(existing) {
		resolved, err := filepath.EvalSymlinks(existing)
		if err == nil {
			relative, err := filepath.Rel(existing, abs)
			if err != nil {
				return "", err
			}
			return filepath.Clean(filepath.Join(resolved, relative)), nil
		}
		if !errors.Is(err, os.ErrNotExist) {
			return "", err
		}
		parent := filepath.Dir(existing)
		if parent == existing {
			return abs, nil
		}
	}
}

func validateProbeDiagnostic(d ProbeDiagnostic) error {
	if d.Schema != diagnosticSchema || d.Version != 1 || d.Protocol != protocol.CurrentProtocol {
		return errors.New("unexpected diagnostic identity")
	}
	if d.Scenario != diagnosticScenarioJoin && d.Scenario != diagnosticScenarioBasicActions && d.Scenario != diagnosticScenarioInvalid {
		return errors.New("unexpected diagnostic scenario")
	}
	if d.Outcome != diagnosticOutcomePass && d.Outcome != diagnosticOutcomeFail {
		return errors.New("unexpected diagnostic outcome")
	}
	validStage := map[string]bool{
		diagnosticStageDialDeadline: true, diagnosticStageDialError: true,
		diagnosticStageSpawnDeadline: true, diagnosticStageSpawnError: true,
		diagnosticStageSpawnPackets: true, diagnosticStageSpawnContract: true,
		diagnosticStageActions: true, diagnosticStageHoldDisconnect: true,
		diagnosticStageWireViolation: true, diagnosticStageResultWrite: true,
		diagnosticStageTraceError: true, diagnosticStagePass: true,
	}
	if !validStage[d.Stage] || (d.Outcome == diagnosticOutcomePass) != (d.Stage == diagnosticStagePass) {
		return errors.New("unexpected diagnostic stage")
	}
	if d.Counters.PacketsTotal < 0 || d.Counters.PacketsClientToSV < 0 || d.Counters.PacketsServerToCL < 0 ||
		d.Counters.InternalTotal < 0 || d.Counters.WireViolations < 0 ||
		d.Counters.PacketsTotal != d.Counters.PacketsClientToSV+d.Counters.PacketsServerToCL ||
		d.Counters.WireViolations > d.Counters.PacketsTotal {
		return errors.New("unexpected diagnostic counters")
	}
	for _, value := range []uint8{
		d.Milestones.NetworkSettingsSeen, d.Milestones.ServerHandshakeSeen, d.Milestones.PlayStatusLoginSeen,
		d.Milestones.ResourcePacksInfoSeen, d.Milestones.ResourcePackStackSeen, d.Milestones.StartGameSeen,
		d.Milestones.ChunkRadiusUpdatedSeen, d.Milestones.LevelChunkSeen,
	} {
		if value > 1 {
			return errors.New("unexpected diagnostic milestone")
		}
	}
	return nil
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

// answeringConn answers when the server measures the latency, as a real client
// does. gophertunnel leaves that to its user. Geyserite only tells the Java
// server that the player teleported after this answer, and the server ignores
// every movement until then.
type answeringConn struct {
	*minecraft.Conn
	answered int
}

func (conn *answeringConn) ReadPacket() (packet.Packet, error) {
	pk, err := conn.Conn.ReadPacket()
	if err != nil {
		return nil, err
	}
	if answer := answerTo(pk); answer != nil {
		if err := conn.WritePacket(answer); err != nil {
			return nil, err
		}
		conn.answered++
	}
	return pk, nil
}

// answerTo returns what a client sends back at once, or nil.
func answerTo(pk packet.Packet) packet.Packet {
	ping, ok := pk.(*packet.NetworkStackLatency)
	if !ok || !ping.NeedsResponse {
		return nil
	}
	return &packet.NetworkStackLatency{Timestamp: ping.Timestamp}
}

// confirmSpawnTeleport reads until the first latency packet is answered. It
// follows the teleport that puts the player into the world.
func (conn *answeringConn) confirmSpawnTeleport(timeout time.Duration) error {
	_ = conn.SetReadDeadline(time.Now().Add(timeout))
	for conn.answered == 0 {
		if _, err := conn.ReadPacket(); err != nil {
			return errors.New("no latency packet followed the teleport into the world")
		}
	}
	return nil
}

func drainSpawnPackets(conn *answeringConn, rec *Recorder, timeout time.Duration) error {
	deadline := time.Now().Add(timeout)
	// Once is enough, and it panics if the deadline has just passed.
	_ = conn.SetReadDeadline(deadline)
	for time.Now().Before(deadline) {
		if rec.InternalCount("ChunkRadiusUpdated") > 0 && rec.InternalCount("LevelChunk") > 0 {
			return nil
		}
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
func runBasicActions(conn *answeringConn, nonce string) error {
	command, markerNonce, err := markerCommandWithNonce(nonce)
	if err != nil {
		return err
	}
	if err := conn.confirmSpawnTeleport(5 * time.Second); err != nil {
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
