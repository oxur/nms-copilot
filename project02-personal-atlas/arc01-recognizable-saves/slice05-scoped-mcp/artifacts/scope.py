"""Independent stdio MCP witness for four registered saves and read-only scope."""
import http.client
import json
import re
import signal
import socket
import subprocess
import time
import sys
import tempfile
from pathlib import Path

prior_artifacts = Path(__file__).resolve().parents[2] / 'slice04-safe-repl-switching' / 'artifacts'
if prior_artifacts.is_dir():
    sys.path.insert(0, str(prior_artifacts))

from switch import COPILOT, Fixture, Rpc, command, drive, marker
from watch_identity import Session, payload


def assert_invalid(answer, private_root):
    assert ('error' in answer or answer.get('result', {}).get('isError')), answer
    assert str(private_root) not in json.dumps(answer), answer


def inventory_row(inventory, replica_id):
    matches=[row for row in inventory['saves'] if row.get('replica_id')==replica_id]
    assert len(matches)==1,(replica_id,inventory)
    return matches[0]


def prepare_four(f):
    fourth = f.first / 'save3.hg'
    marker(f.a, 'Twin name', 1793, 101, 0, 'Aster Annex', 1700000010)
    marker(f.b, 'Twin name', 1794, 202, 0, 'Branched Bay', 1700000050)
    marker(f.c, '星 Third', 1795, 303, 9, 'Cinder Cove', 1700000060)
    marker(fourth, '', 1800, 404, 9, 'Dunes Depot', 1700000070)
    f.nms('profiles','refresh')
    report = json.loads(f.nms('profiles','list','--json').stdout)
    accounts = {a['relative_path']: a['id'] for a in report['accounts']}
    choices = {(r['account_id'], r['slot']): r['id'] for r in report['replicas'] if not r['retired']}
    a = choices[accounts[f.first.name], 1]
    b = choices[accounts[f.second.name], 1]
    c = choices[accounts[f.second.name], 2]
    d = choices[accounts[f.first.name], 2]
    f.nms('profiles','use',a)
    return a,b,c,d


def composition(f):
    a,b,c,d = prepare_four(f)
    state = f.registry_bytes()
    for replica,base in zip((a,b,c,d),('Aster Annex','Branched Bay','Cinder Cove','Dunes Depot'),strict=True):
        f.info('--profile',replica,'show','base',base,name=base)
    ambiguous=f.nms('--profile','Twin name','info',expected=None)
    assert b'ambiguous' in ambiguous.stderr.lower()
    assert f.registry_bytes()==state
    config = f.config.read_bytes()
    sources = f.snapshot()
    client = Session(f)
    try:
        tools = {tool['name']:tool for tool in client.request('tools/list')['result']['tools']}
        assert 'list_saves' in tools
        assert 'save' not in tools['convert_coordinates']['inputSchema'].get('properties', {})
        model_tools = {'search_planets','plan_route','where_am_i','whats_nearby',
                       'show_system','show_base','galaxy_stats'}
        assert model_tools.issubset(tools),tools.keys()
        for tool in model_tools:
            schema=tools[tool]['inputSchema']
            assert schema['properties']['save']['type']=='string',tool
            assert 'save' not in schema.get('required',[]),tool
        inventory = payload(client.call('list_saves',{}))
        assert inventory['schema_version'] == 1, inventory
        assert inventory['inventory']=='complete',inventory
        assert 'selector' in inventory['selection'],inventory
        rendered = json.dumps(inventory, ensure_ascii=False)
        assert all(replica in rendered for replica in [a,b,c,d]),inventory
        assert str(f.root) not in rendered and f.first.name not in rendered, inventory
        assert '星 Third' in rendered and 'Unnamed' in rendered,inventory
        assert inventory_row(inventory,a)['active'] is True
        assert all(inventory_row(inventory,id)['active'] is False for id in [b,c,d])
        assert payload(client.call('where_am_i',{}))['voxel_x'] == 101
        assert payload(client.call('galaxy_stats',{})) == payload(client.call('galaxy_stats',{'save':a}))
        assert payload(client.call('whats_nearby',{})) == payload(client.call('whats_nearby',{'save':a}))
        for key,x in [(a,101),(b,202),('星 Third',303),(d,404)]:
            assert payload(client.call('where_am_i',{'save':key}))['voxel_x'] == x
        assert 'Branched Bay' in json.dumps(payload(client.call('show_base',
                    {'save':b,'name':'Branched Bay'})))
        for key in ['Twin name','星 third',str(f.a),18,None,'','unknown fixture scope']:
            assert_invalid(client.call('where_am_i',{'save':key}),f.root)
        requests = {client.send('tools/call', {'name':'where_am_i','arguments':{'save':scope}}):x
                    for scope,x in [(b,202),(d,404)]}
        for _ in range(len(requests)):
            response = client.read()
            assert payload(response)['voxel_x']==requests[response['id']],response
        assert payload(client.call('where_am_i',{}))['voxel_x'] == 101
        resource = client.request('resources/read', {'uri':'nms://player/location'})
        assert json.loads(resource['result']['contents'][0]['text'])['voxel_x']==101
        assert f.registry_bytes()==state and f.config.read_bytes()==config and f.snapshot()==sources
        assert not list(f.app.rglob('*.rkyv'))

        # Another process can make its own deliberate selection while this
        # live process is still on A. Report the live session in inventory.
        f.nms('profiles','use',d)
        external_choice=f.registry_bytes()
        assert external_choice!=state
        inventory=payload(client.call('list_saves',{}))
        assert inventory_row(inventory,a)['active'] is True
        assert inventory_row(inventory,d)['active'] is False
        assert payload(client.call('where_am_i',{}))['voxel_x']==101

        f.b.unlink()
        inventory=payload(client.call('list_saves',{}))
        assert inventory_row(inventory,b)['availability']=='unavailable',inventory
        assert_invalid(client.call('where_am_i',{'save':b}),f.root)
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
        marker(f.b,'Other occupant',1888,212,0,'New Bead',1700000080)
        assert_invalid(client.call('where_am_i',{'save':b}),f.root)
        assert payload(client.call('where_am_i',{'save':c}))['voxel_x']==303
        assert f.registry_bytes()==external_choice and f.config.read_bytes()==config
    finally:
        client.close()
    print('PASS: four-save wire scope, opaque inventory, disagreement controls, simultaneous explicit requests, default stability')

def http_composition(f):
    a,b,c,d = prepare_four(f)
    before_config=f.config.read_bytes()
    before_sources=f.snapshot()

    def operate(expect,write):
        endpoint=expect(re.compile(rb'MCP endpoint: (http://127\.0\.0\.1:\d+/mcp)'))[1].decode()
        rpc=Rpc(endpoint)

        def call(tool,arguments=None):
            _, response=rpc.request('tools/call',{'name':tool,'arguments':arguments or {}})
            return response

        initial_state=f.registry_bytes()
        assert rpc.location()['voxel_x']==101
        command(expect,write,'saves')
        expect(re.compile(rb'(?is)Twin name[^\r\n]*.*?Twin name[^\r\n]*'))
        expect('星 Third')
        assert payload(call('where_am_i',{'save':b}))['voxel_x']==202
        assert payload(call('where_am_i',{'save':d}))['voxel_x']==404
        assert_invalid(call('where_am_i',{'save':str(f.a)}),f.root)
        inventory=payload(call('list_saves'))
        rendered=json.dumps(inventory,ensure_ascii=False)
        assert all(id in rendered for id in [a,b,c,d]),inventory
        assert inventory_row(inventory,a)['active'] is True
        assert rpc.location()['voxel_x']==101 and f.registry_bytes()==initial_state
        time.sleep(0.2)
        command(expect,write,f'use {b}')
        expect(re.compile(rb'(?i)(reset|cleared)'))
        assert rpc.location()['voxel_x']==202
        switched=payload(call('list_saves'))
        assert inventory_row(switched,b)['active'] is True
        assert inventory_row(switched,a)['active'] is False
        assert payload(call('where_am_i',{'save':'星 Third'}))['voxel_x']==303
        assert payload(call('where_am_i',{'save':a}))['voxel_x']==101
        updated=f.registry_bytes()
        assert updated!=initial_state
        assert payload(call('where_am_i'))['voxel_x']==202
        assert f.registry_bytes()==updated
        assert not list(f.app.rglob('*.rkyv'))
        command(expect,write,'quit')

    drive(f,['--no-cache'],operate)
    assert f.config.read_bytes()==before_config and f.snapshot()==before_sources
    print('PASS: HTTP scoped reads leave the active session alone before and after a deliberate REPL switch')

def unregistered(f):
    assert not f.registry.exists()
    sources=f.snapshot()
    config=f.config.read_bytes()
    client=Session(f,'--save',str(f.a))
    try:
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
        inventory=payload(client.call('list_saves',{}))
        assert inventory['schema_version']==1,inventory
        rendered=json.dumps(inventory,ensure_ascii=False)
        assert 'Gravitino Primary' in rendered and str(f.root) not in rendered
        assert_invalid(client.call('where_am_i',{'save':'Gravitino Primary'}),f.root)
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
    finally:
        client.close()
    assert not f.registry.exists() and f.snapshot()==sources and f.config.read_bytes()==config
    print('PASS: unregistered conventional inventory is readable; per-request selection needs registration and writes nothing')

def copied_replica(f):
    a,_,_,_ = prepare_four(f)
    alternate=f.home/'Synced Copy'
    account=alternate/'st_833333'
    account.mkdir(parents=True)
    replica_file=account/'save.hg'
    marker(replica_file,'Replica Mirror',1793,515,9,'Mirror Base',1700000100)
    f.nms('profiles','register',alternate)
    report=json.loads(f.nms('profiles','list','--json').stdout)
    original=next(r for r in report['replicas'] if r['id']==a)
    copy=next(r for r in report['replicas'] if r['in_game_name']=='Replica Mirror')
    assert original['effective_profile_id']!=copy['effective_profile_id']
    replica_bytes=replica_file.read_bytes()
    preference=f.registry_bytes()
    client=Session(f)
    try:
        assert payload(client.call('where_am_i',{'save':'Replica Mirror'}))['voxel_x']==515
        inventory=payload(client.call('list_saves',{}))
        assert inventory_row(inventory,copy['id'])['profile_id']!=inventory_row(inventory,a)['profile_id']
        assert str(alternate) not in json.dumps(inventory)
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
        assert f.registry_bytes()==preference

        f.nms('profiles','link',copy['id'],original['effective_profile_id'])
        linked=f.registry_bytes()
        assert linked!=preference
        conflict=client.call('where_am_i',{'save':original['effective_profile_id']})
        assert_invalid(conflict,f.root)
        assert 'ambigu' in json.dumps(conflict).lower(),conflict
        assert payload(client.call('where_am_i',{'save':copy['id']}))['voxel_x']==515
        assert payload(client.call('where_am_i',{'save':a}))['voxel_x']==101
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
        assert f.registry_bytes()==linked and replica_file.read_bytes()==replica_bytes
    finally:
        client.close()
    print('PASS: equal-native-key synced copy stays separate until linked; linked origin choice remains explicit')

def headless_http(f):
    a,b,_,_ = prepare_four(f)
    state, config, sources = f.registry_bytes(), f.config.read_bytes(), f.snapshot()
    with socket.socket() as reservation:
        reservation.bind(('127.0.0.1',0))
        port=reservation.getsockname()[1]
    address=f'127.0.0.1:{port}'
    endpoint=f'http://{address}/mcp'
    child=subprocess.Popen([COPILOT,'--headless','--http',address,'--no-cache'],
        cwd=f.home, env=f.env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        deadline=time.monotonic()+10
        while time.monotonic()<deadline:
            assert child.poll() is None,child.stderr.read()
            conn=http.client.HTTPConnection('127.0.0.1',port,timeout=2)
            try:
                conn.request('GET','/health')
                health=conn.getresponse()
                if health.status==200:
                    break
            except OSError:
                time.sleep(0.1)
            finally:
                conn.close()
        else:
            raise AssertionError('headless HTTP listener did not become healthy')
        probe=f.run(COPILOT,'mcp-smoke','--url',endpoint,'--json')
        assert 'list_saves' in json.loads(probe.stdout)['tools']
        rpc=Rpc(endpoint)
        assert rpc.location()['voxel_x']==101
        _, inventory=rpc.request('tools/call',{'name':'list_saves','arguments':{}})
        assert inventory_row(payload(inventory),a)['active'] is True
        _, explicit=rpc.request('tools/call',{'name':'where_am_i','arguments':{'save':b}})
        assert payload(explicit)['voxel_x']==202
        assert rpc.location()['voxel_x']==101
        assert f.registry_bytes()==state and f.config.read_bytes()==config and f.snapshot()==sources
    finally:
        if child.poll() is None:
            child.terminate()
        child.communicate(timeout=10)
    print('PASS: standalone headless HTTP health/probe, registered inventory and explicit scope')

def inventory_boundaries(f):
    a,_,_,_ = prepare_four(f)
    marker(f.first/'save5.hg','Unresolved pair',1901,505,0,'Manual Conflict',1700000090)
    marker(f.first/'save6.hg','Unresolved pair',1902,606,0,'Auto Conflict',1700000091)
    f.nms('profiles','refresh')
    report=json.loads(f.nms('profiles','list','--json').stdout)
    assert any(row['slot']==3 and row['status']=='conflict' and row['replica_id'] is None
               for row in report['slots']),report
    state=f.registry_bytes()
    client=Session(f)
    try:
        inventory=payload(client.call('list_saves',{}))
        row=inventory_row(inventory,a)
        assert row['active'] is True
        conflict=[row for row in inventory['saves'] if row['slot']==3]
        assert len(conflict)==1 and conflict[0]['availability']=='conflict',inventory
        assert conflict[0].get('replica_id') is None
        assert_invalid(client.call('where_am_i',{'save':'Unresolved pair'}),f.root)
        assert f.registry_bytes()==state
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
    finally:
        client.close()

    # A checked file can still be used directly when neither a registry nor
    # a platform-conventional directory exists.
    f.registry.unlink()
    client=Session(f,'--save',str(f.a))
    try:
        inventory=payload(client.call('list_saves',{}))
        assert inventory['schema_version']==1 and inventory['saves']==[],inventory
        assert payload(client.call('where_am_i',{}))['voxel_x']==101
    finally:
        client.close()
    assert not f.registry.exists()
    print('PASS: explicit unassigned conflict and a genuinely empty inventory both remain observable')


if __name__=='__main__':
    signal.alarm(90)
    with tempfile.TemporaryDirectory(prefix='nms-slice05-stdio.') as directory:
        composition(Fixture(directory))
    with tempfile.TemporaryDirectory(prefix='nms-slice05-http.') as directory:
        http_composition(Fixture(directory))
    with tempfile.TemporaryDirectory(prefix='nms-slice05-unregistered.') as directory:
        unregistered(Fixture(directory,conventional=True))
    with tempfile.TemporaryDirectory(prefix='nms-slice05-synced-copy.') as directory:
        copied_replica(Fixture(directory))
    with tempfile.TemporaryDirectory(prefix='nms-slice05-headless-http.') as directory:
        headless_http(Fixture(directory))
    with tempfile.TemporaryDirectory(prefix='nms-slice05-inventory-boundary.') as directory:
        inventory_boundaries(Fixture(directory))
