package main

import (
	"encoding/json"
	"errors"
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
		return "", errors.New("resolve identity home failed; path redacted")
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
// disk. Provisioning is deliberately not performed by the probe: device codes
// and URLs must never be mixed into packet-test stdout/stderr artifacts.
//
// Refreshed tokens are written back to the cache so that the refresh token
// keeps rolling forward and the cache does not go stale.
func cachedTokenSource() (oauth2.TokenSource, error) {
	path, err := tokenPath()
	if err != nil {
		return nil, err
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return nil, errors.New("create identity directory failed; path redacted")
	}

	tok, err := readToken(path)
	if err != nil {
		return nil, err
	}
	if tok == nil {
		return nil, errors.New(
			"Xbox identity is not provisioned; packet-test processes must not run an interactive device-code flow",
		)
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
		return nil, errors.New("refresh live token failed; provider response redacted")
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
		return nil, errors.New("read token cache failed; path redacted")
	}
	tok := new(oauth2.Token)
	if err := json.Unmarshal(b, tok); err != nil {
		return nil, errors.New("parse token cache failed; path and contents redacted")
	}
	return tok, nil
}

func writeToken(path string, tok *oauth2.Token) error {
	b, err := json.MarshalIndent(tok, "", "  ")
	if err != nil {
		return errors.New("encode token cache failed; contents redacted")
	}
	if err := os.WriteFile(path, b, 0o600); err != nil {
		return errors.New("write token cache failed; path redacted")
	}
	return nil
}
