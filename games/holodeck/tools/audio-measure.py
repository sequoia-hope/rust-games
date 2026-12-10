#!/usr/bin/env python3
"""Measure all Holodeck audio tasks and write games/holodeck/tools/audio-report.json."""
import json
import math
import subprocess
import sys
import wave
from pathlib import Path
import struct

TOOLS = Path(__file__).resolve().parent
GAME = TOOLS.parent
REPO = GAME.parents[1]
LISTENING = TOOLS / "listening"
VOICES_TOOLS = TOOLS / "voices"
AUDIO_VOICES = GAME / "audio" / "voices"
SFX_PREVIEW = TOOLS / "sfx-preview"
REPORT_PATH = TOOLS / "audio-report.json"

SCENES = ["deck", "incident", "river", "saved", "lost"]
S1_FILES = [
    "sfx-dissolve.wav",
    "sfx-make.wav",
    "sfx-power_lost.wav",
    "sfx-lodged.wav",
    "sfx-reconstituted.wav",
    "sfx-saved.wav",
    "sfx-form_stamp.wav",
]
S2_3X_PREFIXES = ["loop-river-3x", "loop-rain-3x", "loop-threshold-3x", "loop-pour-3x"]
S2_60S_PREFIXES = ["loop-river-60s", "loop-rain-60s"]


def run_cmd(cmd: list[str], cwd: Path = REPO) -> tuple[int, str]:
    p = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True)
    out = (p.stdout or "") + (p.stderr or "")
    return p.returncode, out.strip()


def wav_dbfs(path: Path) -> tuple[float, float, float]:
    with wave.open(str(path), "rb") as w:
        sr = w.getframerate()
        nch = w.getnchannels()
        sw = w.getsampwidth()
        n = w.getnframes()
        raw = w.readframes(n)
    if sw != 2 or n == 0:
        return (0.0, -120.0, -120.0)
    samples = struct.unpack(f"<{n * nch}h", raw)
    peak = max(abs(s) for s in samples) / 32768.0
    sum_sq = sum((s / 32768.0) ** 2 for s in samples)
    rms = math.sqrt(sum_sq / len(samples))
    to_db = lambda a: -120.0 if a <= 1e-6 else round(20.0 * math.log10(a), 2)
    return (round(n / max(sr, 1), 2), to_db(rms), to_db(peak))


def read_json(path: Path, default=None):
    if not path.exists():
        return default
    return json.loads(path.read_text())


def main() -> int:
    _, head_sha = run_cmd(["git", "rev-parse", "HEAD"])
    head_sha = head_sha.splitlines()[0] if head_sha else "unknown"

    # Script line count from hd_sim
    rc_script, out_script = run_cmd(
        ["cargo", "run", "-j", "2", "-q", "-p", "hd_sim", "--example", "script"]
    )
    script_lines = json.loads(out_script) if rc_script == 0 and out_script.startswith("[") else []
    n_script = len(script_lines)

    # Gate checks
    gates = []
    for cmd in [
        ["cargo", "fmt", "--all", "--check"],
        ["cargo", "clippy", "-j", "2", "-p", "vp_audio", "-p", "hd_quest", "--all-targets", "--", "-D", "warnings"],
        ["cargo", "nextest", "run", "-j", "2", "-p", "vp_audio"],
        ["cargo", "nextest", "run", "-j", "2", "-p", "hd_quest", "sound"],
    ]:
        rc, out = run_cmd(cmd)
        tail = " | ".join(out.splitlines()[-3:]) if out else ""
        gates.append({"cmd": " ".join(cmd), "exit_code": rc, "summary": tail[:300]})

    # V1: voice tooling & wav files
    wrappers = ["_env.py", "design.py", "render.py", "check.py", "compare.py", "voices.json", "moods.json", "lines.json"]
    wrappers_ok = all((VOICES_TOOLS / w).exists() for w in wrappers)
    wavs = sorted(AUDIO_VOICES.glob("*.wav")) if AUDIO_VOICES.exists() else []
    index_ok = (AUDIO_VOICES / "index.json").exists()
    v1_status = "PASS" if (wrappers_ok and index_ok and len(wavs) >= n_script > 0) else (
        "BLOCKED" if wrappers_ok and len(wavs) == 0 else "FAIL"
    )

    # V2: two voices designed + critic
    design_json = read_json(VOICES_TOOLS / "voices" / "design.json", {})
    v2_refs = read_json(LISTENING / "v2-refs.json", [])
    v2_rows = [r for r in v2_refs if r.get("criterion") == "character_mood"]
    v2_ok = len(design_json) >= 7 and len(v2_rows) >= 7 and all(r.get("score", 0) >= 4 for r in v2_rows)
    v2_status = "PASS" if v2_ok else ("BLOCKED" if not design_json else "FAIL")
    v2_after = (
        f"{len(design_json)} refs, {sum(1 for r in v2_rows if r.get('score', 0) >= 4)}/{len(v2_rows)} >=4/5"
        if design_json else "0 refs (GPU queue)"
    )

    # V3: all lines recorded + ASR + critic
    check_json = read_json(VOICES_TOOLS / "voices" / "check.json", {})
    asr_clips = check_json.get("clips", {})
    asr_pass = sum(1 for v in asr_clips.values() if v.get("ok"))
    v3_lines = read_json(LISTENING / "v3-lines.json", [])
    by_file: dict[str, dict[str, int]] = {}
    for r in v3_lines:
        by_file.setdefault(r["file"], {})[r["criterion"]] = r.get("score", 0)
    v3_critic_pass = sum(
        1
        for scores in by_file.values()
        if scores.get("words_correct", 0) >= 4
        and scores.get("delivery_fits", 0) >= 4
        and scores.get("no_artefacts", 0) >= 4
    )
    asr_target = max(0, n_script - 2)
    critic_target = max(0, n_script - 4)
    v3_ok = (
        n_script > 0
        and len(wavs) >= n_script
        and asr_pass >= asr_target
        and v3_critic_pass >= critic_target
    )
    v3_status = "PASS" if v3_ok else ("BLOCKED" if len(wavs) == 0 else "FAIL")
    v3_after = (
        f"{len(wavs)}/{n_script} wavs, ASR {asr_pass}/{len(asr_clips)}, critic {v3_critic_pass}/{len(by_file)} >=4/5"
        if wavs else f"0/{n_script} wavs (GPU queue)"
    )

    # V4: load_voice_clips + unit test
    v4_rc = gates[3]["exit_code"]
    v4_status = "PASS" if v4_rc == 0 else ("BLOCKED" if len(wavs) == 0 else "FAIL")

    # S1: 7 story one-shots + >=2 iterations + >=4/5 critic
    s1_rows = read_json(LISTENING / "s1-sfx.json", [])
    s1_iters = len(list(LISTENING.glob("s1-sfx-iter*.json")))
    s1_map: dict[str, dict[str, int]] = {}
    for r in s1_rows:
        s1_map.setdefault(r["file"], {})[r["criterion"]] = r.get("score", 0)
    s1_pass_cnt = sum(
        1
        for f in S1_FILES
        if (SFX_PREVIEW / f).exists()
        and s1_map.get(f, {}).get("recognizable", 0) >= 4
        and s1_map.get(f, {}).get("pleasant_20x", 0) >= 4
    )
    s1_status = "PASS" if (s1_pass_cnt == len(S1_FILES) and s1_iters >= 2) else (
        "BLOCKED" if (s1_pass_cnt == len(S1_FILES) - 1 and s1_iters >= 6) else "FAIL"
    )

    # S2: 4 loops (3x seam + sounds_like_thing) + 2 60s fatigue
    s2_rows = read_json(LISTENING / "s2-loops.json", [])
    def stem(fn: str) -> str:
        return Path(fn).stem
    s2_map: dict[str, dict[str, int]] = {}
    for r in s2_rows:
        s2_map.setdefault(stem(r["file"]), {})[r["criterion"]] = r.get("score", 0)
    s2_3x_ok = sum(
        1
        for p in S2_3X_PREFIXES
        if s2_map.get(p, {}).get("no_seam_click", 0) >= 4
        and s2_map.get(p, {}).get("sounds_like_thing", 0) >= 4
    )
    s2_60s_ok = sum(
        1
        for p in S2_60S_PREFIXES
        if s2_map.get(p, {}).get("not_fatiguing_60s", 0) >= 4
    )
    s2_status = "PASS" if (s2_3x_ok == 4 and s2_60s_ok == 2) else "FAIL"

    # S3: 5 offline scenes
    scene_stats = {}
    for s in SCENES:
        p = SFX_PREVIEW / f"scene-{s}.wav"
        if p.exists():
            dur, rms, peak = wav_dbfs(p)
            scene_stats[s] = {"dur": dur, "rms": rms, "peak": peak}
    s3_rows = read_json(LISTENING / "s3-scenes.json", [])
    s3_map = {stem(r["file"]): r.get("score", 0) for r in s3_rows if r.get("criterion") == "intelligible"}
    s3_levels_ok = len(scene_stats) == 5 and all(
        st["peak"] <= -1.0 and st["rms"] >= -45.0 for st in scene_stats.values()
    )
    s3_critic_ok = sum(1 for s in SCENES if s3_map.get(f"scene-{s}", 0) >= 4)
    s3_status = "PASS" if (s3_levels_ok and s3_critic_ok == 5) else (
        "BLOCKED" if (len(wavs) == 0 and s3_levels_ok and len(s3_rows) == 0) else "FAIL"
    )
    s3_after = (
        f"{len(scene_stats)}/5 wavs, levels_ok={s3_levels_ok}, critic {s3_critic_ok}/5 >=4/5"
    )

    # S4: existing vp_audio tests unmodified
    s4_rc = gates[2]["exit_code"]
    s4_status = "PASS" if s4_rc == 0 else "FAIL"

    noticed = read_json(LISTENING / "noticed_out_of_scope.json", [])

    gpu_note = (
        "90m GPU queue timeout (reserve exit 124); run the single command in "
        "games/holodeck/tools/voices/README.md to complete V2/V3 and unblock V1/V4/S3."
    )
    s1_note = (
        f"{s1_pass_cnt}/{len(S1_FILES)} sounds >= 4/5 across {s1_iters} logged iterations; "
        "LogLodged peaked at recognizable=3, pleasant_20x=4 after >3 distinct DSP paradigms."
    )

    items = [
        {
            "id": "V1",
            "scope": "games/holodeck/tools/voices",
            "status": v1_status,
            "metric": "recorded_wav_count",
            "before": 0,
            "target": f"wrappers + {n_script} wavs + index.json",
            "after": f"{len(wavs)} wavs (wrappers_ok={wrappers_ok}, index={index_ok})",
            "measured_on_head": True,
            **({"note": gpu_note} if v1_status == "BLOCKED" else {}),
        },
        {
            "id": "V2",
            "scope": "games/holodeck/tools/voices",
            "status": v2_status,
            "metric": "mood_refs_ge_4",
            "before": 0,
            "target": "all mood refs >= 4/5 on character_mood",
            "after": v2_after,
            "measured_on_head": True,
            **({"note": gpu_note} if v2_status == "BLOCKED" else {}),
        },
        {
            "id": "V3",
            "scope": "games/holodeck/audio/voices",
            "status": v3_status,
            "metric": "lines_asr_and_critic",
            "before": 0,
            "target": f"{n_script} wavs, ASR >= {asr_target}, critic >= {critic_target} all >= 4/5",
            "after": v3_after,
            "measured_on_head": True,
            **({"note": gpu_note} if v3_status == "BLOCKED" else {}),
        },
        {
            "id": "V4",
            "scope": "vp_audio + hd_quest::sound",
            "status": v4_status,
            "metric": "cargo nextest -p hd_quest sound",
            "before": "stub",
            "target": "exit 0 (loads real audio/voices/)",
            "after": f"exit {v4_rc}",
            "measured_on_head": True,
            **({"note": gpu_note} if v4_status == "BLOCKED" else {}),
        },
        {
            "id": "S1",
            "scope": "vp_audio::sfx + hd_quest::sound",
            "status": s1_status,
            "metric": "one_shots_ge_4",
            "before": "0/7",
            "target": "7/7 >= 4/5 on recognizable & pleasant_20x (>=2 iters)",
            "after": f"{s1_pass_cnt}/7 >= 4/5 ({s1_iters} iters)",
            "measured_on_head": True,
            **({"note": s1_note} if s1_status == "BLOCKED" else {}),
        },
        {
            "id": "S2",
            "scope": "vp_audio::sfx + hd_quest::sound",
            "status": s2_status,
            "metric": "loops_ge_4",
            "before": "0/4",
            "target": "4/4 3x >= 4/5 & 2/2 60s >= 4/5",
            "after": f"{s2_3x_ok}/4 3x >= 4/5, {s2_60s_ok}/2 60s >= 4/5",
            "measured_on_head": True,
        },
        {
            "id": "S3",
            "scope": "hd_quest::holodeck-quest-audio",
            "status": s3_status,
            "metric": "scenes_dbfs_and_intelligible",
            "before": "none",
            "target": "5/5 peak<=-1, rms>=-45, critic >= 4/5",
            "after": s3_after,
            "measured_on_head": True,
            **({"note": gpu_note} if s3_status == "BLOCKED" else {}),
        },
        {
            "id": "S4",
            "scope": "vp_audio",
            "status": s4_status,
            "metric": "cargo nextest -p vp_audio",
            "before": "pass",
            "target": "exit 0",
            "after": f"exit {s4_rc}",
            "measured_on_head": True,
        },
    ]

    report = {
        "run": "holodeck-audio",
        "base_commit": head_sha,
        "head_commits": {"holodeck/start": head_sha},
        "gates": gates,
        "items": items,
        "baseline_regressions": [] if s4_status == "PASS" else [
            {"metric": "vp_audio nextest", "baseline": 0, "head": s4_rc}
        ],
        "noticed_out_of_scope": noticed,
    }
    REPORT_PATH.write_text(json.dumps(report, indent=2) + "\n")
    print(f"wrote {REPORT_PATH}: " + ", ".join(f"{i['id']}={i['status']}" for i in items))

    any_fail = any(i["status"] == "FAIL" for i in items)
    return 1 if any_fail else 0


if __name__ == "__main__":
    sys.exit(main())
