from __future__ import annotations

from dataclasses import dataclass, field

import httpx

from connectors.base import RateLimitedError

MAX_TRANSACTION_ATTEMPTS = 5


class RetryableTransactionError(Exception):
    pass


def is_retryable_error(exc: BaseException) -> bool:
    if isinstance(exc, httpx.HTTPStatusError):
        status = exc.response.status_code
        return status == 429 or status >= 500
    return isinstance(exc, (httpx.TransportError, RateLimitedError))


@dataclass
class TransactionState:
    handled_event_ids: set[str] = field(default_factory=set)
    attempts: int = 0

    def is_handled(self, event_id: str) -> bool:
        return bool(event_id) and event_id in self.handled_event_ids

    def mark_handled(self, event_id: str) -> None:
        if event_id:
            self.handled_event_ids.add(event_id)

    @property
    def is_exhausted(self) -> bool:
        return self.attempts >= MAX_TRANSACTION_ATTEMPTS
