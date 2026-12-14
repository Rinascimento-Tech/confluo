package relay_test

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/baldarn/confluo/relay/internal/store"
)

type storeStep = func(*store.Store, string) error

var suspensionTestNow = time.Date(2026, 12, 11, 12, 0, 0, 0, time.UTC)

func adminPause(st *store.Store, slug string) error {
	_, err := st.SetAdminSuspended(slug, true)
	return err
}

func adminResume(st *store.Store, slug string) error {
	_, err := st.SetAdminSuspended(slug, false)
	return err
}

func billingEvent(event string) storeStep {
	return func(st *store.Store, slug string) error {
		_, err := st.ApplyBillingEvent(slug, event, time.Time{})
		return err
	}
}

func applySteps(t *testing.T, st *store.Store, slug string, steps ...storeStep) {
	t.Helper()
	for _, step := range steps {
		if err := step(st, slug); err != nil {
			t.Fatal(err)
		}
	}
}

func newSuspensionTestStore(t *testing.T, storePath string) *store.Store {
	t.Helper()
	st, err := store.New(storePath)
	if err != nil {
		t.Fatal(err)
	}
	st.SetClock(func() time.Time { return suspensionTestNow })
	return st
}

func createTrialSlug(t *testing.T, st *store.Store) string {
	t.Helper()
	acc, _, err := st.CreateTrial()
	if err != nil {
		t.Fatal(err)
	}
	return acc.Slug
}

func readPersistedAccount(t *testing.T, storePath string) map[string]any {
	t.Helper()
	data, err := os.ReadFile(storePath)
	if err != nil {
		t.Fatal(err)
	}
	var accounts []map[string]any
	if err := json.Unmarshal(data, &accounts); err != nil {
		t.Fatal(err)
	}
	if len(accounts) != 1 {
		t.Fatalf("expected one persisted account, got %d", len(accounts))
	}
	return accounts[0]
}

func TestAdminPauseAndBillingSuspensionStayIndependent(t *testing.T) {
	tests := []struct {
		name       string
		steps      []storeStep
		wantStatus string
	}{
		{"admin pause survives subscription.renewed", []storeStep{adminPause, billingEvent("subscription.renewed")}, "suspended"},
		{"admin pause survives subscription.active", []storeStep{adminPause, billingEvent("subscription.active")}, "suspended"},
		{"admin pause survives subscription.canceled", []storeStep{adminPause, billingEvent("subscription.canceled")}, "suspended"},
		{"admin resume keeps billing suspension", []storeStep{billingEvent("account.suspended"), adminResume}, "suspended"},
		{"renewal lifts billing suspension", []storeStep{billingEvent("account.suspended"), billingEvent("subscription.renewed")}, "active"},
		{"admin resume lifts admin pause", []storeStep{adminPause, adminResume}, "trial"},
		{"both sources must be lifted", []storeStep{adminPause, billingEvent("account.suspended"), adminResume, billingEvent("subscription.renewed")}, "active"},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			st := newSuspensionTestStore(t, "")
			slug := createTrialSlug(t, st)
			applySteps(t, st, slug, tc.steps...)
			got, _ := st.GetBySlug(slug)
			if status := got.EffectiveStatus(suspensionTestNow); status != tc.wantStatus {
				t.Fatalf("status = %q, want %q (%+v)", status, tc.wantStatus, got)
			}
			if got.IsSuspended() != (tc.wantStatus == "suspended") {
				t.Fatalf("IsSuspended = %v, want status %q", got.IsSuspended(), tc.wantStatus)
			}
		})
	}
}

func TestLegacySuspendedAccountLoadsAsAdminPause(t *testing.T) {
	storePath := filepath.Join(t.TempDir(), "accounts.json")
	legacy := `[{"slug":"u-legacy","token_hash":"abc","created_at":"2026-12-01T00:00:00Z","trial_expires_at":"2026-12-31T00:00:00Z","suspended":true}]`
	if err := os.WriteFile(storePath, []byte(legacy), 0o600); err != nil {
		t.Fatal(err)
	}
	st := newSuspensionTestStore(t, storePath)

	acc, ok := st.GetBySlug("u-legacy")
	if !ok || !acc.AdminSuspended || acc.BillingSuspended || !acc.IsSuspended() {
		t.Fatalf("legacy suspended account must load as admin pause, got %+v", acc)
	}
	if acc, _ = st.ApplyBillingEvent("u-legacy", "subscription.renewed", time.Time{}); !acc.IsSuspended() {
		t.Fatalf("renewal must not lift a legacy suspension, got %+v", acc)
	}
	if acc, _ = st.SetAdminSuspended("u-legacy", false); acc.IsSuspended() {
		t.Fatalf("admin resume must lift a legacy suspension, got %+v", acc)
	}
}

func TestSuspensionFlagsPersistAcrossRestart(t *testing.T) {
	storePath := filepath.Join(t.TempDir(), "accounts.json")
	st := newSuspensionTestStore(t, storePath)
	slug := createTrialSlug(t, st)
	applySteps(t, st, slug, adminPause, billingEvent("account.suspended"))

	persisted := readPersistedAccount(t, storePath)
	if persisted["suspended"] != true || persisted["billing_suspended"] != true {
		t.Fatalf("both suspension flags must be persisted, got %v", persisted)
	}
	reloaded, _ := newSuspensionTestStore(t, storePath).GetBySlug(slug)
	if !reloaded.AdminSuspended || !reloaded.BillingSuspended {
		t.Fatalf("both suspension flags must survive a restart, got %+v", reloaded)
	}

	applySteps(t, st, slug, adminResume, billingEvent("subscription.renewed"))
	persisted = readPersistedAccount(t, storePath)
	_, hasAdminFlag := persisted["suspended"]
	_, hasBillingFlag := persisted["billing_suspended"]
	if hasAdminFlag || hasBillingFlag {
		t.Fatalf("cleared suspension flags must be omitted, got %v", persisted)
	}
}
