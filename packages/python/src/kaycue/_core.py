"""Sends messages to the WebAssembly core, as described in crates/kaycue-wasm/PROTOCOL.md."""

import json
from importlib.resources import files
from threading import Lock
from typing import Any

from wasmtime import Engine, Func, Instance, Memory, Module, Store

_compiled: tuple[Engine, Module] | None = None
_compile_lock = Lock()


class KayCueConfigError(Exception):
    """The application made a mistake in the schema or the access rules. Do not show this to users."""


def _compile() -> tuple[Engine, Module]:
    """Compiles the WebAssembly file once and shares it between all instances."""
    global _compiled
    with _compile_lock:
        if _compiled is None:
            engine = Engine()
            _compiled = engine, Module(engine, files("kaycue").joinpath("kaycue.wasm").read_bytes())
        return _compiled


class _Instance:
    def __init__(self) -> None:
        engine, module = _compile()
        self._store = Store(engine)
        self._exports = Instance(self._store, module, []).exports(self._store)

    def _call(self, name: str, *args: int) -> int:
        function = self._exports[name]
        assert isinstance(function, Func)
        result = function(self._store, *args)
        # Wasmtime returns signed integers, but addresses and lengths are unsigned.
        return int(result) & 0xFFFFFFFF if result is not None else 0

    def send(self, request: bytes) -> dict[str, Any]:
        memory = self._exports["memory"]
        assert isinstance(memory, Memory)
        address = self._call("kaycue_reserve", len(request))
        memory.write(self._store, request, address)
        length = self._call("kaycue_call")
        address = self._call("kaycue_response")
        response: dict[str, Any] = json.loads(memory.read(self._store, address, address + length))
        return response


def _encode(request: dict[str, Any]) -> bytes:
    try:
        return json.dumps(request, ensure_ascii=False, allow_nan=False).encode()
    except UnicodeEncodeError:
        # A query cannot cause this, because its surrogates have been replaced.
        raise KayCueConfigError("A name or value contains half of a surrogate pair, which is not valid text.") from None


def _check(response: dict[str, Any]) -> dict[str, Any]:
    if "configError" in response:
        raise KayCueConfigError(response["configError"])
    return response


class Core:
    """A WebAssembly instance that holds one schema. The lock lets several threads share it."""

    def __init__(self, tables: list[dict[str, Any]]) -> None:
        self._schema = _encode({"method": "setSchema", "tables": tables})
        self._lock = Lock()
        self._instance: _Instance | None = None
        with self._lock:
            self._instance = self._start()

    def _start(self) -> _Instance:
        instance = _Instance()
        _check(instance.send(self._schema))
        return instance

    def call(self, request: dict[str, Any]) -> dict[str, Any]:
        data = _encode(request)
        with self._lock:
            try:
                if self._instance is None:
                    self._instance = self._start()
                response = self._instance.send(data)
            except BaseException:
                # After a crash, the state of the instance is unknown. The next call starts a new one.
                self._instance = None
                raise
        return _check(response)
