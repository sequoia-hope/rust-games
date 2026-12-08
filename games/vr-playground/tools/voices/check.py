"""Check every recorded clip against its line with Qwen3-ASR.

Transcribes audio/voices/<id>.wav (after Tinker-7's robot timbre, so this
also checks the timbre keeps the words clear) and scores how much of the
line's words came back (0..1). Writes every clip's score and transcript to
voices/check.json and the ids under --min to voices/check.txt, and prints
those worst first. Re-record one with `render.py --seed <n> --only <id>`
(and keep a good seed in voices.json clip_seeds).

    python check.py [--min 0.8] [--only <id-part>] [--refs]

--refs checks the reference clips (voices/*--*.flac) against their ref_text
instead. Needs the qwen-asr Python, a CUDA GPU and librosa.
"""
import argparse
import difflib
import re

import librosa
import torch
from qwen_asr import Qwen3ASRModel

from common import OUT, REFS, config, lines, mood_spec, write_json

MODEL = '/mnt/carson/qwen3-speech-bench/models/Qwen3-ASR-1.7B'

# How the recogniser writes what the script spells out.
SAME = {'okay': 'okay', 'ok': 'okay', 'gonna': 'going to', '7': 'seven', 'tinker7': 'tinker seven',
        'favorite': 'favourite', '100': 'one hundred', '31': 'thirty one'}


def words(s):
    s = s.lower().replace('-', ' ')
    out = []
    for w in re.findall(r"[a-z0-9']+", s):
        out += SAME.get(w, w).split()
    return out


def score(want, got):
    a, b = words(want), words(got)
    if not a:
        return 1.0
    m = difflib.SequenceMatcher(a=a, b=b)
    return sum(x.size for x in m.get_matching_blocks()) / len(a)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--min', type=float, default=0.8)
    ap.add_argument('--only', default='')
    ap.add_argument('--refs', action='store_true', help='check the reference clips instead of the lines')
    ap.add_argument('--model', default=MODEL)
    args = ap.parse_args()
    if args.refs:
        cfg = config()
        items = []
        for p in sorted(REFS.glob('*--*.flac')):
            cand, mood = p.stem.split('--')
            who = next((w for w, ch in cfg['characters'].items() if cand in ch['candidates']), None)
            if who and mood in cfg['characters'][who]['moods']:
                items.append((p.stem, p, mood_spec(cfg, who, cand, mood)['ref_text']))
        out_json = REFS / 'check-refs.json'
    else:
        items = [(c['id'], OUT / f"{c['id']}.wav", c['text']) for c in lines()]
        out_json = REFS / 'check.json'
    items = [i for i in items if args.only in i[0] and i[1].exists()]
    asr = Qwen3ASRModel.from_pretrained(args.model, dtype=torch.bfloat16, device_map='cuda:0', max_new_tokens=160)
    results, bad = {}, []
    for i in range(0, len(items), 8):
        batch = items[i:i + 8]
        audio = [(librosa.load(p, sr=16000)[0], 16000) for _, p, _ in batch]
        for (cid, _, want), r in zip(batch, asr.transcribe(audio=audio, language=['English'] * len(batch))):
            got = getattr(r, 'text', str(r))
            s = score(want, got)
            results[cid] = {'score': round(s, 3), 'want': want, 'got': got, 'ok': s >= args.min}
            if s < args.min:
                bad.append((s, cid, want, got))
    bad.sort()
    for s, cid, want, got in bad:
        print(f'{s:.2f} {cid}\n     want: {want}\n     got:  {got}')
    write_json(out_json, {'min': args.min, 'clips': results})
    if not args.refs:
        (REFS / 'check.txt').write_text(''.join(f'{cid}\n' for _, cid, _, _ in bad))
    mean = sum(r['score'] for r in results.values()) / max(1, len(results))
    print(f'{len(items) - len(bad)} of {len(items)} clips match their lines (>= {args.min}), mean {mean:.3f}; {out_json}')


if __name__ == '__main__':
    main()
