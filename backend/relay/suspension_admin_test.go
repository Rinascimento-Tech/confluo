package relay_test

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"net/url"
	"testing"

	"github.com/baldarn/confluo/relay/internal/server"
)

const suspensionTestBaseDomain = "relay.confluo.app"

func TestAdminOutputReportsEffectiveSuspension(t *testing.T) {
	st := newSuspensionTestStore(t, "")
	relaySrv := server.New(server.Config{BaseDomain: suspensionTestBaseDomain, PoWDifficulty: 8}, st)
	adminToken := "admin-suspension-secret"
	adminTS := httptest.NewServer(relaySrv.AdminHandler(adminToken))
	defer adminTS.Close()

	slug := createTrialSlug(t, st)
	applySteps(t, st, slug, billingEvent("account.suspended"))

	req, _ := http.NewRequest(http.MethodPost, adminTS.URL+"/admin/accounts/"+slug+"/resume", nil)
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

func TestBillingSuspensionDeniesCertificateUntilRenewal(t *testing.T) {
	st := newSuspensionTestStore(t, "")
	relayTS := httptest.NewServer(server.New(server.Config{BaseDomain: suspensionTestBaseDomain, PoWDifficulty: 8}, st))
	defer relayTS.Close()
	slug := createTrialSlug(t, st)
	tlsAskURL := relayTS.URL + "/internal/tls-ask?domain=" + url.QueryEscape(slug+"."+suspensionTestBaseDomain)

	steps := []struct {
		name     string
		step     storeStep
		wantCode int
	}{
		{"paid account", billingEvent("subscription.active"), http.StatusOK},
		{"billing suspension", billingEvent("account.suspended"), http.StatusForbidden},
		{"admin resume", adminResume, http.StatusForbidden},
		{"renewal", billingEvent("subscription.renewed"), http.StatusOK},
	}
	for _, tc := range steps {
		applySteps(t, st, slug, tc.step)
		resp, err := http.Get(tlsAskURL)
		if err != nil {
			t.Fatal(err)
		}
		_ = resp.Body.Close()
		if resp.StatusCode != tc.wantCode {
			t.Fatalf("%s: tls-ask = %d, want %d", tc.name, resp.StatusCode, tc.wantCode)
		}
	}
}
