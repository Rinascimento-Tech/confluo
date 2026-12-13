from __future__ import annotations

import copy
from typing import Any, Awaitable, Callable


class SessionRollbackMixin:
    session_attributes: tuple[str, ...] = ()

    def _sync_cookie_jar(self) -> None:
        raise NotImplementedError

    async def _login_or_restore(
        self, login: Callable[[], Awaitable[dict[str, Any]]]
    ) -> dict[str, Any]:
        previous_state = {name: copy.copy(getattr(self, name)) for name in self.session_attributes}
        try:
            return await login()
        except BaseException:
            for name, value in previous_state.items():
                setattr(self, name, value)
            self._sync_cookie_jar()
            raise
