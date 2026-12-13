from __future__ import annotations

import httpx
import pytest

from connectors.base import RateLimitedError
from transaction_retry import MAX_TRANSACTION_ATTEMPTS, TransactionState, is_retryable_error


def _status_error(status: int) -> httpx.HTTPStatusError:
    request = httpx.Request("POST", "http://synapse:8008/_matrix/client/v3/join/room")
    return httpx.HTTPStatusError("failed", request=request, response=httpx.Response(status, request=request))


@pytest.mark.parametrize("status", [429, 500, 502, 503])
def test_rate_limit_and_server_errors_are_retryable(status) -> None:
    assert is_retryable_error(_status_error(status))


@pytest.mark.parametrize("status", [400, 403, 404])
def test_client_errors_are_permanent(status) -> None:
    assert not is_retryable_error(_status_error(status))


def test_transport_errors_and_connector_rate_limits_are_retryable() -> None:
    assert is_retryable_error(httpx.ConnectError("refused"))
    assert is_retryable_error(httpx.ReadTimeout("timeout"))
    assert is_retryable_error(RateLimitedError("slow down"))


def test_unexpected_exceptions_are_permanent() -> None:
    assert not is_retryable_error(Exception("bug"))
    assert not is_retryable_error(KeyError("missing"))


def test_transaction_state_tracks_handled_events_and_exhaustion() -> None:
    state = TransactionState()
    state.mark_handled("$a")
    state.mark_handled("")

    assert state.is_handled("$a")
    assert not state.is_handled("")
    assert state.handled_event_ids == {"$a"}
    state.attempts = MAX_TRANSACTION_ATTEMPTS - 1
    assert not state.is_exhausted
    state.attempts = MAX_TRANSACTION_ATTEMPTS
    assert state.is_exhausted
