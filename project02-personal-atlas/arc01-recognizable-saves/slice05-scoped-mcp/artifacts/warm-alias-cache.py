"""Replay warm and cold startup after an exact save alias is retargeted."""
import argparse
import json
import os
import signal
import tempfile

from scope import Fixture, Session, marker, payload
from watch_identity import active_x


def check_startup(fixture, selected, *, cached, position, active):
    client = Session(fixture, '--save', str(selected), cache=cached)
    try:
        assert active_x(client) == position, (selected, cached, position)
        inventory = payload(client.call('list_saves', {}))
        names = [row['in_game_name'] for row in inventory['saves'] if row['active']]
        assert names == active, (selected, cached, names)
        assert str(fixture.home) not in json.dumps(inventory)
    finally:
        client.close()


def restart(fixture, *, configured, parent_alias, expect_disagreement):
    cache_root = fixture.home / 'Configured cache anchor' if configured else fixture.app
    if configured:
        cache_root.mkdir()
        with fixture.config.open('a') as config:
            config.write(f'\n[cache]\npath = {json.dumps(str(cache_root / "configured.rkyv"))}\n')

    a, b = fixture.a, fixture.b
    b_active = ['Galactic Second']
    if parent_alias:
        b = fixture.home / 'Separate physical root' / a.parent.name / a.name
        b.parent.mkdir(parents=True)
        marker(b, 'Same-tail outside fixture', 2020, 202, 0, 'B Fixture Base', 1700000085)
        b_active = []

    alias = fixture.home / 'Startup save alias'
    alias.symlink_to(a.parent if parent_alias else a, target_is_directory=parent_alias)
    requested = alias / a.name if parent_alias else alias
    before = fixture.snapshot(), fixture.config.read_bytes(), a.read_bytes(), b.read_bytes()

    check_startup(fixture, requested, cached=True, position=101, active=['Gravitino Primary'])
    paths = list(cache_root.rglob('*.rkyv'))
    assert len(paths) == 1, paths
    a_cache = paths[0]
    os.utime(a_cache, ns=(1700000200 * 10**9, 1700000200 * 10**9))
    cached_a = a_cache.stat().st_mtime_ns, a_cache.read_bytes()
    check_startup(fixture, requested, cached=True, position=101, active=['Gravitino Primary'])
    assert (a_cache.stat().st_mtime_ns, a_cache.read_bytes()) == cached_a

    replacement = fixture.home / 'New startup save alias'
    replacement.symlink_to(b.parent if parent_alias else b, target_is_directory=parent_alias)
    replacement.replace(alias)
    warm_b = 101 if expect_disagreement else 202
    check_startup(fixture, requested, cached=True, position=warm_b, active=b_active)
    caches = sorted(cache_root.rglob('*.rkyv'))
    assert len(caches) == (1 if expect_disagreement else 2), caches
    assert (a_cache.stat().st_mtime_ns, a_cache.read_bytes()) == cached_a
    cached_before_cold = {path: (path.stat().st_mtime_ns, path.read_bytes()) for path in caches}
    check_startup(fixture, requested, cached=False, position=202, active=b_active)
    assert {path: (path.stat().st_mtime_ns, path.read_bytes()) for path in caches} == cached_before_cold
    assert not fixture.registry.exists()
    assert (fixture.snapshot(), fixture.config.read_bytes(), a.read_bytes(), b.read_bytes()) == before
    route = 'configured directory-alias cache with same-tail target' if configured else 'default file-alias cache'
    print(f'{route}: warm restart voxel {warm_b}, cold restart voxel 202.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--expect-disagreement', action='store_true')
    options = parser.parse_args()
    signal.alarm(45)
    for configured in (False, True):
        with tempfile.TemporaryDirectory(prefix='nms-arc-warm-alias.') as path:
            restart(Fixture(path, conventional=True), configured=configured, parent_alias=configured,
                    expect_disagreement=options.expect_disagreement)
