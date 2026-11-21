"""Replay the CDC synthetic inventory witness against a built nms binary.

Arguments: path to nms, then path to the tracked save56_minimal.json fixture.
All save roots and outputs used by this script are temporary.
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

binary, fixture = map(Path, sys.argv[1:])
base = json.loads(fixture.read_bytes())
with tempfile.TemporaryDirectory(prefix='nms-arc01-witness.') as directory:
    house = Path(directory)
    first, second = house / '星の保存', house / 'Other saves'
    one, two, three = first / 'st_999000001234', first / 'st_999000001567', second / 'st_999000001234'
    for account in (one, two, three):
        account.mkdir(parents=True)
    (first / 'No save files').mkdir()
    def write(path, time, name, platform='Test|Final', context='Main'):
        if name is None:
            data = b'{"malformed-unique-source-data":'
        else:
            save = {**base, 'Platform': platform, 'ActiveContext': context,
                    'CommonStateData': {**base['CommonStateData'], 'SaveName': name}}
            data = json.dumps(save, ensure_ascii=False, separators=(',', ':')).encode()
        path.write_bytes(data)
        os.utime(path, ns=(time * 10**9, time * 10**9))
    write(one / 'save.hg', 1700000001, 'Readable older version')
    write(one / 'save2.hg', 1700000002, None)
    write(one / 'save3.hg', 1700000004, '探検', 'Steam', 'Expedition')
    write(one / 'save4.hg', 1700000004, 'Auto tie witness')
    write(two / 'save.hg', 1700000005, '探検', 'XBX|Final')
    write(three / 'save.hg', 1700000001, '')
    alias = house / 'alias'
    alias.symlink_to(first, target_is_directory=True)
    missing = house / 'missing'
    def snapshot():
        return {str(p.relative_to(house)): (p.stat().st_mtime_ns, p.read_bytes())
                for p in house.rglob('*') if p.is_file()}
    before = snapshot()
    def run(*args):
        return subprocess.run([binary, 'saves', *args], capture_output=True, timeout=15,
                              stdin=subprocess.DEVNULL)
    args = ['--root', first, '--root', alias, '--root', missing, '--root', second]
    result = run(*args, '--json', '--details')
    assert result.returncode == 0, result.stderr
    doc = json.loads(result.stdout)
    assert doc['schema_version'] == 1, doc
    assert [r['status'] for r in doc['roots']] == ['complete','duplicate','failed','complete'], doc
    assert doc['roots'][1]['duplicate_of'] == str(first), doc
    rows = doc['saves']
    assert len(rows) == 4 and [row['slot'] for row in rows] == [1,2,1,1], rows
    first_slot, tie_slot, repeated, unnamed = rows
    assert first_slot['preferred_type'] == 'auto' and first_slot['auto']['status'] == 'invalid', first_slot
    assert first_slot['manual']['metadata']['save_name'] == 'Readable older version', first_slot
    assert first_slot['display_name'] == 'Unavailable save · slot 1', first_slot
    assert (tie_slot['preferred_type'], tie_slot['manual']['metadata'], tie_slot['manual']['file_updated']) == ('manual', {
        'save_name':'探検','active_context':'Expedition','recorded_platform':'Steam'}, {'seconds':1700000004,'nanoseconds':0}), tie_slot
    assert repeated['manual']['metadata']['recorded_platform'] == 'XBX|Final', repeated
    assert unnamed['display_name'] == 'Unnamed save · slot 1', unnamed
    human = run(*args)
    assert human.returncode == 0 and b'\x1b' not in human.stdout + human.stderr, human
    assert '探検'.encode() in human.stdout and b'Readable older version' not in human.stdout, human
    assert b'999000001234' not in human.stdout and b'999000001567' not in human.stdout, human
    assert b'malformed-unique-source-data' not in result.stdout + result.stderr + human.stdout + human.stderr
    bad = run('--root', missing, '--json')
    assert bad.returncode == 1 and json.loads(bad.stdout)['saves'] == [], bad
    assert before == snapshot(), 'fixture files changed'
    print('PASS: four rows across two roots, duplicate alias, partial error, failed newest, manual tie, Unicode, exact metadata and mtime, unnamed fallback, clean human output, exit 1 JSON, unchanged fixture bytes and mtimes')
