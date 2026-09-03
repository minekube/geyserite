package main

import (
	"errors"
	"regexp"
)

var errUnsafeTrace = errors.New("trace-v2 output rejected by secret policy")

var secretPatterns = []*regexp.Regexp{
	regexp.MustCompile(`[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}`),
	regexp.MustCompile(`(?i)\b(access_token|refresh_token|id_token|client_secret|authorization)\b`),
	regexp.MustCompile(`(?i)\bbearer\s+[A-Za-z0-9._~+/=-]{8,}`),
	regexp.MustCompile(`(?i)-----BEGIN(?: [A-Z0-9]+)? PRIVATE KEY-----`),
	regexp.MustCompile(`(?i)\b[A-Z0-9.!#$%&'*+/=?^_` + "`" + `{|}~-]+@[A-Z0-9-]+(?:\.[A-Z0-9-]+)+\b`),
	regexp.MustCompile(`(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\b`),
	regexp.MustCompile(`\b[0-9]{16,20}\b`),
	regexp.MustCompile(`(?i)\bhttps?://[^\s"']+`),
	regexp.MustCompile(`\b[A-Za-z0-9_+/=-]{80,}\b`),
}

func scanForSecrets(value []byte) error {
	for _, pattern := range secretPatterns {
		if pattern.Match(value) {
			return errUnsafeTrace
		}
	}
	return nil
}

func validateTraceRecord(record Record) error {
	if record.Schema != traceSchema || record.Version != traceVersion ||
		record.Seq <= 0 || record.TimestampUs < 0 ||
		(record.Dir != dirC2S && record.Dir != dirS2C) ||
		record.Protocol != bedrockProtocolName || record.BedrockProtocol <= 0 ||
		record.Classification != payloadClass ||
		record.Data.Kind != payloadRemoved || record.Data.ByteLength != record.Size ||
		!safeLabel(record.Name, 128) || !safeLabel(record.State, 64) ||
		!safeVerdict(record.Verdict) || !safeDetail(record.Detail) {
		return errUnsafeTrace
	}
	return nil
}

func safeVerdict(verdict Verdict) bool {
	switch verdict {
	case VerdictOK, VerdictUnknownID, VerdictDecodeError, VerdictTrailing, VerdictReencodeDiff:
		return true
	default:
		return false
	}
}

func safeDetail(value string) bool {
	if len(value) > 256 {
		return false
	}
	for _, character := range value {
		if (character >= 'a' && character <= 'z') ||
			(character >= 'A' && character <= 'Z') ||
			(character >= '0' && character <= '9') ||
			character == ' ' {
			continue
		}
		switch character {
		case '-', '_', '.', ':', '/', '(', ')':
			continue
		default:
			return false
		}
	}
	return true
}

func safeLabel(value string, maxLength int) bool {
	if value == "" || len(value) > maxLength {
		return false
	}
	for _, character := range value {
		if (character >= 'a' && character <= 'z') ||
			(character >= 'A' && character <= 'Z') ||
			(character >= '0' && character <= '9') {
			continue
		}
		switch character {
		case '_', '-', '.', ':', '#', '(', ')':
			continue
		default:
			return false
		}
	}
	return true
}
