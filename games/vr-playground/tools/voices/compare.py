"""How alike the voices are: a character's moods to each other, and every
reference to the repo's other games' voices.

Embeds each reference clip (voices/<candidate>--<mood>.flac) and the other
games' reference voices with Qwen3-TTS's own speaker encoder (what its
cloning works from), and reports cosine similarity measured from the pool's
mean (raw embeddings are all ~0.98 alike), plus each clip's median pitch.

- moods: for every candidate, its moods against each other. High (say
  > 0.6) means the moods are one person; a low one is a mood that drifted
  into another voice: redesign it with more tries or another seed.
- others: each reference's closest voices from other games (Midnight
  Playground's DJs, Snowboarding's announcers). Keep these low so the
  characters don't sound like voices the owner already knows.

Writes voices/compare.json and prints a summary.

    python compare.py                    # chosen candidates
    python compare.py --all              # every candidate
    python compare.py --others DIR ...   # other voice directories (default: the two games')

Needs the qwen-tts Python, a CUDA GPU and librosa.
"""
import argparse
from pathlib import Path

import librosa
import numpy as np
import torch
from qwen_tts import Qwen3TTSModel

from common import CLONE_MODEL, GAME, REFS, config, median_f0, write_json

GAMES = GAME.parent
OTHERS = [GAMES / 'midnight-playground' / 'tools' / 'dj-voice' / 'voices',
          GAMES / 'snowboarding' / 'tools' / 'announcers' / 'voices']


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--all', action='store_true', help='every candidate, not just the chosen ones')
    ap.add_argument('--others', nargs='*', type=Path, default=OTHERS)
    ap.add_argument('--lines', action='store_true',
                    help="the recorded lines instead: each mood's mean voice against the others' (lines.json clips)")
    args = ap.parse_args()
    cfg = config()
    cands = {c: who for who, ch in cfg['characters'].items()
             for c in (ch['candidates'] if args.all else [ch['chosen']])}
    tts = Qwen3TTSModel.from_pretrained(CLONE_MODEL, device_map='cuda:0', dtype=torch.bfloat16)
    sr = tts.model.speaker_encoder_sample_rate

    def embed(path):
        wav, _ = librosa.load(path, sr=sr)
        with torch.inference_mode():
            e = tts.model.extract_speaker_embedding(audio=wav, sr=sr).float().flatten().cpu().numpy()
        return e / np.linalg.norm(e), median_f0(wav, sr)

    if args.lines:
        return compare_lines(cfg, embed)
    mine = {p.stem: embed(p) for p in sorted(REFS.glob('*--*.flac')) if p.stem.split('--')[0] in cands}
    others = {f'{d.parent.name}/{p.stem}': embed(p) for d in args.others for p in sorted(d.glob('*.flac'))}
    mean = np.mean([e for e, _ in {**mine, **others}.values()], axis=0)

    def centred(e):
        c = e - mean
        return c / np.linalg.norm(c)

    cm = {k: centred(e) for k, (e, _) in mine.items()}
    co = {k: centred(e) for k, (e, _) in others.items()}
    report = {'candidates': {}, 'others_f0_hz': {k: round(f, 1) for k, (_, f) in others.items()}}
    for cand, who in cands.items():
        refs = sorted(k for k in mine if k.split('--')[0] == cand)
        if not refs:
            continue
        moods = {k.split('--')[1]: k for k in refs}
        pairs = {f'{a}~{b}': round(float(cm[moods[a]] @ cm[moods[b]]), 3)
                 for i, a in enumerate(moods) for b in list(moods)[i + 1:]}
        anchor = cfg['characters'][who]['anchor']
        entry = {'who': who, 'moods_f0_hz': {m: round(mine[k][1], 1) for m, k in moods.items()},
                 'mood_pairs': pairs,
                 'min_mood_pair': min(pairs.values()) if pairs else None,
                 'like_anchor': {m: pairs.get(f'{anchor}~{m}', pairs.get(f'{m}~{anchor}'))
                                 for m in moods if m != anchor},
                 'closest_others': {}}
        for m, k in moods.items():
            rows = sorted(((float(cm[k] @ o), n) for n, o in co.items()), reverse=True)[:3]
            entry['closest_others'][m] = [{'voice': n, 'sim': round(s, 3)} for s, n in rows]
        entry['max_other_sim'] = max((r['sim'] for v in entry['closest_others'].values() for r in v), default=None)
        report['candidates'][cand] = entry
        print(f'{cand} ({who}): pitch ' + ', '.join(f'{m} {f:.0f} Hz' for m, f in entry['moods_f0_hz'].items()))
        print('   moods alike: ' + ', '.join(f'{p} {s:.2f}' for p, s in pairs.items()))
        print(f"   closest other voice: {entry['max_other_sim']}  " + '; '.join(
            f"{m}: {v[0]['voice']} {v[0]['sim']:.2f}" for m, v in entry['closest_others'].items() if v))
    out = REFS / 'compare.json'
    write_json(out, report)
    print(f'{out}')


def compare_lines(cfg, embed):
    """How alike the recorded lines' moods are: the mean embedding of each
    (character, mood)'s clips, centred on the mean of all of them."""
    from common import OUT, lines
    groups = {}
    for c in lines():
        p = OUT / f"{c['id']}.wav"
        if p.exists():
            e, f0 = embed(p)
            groups.setdefault((c['who'], c['mood']), []).append((e, f0))
    means = {k: (np.mean([e for e, _ in v], axis=0), float(np.median([f for _, f in v]))) for k, v in groups.items()}
    pool = np.mean([e for e, _ in means.values()], axis=0)
    report = {}
    for who in cfg['characters']:
        moods = {m: means[(w, m)] for (w, m) in means if w == who}
        cen = {m: (e - pool) / np.linalg.norm(e - pool) for m, (e, _) in moods.items()}
        pairs = {f'{a}~{b}': round(float(cen[a] @ cen[b]), 3)
                 for i, a in enumerate(cen) for b in list(cen)[i + 1:]}
        report[who] = {'mood_pairs': pairs, 'min_mood_pair': min(pairs.values()) if pairs else None,
                       'median_f0_hz': {m: round(f, 1) for m, (_, f) in moods.items()}}
        print(f"{who} lines: pitch " + ', '.join(f'{m} {f:.0f} Hz' for m, (_, f) in moods.items()))
        print('   moods alike: ' + ', '.join(f'{p} {s:.2f}' for p, s in pairs.items()))
    out = REFS / 'compare-lines.json'
    write_json(out, report)
    print(out)


if __name__ == '__main__':
    main()
