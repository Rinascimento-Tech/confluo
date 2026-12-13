from __future__ import annotations

import copy
from typing import Any, Awaitable, Callable

import httpx


class SessionRollbackMixin:
    session_attributes: tuple[str, ...] = ()
    _client: httpx.AsyncClient

    async def _login_or_restore(
        self, login: Callable[[], Awaitable[dict[str, Any]]]
    ) -> dict[str, Any]:
        previous_state = {name: copy.copy(getattr(self, name)) for name in self.session_attributes}
        previous_cookies = list(self._client.cookies.jar)
        try:
            return await login()
        except BaseException:
            for name, value in previous_state.items():
                setattr(self, name, value)
            self._client.cookies.clear()
            for cookie in previous_cookies:
                self._client.cookies.jar.set_cookie(cookie)
            raise
