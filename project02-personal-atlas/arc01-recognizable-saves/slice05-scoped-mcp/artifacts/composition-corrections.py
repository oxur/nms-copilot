"""Check same-ID name changes, live conflicts and conventional active rows."""
import argparse
import json
import signal
import tempfile

from scope import (
    Fixture, Session, assert_invalid, command, drive, inventory_row, marker, payload, prepare_four,
)
from watch_identity import active_x, wait_x, watch_config


def rename_and_conflict(fixture):
    a, b, c, _ = prepare_four(fixture)
    unchanged_registry = fixture.registry_bytes()
    client = Session(fixture)
    try:
        backup = fixture.home / 'Registered save fixture backup.hg'
        fixture.b.rename(backup)
        missing = payload(client.call('list_saves', {}))
        assert inventory_row(missing, b)['availability'] == 'unavailable', missing
        assert 'Twin name' in inventory_row(missing, b)['label'], missing
        assert payload(client.call('where_am_i', {'save': 'Twin name'}))['voxel_x'] == 101
        fixture.info('--profile', 'Twin name', 'show', 'base', 'Aster Annex', name='Aster Annex')
        fixture.b.write_bytes(b'intentionally unreadable fixture')
        unreadable = payload(client.call('list_saves', {}))
        assert inventory_row(unreadable, b)['availability'] == 'unavailable', unreadable
        assert_invalid(client.call('where_am_i', {'save': b}), fixture.root)
        fixture.b.unlink()
        backup.rename(fixture.b)
        assert fixture.registry_bytes() == unchanged_registry

        marker(fixture.b, 'Renamed live fixture', 1794, 202, 0, 'Branched Bay', 1700000080)
        physical = fixture.nms('saves', '--root', fixture.root, '--json')
        assert b'Renamed live fixture' in physical.stdout
        checked_inventory = payload(client.call('list_saves', {}))
        checked = inventory_row(checked_inventory, b)
        assert checked['availability'] == 'available', checked
        assert checked['in_game_name'] == 'Renamed live fixture', checked
        assert 'Renamed live fixture' in checked['label'], checked
        assert payload(client.call('where_am_i', {'save': 'Renamed live fixture'}))['voxel_x'] == 202
        assert payload(client.call('where_am_i', {'save': 'Twin name'}))['voxel_x'] == 101
        assert payload(client.call('where_am_i', {'save': b}))['voxel_x'] == 202
        fixture.info('--profile', 'Renamed live fixture', 'show', 'base',
                     'Branched Bay', name='Branched Bay')

        registered = json.loads(fixture.nms('profiles', 'list', '--json').stdout)
        profile = next(row['effective_profile_id'] for row in registered['replicas'] if row['id'] == c)
        fixture.nms('profiles', 'alias', profile, 'Distinct local alias')
        assert payload(client.call('where_am_i', {'save': 'Distinct local alias'}))['voxel_x'] == 303
        fixture.nms('profiles', 'alias', profile, 'Twin name')
        aliased_registry = fixture.registry_bytes()
        assert_invalid(client.call('where_am_i', {'save': 'Twin name'}), fixture.root)
        assert b'ambiguous' in fixture.nms('--profile', 'Twin name', 'info', expected=None).stderr.lower()
        assert fixture.registry_bytes() == aliased_registry
        fixture.nms('profiles', 'unalias', profile)

        def repl_inventory(expect, write):
            expect('Using save: Twin name')
            command(expect, write, 'saves')
            expect('Renamed live fixture')
            command(expect, write, 'quit')
            expect('Goodbye!')

        drive(fixture, ['--no-cache'], repl_inventory)
        assert fixture.registry_bytes() == unchanged_registry
        conflicting = fixture.second / 'save2.hg'
        marker(conflicting, 'Conflict fixture', 1960, 290, 0, 'Conflict Base', 1700000081)
        with_conflict = payload(client.call('list_saves', {}))
        assert inventory_row(with_conflict, b)['availability'] == 'conflict', with_conflict
        assert_invalid(client.call('where_am_i', {'save': b}), fixture.root)
        assert inventory_row(with_conflict, a)['active'] is True
        assert payload(client.call('where_am_i', {}))['voxel_x'] == 101
        assert fixture.registry_bytes() == unchanged_registry
        conflicting.unlink()
        restored = payload(client.call('list_saves', {}))
        assert inventory_row(restored, b)['availability'] == 'available', restored
        assert payload(client.call('where_am_i', {'save': 'Renamed live fixture'}))['voxel_x'] == 202
        assert fixture.registry_bytes() == unchanged_registry
    finally:
        client.close()
    print('PASS: current names, missing duplicate, unreadable and fresh conflict/recovery across CLI, REPL and MCP')


def conventional_active(fixture):
    linked = fixture.home / 'Explicit alias path.hg'
    linked.symlink_to(fixture.a)
    before = fixture.snapshot()
    for path, position in ((fixture.a, 101), (linked, 101), (fixture.a_auto, 102)):
        client = Session(fixture, '--save', str(path))
        try:
            inventory = payload(client.call('list_saves', {}))
            active = [row for row in inventory['saves'] if row['active']]
            assert len(active) == 1 and 'Gravitino Primary' in active[0]['label'], inventory
            assert 'replica_id' not in active[0] or active[0]['replica_id'] is None, active[0]
            assert str(fixture.root) not in json.dumps(inventory)
            assert payload(client.call('where_am_i', {}))['voxel_x'] == position
        finally:
            client.close()
    outside = fixture.home / 'Outside conventional inventory.hg'
    marker(outside, 'Outside fixture', 2020, 505, 0, 'Outside Base', 1700000082)
    outside_bytes = outside.read_bytes()
    client = Session(fixture, '--save', str(outside))
    try:
        inventory = payload(client.call('list_saves', {}))
        assert inventory['saves'] and not any(row['active'] for row in inventory['saves']), inventory
        assert str(fixture.home) not in json.dumps(inventory)
        assert payload(client.call('where_am_i', {}))['voxel_x'] == 505
    finally:
        client.close()
    assert outside.read_bytes() == outside_bytes
    assert not fixture.registry.exists() and fixture.snapshot() == before
    print('PASS: preferred file, path alias and older autosave mark the slot; outside file stays unlisted')


def retargeted_alias(fixture, expect_disagreement):
    linked = fixture.home / 'Launch alias.hg'
    linked.symlink_to(fixture.a)
    before = fixture.snapshot()
    client = Session(fixture, '--save', str(linked))
    try:
        def current():
            inventory = payload(client.call('list_saves', {}))
            assert str(fixture.home) not in json.dumps(inventory)
            active = [row for row in inventory['saves'] if row['active']]
            assert len(active) == 1, inventory
            return active[0]['in_game_name']

        assert current() == 'Gravitino Primary'
        assert payload(client.call('where_am_i', {}))['voxel_x'] == 101
        replacement = fixture.home / 'Replacement alias.hg'
        replacement.symlink_to(fixture.b)
        replacement.replace(linked)
        assert payload(client.call('where_am_i', {}))['voxel_x'] == 101
        active_name = current()
        expected = 'Galactic Second' if expect_disagreement else 'Gravitino Primary'
        assert active_name == expected, active_name
    finally:
        client.close()
    assert not fixture.registry.exists() and fixture.snapshot() == before
    print(f'After symlink retarget, model remains at voxel 101 and the active row is {active_name}.')


def watching_alias(fixture):
    watch_config(fixture)
    original_config = fixture.config.read_bytes()
    linked = fixture.home / 'Watched launch alias.hg'
    linked.symlink_to(fixture.a)
    client = Session(fixture, '--save', str(linked))
    try:
        assert active_x(client) == 101
        replacement = fixture.home / 'Watched replacement alias.hg'
        replacement.symlink_to(fixture.b)
        replacement.replace(linked)
        marker(fixture.b, 'Different slot', 1794, 222, 0, 'B Updated Base', 1700000082)
        marker(fixture.a, 'Loaded slot', 1793, 121, 0, 'A Updated Base', 1700000083)
        changed_sources = fixture.snapshot()
        wait_x(client, 121)
        inventory = payload(client.call('list_saves', {}))
        active = [row['in_game_name'] for row in inventory['saves'] if row['active']]
        assert active == ['Loaded slot'], inventory
        assert fixture.snapshot() == changed_sources and fixture.config.read_bytes() == original_config
    finally:
        client.close()
    assert not fixture.registry.exists()
    print('PASS: after retarget, the watcher still updates only the physical save loaded at startup')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--expect-retarget-disagreement', action='store_true')
    arguments = parser.parse_args()
    signal.alarm(45)
    with tempfile.TemporaryDirectory(prefix='nms-arc-rename-control.') as path:
        rename_and_conflict(Fixture(path))
    with tempfile.TemporaryDirectory(prefix='nms-arc-active-conventional.') as path:
        conventional_active(Fixture(path, conventional=True))
    with tempfile.TemporaryDirectory(prefix='nms-arc-symlink-retarget.') as path:
        retargeted_alias(Fixture(path, conventional=True), arguments.expect_retarget_disagreement)
    if not arguments.expect_retarget_disagreement:
        with tempfile.TemporaryDirectory(prefix='nms-arc-symlink-watch.') as path:
            watching_alias(Fixture(path, conventional=True))
