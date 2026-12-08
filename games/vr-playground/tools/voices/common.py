"""What design.py, render.py, check.py and compare.py share: paths, the
config, levelling, encoding and Tinker-7's robot timbre.

Only numpy, librosa, soundfile and ffmpeg here, so check.py (the ASR venv)
can import it without qwen-tts.
"""
import hashlib
import json
import subprocess
from pathlib import Path

import librosa
import numpy as np

HERE = Path(__file__).resolve().parent
GAME = HERE.parent.parent  # games/vr-playground
OUT = GAME / 'audio' / 'voices'  # the game's clips: <id>.wav + index.json
REFS = HERE / 'voices'  # reference clips: <candidate>--<mood>.flac
PREVIEW = HERE / 'preview'  # git-ignored mp3s for the listening page
RATE = 24000

DESIGN_MODEL = 'Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign'
CLONE_MODEL = 'Qwen/Qwen3-TTS-12Hz-1.7B-Base'


def config():
    return json.loads((HERE / 'voices.json').read_text())


def lines():
    return json.loads((HERE / 'lines.json').read_text())['clips']


def write_json(path, data):
    Path(path).write_text(json.dumps(data, indent=1, sort_keys=True, ensure_ascii=False) + '\n')


def mood_spec(cfg, who, cand, mood):
    """A candidate's reference for one mood: the character's mood entry with
    the candidate's per-mood overrides on top (ref_text, delivery, seed,
    tries, max_pause_s)."""
    ch = cfg['characters'][who]
    c = ch['candidates'][cand]
    spec = {'seed': c.get('seed', 7), 'tries': c.get('tries', 1), 'max_pause_s': c.get('max_pause_s')}
    spec.update(ch['moods'][mood])
    spec.update(c.get('moods', {}).get(mood, {}))
    spec['instruct'] = c['instruct'] + ' ' + spec['delivery']
    return spec


def ref_path(cand, mood):
    return REFS / f'{cand}--{mood}.flac'


def file_hash(path):
    return hashlib.sha1(Path(path).read_bytes()).hexdigest()[:10]


def trim(wav, top_db=38):
    wav = np.asarray(wav, dtype=np.float32)
    _, (a, b) = librosa.effects.trim(wav, top_db=top_db, frame_length=512, hop_length=128)
    return wav[a:b]


def tighten_pauses(wav, sr, max_pause_s, top_db=32):
    """Trim the ends and cap every internal pause at max_pause_s."""
    wav = trim(wav, top_db=35)
    intervals = librosa.effects.split(wav, top_db=top_db, frame_length=1024, hop_length=256)
    if len(intervals) == 0:
        return wav
    pieces, max_gap = [], int(sr * max_pause_s)
    for i, (start, end) in enumerate(intervals):
        if i > 0:
            prev = intervals[i - 1][1]
            keep = min(start - prev, max_gap)
            if keep > 0:
                pieces.append(wav[prev:prev + keep] * 0.25)
        pieces.append(wav[start:end])
    return np.concatenate(pieces)


def level(wav, sr):
    """Pad, set the speech to -16 dBFS RMS and cap the peaks at -1 dBFS."""
    wav = np.concatenate([np.zeros(int(sr * 0.02), np.float32), wav, np.zeros(int(sr * 0.06), np.float32)])
    frames = librosa.util.frame(np.pad(wav, (0, 512)), frame_length=512, hop_length=256)
    rms = np.sqrt((frames ** 2).mean(axis=0))
    voiced = rms[rms > rms.max() * 0.1]
    lvl = np.sqrt((voiced ** 2).mean()) if voiced.size else 1e-3
    wav = wav * (10 ** (-16 / 20) / lvl)
    peak = np.abs(wav).max()
    if peak > 0.89:
        wav *= 0.89 / peak
    return wav.astype(np.float32)


def robot(wav, sr, fx):
    """Tinker-7's timbre: a little ring modulation, a short comb, a gentle
    band limit and a touch of bit reduction, each mixed low enough that the
    words stay clear. `fx` is the character's "robot" entry in voices.json."""
    wav = np.asarray(wav, dtype=np.float32)
    t = np.arange(len(wav)) / sr
    ring = wav * np.sin(2 * np.pi * fx.get('ring_hz', 45.0) * t)
    out = (1 - fx.get('ring_mix', 0.22)) * wav + fx.get('ring_mix', 0.22) * ring
    d = max(1, int(sr * fx.get('comb_ms', 4.0) / 1000))
    fb, mix = fx.get('comb_feedback', 0.35), fx.get('comb_mix', 0.3)
    comb = out.copy()
    for i in range(d, len(comb)):  # short feedback comb (metallic ring)
        comb[i] += fb * comb[i - d]
    comb /= max(1e-6, np.abs(comb).max()) / max(1e-6, np.abs(out).max())
    out = (1 - mix) * out + mix * comb
    bits = fx.get('bits', 10)
    if bits:
        q = 2 ** (bits - 1)
        out = (1 - fx.get('bit_mix', 0.25)) * out + fx.get('bit_mix', 0.25) * np.round(out * q) / q
    lo, hi = fx.get('band_hz', [180, 6000])
    spec = np.fft.rfft(out)
    f = np.fft.rfftfreq(len(out), 1 / sr)
    gain = 1 / np.sqrt(1 + (lo / np.maximum(f, 1)) ** 4) / np.sqrt(1 + (f / hi) ** 8)
    return np.fft.irfft(spec * gain, n=len(out)).astype(np.float32)


def encode(wav, sr, path, codec):
    """codec: 'adpcm' (the game's wav) or 'mp3' (preview)."""
    args = ['-c:a', 'adpcm_ima_wav'] if codec == 'adpcm' else ['-c:a', 'libmp3lame', '-b:a', '64k']
    subprocess.run(
        ['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ar', str(sr), '-ac', '1', '-i', '-',
         '-ar', str(RATE), '-ac', '1', *args, '-map_metadata', '-1', str(path)],
        input=np.asarray(wav, np.float32).tobytes(), check=True)


def median_f0(wav, sr):
    y = librosa.resample(np.asarray(wav, np.float32), orig_sr=sr, target_sr=16000)
    f0, _, _ = librosa.pyin(y, fmin=70, fmax=500, sr=16000)
    return float(np.nanmedian(f0)) if np.any(~np.isnan(f0)) else 0.0


def words_per_sec(text, secs):
    return round(len(text.split()) / max(secs, 1e-3), 2)
