"""Replay the independent Slice02 CLI fixture on a built nms binary.

Usage: python3 verify-profiles-cli.py PATH_TO_NMS PATH_TO_SAVE56_MINIMAL_JSON
This macOS/Unix witness uses flock on a temporary registry lock. It changes
only temporary synthetic fixtures and never reads the user's game saves.
"""
import fcntl
import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from uuid import UUID


class Fixture:
    def __init__(self, binary, seed, scratch):
        self.binary = Path(binary).resolve()
        self.seed = json.loads(Path(seed).read_bytes())
        self.scratch = Path(scratch)
        self.app = self.scratch / 'application-state'
        self.a = self.scratch / 'Local saves'
        self.b = self.scratch / 'Replica 🪐'
        self.acc_a = self.a / 'st_998800001111'
        self.acc_b = self.b / 'st_998800002222'
        self.acc_a.mkdir(parents=True)
        self.acc_b.mkdir(parents=True)
        self.registry = self.app / 'profiles.json'
        self.lock = self.app / 'profiles.lock'
        # Opposing mtimes and formats are deliberate. The two root coordinates
        # share native evidence for slot 1. None of the names is an identity key.
        self.write(self.acc_a / 'save.hg', 'Same Name', '0xFEDCBA9876543210', 1700000310)
        self.write(self.acc_a / 'save2.hg', 'Same Name', 18364758544493064720, 1700000320)
        self.write(self.acc_a / 'save3.hg', 'Same Name', '0x37', 1700000330)
        self.write(self.acc_b / 'save.hg', 'Same Name', '18364758544493064720', 1700000300)
        self.write(self.acc_b / 'save3.hg', 'Same Name', None, 1700000290)

    def write(self, path, name, native, seconds):
        common = dict(self.seed['CommonStateData'], SaveName=name)
        if native is not None:
            common['SaveUniversalId'] = native
        data = dict(self.seed, CommonStateData=common)
        path.write_text(json.dumps(data, ensure_ascii=False, separators=(',', ':')))
        ns = seconds * 10**9
        os.utime(path, ns=(ns, ns))

    def run(self, *args, expected=0):
        p = subprocess.run([self.binary, 'profiles', '--app-dir', self.app, *args],
                           stdin=subprocess.DEVNULL, capture_output=True, timeout=25)
        assert p.returncode == expected if isinstance(expected, int) else p.returncode != 0, (
            args, p.returncode, p.stdout, p.stderr)
        assert b'\x1b' not in p.stdout + p.stderr, (args, p.stdout, p.stderr)
        return p

    def list(self):
        out = self.run('list', '--json').stdout
        for spelling in [b'FEDCBA9876543210', b'fedcba9876543210', b'18364758544493064720']:
            assert spelling not in out, ('raw native ID leaked', out)
        value = json.loads(out)
        assert value['schema_version'] == 1, value
        return value

    def snapshot(self):
        return {str(p.relative_to(self.scratch)): (p.stat().st_mtime_ns,
                hashlib.sha256(p.read_bytes()).hexdigest())
                for root in (self.a, self.b) for p in root.rglob('*') if p.is_file()}


def uuid_v4(value):
    assert UUID(value).version == 4 and str(UUID(value)) == value, value
    return value


def one(rows, **matches):
    actual = [row for row in rows if all(row.get(k) == v for k, v in matches.items())]
    assert len(actual) == 1, (matches, rows)
    return actual[0]


def live_slot(report, account_id, slot):
    matching = [r for r in report['replicas'] if r['account_id'] == account_id and
                r['slot'] == slot and r['status'] != 'retired']
    assert len(matching) == 1, (account_id, slot, matching, report)
    return matching[0]


def exercise(f):
    assert not f.app.exists()
    assert not f.list()['profiles']
    assert not f.app.exists(), 'read-only list initialized app state'
    f.run('register', f.a)
    f.run('register', f.b)
    root_alias = f.scratch / 'Alias of A'
    root_alias.symlink_to(f.a, target_is_directory=True)
    f.run('register', root_alias)
    d = f.list()
    assert len(d['roots']) == 2 and len(d['accounts']) == 2, d
    assert len(d['replicas']) == 4 and len(d['profiles']) == 4, d
    all_ids = [uuid_v4(row['id']) for group in ('roots', 'accounts', 'replicas', 'profiles') for row in d[group]]
    assert len(set(all_ids)) == len(all_ids), d
    root_a = one(d['roots'], canonical_path=str(f.a.resolve()))
    root_b = one(d['roots'], canonical_path=str(f.b.resolve()))
    account_a = one(d['accounts'], root_id=root_a['id'])
    account_b = one(d['accounts'], root_id=root_b['id'])
    aa, ab = account_a['id'], account_b['id']
    a1, a2, b1, b2 = (live_slot(d, aid, slot) for aid, slot in ((aa, 1), (aa, 2), (ab, 1), (ab, 2)))
    pa, pb = a1['home_profile_id'], b1['home_profile_id']
    assert pa != pb and a2['home_profile_id'] != pa, (a1, a2, b1)
    assert len(d['candidate_associations']) == 1, d
    f.run('alias', pa, '  Home Base  ')
    f.run('account-alias', aa, 'Main Account')
    f.run('alias', pb, 'Traveler Copy')
    d = f.list()
    assert one(d['profiles'], id=pa)['alias'] == 'Home Base'
    assert one(d['accounts'], id=aa)['alias'] == 'Main Account'
    f.write(f.acc_a / 'save.hg', 'Renamed in game', '0xFEDCBA9876543210', 1700000390)
    f.run('refresh')
    d = f.list()
    assert live_slot(d, aa, 1)['id'] == a1['id']
    assert live_slot(d, aa, 1)['in_game_name'] == 'Renamed in game'
    assert one(d['profiles'], id=pa)['alias'] == 'Home Base'
    f.run('link', b1['id'], pa)
    d = f.list()
    linked = live_slot(d, ab, 1)
    assert linked['home_profile_id'] == pb and linked['effective_profile_id'] == pa, linked
    assert one(d['profiles'], id=pb)['alias'] == 'Traveler Copy'
    f.run('separate', b1['id'])
    d = f.list()
    separated = live_slot(d, ab, 1)
    assert separated['home_profile_id'] == pb and separated['effective_profile_id'] == pb, separated
    assert not d['candidate_associations'], d
    # An explicitly linked native mismatch remains a user assertion, and
    # replacing that slot creates an independent home replica.
    f.run('link', a2['id'], pb)
    d = f.list()
    explicit = live_slot(d, aa, 2)
    assert explicit['association'] == 'linked' and explicit['effective_profile_id'] == pb, explicit
    f.write(f.acc_a / 'save3.hg', 'New linked-slot occupant', '0x38', 1700000401)
    f.run('refresh')
    d = f.list()
    split = live_slot(d, aa, 2)
    assert split['id'] != a2['id'] and split['association'] == 'home' and split['effective_profile_id'] != pb, split
    f.write(f.acc_a / 'save2.hg', 'New occupant', '0x99', 1700000400)
    f.run('refresh')
    d = f.list()
    conflict = live_slot(d, aa, 1)
    assert conflict['id'] == a1['id'] and conflict['status'] == 'conflict', conflict
    assert conflict['in_game_name'] == 'Renamed in game', conflict
    (f.acc_a / 'save2.hg').write_bytes(b'{"not-valid":')
    f.run('refresh')
    d = f.list()
    assert live_slot(d, aa, 1)['id'] == a1['id'] and len(d['profiles']) == 5, d
    f.write(f.acc_a / 'save.hg', 'New occupant', '0x99', 1700000410)
    f.write(f.acc_a / 'save2.hg', 'New occupant', '153', 1700000420)
    f.run('refresh')
    d = f.list()
    replacement = live_slot(d, aa, 1)
    assert replacement['id'] != a1['id'] and replacement['home_profile_id'] != pa, d
    assert one(d['replicas'], id=a1['id'])['status'] == 'retired'
    assert one(d['profiles'], id=pa)['alias'] == 'Home Base'
    assert one(d['profiles'], id=replacement['home_profile_id'])['alias'] is None
    (f.acc_b / 'save3.hg').unlink()
    f.run('refresh')
    d = f.list()
    assert live_slot(d, ab, 2)['id'] == b2['id'], d
    assert live_slot(d, ab, 2)['status'] == 'unavailable', d
    f.write(f.acc_b / 'save3.hg', 'Unknown after gap', None, 1700000500)
    f.run('refresh')
    f.write(f.acc_b / 'save3.hg', 'Decisive after gap', '0x84', 1700000510)
    f.run('refresh')
    d = f.list()
    assert live_slot(d, ab, 2)['id'] != b2['id'], d
    assert one(d['replicas'], id=b2['id'])['status'] == 'retired'
    moved = f.scratch / 'temporarily offline'
    f.a.rename(moved)
    f.run('refresh')
    assert one(f.list()['roots'], id=root_a['id'])['status'] == 'unavailable'
    f.a.symlink_to(f.b, target_is_directory=True)
    f.run('refresh')
    rebound = one(f.list()['roots'], id=root_a['id'])
    assert rebound['status'] == 'unavailable' and rebound['canonical_path'] == root_a['canonical_path'], rebound
    f.a.unlink()
    moved.rename(f.a)
    f.run('refresh')
    assert live_slot(f.list(), aa, 1)['id'] == replacement['id']
    visible = f.run('list').stdout.decode()
    assert 'Home Base' in visible and 'Main Account' in visible and 'Traveler Copy' in visible, visible
    before = f.registry.read_bytes()
    with f.lock.open('r+b') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        r = f.run('alias', pa, 'Write while locked', expected=None)
        assert b'busy' in r.stderr.lower() or b'lock' in r.stderr.lower(), r.stderr
        assert f.registry.read_bytes() == before
        assert f.list()['schema_version'] == 1
    invalid = b'{"schema_version":987}'
    for payload in (b'{', invalid):
        f.registry.write_bytes(payload)
        f.run('alias', pa, 'Write corrupt state', expected=None)
        assert f.registry.read_bytes() == payload
    f.registry.write_bytes(before)
    f.run('alias', pa, 'Bad\nLabel', expected=None)
    f.run('alias', aa, 'Wrong-kind identifier', expected=None)
    assert f.registry.read_bytes() == before
    assert not (f.app / 'config.toml').exists()
    c = f.scratch / 'Initial conflict'
    account_c = c / 'DefaultUser'
    account_c.mkdir(parents=True)
    f.write(account_c / 'save.hg', 'First conflicting file', '0x14', 1700000520)
    f.write(account_c / 'save2.hg', 'Other conflicting file', '0x15', 1700000530)
    f.run('register', c)
    report = f.list()
    root_c = one(report['roots'], canonical_path=str(c.resolve()))
    ac = one(report['accounts'], root_id=root_c['id'])['id']
    slot = one(report['slots'], account_id=ac, slot=1)
    assert slot['replica_id'] is None and slot['status'] == 'conflict', slot
    (account_c / 'save.hg').unlink()
    (account_c / 'save2.hg').unlink()
    f.run('refresh')
    slot = one(f.list()['slots'], account_id=ac, slot=1)
    assert slot['replica_id'] is None and slot['status'] == 'unavailable', slot
    f.write(f.acc_b / 'save5.hg', 'Continuous provisional', None, 1700000540)
    f.run('refresh')
    p3 = live_slot(f.list(), ab, 3)
    assert p3['status'] == 'provisional', p3
    f.run('alias', p3['home_profile_id'], 'Carry alias through promotion')
    f.write(f.acc_b / 'save5.hg', 'Continuous decisive', '0x987', 1700000550)
    f.run('refresh')
    after = f.list()
    promoted = live_slot(after, ab, 3)
    assert promoted['status'] == 'current' and promoted['id'] == p3['id'], promoted
    assert one(after['profiles'], id=p3['home_profile_id'])['alias'] == 'Carry alias through promotion'
    print('PASS: read-only startup, four durable identities, canonical roots, aliases, rename, user link/separate, conflict, decisive replacement, gap, unavailable root, lock and corrupt/version refusal')


def main(binary, seed):
    with tempfile.TemporaryDirectory(prefix='nms-slice02-cdc.') as scratch:
        f = Fixture(binary, seed, scratch)
        original_run = f.run
        def read_only_game(*args, **kwargs):
            before = f.snapshot()
            result = original_run(*args, **kwargs)
            assert f.snapshot() == before, ('command modified a game file', args)
            return result
        f.run = read_only_game
        exercise(f)


if __name__ == '__main__':
    main(*sys.argv[1:])
