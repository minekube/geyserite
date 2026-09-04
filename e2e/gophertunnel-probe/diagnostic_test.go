package main

import (
	"encoding/json"
	"errors"
	"io"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/sandertv/gophertunnel/minecraft"
)

func TestProbeDiagnosticSchemaIsExactAndIdentityFree(t *testing.T) {
	recorder := &Recorder{
		records: []Record{
			{Dir: dirC2S, Name: "attacker@example.invalid", ID: 91, Size: 999},
			{Dir: dirS2C, Name: "RefreshToken", ID: 92, Size: 123},
		},
		findings: []Record{{Name: "secret-packet-name", ID: 93}},
		internal: []minecraft.InternalPacket{
			{Name: "NetworkSettings"}, {Name: "ServerToClientHandshake"}, {Name: "PlayStatus"},
			{Name: "ResourcePacksInfo"}, {Name: "ResourcePackStack"}, {Name: "StartGame"},
			{Name: "ChunkRadiusUpdated"}, {Name: "LevelChunk"},
		},
	}
	diagnostic := NewProbeDiagnostic(scenarioJoin)
	diagnostic.Capture(recorder)
	diagnostic.Fail(diagnosticStageDialDeadline)
	path := filepath.Join(t.TempDir(), "diagnostic.json")
	if err := diagnostic.Write(path); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if info, err := os.Stat(path); err != nil || info.Mode().Perm() != 0o600 {
		t.Fatalf("diagnostic result must be 0600: info=%v err=%v", info, err)
	}
	for _, forbidden := range []string{"attacker@example.invalid", "RefreshToken", "secret-packet-name", "\"id\"", "\"size\"", "\"ts\""} {
		if strings.Contains(string(b), forbidden) {
			t.Fatalf("diagnostic leaked forbidden metadata %q", forbidden)
		}
	}

	var root map[string]json.RawMessage
	if err := json.Unmarshal(b, &root); err != nil {
		t.Fatal(err)
	}
	assertExactJSONKeys(t, root, map[string]struct{}{
		"schema": {}, "v": {}, "bedrock_protocol": {}, "scenario": {}, "outcome": {}, "stage": {},
		"stages": {}, "counters": {}, "milestones": {},
	})
	assertExactJSONKeys(t, decodeObject(t, root["stages"]), map[string]struct{}{
		"dial_completed": {}, "spawn_completed": {}, "spawn_packets_passed": {}, "spawn_contract_passed": {},
		"actions_passed": {}, "hold_completed": {}, "wire_clean": {},
	})
	assertExactJSONKeys(t, decodeObject(t, root["counters"]), map[string]struct{}{
		"packets_total": {}, "packets_client_to_server": {}, "packets_server_to_client": {},
		"internal_packets_total": {}, "wire_violations": {},
	})
	assertExactJSONKeys(t, decodeObject(t, root["milestones"]), map[string]struct{}{
		"network_settings_seen": {}, "server_handshake_seen": {}, "play_status_login_seen": {},
		"resource_packs_info_seen": {}, "resource_pack_stack_seen": {}, "start_game_seen": {},
		"chunk_radius_updated_seen": {}, "level_chunk_seen": {},
	})
	assertExactStructJSONKeys(t, reflect.TypeOf(ProbeDiagnostic{}), map[string]struct{}{
		"schema": {}, "v": {}, "bedrock_protocol": {}, "scenario": {}, "outcome": {}, "stage": {},
		"stages": {}, "counters": {}, "milestones": {},
	})
	assertExactStructJSONKeys(t, reflect.TypeOf(ProbeDiagnosticStages{}), map[string]struct{}{
		"dial_completed": {}, "spawn_completed": {}, "spawn_packets_passed": {}, "spawn_contract_passed": {},
		"actions_passed": {}, "hold_completed": {}, "wire_clean": {},
	})
	assertExactStructJSONKeys(t, reflect.TypeOf(ProbeDiagnosticCounters{}), map[string]struct{}{
		"packets_total": {}, "packets_client_to_server": {}, "packets_server_to_client": {},
		"internal_packets_total": {}, "wire_violations": {},
	})
	assertExactStructJSONKeys(t, reflect.TypeOf(ProbeDiagnosticMilestones{}), map[string]struct{}{
		"network_settings_seen": {}, "server_handshake_seen": {}, "play_status_login_seen": {},
		"resource_packs_info_seen": {}, "resource_pack_stack_seen": {}, "start_game_seen": {},
		"chunk_radius_updated_seen": {}, "level_chunk_seen": {},
	})
}

func TestProbeDiagnosticRejectsUnreviewedValuesAndLeaks(t *testing.T) {
	path := filepath.Join(t.TempDir(), "diagnostic.json")
	diagnostic := NewProbeDiagnostic("player@example.invalid")
	diagnostic.Fail(diagnosticStageDialError)
	if err := diagnostic.Write(path); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(b), "player@example.invalid") {
		t.Fatal("caller-controlled scenario leaked into diagnostic")
	}

	diagnostic = NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail("dial error: xuid=2535000000000001")
	if err := diagnostic.Write(filepath.Join(t.TempDir(), "invalid-stage.json")); err == nil {
		t.Fatal("accepted unreviewed diagnostic stage")
	}
	diagnostic = NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	diagnostic.Counters.PacketsTotal = 1
	if err := diagnostic.Write(filepath.Join(t.TempDir(), "invalid-counters.json")); err == nil {
		t.Fatal("accepted inconsistent diagnostic counters")
	}
	diagnostic = NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	diagnostic.Milestones.StartGameSeen = 2
	if err := diagnostic.Write(filepath.Join(t.TempDir(), "invalid-milestone.json")); err == nil {
		t.Fatal("accepted non-binary diagnostic milestone")
	}
}

func TestResultPathsConflictResolvesRelativeAndSymlinkedParents(t *testing.T) {
	base := t.TempDir()
	realParent := filepath.Join(base, "real")
	if err := os.Mkdir(realParent, 0o700); err != nil {
		t.Fatal(err)
	}
	linkedParent := filepath.Join(base, "linked")
	if err := os.Symlink(realParent, linkedParent); err != nil {
		t.Fatal(err)
	}
	conflicts, err := resultPathsConflict(filepath.Join(realParent, "result.json"), filepath.Join(linkedParent, "result.json"))
	if err != nil || !conflicts {
		t.Fatalf("symlink-equivalent paths must conflict: conflicts=%v err=%v", conflicts, err)
	}
	conflicts, err = resultPathsConflict("", filepath.Join(realParent, "result.json"))
	if err != nil || conflicts {
		t.Fatalf("empty optional path must not conflict: conflicts=%v err=%v", conflicts, err)
	}
	conflicts, err = resultPathsConflict(filepath.Join(realParent, "result.json"), filepath.Join(realParent, "other.json"))
	if err != nil || conflicts {
		t.Fatalf("distinct paths must not conflict: conflicts=%v err=%v", conflicts, err)
	}
}

func TestAtomicResultReplacementLeavesPrivateCompleteJSON(t *testing.T) {
	path := filepath.Join(t.TempDir(), "result.json")
	if err := os.WriteFile(path, []byte("partial"), 0o644); err != nil {
		t.Fatal(err)
	}
	diagnostic := NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	if err := diagnostic.Write(path); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(path)
	if err != nil || info.Mode().Perm() != 0o600 {
		t.Fatalf("replaced result must be 0600: info=%v err=%v", info, err)
	}
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var decoded ProbeDiagnostic
	if err := json.Unmarshal(b, &decoded); err != nil {
		t.Fatalf("atomic replacement must leave complete JSON: %v", err)
	}
	if decoded.Stage != diagnosticStageDialError || decoded.Schema != diagnosticSchema {
		t.Fatal("replacement did not contain the committed diagnostic")
	}
}

func TestFinalizeDiagnosticKeepsEarlierFailureStageOverCloseFailure(t *testing.T) {
	prior := errors.New("prior fixed failure")
	diagnostic := NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	recorder := &Recorder{jsonl: closeFailure{}}
	if got := finalizeProbeDiagnostic(recorder, diagnostic, "", prior); !errors.Is(got, prior) {
		t.Fatalf("prior failure must win: got %v", got)
	}
	if diagnostic.Stage != diagnosticStageDialError {
		t.Fatalf("close failure overwrote useful failure stage: %q", diagnostic.Stage)
	}

	diagnostic = NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	recorder = &Recorder{jsonl: closeFailure{}}
	if got := finalizeProbeDiagnostic(recorder, diagnostic, "", nil); got == nil {
		t.Fatal("close failure must fail an otherwise successful probe")
	}
	if diagnostic.Stage != diagnosticStageTraceError {
		t.Fatalf("close failure must use trace_error stage: %q", diagnostic.Stage)
	}
}

func TestFinalizeDiagnosticKeepsEarlierFailureOverDiagnosticWriteFailure(t *testing.T) {
	prior := errors.New("prior fixed failure")
	diagnostic := NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	if got := finalizeProbeDiagnostic(nil, diagnostic, t.TempDir(), prior); !errors.Is(got, prior) {
		t.Fatalf("prior failure must win over diagnostic write failure: got %v", got)
	}

	diagnostic = NewProbeDiagnostic(scenarioJoin)
	diagnostic.Fail(diagnosticStageDialError)
	if got := finalizeProbeDiagnostic(nil, diagnostic, t.TempDir(), nil); got == nil {
		t.Fatal("diagnostic write failure must fail an otherwise successful probe")
	}
}

type closeFailure struct{}

func (closeFailure) Write([]byte) (int, error) { return 0, io.ErrClosedPipe }
func (closeFailure) Close() error              { return io.ErrClosedPipe }

func decodeObject(t *testing.T, raw json.RawMessage) map[string]json.RawMessage {
	t.Helper()
	var object map[string]json.RawMessage
	if err := json.Unmarshal(raw, &object); err != nil {
		t.Fatal(err)
	}
	return object
}

func assertExactJSONKeys(t *testing.T, object map[string]json.RawMessage, want map[string]struct{}) {
	t.Helper()
	got := make(map[string]struct{}, len(object))
	for key := range object {
		got[key] = struct{}{}
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("unexpected JSON keys: got %v, want %v", got, want)
	}
}

func assertExactStructJSONKeys(t *testing.T, typ reflect.Type, want map[string]struct{}) {
	t.Helper()
	got := make(map[string]struct{}, typ.NumField())
	for i := 0; i < typ.NumField(); i++ {
		tag := strings.Split(typ.Field(i).Tag.Get("json"), ",")[0]
		if tag != "" && tag != "-" {
			got[tag] = struct{}{}
		}
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("unreviewed serialisable field: got %v, want %v", got, want)
	}
}
