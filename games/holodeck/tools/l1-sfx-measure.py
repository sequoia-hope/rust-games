#!/usr/bin/env python3
"""Render, measure, and verify Holodeck Level 1 procedural SFX & loops (T0..T11)."""

from __future__ import annotations

import json
import math
import re
import struct
import subprocess
import sys
import wave
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
REPO = Path(__file__).resolve().parents[3]
LISTENING = TOOLS / "listening"
SFX_PREVIEW = TOOLS / "sfx-preview"
REPORT_PATH = TOOLS / "l1-sfx-report.json"
BASELINE_HASHES_PATH = LISTENING / "l1-baseline-hashes.json"
EXTRA_NOTICED_PATH = LISTENING / "l1-noticed-out-of-scope.json"

SFX_RS = REPO / "games/vr-playground/crates/vp_audio/src/sfx.rs"
LIB_RS = REPO / "games/vr-playground/crates/vp_audio/src/lib.rs"
RENDER_SFX_RS = REPO / "games/vr-playground/crates/vp_audio/examples/render_sfx.rs"

SILENCE_DBFS = -120.0

ONESHOTS = [
    ("T1", "shuttle_touchdown", "ShuttleTouchdown", 2.0, 3.0),
    ("T2", "hatch_open", "HatchOpen", 1.4, 1.8),
    ("T3", "signed_chime", "SignedChime", 0.5, 1.0),
    ("T4", "watch_on", "WatchOn", 0.4, 0.8),
    ("T5", "deck_door", "DeckDoor", 1.0, 1.3),
    ("T6", "program_start", "ProgramStart", 1.5, 2.5),
    ("T7", "program_end", "ProgramEnd", 1.5, 2.5),
]

LOOPS = [
    ("T8", "shuttle_cabin", "ShuttleCabin", 4.0),
    ("T9", "crowd_murmur", "CrowdMurmur", 6.0),
]

DEFAULT_NOTICED = [
    {
        "finding": "audio_all_events_mapped manual events slice omits Event::Holster, Event::MinigameLost, and Event::Impact.",
        "where": "games/vr-playground/crates/vp_audio/src/lib.rs:284-439",
        "why_not_acted": "FROZEN",
        "severity_guess": "MINOR",
        "evidence": "event_to_sound in sfx.rs:199,234,237 maps Holster, MinigameLost, and Impact, and the ALL_SOUNDS sweep at lib.rs:464 covers their SoundIds, so only the manual Event array omits those 3 variants.",
        "found_by": "author",
    },
    {
        "finding": "Existing baseline-sound-hashes.json contains 67 entries, predating SoundId::LogFreed and all 9 LoopKind variants.",
        "where": "games/holodeck/tools/listening/baseline-sound-hashes.json",
        "why_not_acted": "OUTSIDE_WRITE_SET",
        "severity_guess": "MINOR",
        "evidence": "baseline-sound-hashes.json has 67 keys vs 68 frozen SoundIds + 9 frozen LoopKinds = 77 keys captured in l1-baseline-hashes.json.",
        "found_by": "author",
    },
]

VALID_WHY = {"FROZEN", "OUT_OF_SCOPE", "OUTSIDE_WRITE_SET", "UNSURE", "NO_BUDGET"}
VALID_SEV = {"BLOCKER", "MAJOR", "MINOR", "UNKNOWN"}


def run_cmd(cmd: list[str], cwd: Path = REPO) -> tuple[int, str, str]:
    proc = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True)
    return proc.returncode, (proc.stdout or "").strip(), (proc.stderr or "").strip()


def to_dbfs(amp: float) -> float:
    if amp <= 1e-6:
        return SILENCE_DBFS
    return round(20.0 * math.log10(amp), 2)


def measure_wav(path: Path) -> dict:
    if not path.exists():
        return {
            "exists": False,
            "duration_s": 0.0,
            "rms_dbfs": SILENCE_DBFS,
            "peak_dbfs": SILENCE_DBFS,
            "first_250ms_rms_dbfs": SILENCE_DBFS,
            "tail_20ms_rms_dbfs": 0.0,
            "tail_20ms_peak_dbfs": 0.0,
            "max_1s_dev_db": 999.0,
            "clipped": True,
            "max_abs_pcm": 32767,
        }
    with wave.open(str(path), "rb") as w:
        sr = w.getframerate()
        nch = w.getnchannels()
        sw = w.getsampwidth()
        n_frames = w.getnframes()
        raw = w.readframes(n_frames)
    if sw != 2 or n_frames == 0 or sr <= 0 or nch <= 0:
        return {
            "exists": True,
            "duration_s": 0.0,
            "rms_dbfs": SILENCE_DBFS,
            "peak_dbfs": SILENCE_DBFS,
            "first_250ms_rms_dbfs": SILENCE_DBFS,
            "tail_20ms_rms_dbfs": 0.0,
            "tail_20ms_peak_dbfs": 0.0,
            "max_1s_dev_db": 999.0,
            "clipped": True,
            "max_abs_pcm": 32767,
        }

    total_samples = n_frames * nch
    samples = struct.unpack(f"<{total_samples}h", raw)
    inv = 1.0 / 32768.0
    max_abs = max(abs(s) for s in samples)
    clipped = max_abs >= 32767
    rms = math.sqrt(sum((s * inv) ** 2 for s in samples) / total_samples)
    peak = max_abs * inv
    rms_db = to_dbfs(rms)
    peak_db = to_dbfs(peak)

    n_first = min(n_frames, max(1, int(round(sr * 0.25)))) * nch
    first_rms = math.sqrt(sum((s * inv) ** 2 for s in samples[:n_first]) / n_first)

    n_tail = min(n_frames, max(1, int(round(sr * 0.020)))) * nch
    tail_slice = samples[-n_tail:]
    tail_rms = math.sqrt(sum((s * inv) ** 2 for s in tail_slice) / len(tail_slice))
    tail_peak = max(abs(s) for s in tail_slice) * inv

    win_samples = sr * nch
    n_wins = total_samples // win_samples
    win_dbs: list[float] = []
    for idx in range(n_wins):
        seg = samples[idx * win_samples : (idx + 1) * win_samples]
        w_rms = math.sqrt(sum((s * inv) ** 2 for s in seg) / len(seg))
        win_dbs.append(to_dbfs(w_rms))
    max_1s_dev = round(max((abs(w_db - rms_db) for w_db in win_dbs), default=0.0), 2)

    return {
        "exists": True,
        "duration_s": round(n_frames / sr, 4),
        "rms_dbfs": rms_db,
        "peak_dbfs": peak_db,
        "first_250ms_rms_dbfs": to_dbfs(first_rms),
        "tail_20ms_rms_dbfs": to_dbfs(tail_rms),
        "tail_20ms_peak_dbfs": to_dbfs(tail_peak),
        "max_1s_dev_db": max_1s_dev,
        "clipped": clipped,
        "max_abs_pcm": max_abs,
    }


def read_listening_log(slug: str) -> list[dict]:
    path = LISTENING / f"l1-{slug}.json"
    if not path.exists():
        return []
    try:
        data = json.loads(path.read_text())
    except json.JSONDecodeError:
        return []
    if isinstance(data, list):
        return [entry for entry in data if isinstance(entry, dict)]
    return []


def extract_block(text: str, start_marker: str, end_marker: str) -> str:
    i = text.find(start_marker)
    if i < 0:
        return ""
    j = text.find(end_marker, i + len(start_marker))
    if j < 0:
        return text[i:]
    return text[i : j + len(end_marker)]


def load_noticed() -> list[dict]:
    merged: list[dict] = []
    seen: set[tuple[str, str]] = set()

    sources = list(DEFAULT_NOTICED)
    if EXTRA_NOTICED_PATH.exists():
        try:
            extra = json.loads(EXTRA_NOTICED_PATH.read_text())
            if isinstance(extra, list):
                sources.extend(x for x in extra if isinstance(x, dict))
        except json.JSONDecodeError:
            pass

    for entry in sources:
        finding = str(entry.get("finding", "")).strip()
        where = str(entry.get("where", "")).strip()
        if not finding or not where or (finding, where) in seen:
            continue
        seen.add((finding, where))
        why = str(entry.get("why_not_acted", "OUT_OF_SCOPE")).strip().upper()
        if why not in VALID_WHY:
            why = "OUTSIDE_WRITE_SET" if "WRITE" in why else "OUT_OF_SCOPE"
        sev = str(entry.get("severity_guess", "UNKNOWN")).strip().upper()
        if sev not in VALID_SEV:
            sev = "UNKNOWN"
        item: dict[str, str] = {
            "finding": finding,
            "where": where,
            "why_not_acted": why,
            "severity_guess": sev,
        }
        if entry.get("evidence"):
            item["evidence"] = str(entry["evidence"])
        if entry.get("found_by"):
            item["found_by"] = str(entry["found_by"])
        merged.append(item)
    return merged


def main() -> int:
    SFX_PREVIEW.mkdir(parents=True, exist_ok=True)

    _, sha_out, _ = run_cmd(["git", "rev-parse", "HEAD"])
    head_sha = sha_out.splitlines()[0] if sha_out else "unknown"
    _, branch_out, _ = run_cmd(["git", "rev-parse", "--abbrev-ref", "HEAD"])
    branch_name = branch_out.splitlines()[0] if branch_out else "holodeck/start"

    items: list[dict] = []
    baseline_regressions: list[dict] = []

    # --- T0 & T10: Baseline hashes & render_sfx ---
    baseline_map: dict[str, str] = {}
    if BASELINE_HASHES_PATH.exists():
        try:
            raw_base = json.loads(BASELINE_HASHES_PATH.read_text())
            if isinstance(raw_base, dict):
                baseline_map = {str(k): str(v) for k, v in raw_base.items()}
        except json.JSONDecodeError:
            baseline_map = {}

    rc_hash, out_hash, err_hash = run_cmd(
        ["cargo", "run", "-j", "4", "-q", "-p", "vp_audio", "--example", "render_sfx", "--", "hashes"]
    )
    current_hashes: dict[str, str] = {}
    if rc_hash == 0:
        for line in out_hash.splitlines():
            parts = line.strip().split()
            if len(parts) == 2:
                current_hashes[parts[0]] = parts[1]

    hex16_re = re.compile(r"^[0-9a-f]{16}$")
    t0_ok = (
        RENDER_SFX_RS.exists()
        and len(baseline_map) == 77
        and all(hex16_re.match(v) for v in baseline_map.values())
        and rc_hash == 0
        and len(current_hashes) >= 77
    )
    items.append(
        {
            "id": "T0",
            "scope": "vp_audio::examples::render_sfx + listening/l1-baseline-hashes.json",
            "status": "PASS" if t0_ok else "FAIL",
            "metric": "baseline_hash_entries",
            "before": 0,
            "target": "render_sfx example + 77 deterministic FNV-1a baseline hashes",
            "after": f"baseline={len(baseline_map)} hashes, live={len(current_hashes)} hashes (rc={rc_hash})",
            "measured_on_head": True,
            **({"note": err_hash[:240]} if (not t0_ok and err_hash) else {}),
        }
    )

    # --- T1..T7: One-shot SFX ---
    for tid, slug, sound_name, min_dur, max_dur in ONESHOTS:
        wav_path = SFX_PREVIEW / f"l1-{slug}.wav"
        rc_r, _, err_r = run_cmd(
            [
                "cargo",
                "run",
                "-j",
                "4",
                "-q",
                "-p",
                "vp_audio",
                "--example",
                "render_sfx",
                "--",
                str(wav_path.relative_to(REPO)),
                f"sound={sound_name}",
            ]
        )
        m = measure_wav(wav_path) if rc_r == 0 else measure_wav(Path("/nonexistent"))
        dur_ok = min_dur <= m["duration_s"] <= max_dur
        rms_ok = -32.0 <= m["rms_dbfs"] <= -16.0
        peak_ok = -12.0 <= m["peak_dbfs"] <= -3.0
        early_ok = m["first_250ms_rms_dbfs"] > -60.0
        clip_ok = not m["clipped"]
        tail_ok = m["tail_20ms_rms_dbfs"] < -50.0 and m["tail_20ms_peak_dbfs"] < -50.0
        numeric_ok = rc_r == 0 and dur_ok and rms_ok and peak_ok and early_ok and clip_ok and tail_ok

        log = read_listening_log(slug)
        last = log[-1] if log else {}
        blind_pass = last.get("blind_pass") is True
        described_score = last.get("described_score")
        desc_ok = isinstance(described_score, (int, float)) and not isinstance(described_score, bool) and described_score >= 4
        listener_ok = bool(log) and blind_pass and desc_ok

        if numeric_ok and listener_ok:
            status = "PASS"
        elif numeric_ok and len(log) >= 6 and not listener_ok:
            status = "BLOCKED"
        else:
            status = "FAIL"

        after_str = (
            f"dur={m['duration_s']:.2f}s, rms={m['rms_dbfs']:.2f}dBFS, peak={m['peak_dbfs']:.2f}dBFS, "
            f"tail20ms=({m['tail_20ms_rms_dbfs']:.1f}/{m['tail_20ms_peak_dbfs']:.1f})dBFS, "
            f"clipped={m['clipped']}, iters={len(log)}, blind_pass={blind_pass}, desc={described_score}"
        )
        item: dict = {
            "id": tid,
            "scope": f"vp_audio::sfx::SoundId::{sound_name}",
            "status": status,
            "metric": "LEVEL_and_critic",
            "before": "none",
            "target": (
                f"dur {min_dur:.1f}..{max_dur:.1f}s, rms [-32,-16]dBFS, peak [-12,-3]dBFS, "
                "first250ms>-60dBFS, tail20ms<-50dBFS, unclipped, blind_pass=true, described_score>=4"
            ),
            "after": after_str,
            "measured_on_head": True,
        }
        if status == "BLOCKED":
            item["note"] = (
                f"After {len(log)} iterations numeric invariants pass but critic failed: "
                f"blind_heard={last.get('blind_heard', '')!r}; "
                f"described_heard={last.get('described_heard', '')!r}"
            )
        elif status == "FAIL" and not numeric_ok and err_r:
            item["note"] = f"render_sfx error: {err_r[:240]}"
        elif status == "FAIL" and numeric_ok and not log:
            item["note"] = f"Numeric LEVEL checks pass; awaiting listening/l1-{slug}.json."
        items.append(item)

    # --- T8..T9: Loops ---
    for tid, slug, loop_name, max_dev_limit in LOOPS:
        wav_3x = SFX_PREVIEW / f"l1-{slug}-3x.wav"
        wav_60s = SFX_PREVIEW / f"l1-{slug}-60s.wav"
        rc_3x, _, err_3x = run_cmd(
            [
                "cargo",
                "run",
                "-j",
                "4",
                "-q",
                "-p",
                "vp_audio",
                "--example",
                "render_sfx",
                "--",
                str(wav_3x.relative_to(REPO)),
                f"loop={loop_name}",
                "secs=12",
            ]
        )
        rc_60s, _, err_60s = run_cmd(
            [
                "cargo",
                "run",
                "-j",
                "4",
                "-q",
                "-p",
                "vp_audio",
                "--example",
                "render_sfx",
                "--",
                str(wav_60s.relative_to(REPO)),
                f"loop={loop_name}",
                "secs=60",
            ]
        )
        m3 = measure_wav(wav_3x) if rc_3x == 0 else measure_wav(Path("/nonexistent"))
        m60 = measure_wav(wav_60s) if rc_60s == 0 else measure_wav(Path("/nonexistent"))

        dur_ok = abs(m3["duration_s"] - 12.0) <= 0.05 and abs(m60["duration_s"] - 60.0) <= 0.05
        rms_ok = -34.0 <= m60["rms_dbfs"] <= -24.0
        peak_ok = m60["peak_dbfs"] < -9.0 and m3["peak_dbfs"] < -9.0
        clip_ok = (not m60["clipped"]) and (not m3["clipped"])
        dev_ok = m60["max_1s_dev_db"] <= max_dev_limit
        numeric_ok = rc_3x == 0 and rc_60s == 0 and dur_ok and rms_ok and peak_ok and clip_ok and dev_ok

        log = read_listening_log(slug)
        last = log[-1] if log else {}
        blind_pass = last.get("blind_pass") is True
        described_score = last.get("described_score")
        desc_ok = isinstance(described_score, (int, float)) and not isinstance(described_score, bool) and described_score >= 4
        seam_pass = last.get("seam_pass") is True
        fatigue_pass = last.get("fatigue_60s_pass") is True
        listener_ok = bool(log) and blind_pass and desc_ok and seam_pass and fatigue_pass

        if numeric_ok and listener_ok:
            status = "PASS"
        elif numeric_ok and len(log) >= 6 and not listener_ok:
            status = "BLOCKED"
        else:
            status = "FAIL"

        after_str = (
            f"60s: dur={m60['duration_s']:.2f}s, rms={m60['rms_dbfs']:.2f}dBFS, peak={m60['peak_dbfs']:.2f}dBFS, "
            f"max_1s_dev={m60['max_1s_dev_db']:.2f}dB, clipped={m60['clipped'] or m3['clipped']}, "
            f"iters={len(log)}, blind={blind_pass}, desc={described_score}, seam={seam_pass}, fatigue60s={fatigue_pass}"
        )
        item = {
            "id": tid,
            "scope": f"vp_audio::sfx::LoopKind::{loop_name}",
            "status": status,
            "metric": "LOOPLEVEL_and_critic",
            "before": "none",
            "target": (
                f"60s rms [-34,-24]dBFS, peak<-9dBFS, max_1s_dev<={max_dev_limit:.1f}dB, unclipped, "
                "blind_pass=true, described_score>=4, seam_pass=true, fatigue_60s_pass=true"
            ),
            "after": after_str,
            "measured_on_head": True,
        }
        if status == "BLOCKED":
            item["note"] = (
                f"After {len(log)} iterations numeric invariants pass but critic failed: "
                f"blind_heard={last.get('blind_heard', '')!r}; "
                f"described_heard={last.get('described_heard', '')!r}"
            )
        elif status == "FAIL" and not numeric_ok and (err_3x or err_60s):
            item["note"] = f"render_sfx error: {(err_3x or err_60s)[:240]}"
        elif status == "FAIL" and numeric_ok and not log:
            item["note"] = f"Numeric LOOPLEVEL checks pass; awaiting listening/l1-{slug}.json."
        items.append(item)

    # --- T10: Frozen baseline hash regression check ---
    for name, expected_hash in sorted(baseline_map.items()):
        actual_hash = current_hashes.get(name)
        if actual_hash != expected_hash:
            baseline_regressions.append(
                {
                    "metric": f"baseline_hash:{name}",
                    "baseline": expected_hash,
                    "head": actual_hash if actual_hash is not None else "MISSING",
                }
            )
    t10_ok = len(baseline_map) == 77 and rc_hash == 0 and len(baseline_regressions) == 0
    items.append(
        {
            "id": "T10",
            "scope": "vp_audio::sfx (68 frozen SoundIds + 9 frozen LoopKinds)",
            "status": "PASS" if t10_ok else "FAIL",
            "metric": "frozen_hash_mismatches",
            "before": 0,
            "target": "0 hash mismatches across all 77 frozen baseline sounds and loops",
            "after": f"{len(baseline_regressions)} mismatches across {len(baseline_map)} frozen entries",
            "measured_on_head": True,
        }
    )

    # --- Gates ---
    gate_cmds = [
        [
            "rustfmt",
            "--edition",
            "2024",
            "--check",
            "games/vr-playground/crates/vp_audio/src/sfx.rs",
            "games/vr-playground/crates/vp_audio/src/lib.rs",
            "games/vr-playground/crates/vp_audio/examples/render_sfx.rs",
        ],
        ["cargo", "clippy", "-j", "4", "-p", "vp_audio", "--all-targets", "--", "-D", "warnings"],
        ["cargo", "nextest", "run", "-j", "4", "-p", "vp_audio"],
        ["git", "diff", "--cached", "--quiet"],
    ]
    gates: list[dict] = []
    nextest_rc = 1
    for cmd in gate_cmds:
        rc, out, err = run_cmd(cmd)
        combined = "\n".join(x for x in (out, err) if x)
        tail = " | ".join(combined.splitlines()[-3:]) if combined else ""
        gates.append({"cmd": " ".join(cmd), "exit_code": rc, "summary": tail[:300]})
        if cmd[:3] == ["cargo", "nextest", "run"]:
            nextest_rc = rc

    # --- T11: Test coverage for new SoundIds in ALL_SOUNDS and new LoopKinds in lib.rs ---
    sfx_text = SFX_RS.read_text() if SFX_RS.exists() else ""
    lib_text = LIB_RS.read_text() if LIB_RS.exists() else ""
    all_sounds_block = extract_block(sfx_text, "pub const ALL_SOUNDS: &[SoundId] = &[", "];")
    loop_test_block = extract_block(
        lib_text,
        "fn holodeck_loops_render_audibly_with_zero_allocs()",
        "new loops must not deallocate",
    )

    missing_sounds = [
        name for _, _, name, _, _ in ONESHOTS if f"SoundId::{name}" not in all_sounds_block
    ]
    missing_loops = [
        name for _, _, name, _ in LOOPS if f"LoopKind::{name}" not in loop_test_block
    ]
    t11_ok = (not missing_sounds) and (not missing_loops) and nextest_rc == 0
    items.append(
        {
            "id": "T11",
            "scope": "vp_audio::sfx::ALL_SOUNDS + vp_audio::tests::holodeck_loops_render_audibly_with_zero_allocs",
            "status": "PASS" if t11_ok else "FAIL",
            "metric": "l1_unit_and_zero_alloc_tests",
            "before": "68 SoundIds, 4 Holodeck loops",
            "target": "7 new SoundIds in ALL_SOUNDS + 2 new LoopKinds in zero-alloc test + nextest exit 0",
            "after": (
                f"missing_sounds={missing_sounds}, missing_loops={missing_loops}, nextest_exit={nextest_rc}"
            ),
            "measured_on_head": True,
        }
    )

    report = {
        "run": "holodeck-l1-sfx",
        "base_commit": head_sha,
        "head_commits": {branch_name: head_sha},
        "gates": gates,
        "items": items,
        "baseline_regressions": baseline_regressions,
        "noticed_out_of_scope": load_noticed(),
    }
    REPORT_PATH.write_text(json.dumps(report, indent=2) + "\n")

    summary = ", ".join(f"{it['id']}={it['status']}" for it in items)
    gates_ok = all(g["exit_code"] == 0 for g in gates)
    print(f"wrote {REPORT_PATH.relative_to(REPO)}: {summary} (gates_ok={gates_ok}, regressions={len(baseline_regressions)})")

    any_fail = any(it["status"] == "FAIL" for it in items)
    if any_fail or baseline_regressions or not gates_ok:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
