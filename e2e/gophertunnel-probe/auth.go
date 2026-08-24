package main

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"

	"github.com/sandertv/gophertunnel/minecraft/auth"
	"golang.org/x/oauth2"
)

// identityHome returns the directory that holds live Xbox credentials.
//
// This path is deliberately OUTSIDE the git working directory: the project
// forbids live tokens/identity material anywhere inside the repo, even
// temporarily. It is fixed and well-known so that the one-time device-code
// login is reused automatically by every later run, with no human interaction.
//
// Override with GEYSERITE_PROBE_HOME.
func identityHome() (string, error) {
	if v := os.Getenv("GEYSERITE_PROBE_HOME"); v != "" {
		return v, nil
	}
	home, err := os.UserHomeDir()
	if err != nil {
		return "", fmt.Errorf("resolve home dir: %w", err)
	}
	return filepath.Join(home, ".geyserite-probe"), nil
}

// tokenPath is the cache file for the Microsoft Live OAuth2 token.
func tokenPath() (string, error) {
	dir, err := identityHome()
	if err != nil {
		return "", err
	}
	return filepath.Join(dir, "live-token.json"), nil
}

// cachedTokenSource returns an oauth2.TokenSource backed by a token cached on
// disk. On the very first run (no cache present) it performs the Microsoft
// device-code flow, printing the code and URL to prompt. Every later run reads
// the cache and refreshes silently, so no human interaction is ever needed
// again.
//
// Refreshed tokens are written back to the cache so that the refresh token
// keeps rolling forward and the cache does not go stale.
func cachedTokenSource(prompt io.Writer) (oauth2.TokenSource, error) {
	path, err := tokenPath()
	if err != nil {
		return nil, err
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return nil, fmt.Errorf("create identity dir: %w", err)
	}

	tok, err := readToken(path)
	if err != nil {
		return nil, err
	}
	if tok == nil {
		fmt.Fprintf(prompt, "\n=== ONE-TIME XBOX DEVICE-CODE LOGIN ===\n")
		fmt.Fprintf(prompt, "No cached identity at %s.\n", path)
		fmt.Fprintf(prompt, "Follow the instructions below once; the result is cached and reused forever after.\n\n")
		tok, err = auth.RequestLiveTokenWriter(prompt)
		if err != nil {
			return nil, fmt.Errorf("device-code login: %w", err)
		}
		if err := writeToken(path, tok); err != nil {
			return nil, err
		}
		fmt.Fprintf(prompt, "\nIdentity cached at %s. Future runs are fully unattended.\n\n", path)
	}

	return &persistingSource{
		src:  auth.RefreshTokenSource(tok),
		path: path,
		last: tok,
	}, nil
}

// persistingSource writes any refreshed token back to the on-disk cache.
type persistingSource struct {
	src  oauth2.TokenSource
	path string
	last *oauth2.Token
}

func (p *persistingSource) Token() (*oauth2.Token, error) {
	tok, err := p.src.Token()
	if err != nil {
		return nil, fmt.Errorf("refresh live token (delete %s and re-run to redo device-code login): %w", p.path, err)
	}
	if p.last == nil || tok.AccessToken != p.last.AccessToken || tok.RefreshToken != p.last.RefreshToken {
		if err := writeToken(p.path, tok); err != nil {
			return nil, err
		}
		p.last = tok
	}
	return tok, nil
}

// readToken loads a cached token, returning (nil, nil) when no cache exists.
func readToken(path string) (*oauth2.Token, error) {
	b, err := os.ReadFile(path)
	if os.IsNotExist(err) {
		return nil, nil
	}
	if err != nil {
		return nil, fmt.Errorf("read token cache: %w", err)
	}
	tok := new(oauth2.Token)
	if err := json.Unmarshal(b, tok); err != nil {
		return nil, fmt.Errorf("parse token cache %s (delete it to redo login): %w", path, err)
	}
	return tok, nil
}

func writeToken(path string, tok *oauth2.Token) error {
	b, err := json.MarshalIndent(tok, "", "  ")
	if err != nil {
		return fmt.Errorf("encode token: %w", err)
	}
	if err := os.WriteFile(path, b, 0o600); err != nil {
		return fmt.Errorf("write token cache: %w", err)
	}
	return nil
}
