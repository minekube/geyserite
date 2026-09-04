package main

import (
	"bytes"
	"io"
	"testing"
)

func TestClassifyProducesOnlyFixedCategories(t *testing.T) {
	output, err := classify(bytes.NewBufferString("LAST SEEN MESSAGES\nsecure chat validation\nDecoderException: dynamic detail"))
	if err != nil {
		t.Fatal(err)
	}
	if !output.LastSeenValidationMention || !output.ChatValidationMention || !output.ProtocolDisconnectMention {
		t.Fatalf("expected every reviewed category to be true: %#v", output)
	}
	if output.Schema != "geyserite.paper-log-classifier-v1" || output.Version != 1 || !output.Scanned {
		t.Fatalf("unexpected fixed diagnostic identity: %#v", output)
	}
}

func TestClassifyFindsFragmentAcrossReadBoundary(t *testing.T) {
	input := append(bytes.Repeat([]byte{'x'}, 4090), []byte("message acknowledgement")...)
	output, err := classify(&oneByteReader{data: input})
	if err != nil {
		t.Fatal(err)
	}
	if !output.LastSeenValidationMention || output.ChatValidationMention || output.ProtocolDisconnectMention {
		t.Fatalf("unexpected boundary classification: %#v", output)
	}
}

func TestClassifyRejectsOversizedInputWithoutResult(t *testing.T) {
	_, err := classify(io.LimitReader(repeatReader{}, maxInputBytes+1))
	if err == nil {
		t.Fatal("accepted oversized Paper log")
	}
}

type oneByteReader struct {
	data []byte
}

func (r *oneByteReader) Read(p []byte) (int, error) {
	if len(r.data) == 0 {
		return 0, io.EOF
	}
	p[0] = r.data[0]
	r.data = r.data[1:]
	return 1, nil
}

type repeatReader struct{}

func (repeatReader) Read(p []byte) (int, error) {
	for i := range p {
		p[i] = 'x'
	}
	return len(p), nil
}
