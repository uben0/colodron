#!/usr/bin/env python3
"""End-to-end UI test for colodron, driven through AT-SPI.

Drives the real GTK window on a *copy* of an audio file:

  * Save starts insensitive
  * editing a field enables Save
  * reverting the field disables it again
  * an invalid number keeps Save disabled
  * a valid change enables it again
  * clicking Save writes the file and closes the window

`pyatspi` cannot be used here: the current nixpkgs build is GI-based and the
Atspi typelib needs a `DBus-1.0` typelib that glib no longer ships.  Instead we
call `libatspi` directly via ctypes, which sidesteps GObject Introspection.

Usage:
    scripts/a11y_test.py path/to/audio.mp3
    scripts/a11y_test.py --binary target/debug/colodron path/to/audio.ogg
"""

from __future__ import annotations

import argparse
import ctypes
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

SENSITIVE = 24  # AtspiStateType::ATSPI_STATE_SENSITIVE
NEW_TITLE = "A11y Title"
NEW_YEAR = "1999"


# --- library discovery -------------------------------------------------------


def _first_existing(paths: list[str | None]) -> str | None:
    for path in paths:
        if path and Path(path).exists():
            return path
    return None


def _pkg_config_libdir(package: str) -> Path | None:
    """Ask pkg-config where a package's libraries live (works inside `nix develop`)."""
    try:
        result = subprocess.run(
            ["pkg-config", "--variable=libdir", package],
            capture_output=True,
            text=True,
            check=True,
        )
    except (OSError, subprocess.CalledProcessError):
        return None
    value = result.stdout.strip()
    return Path(value) if value else None


def find_glib_lib() -> Path:
    """Return the directory holding libglib-2.0.so.0."""
    hint = os.environ.get("COLODRON_GLIB_LIB")
    if hint:
        return Path(hint).parent

    libdir = _pkg_config_libdir("glib-2.0")
    if libdir and (libdir / "libglib-2.0.so.0").exists():
        return libdir

    # GI_TYPELIB_PATH usually points at <glib>/lib/girepository-1.0.
    for entry in os.environ.get("GI_TYPELIB_PATH", "").split(":"):
        candidate = Path(entry).parent / "libglib-2.0.so.0"
        if candidate.exists():
            return candidate.parent

    for system in ("/run/current-system/sw/lib", "/usr/lib/x86_64-linux-gnu", "/usr/lib64"):
        if Path(system, "libglib-2.0.so.0").exists():
            return Path(system)

    raise SystemExit("could not find libglib-2.0.so.0; set COLODRON_GLIB_LIB to its full path")


def find_atspi_lib() -> str:
    atspi_libdir = _pkg_config_libdir("atspi-2")
    hint = _first_existing(
        [
            os.environ.get("COLODRON_ATSPI_LIB"),
            str(atspi_libdir / "libatspi.so.0") if atspi_libdir else None,
            "/run/current-system/sw/lib/libatspi.so.0",
            "/usr/lib/x86_64-linux-gnu/libatspi.so.0",
            "/usr/lib64/libatspi.so.0",
        ]
    )
    if hint:
        return hint
    raise SystemExit("could not find libatspi.so.0; set COLODRON_ATSPI_LIB to its full path")


# --- AT-SPI bindings ---------------------------------------------------------

Ptr = ctypes.c_void_p


class A11y:
    """Minimal ctypes wrapper around the parts of libatspi we need."""

    def __init__(self) -> None:
        glib_dir = find_glib_lib()
        self.liba = ctypes.CDLL(find_atspi_lib(), mode=ctypes.RTLD_GLOBAL)
        self.glib = ctypes.CDLL(str(glib_dir / "libglib-2.0.so.0"), mode=ctypes.RTLD_GLOBAL)
        self.gobj = ctypes.CDLL(str(glib_dir / "libgobject-2.0.so.0"), mode=ctypes.RTLD_GLOBAL)

        self._proto("atspi_init", [], ctypes.c_int)
        self._proto("atspi_exit", [], None)
        self._proto("atspi_get_desktop", [ctypes.c_int], Ptr)
        self._proto("atspi_accessible_get_child_count", [Ptr, Ptr], ctypes.c_int)
        self._proto("atspi_accessible_get_child_at_index", [Ptr, ctypes.c_int, Ptr], Ptr)
        self._proto("atspi_accessible_get_name", [Ptr, Ptr], Ptr)
        self._proto("atspi_accessible_get_role_name", [Ptr, Ptr], Ptr)
        self._proto("atspi_accessible_get_state_set", [Ptr], Ptr)
        self._proto("atspi_state_set_contains", [Ptr, ctypes.c_int], ctypes.c_int)
        self._proto("atspi_accessible_get_action_iface", [Ptr], Ptr)
        self._proto("atspi_action_do_action", [Ptr, ctypes.c_int, Ptr], ctypes.c_int)
        self._proto("atspi_accessible_get_editable_text_iface", [Ptr], Ptr)
        self._proto("atspi_editable_text_set_text_contents", [Ptr, ctypes.c_char_p, Ptr], ctypes.c_int)
        self._proto("atspi_accessible_get_text_iface", [Ptr], Ptr)
        self._proto("atspi_text_get_text", [Ptr, ctypes.c_int, ctypes.c_int, Ptr], Ptr)

        self.glib.g_free.argtypes = [Ptr]
        self.gobj.g_object_unref.argtypes = [Ptr]

        if self.liba.atspi_init() != 0:
            raise SystemExit("atspi_init() failed; is an accessibility bus running?")

        self.desktop = self.liba.atspi_get_desktop(0)

    def _proto(self, name: str, argtypes: list, restype) -> None:
        fn = getattr(self.liba, name)
        fn.argtypes = argtypes
        fn.restype = restype

    def close(self) -> None:
        self.liba.atspi_exit()

    # -- strings --------------------------------------------------------------

    def _take_string(self, pointer: int | None) -> str:
        if not pointer:
            return ""
        value = ctypes.cast(pointer, ctypes.c_char_p).value or b""
        self.glib.g_free(pointer)
        return value.decode("utf-8", "replace")

    def name(self, node: int) -> str:
        return self._take_string(self.liba.atspi_accessible_get_name(node, None))

    def role(self, node: int) -> str:
        return self._take_string(self.liba.atspi_accessible_get_role_name(node, None))

    # -- tree ----------------------------------------------------------------

    def child_count(self, node: int) -> int:
        return self.liba.atspi_accessible_get_child_count(node, None)

    def child_at(self, node: int, index: int) -> int:
        return self.liba.atspi_accessible_get_child_at_index(node, index, None)

    def children(self, node: int) -> list[int]:
        return [self.child_at(node, i) for i in range(self.child_count(node))]

    def walk(self, root: int):
        stack = [root]
        while stack:
            node = stack.pop()
            yield node
            stack.extend(reversed(self.children(node)))

    def find(self, root: int, role: str | None = None, name: str | None = None):
        for node in self.walk(root):
            if role is not None and self.role(node) != role:
                continue
            if name is not None and self.name(node) != name:
                continue
            return node
        return None

    def find_app(self, app_name: str):
        for node in self.children(self.desktop):
            if self.name(node) == app_name:
                return node
        return None

    # -- state ---------------------------------------------------------------

    def sensitive(self, node: int) -> bool:
        states = self.liba.atspi_accessible_get_state_set(node)
        if not states:
            return False
        try:
            return bool(self.liba.atspi_state_set_contains(states, SENSITIVE))
        finally:
            self.gobj.g_object_unref(states)

    # -- actions -------------------------------------------------------------

    def click(self, node: int) -> bool:
        iface = self.liba.atspi_accessible_get_action_iface(node)
        if not iface:
            return False
        try:
            return bool(self.liba.atspi_action_do_action(iface, 0, None))
        finally:
            self.gobj.g_object_unref(iface)

    def set_text(self, node: int, value: str) -> bool:
        iface = self.liba.atspi_accessible_get_editable_text_iface(node)
        if not iface:
            return False
        try:
            return bool(self.liba.atspi_editable_text_set_text_contents(iface, value.encode(), None))
        finally:
            self.gobj.g_object_unref(iface)

    def text(self, node: int) -> str:
        iface = self.liba.atspi_accessible_get_text_iface(node)
        if not iface:
            return ""
        try:
            return self._take_string(self.liba.atspi_text_get_text(iface, 0, -1, None))
        finally:
            self.gobj.g_object_unref(iface)


# --- test runner -------------------------------------------------------------


def wait_for(description: str, predicate, timeout: float = 10.0, interval: float = 0.05):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = predicate()
        if value:
            return value
        time.sleep(interval)
    raise TimeoutError(f"timed out waiting for {description}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("audio", type=Path, help="audio file to open (a copy is used, the original is untouched)")
    parser.add_argument("--binary", type=Path, help="path to colodron (default: target/debug/colodron)")
    parser.add_argument("--keep", action="store_true", help="keep the edited copy after the test")
    args = parser.parse_args()

    repo = Path(__file__).resolve().parent.parent
    binary = (args.binary or Path(os.environ.get("COLODRON_ADW", repo / "target/debug/colodron"))).resolve()
    if not binary.exists():
        raise SystemExit(f"{binary} does not exist; run `cargo build` first")
    if not args.audio.exists():
        raise SystemExit(f"{args.audio} does not exist")

    workdir = Path(tempfile.mkdtemp(prefix="colodron-a11y-"))
    target = workdir / args.audio.name
    shutil.copy2(args.audio, target)

    print(f"audio:  {args.audio} (copied to {target})")
    print(f"binary: {binary}")

    a11y = A11y()
    proc = subprocess.Popen([str(binary), str(target)], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    failures: list[str] = []

    def check(label: str, condition: bool) -> None:
        status = "PASS" if condition else "FAIL"
        print(f"  [{status}] {label}")
        if not condition:
            failures.append(label)

    try:
        app = wait_for("the application on the accessibility bus", lambda: a11y.find_app(binary.name))
        save = wait_for("the Save button", lambda: a11y.find(app, role="button", name="Save"))
        title = wait_for("the Title field", lambda: a11y.find(app, role="text", name="Title"))
        year = wait_for("the Year field", lambda: a11y.find(app, role="text", name="Year"))

        check("Save is insensitive on open", not a11y.sensitive(save))

        original_title = a11y.text(title)
        print(f"  [INFO] original Title: {original_title!r}")

        check("editing Title succeeds", a11y.set_text(title, NEW_TITLE))
        check(
            "Save becomes sensitive after editing Title",
            bool(wait_for("Save to become sensitive", lambda: a11y.sensitive(save), timeout=3)),
        )

        check("reverting Title succeeds", a11y.set_text(title, original_title))
        check(
            "Save becomes insensitive after reverting Title",
            bool(wait_for("Save to become insensitive", lambda: not a11y.sensitive(save), timeout=3)),
        )

        check("typing an invalid number succeeds", a11y.set_text(year, "abc"))
        check(
            "Save stays insensitive with an invalid number",
            bool(wait_for("Save to stay insensitive", lambda: not a11y.sensitive(save), timeout=3)),
        )

        check("typing a valid number succeeds", a11y.set_text(year, NEW_YEAR))
        check(
            "Save becomes sensitive with a valid number",
            bool(wait_for("Save to become sensitive", lambda: a11y.sensitive(save), timeout=3)),
        )

        check("editing Title again succeeds", a11y.set_text(title, NEW_TITLE))
        check(
            "clicking Save succeeds",
            a11y.click(save),
        )

        closed = wait_for("the window to close", lambda: proc.poll() is not None, timeout=5)
        check("window closes after Save", closed)

        data = target.read_bytes()
        check(f"file contains the new title ({NEW_TITLE!r})", NEW_TITLE.encode() in data)
        check(f"file contains the new year ({NEW_YEAR!r})", NEW_YEAR.encode() in data)

        if proc.returncode not in (0, None):
            stderr = proc.stderr.read().decode("utf-8", "replace") if proc.stderr else ""
            check(f"application exited cleanly (status {proc.returncode})\n{stderr}", False)
    except (TimeoutError, AssertionError) as error:
        failures.append(str(error))
        print(f"  [FAIL] {error}")
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                proc.kill()
        a11y.close()
        if args.keep:
            print(f"kept:  {target}")
        else:
            shutil.rmtree(workdir, ignore_errors=True)

    if failures:
        print(f"\n{len(failures)} check(s) failed")
        return 1
    print("\nall checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
