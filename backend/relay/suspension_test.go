package relay_test

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/baldarn/confluo/relay/internal/server"
	"github.com/baldarn/confluo/relay/internal/store"
)

func adminPause(st *store.Store, slug string) error {
	_, err := st.SetSuspended(slug, true)
	return err
}

func adminResume(st *store.Store, slug string) error {
	_, err := st.SetSuspended(slug, false)
	return err
}

func billingEvent(event string) func(*store.Store, string) error {
	return func(st *store.Store, slug string) error {
		_, err := st.ApplyBillingEvent(slug, event, time.Time{})
		return err
	}
}

func TestAdminPauseAndBillingSuspensionStayIndependent(t *testing.T) {
	now := time.Date(2026, 12, 11, 12, 0, 0, 0, time.UTC)
	tests := []struct {
		name       string
		steps      []func(*store.Store, string) error
		wantStatus string
	}{
		{"admin pause survives subscription.renewed", []func(*store.Store, string) error{adminPause, billingEvent("subscription.renewed")}, "suspended"},
		{"admin pause survives subscription.active", []func(*store.Store, string) error{adminPause, billingEvent("subscription.active")}, "suspended"},
		{"admin resume keeps billing suspension", []func(*store.Store, string) error{billingEvent("account.suspended"), adminResume}, "suspended"},
		{"renewal lifts billing suspension", []func(*store.Store, string) error{billingEvent("account.suspended"), billingEvent("subscription.renewed")}, "active"},
		{"admin resume lifts admin pause", []func(*store.Store, string) error{adminPause, adminResume}, "trial"},
		{"both sources must be lifted", []func(*store.Store, string) error{adminPause, billingEvent("account.suspended"), adminResume, billingEvent("subscription.renewed")}, "active"},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			st, err := store.New("")
			if err != nil {
				t.Fatal(err)
			}
			st.SetClock(func() time.Time { return now })
			acc, _, err := st.CreateTrial()
			if err != nil {
				t.Fatal(err)
			}
			for _, step := range tc.steps {
				if err := step(st, acc.Slug); err != nil {
					t.Fatal(err)
				}
			}
			got, _ := st.GetBySlug(acc.Slug)
			if status := got.EffectiveStatus(now); status != tc.wantStatus {
				t.Fatalf("status = %q, want %q (%+v)", status, tc.wantStatus, got)
			}
			if got.IsSuspended() != (tc.wantStatus == "suspended") {
				t.Fatalf("IsSuspended = %v, want status %q", got.IsSuspended(), tc.wantStatus)
			}
		})
	}
}

func TestLegacySuspendedAccountLoadsAsAdminPause(t *testing.T) {
	now := time.Date(2026, 12, 11, 12, 0, 0, 0, time.UTC)
	storePath := filepath.Join(t.TempDir(), "accounts.json")
	legacy := `[{"slug":"u-legacy","token_hash":"abc","created_at":"2026-12-01T00:00:00Z","trial_expires_at":"2026-12-31T00:00:00Z","suspended":true}]`
	if err := os.WriteFile(storePath, []byte(legacy), 0o600); err != nil {
		t.Fatal(err)
	}
	st, err := store.New(storePath)
	if err != nil {
		t.Fatal(err)
	}
	st.SetClock(func() time.Time { return now })

	acc, ok := st.GetBySlug("u-legacy")
	if !ok || !acc.AdminSuspended || acc.BillingSuspended || !acc.IsSuspended() {
		t.Fatalf("legacy suspended account must load as admin pause, got %+v", acc)
	}
	if acc, _ = st.ApplyBillingEvent("u-legacy", "subscription.renewed", time.Time{}); !acc.IsSuspended() {
		t.Fatalf("renewal must not lift a legacy suspension, got %+v", acc)
	}
	if acc, _ = st.SetSuspended("u-legacy", false); acc.IsSuspended() {
		t.Fatalf("admin resume must lift a legacy suspension, got %+v", acc)
	}
}

func TestAdminOutputReportsEffectiveSuspension(t *testing.T) {
	now := time.Date(2026, 12, 11, 12, 0, 0, 0, time.UTC)
	st, err := store.New("")
	if err != nil {
		t.Fatal(err)
	}
	st.SetClock(func() time.Time { return now })
	relaySrv := server.New(server.Config{BaseDomain: "relay.confluo.app", PoWDifficulty: 8}, st)
	adminToken := "admin-suspension-secret"
	adminTS := httptest.NewServer(relaySrv.AdminHandler(adminToken))
	defer adminTS.Close()

	acc, _, err := st.CreateTrial()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := st.ApplyBillingEvent(acc.Slug, "account.suspended", time.Time{}); err != nil {
		t.Fatal(err)
	}

	req, _ := http.NewRequest(http.MethodPost, adminTS.URL+"/admin/accounts/"+acc.Slug+"/resume", nil)
	req.Header.Set("Authorization", "Bearer "+adminToken)
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	var body struct {
		Status    string `json:"status"`
		Suspended bool   `json:"suspended"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&body); err != nil {
		t.Fatal(err)
	}
	_ = resp.Body.Close()
	if resp.StatusCode != http.StatusOK || !body.Suspended || body.Status != "suspended" {
		t.Fatalf("resume must report the remaining billing suspension (%d): %+v", resp.StatusCode, body)
	}

	sum := relaySrv.BuildAdminSummary()
	if len(sum.Accounts) != 1 || sum.Counts.Suspended != 1 {
		t.Fatalf("unexpected admin summary: %+v", sum)
	}
	view := sum.Accounts[0]
	if !view.Suspended || view.AdminSuspended || !view.BillingSuspended || view.Status != "suspended" {
		t.Fatalf("admin view must expose effective and per-source suspension, got %+v", view)
	}
}
