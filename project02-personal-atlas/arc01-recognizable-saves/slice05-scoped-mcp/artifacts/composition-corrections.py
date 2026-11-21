"""Check same-ID name changes, live conflicts and conventional active rows."""
import json
import signal
import tempfile

from scope import Fixture, Session, assert_invalid, inventory_row, marker, payload, prepare_four


def rename_and_conflict(fixture):
    a, b, _, _ = prepare_four(fixture)
    unchanged_registry = fixture.registry_bytes()
    client = Session(fixture)
    try:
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
    print('PASS: exact current names and fresh conflict/recovery agree across CLI and MCP')


def conventional_active(fixture):
    linked = fixture.home / 'Explicit alias path.hg'
    linked.symlink_to(fixture.a)
    before = fixture.snapshot()
    for path in (fixture.a, linked):
        client = Session(fixture, '--save', str(path))
        try:
            inventory = payload(client.call('list_saves', {}))
            active = [row for row in inventory['saves'] if row['active']]
            assert len(active) == 1 and 'Gravitino Primary' in active[0]['label'], inventory
            assert 'replica_id' not in active[0] or active[0]['replica_id'] is None, active[0]
            assert str(fixture.root) not in json.dumps(inventory)
            assert payload(client.call('where_am_i', {}))['voxel_x'] == 101
        finally:
            client.close()
    assert not fixture.registry.exists() and fixture.snapshot() == before
    print('PASS: conventional exact file and path alias yield one private active row')


if __name__ == '__main__':
    signal.alarm(45)
    with tempfile.TemporaryDirectory(prefix='nms-arc-rename-control.') as path:
        rename_and_conflict(Fixture(path))
    with tempfile.TemporaryDirectory(prefix='nms-arc-active-conventional.') as path:
        conventional_active(Fixture(path, conventional=True))
