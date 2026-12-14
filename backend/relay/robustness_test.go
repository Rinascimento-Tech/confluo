package relay_test

import (
	"context"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"sync"
	"testing"
	"time"

	"github.com/baldarn/confluo/relay/internal/client"
	"github.com/baldarn/confluo/relay/internal/server"
	"github.com/baldarn/confluo/relay/internal/store"
)

func TestApplyBillingEventRollsBackOnSaveFailure(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "accounts.json")
	st, err := store.New(path)
	if err != nil {
		t.Fatalf("store.New: %v", err)
	}
	acc, _, err := st.CreateTrial()
	if err != nil {
		t.Fatalf("CreateTrial: %v", err)
	}

	// Make the parent directory read-only so saveLocked fails on temp file creation.
	if err := os.Chmod(dir, 0o500); err != nil {
		t.Fatalf("chmod: %v", err)
	}
	defer func() { _ = os.Chmod(dir, 0o700) }()

	if _, err := st.ApplyBillingEvent(acc.Slug, "account.suspended", time.Time{}); err == nil {
		t.Fatal("expected ApplyBillingEvent to fail when directory is read-only")
	}

	got, ok := st.GetBySlug(acc.Slug)
	if !ok {
		t.Fatal("account disappeared after failed ApplyBillingEvent")
	}
	if got.BillingSuspended {
		t.Fatal("in-memory BillingSuspended was not rolled back after save failure")
	}
}

func TestMarkConnectedThrottlesDiskWritesOnFlapping(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "accounts.json")
	st, err := store.New(path)
	if err != nil {
		t.Fatalf("store.New: %v", err)
	}
	now := time.Date(2026, 12, 14, 10, 0, 0, 0, time.UTC)
	st.SetClock(func() time.Time { return now })
	st.SetMarkConnectedMinInterval(60 * time.Second)

	acc, _, err := st.CreateTrial()
	if err != nil {
		t.Fatalf("CreateTrial: %v", err)
	}

	// First connect must persist immediately.
	if err := st.MarkConnected(acc.Slug); err != nil {
		t.Fatalf("first MarkConnected: %v", err)
	}
	firstInfo, err := os.Stat(path)
	if err != nil {
		t.Fatalf("stat: %v", err)
	}

	// Flapping reconnect 5s later must not rewrite the file on disk.
	now = now.Add(5 * time.Second)
	if err := os.Chmod(dir, 0o500); err != nil {
		t.Fatalf("chmod ro: %v", err)
	}
	if err := st.MarkConnected(acc.Slug); err != nil {
		_ = os.Chmod(dir, 0o700)
		t.Fatalf("throttled MarkConnected unexpectedly tried to write to disk: %v", err)
	}
	_ = os.Chmod(dir, 0o700)

	got, _ := st.GetBySlug(acc.Slug)
	if !got.LastConnectedAt.Equal(now) {
		t.Fatalf("expected in-memory LastConnectedAt=%v, got %v", now, got.LastConnectedAt)
	}

	// Reconnect after the min interval must persist again.
	now = now.Add(61 * time.Second)
	if err := st.MarkConnected(acc.Slug); err != nil {
		t.Fatalf("post-interval MarkConnected: %v", err)
	}
	reloaded, err := store.New(path)
	if err != nil {
		t.Fatalf("reload: %v", err)
	}
	reloadedAcc, _ := reloaded.GetBySlug(acc.Slug)
	if !reloadedAcc.LastConnectedAt.Equal(now) {
		t.Fatalf("expected persisted LastConnectedAt=%v (first mod %v), got %v", now, firstInfo.ModTime(), reloadedAcc.LastConnectedAt)
	}
}

func TestPerSlugConcurrencyLimitReturns429(t *testing.T) {
	gate := make(chan struct{})
	inUpstream := make(chan struct{}, 2)
	synapse := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		inUpstream <- struct{}{}
		<-gate
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte(`{"ok":true}`))
	}))
	defer synapse.Close()

	st, err := store.New("")
	if err != nil {
		t.Fatalf("store.New: %v", err)
	}
	acc, token, err := st.CreateTrial()
	if err != nil {
		t.Fatalf("CreateTrial: %v", err)
	}

	relaySrv := server.New(server.Config{
		BaseDomain:                   "relay.test.local",
		DisablePoW:                   true,
		RequestTimeout:               5 * time.Second,
		MaxConcurrentRequestsPerSlug: 1,
	}, st)
	ts := httptest.NewServer(relaySrv)
	defer ts.Close()

	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	cl := client.New(client.Config{
		RelayURL:        ts.URL,
		Token:           token,
		SynapseUpstream: synapse.URL,
	})
	go func() { _ = cl.Run(ctx) }()

	// Wait for tunnel to connect.
	deadline := time.Now().Add(3 * time.Second)
	for time.Now().Before(deadline) {
		if a, ok := st.GetBySlug(acc.Slug); ok && !a.LastConnectedAt.IsZero() {
			break
		}
		time.Sleep(20 * time.Millisecond)
	}

	var wg sync.WaitGroup
	wg.Add(1)
	firstStatus := 0
	go func() {
		defer wg.Done()
		req, _ := http.NewRequest(http.MethodGet, ts.URL+"/_matrix/client/versions", nil)
		req.Host = acc.Slug + ".relay.test.local"
		resp, err := http.DefaultClient.Do(req)
		if err == nil {
			firstStatus = resp.StatusCode
			_ = resp.Body.Close()
		}
	}()

	// Wait until first request is holding the single slot inside upstream.
	select {
	case <-inUpstream:
	case <-time.After(3 * time.Second):
		t.Fatal("first request never reached upstream")
	}

	// Second concurrent request must be rejected with 429 immediately.
	req2, _ := http.NewRequest(http.MethodGet, ts.URL+"/_matrix/client/versions", nil)
	req2.Host = acc.Slug + ".relay.test.local"
	resp2, err := http.DefaultClient.Do(req2)
	if err != nil {
		t.Fatalf("second request failed: %v", err)
	}
	_ = resp2.Body.Close()
	if resp2.StatusCode != http.StatusTooManyRequests {
		t.Fatalf("expected 429 Too Many Requests, got %d", resp2.StatusCode)
	}

	close(gate)
	wg.Wait()
	if firstStatus != http.StatusOK {
		t.Fatalf("expected first request 200 OK, got %d", firstStatus)
	}
}
