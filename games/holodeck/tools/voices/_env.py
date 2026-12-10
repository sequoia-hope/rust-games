"""Wire Holodeck's voice paths and script into vr-playground's voice tools."""
import json
import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent
_VP = _HERE.parents[2] / 'vr-playground' / 'tools' / 'voices'
if str(_VP) in sys.path:
    sys.path.remove(str(_VP))
sys.path.insert(0, str(_VP))

import common  # noqa: E402

common.HERE = _HERE
common.GAME = _HERE.parent.parent  # games/holodeck
common.OUT = common.GAME / 'audio' / 'voices'
common.REFS = _HERE / 'voices'
common.PREVIEW = _HERE / 'preview'

_SPEAKERS = {'TAMSIN': 'guide', 'INES': 'surveyor', 'PILOT': 'pilot', 'DESK': 'clerk', 'COOK': 'cook'}
_FALLBACK_MOOD = {'guide': 'brisk', 'surveyor': 'relieved', 'pilot': 'easy', 'clerk': 'welcoming', 'cook': 'gruff'}


def _lines():
    raw = json.loads((common.HERE / 'lines.json').read_text())
    moods = json.loads((common.HERE / 'moods.json').read_text())
    out = []
    for item in raw:
        who = _SPEAKERS[item['speaker']]
        mood = moods.get(item['id'], _FALLBACK_MOOD[who])
        out.append({'id': item['id'], 'who': who, 'mood': mood, 'text': item['text']})
    return out


common.lines = _lines
