package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/sandertv/gophertunnel/minecraft/protocol"
	"github.com/sandertv/gophertunnel/minecraft/protocol/packet"
)

func TestRecorderNeverPersistsPayloadOrDecodedFields(t *testing.T) {
	secret := []byte("aaaaaaaa.bbbbbbbb.cccccccc refresh_token=must-never-persist")
	var output bytes.Buffer
	path := filepath.Join(t.TempDir(), "trace.jsonl")
	recorder, err := NewRecorder(&output, path)
	if err != nil {
		t.Fatal(err)
	}

	recorder.record(dirC2S, packet.Pool{}, packet.Header{PacketID: 0xff}, secret)
	if err := recorder.Close(); err != nil {
		t.Fatal(err)
	}
	jsonl, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	combined := output.String() + string(jsonl)
	for _, forbidden := range []string{"aaaaaaaa", "refresh_token", "61616161", "fields", "hex_head"} {
		if strings.Contains(combined, forbidden) {
			t.Fatalf("safe trace persisted forbidden %q", forbidden)
		}
	}
	for _, required := range []string{traceSchema, payloadClass, payloadRemoved, `"byte_length":`} {
		if !strings.Contains(string(jsonl), required) {
			t.Fatalf("safe trace missing %q", required)
		}
	}
}

func TestSecretScannerFailsClosedWithoutEchoingValue(t *testing.T) {
	secrets := [][]byte{
		[]byte("aaaaaaaa.bbbbbbbb.cccccccc"),
		[]byte(`{"refresh_token":"redacted-test-value"}`),
		[]byte("Bearer abcdefghijklmnop"),
		[]byte("-----BEGIN PRIVATE KEY-----"),
		[]byte("player@example.invalid"),
		[]byte("123e4567-e89b-42d3-a456-426614174000"),
		[]byte("2535000000000001"),
		[]byte("https://example.invalid/private"),
		[]byte("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijklmnopqr"),
	}
	for index, secret := range secrets {
		err := scanForSecrets(secret)
		if !errors.Is(err, errUnsafeTrace) {
			t.Fatalf("case %d: expected safe rejection, got %v", index, err)
		}
		if err.Error() != errUnsafeTrace.Error() {
			t.Fatalf("case %d: rejection error echoed captured input", index)
		}
	}
}

func TestCurrentProtocolPacketNamesPassTraceV2Policy(t *testing.T) {
	for poolName, pool := range map[string]packet.Pool{
		"client": packet.NewClientPool(),
		"server": packet.NewServerPool(),
	} {
		for id, factory := range pool {
			record := Record{
				Schema: traceSchema, Version: traceVersion, Seq: 1, Dir: dirC2S,
				Protocol: bedrockProtocolName, BedrockProtocol: protocol.CurrentProtocol,
				ID: id, Name: reflect.TypeOf(factory()).Elem().Name(), State: connectionState,
				Classification: payloadClass, Data: RedactedData{Kind: payloadRemoved},
				Verdict: VerdictOK,
			}
			if err := validateTraceRecord(record); err != nil {
				t.Fatalf("%s packet 0x%x failed structural policy", poolName, id)
			}
			line, err := json.Marshal(record)
			if err != nil {
				t.Fatal(err)
			}
			if err := scanForSecrets(line); err != nil {
				t.Fatalf("%s packet 0x%x failed secret policy", poolName, id)
			}
		}
	}
}
