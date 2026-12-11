"""Record the characters' lines from their mood references (Qwen3-TTS clone).

For every line in lines.json, clones the chosen candidate's reference for
the line's mood (voices/<candidate>--<mood>.flac, made by design.py) with
the Base model, trims and levels it, applies the character's robot timbre
if it has one, and writes the game's clip, audio/voices/<id>.wav (IMA
ADPCM, 24 kHz mono), plus a listening copy, preview/<id>.mp3 (git-ignored).

With "pauses" in voices.json (a mark's pause in seconds, as {"!": 0.38}),
a line is recorded a sentence at a time, split after each of those marks,
and put together with that much silence between: the model alone runs
"Oh good, a person! Welcome..." together without a breath.

audio/voices/index.json records what each clip was made from (text, voice,
mood, reference hash, seed, pauses), so only what changed is recorded
again: a new or edited line, a changed chosen voice, a redesigned
reference, a new seed, new pauses.
Clips no longer in the script are removed.

    python render.py                      # record what's missing or changed
    python render.py --only maren-wry     # re-record ids containing this (repeatable)
    python render.py --who tinker7        # only this character
    python render.py --seed 23 --only id  # a different take (also: clip_seeds in voices.json)
    python render.py --force              # re-record everything
    python render.py --preview-only       # rebuild preview mp3s from the game's clips

Needs the qwen-tts Python, librosa, soundfile, ffmpeg and a CUDA GPU with
~5 GB free.
"""
import argparse
import json
import os
import re
import time

os.environ.setdefault('PYTORCH_ALLOC_CONF', 'expandable_segments:True')
import numpy as np
import soundfile as sf

from common import (OUT, PREVIEW, REFS, config, encode, file_hash, level, lines, mood_spec, ref_path,
                    robot, trim, write_json)

MAX_NEW_TOKENS = 240  # ~20 s at 12 Hz: a seed that misses EOS can't run away
DEFAULT_SEED = 11


def segments(text, pauses):
    """`text` cut after each mark in `pauses` that a space follows: a list
    of (words, seconds of silence after them)."""
    if not pauses:
        return [(text, 0.0)]
    marks = ''.join(re.escape(m) for m in pauses)
    out, start = [], 0
    for m in re.finditer(rf'([{marks}])\s+', text):
        out.append((text[start:m.end(1)].strip(), float(pauses[m.group(1)])))
        start = m.end()
    out.append((text[start:].strip(), 0.0))
    return [(words, gap) for words, gap in out if words]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--only', action='append', default=[], help='re-record ids containing this (repeatable)')
    ap.add_argument('--who', action='append', default=[], help='only these characters')
    ap.add_argument('--force', action='store_true', help='re-record every clip (of --who, if given)')
    ap.add_argument('--seed', type=int, help=f'seed for the clips recorded now (default: clip_seeds, else {DEFAULT_SEED})')
    ap.add_argument('--preview-only', action='store_true', help='only rebuild preview mp3s from audio/voices')
    args = ap.parse_args()

    cfg = config()
    chars = cfg['characters']
    clips = lines()
    for c in clips:
        if c['who'] not in chars or c['mood'] not in chars[c['who']]['moods']:
            raise SystemExit(f"{c['id']}: unknown character or mood {c['who']}/{c['mood']}")
    OUT.mkdir(parents=True, exist_ok=True)
    PREVIEW.mkdir(exist_ok=True)

    if args.preview_only:
        for c in clips:
            w = OUT / f"{c['id']}.wav"
            if w.exists():
                wav, sr = sf.read(w, dtype='float32')
                encode(wav, sr, PREVIEW / f"{c['id']}.mp3", 'mp3')
        print('previews rebuilt')
        return

    design = json.loads((REFS / 'design.json').read_text()) if (REFS / 'design.json').exists() else {}
    refs = {}  # (who, mood) -> (path, ref_text, hash)
    for who, ch in chars.items():
        cand = ch['chosen']
        for mood in ch['moods']:
            p = ref_path(cand, mood)
            if not p.exists():
                continue
            text = mood_spec(cfg, who, cand, mood)['ref_text']
            made = design.get(f'{cand}--{mood}', {}).get('ref_text')
            if made is not None and made != text:
                raise SystemExit(f'{p.name} says an older ref_text than voices.json: run design.py {cand}--{mood}')
            refs[(who, mood)] = (p, text, file_hash(p))

    index_path = OUT / 'index.json'
    old = json.loads(index_path.read_text()) if index_path.exists() else {'clips': {}}

    def picked(c):
        return args.force or any(o in c['id'] for o in args.only)

    def seed_of(c):
        """--seed for the clips named this run; else the line's clip_seeds
        entry; else the seed it was last recorded with; else the default."""
        if args.seed is not None and picked(c):
            return args.seed
        o = old['clips'].get(c['id'], {})
        return cfg.get('clip_seeds', {}).get(c['id'], o.get('seed', DEFAULT_SEED))

    def timbre_of(who):
        return chars[who].get('timbre', 'mood')

    def wanted(c):
        ref = refs[(c['who'], c['mood'])][2]
        if timbre_of(c['who']) == 'anchor':
            ref += '+' + refs[(c['who'], chars[c['who']]['anchor'])][2]
        w = {'text': c['text'], 'voice': chars[c['who']]['chosen'], 'mood': c['mood'],
             'ref': ref, 'seed': seed_of(c), 'timbre': timbre_of(c['who'])}
        if cfg.get('pauses'):
            w['pauses'] = cfg['pauses']
        return w

    def stale(c):
        o = old['clips'].get(c['id'])
        if not o or not (OUT / f"{c['id']}.wav").exists():
            return True
        w = wanted(c)
        return any(o.get(k) != w.get(k) for k in ('text', 'voice', 'mood', 'ref', 'seed', 'timbre', 'pauses'))

    missing = sorted({(c['who'], c['mood']) for c in clips} - set(refs))
    if missing:
        print('no reference yet (run design.py) for:', ', '.join(f'{w}/{m}' for w, m in missing))
    todo = [c for c in clips if (c['who'], c['mood']) in refs and (not args.who or c['who'] in args.who)]
    jobs = [c for c in todo if picked(c) or stale(c)]
    print(f'{len(clips)} lines, {len(jobs)} to record', flush=True)

    made = {}
    if jobs:
        import torch
        from qwen_tts import Qwen3TTSModel
        from common import CLONE_MODEL
        model = Qwen3TTSModel.from_pretrained(CLONE_MODEL, device_map='cuda:0', dtype=torch.bfloat16)
        prompts = {}
        t0 = time.time()
        for n, c in enumerate(jobs, 1):
            key = (c['who'], c['mood'])
            if key not in prompts:
                p, text, _ = refs[key]
                with torch.inference_mode():
                    prompts[key] = model.create_voice_clone_prompt(ref_audio=str(p), ref_text=text)
                if timbre_of(c['who']) == 'anchor':
                    # The mood's delivery (its codec tokens) with the anchor
                    # mood's speaker embedding: one timbre across all moods.
                    a = (c['who'], chars[c['who']]['anchor'])
                    ap_, at, _ = refs[a]
                    with torch.inference_mode():
                        anchor_prompt = model.create_voice_clone_prompt(ref_audio=str(ap_), ref_text=at)
                    prompts[key][0].ref_spk_embedding = anchor_prompt[0].ref_spk_embedding
            w = wanted(c)
            pieces = []
            for words, gap in segments(c['text'], cfg.get('pauses')):
                torch.manual_seed(w['seed'])
                with torch.inference_mode():
                    wavs, sr = model.generate_voice_clone(text=[words], language=['English'],
                                                          voice_clone_prompt=prompts[key],
                                                          max_new_tokens=MAX_NEW_TOKENS)
                pieces.append(trim(wavs[0]))
                if gap > 0:
                    pieces.append(np.zeros(int(sr * gap), np.float32))
            wav = np.concatenate(pieces)
            fx = chars[c['who']].get('robot')
            if fx:
                wav = robot(wav, sr, fx)
            wav = level(wav, sr)
            encode(wav, sr, OUT / f"{c['id']}.wav", 'adpcm')
            encode(wav, sr, PREVIEW / f"{c['id']}.mp3", 'mp3')
            made[c['id']] = {**w, 'secs': round(len(wav) / sr, 2)}
            print(f"  {c['id']}.wav: {len(wav) / sr:.1f} s, seed {w['seed']}  ({n}/{len(jobs)}, {time.time() - t0:.0f} s)", flush=True)

    ids = {c['id'] for c in clips}
    for f in list(OUT.glob('*.wav')) + list(PREVIEW.glob('*.mp3')):
        if f.stem not in ids and '--' not in f.stem:
            f.unlink()
            print(f'  removed {f.name} (no longer in the script)')
    index = {'voices': {w: ch['chosen'] for w, ch in chars.items()}, 'clips': {}}
    for c in clips:
        if (OUT / f"{c['id']}.wav").exists() and (c['id'] in made or c['id'] in old['clips']):
            index['clips'][c['id']] = made.get(c['id']) or old['clips'][c['id']]
    write_json(index_path, index)
    print(f'{index_path}: {len(index["clips"])} of {len(clips)} lines recorded')


if __name__ == '__main__':
    main()
