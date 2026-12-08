"""Design the characters' mood reference clips with Qwen3-TTS VoiceDesign.

For a candidate voice in voices.json, speaks each mood's ref_text with the
candidate's instruct plus the mood's delivery, and saves
voices/<candidate>--<mood>.flac: the clip render.py clones that mood's
lines from. The character's anchor mood is designed first; every other
mood is tried `tries` times (seeds seed, seed+1, ...) and the take most like
the anchor (Qwen3-TTS's own speaker embedding) is kept, so the four moods
stay one person. Metrics for every reference go to voices/design.json.

    python design.py                       # chosen candidates' missing references
    python design.py --all                 # every candidate's missing references
    python design.py maren-cedar           # (re)design all of one candidate's moods
    python design.py maren-cedar--wry      # (re)design one reference
    python design.py tinker-bright --mood anxious --seed 40 --tries 4
    python design.py --force               # redo every chosen reference
    python design.py --preview-only        # rebuild the git-ignored preview mp3s

A named candidate or reference is always redesigned. --seed/--tries
override voices.json for this run only (write them into voices.json to keep
them). Redesigning the anchor does not redo the other moods; name them too.

Needs the qwen-tts Python, librosa, soundfile, a CUDA GPU with ~8 GB free.
"""
import argparse
import os
import time

os.environ.setdefault('PYTORCH_ALLOC_CONF', 'expandable_segments:True')
import json

import numpy as np
import soundfile as sf
import torch
import librosa
from qwen_tts import Qwen3TTSModel

from common import (CLONE_MODEL, DESIGN_MODEL, PREVIEW, REFS, config, encode, level, median_f0,
                    mood_spec, ref_path, robot, tighten_pauses, trim, words_per_sec, write_json)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('names', nargs='*', help='candidates or <candidate>--<mood> references to (re)design')
    ap.add_argument('--all', action='store_true', help='every candidate, not just the chosen ones')
    ap.add_argument('--force', action='store_true', help='redesign even what exists')
    ap.add_argument('--mood', action='append', default=[], help='only these moods (repeatable)')
    ap.add_argument('--seed', type=int, help='first seed, overriding voices.json')
    ap.add_argument('--tries', type=int, help='takes per non-anchor mood, overriding voices.json')
    ap.add_argument('--preview-only', action='store_true', help='only rebuild preview mp3s of the references')
    args = ap.parse_args()
    cfg = config()
    if args.preview_only:
        PREVIEW.mkdir(exist_ok=True)
        for who, ch in cfg['characters'].items():
            for cand in ch['candidates']:
                for m in ch['moods']:
                    if ref_path(cand, m).exists():
                        wav, sr = sf.read(ref_path(cand, m), dtype='float32')
                        prev = robot(wav, sr, ch['robot']) if ch.get('robot') else wav
                        encode(level(prev, sr), sr, PREVIEW / f'{cand}--{m}.mp3', 'mp3')
        print('reference previews rebuilt')
        return
    owner = {c: who for who, ch in cfg['characters'].items() for c in ch['candidates']}

    jobs = []  # (who, cand, mood)
    for n in args.names:
        cand, _, mood = n.partition('--')
        if cand not in owner:
            raise SystemExit(f'not a candidate in voices.json: {cand}')
        moods = [mood] if mood else list(cfg['characters'][owner[cand]]['moods'])
        jobs += [(owner[cand], cand, m) for m in moods]
    if not args.names:
        for who, ch in cfg['characters'].items():
            for cand in (ch['candidates'] if args.all else [ch['chosen']]):
                for m in ch['moods']:
                    if args.force or not ref_path(cand, m).exists():
                        jobs.append((who, cand, m))
    if args.mood:
        jobs = [j for j in jobs if j[2] in args.mood]
    for who, _, m in jobs:
        if m not in cfg['characters'][who]['moods']:
            raise SystemExit(f'{who} has no mood {m}')
    if not jobs:
        print('every reference is designed already (--force or name one to redo it)')
        return
    # Each candidate's anchor first: the other moods are matched to it.
    jobs.sort(key=lambda j: (j[1], j[2] != cfg['characters'][j[0]]['anchor']))

    REFS.mkdir(exist_ok=True)
    PREVIEW.mkdir(exist_ok=True)
    report_path = REFS / 'design.json'
    report = json.loads(report_path.read_text()) if report_path.exists() else {}
    design = Qwen3TTSModel.from_pretrained(DESIGN_MODEL, device_map='cuda:0', dtype=torch.bfloat16)
    clone = Qwen3TTSModel.from_pretrained(CLONE_MODEL, device_map='cuda:0', dtype=torch.bfloat16)
    esr = clone.model.speaker_encoder_sample_rate

    def embed(wav, sr):
        y = librosa.resample(np.asarray(wav, np.float32), orig_sr=sr, target_sr=esr)
        e = clone.model.extract_speaker_embedding(audio=y, sr=esr).float().flatten().cpu().numpy()
        return e / np.linalg.norm(e)

    for who, cand, mood in jobs:
        ch = cfg['characters'][who]
        spec = mood_spec(cfg, who, cand, mood)
        seed = args.seed if args.seed is not None else spec['seed']
        is_anchor = mood == ch['anchor']
        tries = 1 if is_anchor else (args.tries or spec['tries'])
        anchor = None
        if not is_anchor:
            a = ref_path(cand, ch['anchor'])
            if not a.exists():
                raise SystemExit(f'{cand}: design its anchor mood {ch["anchor"]} first')
            aw, asr = sf.read(a, dtype='float32')
            anchor = embed(aw, asr)
        t0 = time.time()
        takes = []
        for k in range(tries):
            torch.manual_seed(seed + k)
            with torch.inference_mode():
                wavs, sr = design.generate_voice_design(text=spec['ref_text'], language='English',
                                                        instruct=spec['instruct'])
            wav = wavs[0]
            wav = tighten_pauses(wav, sr, spec['max_pause_s']) if spec.get('max_pause_s') else trim(wav)
            with torch.inference_mode():
                sim = float(embed(wav, sr) @ anchor) if anchor is not None else 1.0
            takes.append((sim, seed + k, wav, sr))
            print(f'  {cand}--{mood} seed {seed + k}: {len(wav) / sr:.1f} s, like the anchor {sim:.3f}', flush=True)
        sim, used, wav, sr = max(takes, key=lambda t: t[0])
        out = ref_path(cand, mood)
        sf.write(out, wav, sr)
        prev = robot(wav, sr, ch['robot']) if ch.get('robot') else wav
        encode(level(prev, sr), sr, PREVIEW / f'{cand}--{mood}.mp3', 'mp3')
        secs = len(wav) / sr
        report[f'{cand}--{mood}'] = {
            'who': who, 'candidate': cand, 'mood': mood, 'seed': used,
            'tried': sorted(t[1] for t in takes), 'like_anchor': round(sim, 4),
            'secs': round(secs, 2), 'words_per_sec': words_per_sec(spec['ref_text'], secs),
            'median_f0_hz': round(median_f0(wav, sr), 1), 'ref_text': spec['ref_text'],
        }
        write_json(report_path, report)
        print(f'{out.name}: seed {used}, {secs:.1f} s, like the anchor {sim:.3f} ({time.time() - t0:.0f} s)', flush=True)
    print(f'metrics: {report_path}')


if __name__ == '__main__':
    main()
