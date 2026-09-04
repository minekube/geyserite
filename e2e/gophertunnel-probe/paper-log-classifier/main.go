// Command paper-log-classifier reduces ephemeral Paper output to a fixed,
// privacy-safe command-boundary diagnostic. It never prints source log text.
package main

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
)

const maxInputBytes int64 = 4 * 1024 * 1024

type result struct {
	Schema                    string `json:"schema"`
	Version                   int    `json:"v"`
	Scanned                   bool   `json:"scanned"`
	LastSeenValidationMention bool   `json:"last_seen_validation_mentioned"`
	ChatValidationMention     bool   `json:"chat_validation_mentioned"`
	ProtocolDisconnectMention bool   `json:"protocol_disconnect_mentioned"`
}

func classify(r io.Reader) (result, error) {
	output := result{Schema: "geyserite.paper-log-classifier-v1", Version: 1, Scanned: true}
	groups := []struct {
		matched *bool
		needles [][]byte
	}{
		{&output.LastSeenValidationMention, [][]byte{[]byte("last seen messages"), []byte("lastseenmessages"), []byte("message acknowledgement")}},
		{&output.ChatValidationMention, [][]byte{[]byte("chat message validation"), []byte("secure chat validation"), []byte("signed chat validation")}},
		{&output.ProtocolDisconnectMention, [][]byte{[]byte("decoderexception"), []byte("bad packet"), []byte("invalid packet"), []byte("protocol error")}},
	}

	var consumed int64
	var tail []byte
	buffer := make([]byte, 4096)
	for {
		n, err := r.Read(buffer)
		if n > 0 {
			consumed += int64(n)
			if consumed > maxInputBytes {
				return result{}, fmt.Errorf("Paper log classifier input limit exceeded")
			}
			window := append(append([]byte{}, tail...), buffer[:n]...)
			for i := range window {
				if window[i] >= 'A' && window[i] <= 'Z' {
					window[i] += 'a' - 'A'
				}
			}
			for _, group := range groups {
				if *group.matched {
					continue
				}
				for _, needle := range group.needles {
					if contains(window, needle) {
						*group.matched = true
						break
					}
				}
			}
			if len(window) > 64 {
				tail = append(tail[:0], window[len(window)-64:]...)
			} else {
				tail = append(tail[:0], window...)
			}
		}
		if err == io.EOF {
			return output, nil
		}
		if err != nil {
			return result{}, fmt.Errorf("Paper log classifier read failed")
		}
	}
}

func contains(haystack, needle []byte) bool {
	if len(needle) == 0 || len(needle) > len(haystack) {
		return false
	}
	for start := 0; start <= len(haystack)-len(needle); start++ {
		matched := true
		for offset := range needle {
			if haystack[start+offset] != needle[offset] {
				matched = false
				break
			}
		}
		if matched {
			return true
		}
	}
	return false
}

func main() {
	output, err := classify(os.Stdin)
	if err != nil {
		// Never include a source-derived log fragment in an error message.
		fmt.Fprintln(os.Stderr, err.Error())
		os.Exit(1)
	}
	encoded, err := json.Marshal(output)
	if err != nil {
		fmt.Fprintln(os.Stderr, "Paper log classifier encode failed")
		os.Exit(1)
	}
	fmt.Println(string(encoded))
}
