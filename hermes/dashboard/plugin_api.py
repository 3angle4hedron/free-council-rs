"""Free Council dashboard plugin — thin argv/file glue.

Mounted at /api/plugins/free-council/. Runs `free-council seats list` and
`free-council daily` with argv (never a shell), and reads the JSON files the
binary writes under ~/.hermes/free-council/.
"""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path
from typing import Any

from fastapi import APIRouter, HTTPException

router = APIRouter()

TIMEOUT_SEATS = 45
TIMEOUT_DAILY = 60
MAX_JSON_BYTES = 2 * 1024 * 1024


def _home() -> Path:
    return Path.home()


def _bin(name: str) -> str | None:
    if name != "free-council":
        return None
    found = shutil.which(name)
    if found:
        return found
    candidate = _home() / ".local" / "bin" / "free-council"
    return str(candidate) if candidate.is_file() else None


def _run(args: list[str], timeout: int) -> dict[str, Any]:
    binary = _bin("free-council")
    if binary is None:
        return {"ok": False, "error": "free-council binary not installed", "returncode": None, "stdout": "", "stderr": ""}
    try:
        cp = subprocess.run(
            [binary, *args],
            capture_output=True,
            text=True,
            timeout=timeout,
            shell=False,
            stdin=subprocess.DEVNULL,
        )
    except FileNotFoundError:
        return {"ok": False, "error": "free-council binary not installed", "returncode": None, "stdout": "", "stderr": ""}
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": f"timed out after {timeout}s", "returncode": None, "stdout": "", "stderr": ""}
    except OSError as exc:
        return {"ok": False, "error": f"could not run free-council: {exc}", "returncode": None, "stdout": "", "stderr": ""}
    return {
        "ok": cp.returncode == 0,
        "returncode": cp.returncode,
        "stdout": (cp.stdout or "")[:60000],
        "stderr": (cp.stderr or "")[:4000],
    }


def _text(proc: dict[str, Any]) -> str:
    out = (proc.get("stdout") or "").strip()
    err = (proc.get("stderr") or "").strip()
    if out and err:
        return out + "\n" + err
    return out or err or str(proc.get("error") or "")


def _read_json(path: Path) -> Any:
    try:
        if path.is_symlink() or not path.is_file():
            return None
        if path.stat().st_size > MAX_JSON_BYTES:
            return None
        return json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        return None


@router.get("/health")
def health() -> dict[str, Any]:
    binary = _bin("free-council")
    if binary is None:
        return {"ok": False, "error": "free-council binary not installed"}
    proc = _run(["--version"], 15)
    return {"ok": bool(proc.get("ok")), "binary": binary, "version": _text(proc)}


@router.get("/seats")
def seats() -> dict[str, Any]:
    proc = _run(["seats", "list"], TIMEOUT_SEATS)
    dir_path = _home() / ".hermes" / "free-council"
    seats_doc = _read_json(dir_path / "seats.json")
    state_doc = _read_json(dir_path / "state.json")
    today = ""
    try:
        today_path = dir_path / "today.md"
        if today_path.is_file() and today_path.stat().st_size <= MAX_JSON_BYTES:
            today = today_path.read_text(encoding="utf-8-sig")
    except OSError:
        today = ""
    if proc.get("ok") or isinstance(seats_doc, list):
        return {
            "ok": True,
            "seats": seats_doc if isinstance(seats_doc, list) else [],
            "state": state_doc if isinstance(state_doc, dict) else {},
            "today_md": today,
            "text": _text(proc),
        }
    return {"ok": False, "error": _text(proc), "seats": seats_doc if isinstance(seats_doc, list) else [], "text": _text(proc)}


@router.post("/daily")
def daily() -> dict[str, Any]:
    proc = _run(["daily"], TIMEOUT_DAILY)
    return {"ok": bool(proc.get("ok")), "text": _text(proc), "returncode": proc.get("returncode")}


@router.get("/daily")
def daily_get() -> dict[str, Any]:
    return daily()


@router.get("/receipts")
def receipts() -> dict[str, Any]:
    root = _home() / ".hermes" / "free-council" / "receipts"
    if not root.is_dir():
        return {"ok": True, "receipts": []}
    items: list[tuple[int, str, Path]] = []
    try:
        for entry in root.iterdir():
            if entry.is_file() and not entry.is_symlink():
                try:
                    items.append((int(entry.stat().st_mtime), entry.name, entry))
                except OSError:
                    continue
    except OSError as exc:
        raise HTTPException(status_code=500, detail=f"cannot read receipts: {exc}")
    items.sort(key=lambda item: (-item[0], item[1]))
    out: list[dict[str, Any]] = []
    for mtime, name, path in items[:10]:
        try:
            data = _read_json(path)
        except Exception:
            data = None
        out.append({"name": name, "modified": mtime, "data": data})
    return {"ok": True, "receipts": out}
