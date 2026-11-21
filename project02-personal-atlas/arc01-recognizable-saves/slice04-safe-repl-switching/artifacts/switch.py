"""Process-level witness for the active REPL generation and its HTTP observer."""
from contextlib import contextmanager
import errno
import fcntl
import http.client
import json
import os
import pty
import re
import select
import signal
import struct
import sys
import tempfile
import termios
import threading
from pathlib import Path
import time

prior_artifacts = Path(__file__).resolve().parents[2] / 'slice03-save-selection' / 'artifacts'
if prior_artifacts.is_dir():
    sys.path.insert(0, str(prior_artifacts))

from witness import COPILOT, Fixture, headless_location, physical


def drive(fixture, args, operate):
    """Run the real REPL under a PTY that answers terminal cursor queries."""
    pid, master = pty.fork()
    if pid == 0:
        os.chdir(fixture.home)
        os.execve(str(COPILOT), [str(COPILOT), *args], fixture.env)
    fcntl.ioctl(master,termios.TIOCSWINSZ,struct.pack("HHHH",32,150,0,0))
    records = bytearray()
    changed = threading.Condition()
    stopped = threading.Event()
    ended = False
    offset = 0

    def read_terminal():
        nonlocal ended
        cursor = 0
        try:
            while not stopped.is_set():
                if not select.select([master],[],[],0.2)[0]:
                    continue
                block = os.read(master,8192)
                if not block:
                    break
                with changed:
                    records.extend(block)
                    while (query := records.find(b'\x1b[6n',cursor)) >= 0:
                        os.write(master,b'\x1b[1;1R')
                        cursor=query+4
                    cursor=max(cursor,len(records)-3)
                    changed.notify_all()
        except OSError as err:
            if err.errno not in (errno.EIO,errno.EBADF):
                raise
        finally:
            with changed:
                ended=True
                changed.notify_all()

    reader=threading.Thread(target=read_terminal)
    reader.start()

    def expect(text, limit=12):
        nonlocal offset
        pattern=re.compile(re.escape(text.encode())) if isinstance(text,str) else text
        deadline=time.monotonic()+limit
        with changed:
            while True:
                match=pattern.search(bytes(records),offset)
                if match:
                    offset=match.end()
                    return match
                remaining=deadline-time.monotonic()
                assert not ended and remaining>0,(text,bytes(records[-6000:]))
                changed.wait(remaining)

    try:
        operate(expect,lambda value: os.write(master,value))
        stop=time.monotonic()+10
        while time.monotonic()<stop:
            done,status=os.waitpid(pid,os.WNOHANG)
            if done:
                pid=0
                assert os.waitstatus_to_exitcode(status)==0,bytes(records[-6000:])
                return
            time.sleep(0.05)
        raise AssertionError(('REPL did not exit',bytes(records[-6000:])))
    finally:
        if pid:
            os.kill(pid,signal.SIGKILL)
            os.waitpid(pid,0)
        stopped.set()
        reader.join(timeout=2)
        os.close(master)


class Rpc:
    def __init__(self, endpoint):
        url = re.fullmatch(r'http://127\.0\.0\.1:(\d+)/mcp', endpoint)
        assert url, endpoint
        self.port = int(url[1])
        self.session = None
        self.next_id = 1
        headers, init = self.request('initialize', {
            'protocolVersion': '2025-03-26',
            'capabilities': {},
            'clientInfo': {'name': 'cdc-native-switch', 'version': '1'},
        })
        self.session = headers.get('mcp-session-id')
        self.protocol = init['result']['protocolVersion']
        assert self.session
        self.request('notifications/initialized', {}, notification=True)

    def request(self, method, params=None, *, notification=False):
        headers = {
            'accept': 'application/json, text/event-stream',
            'content-type': 'application/json',
            'connection': 'close',
        }
        if self.session:
            headers.update({'mcp-session-id': self.session, 'mcp-protocol-version': self.protocol})
        message = {'jsonrpc': '2.0', 'method': method}
        if params is not None:
            message['params'] = params
        if not notification:
            message['id'] = self.next_id
            self.next_id += 1
        conn = http.client.HTTPConnection('127.0.0.1', self.port, timeout=10)
        try:
            conn.request('POST', '/mcp', json.dumps(message), headers)
            response = conn.getresponse()
            got_headers = {k.lower(): v for k, v in response.getheaders()}
            if notification:
                assert response.status in (200, 202, 204), (method, response.status)
                return got_headers, {}
            if 'text/event-stream' in got_headers.get('content-type', ''):
                for line in response:
                    if line.startswith(b'data:') and line[5:].strip():
                        got = json.loads(line[5:])
                        if got.get('id') == message['id']:
                            return got_headers, got
                raise AssertionError((method, response.status, got_headers))
            return got_headers, json.loads(response.read())
        finally:
            conn.close()

    @contextmanager
    def event_stream(self):
        conn = http.client.HTTPConnection('127.0.0.1', self.port, timeout=10)
        try:
            conn.request('GET','/mcp',headers={'accept':'text/event-stream',
                'connection':'keep-alive','mcp-session-id':self.session,
                'mcp-protocol-version':self.protocol})
            response=conn.getresponse()
            assert response.status==200,response.status
            yield response
        finally:
            conn.close()

    def subscribe(self,uris):
        for uri in uris:
            _, reply=self.request('resources/subscribe',{'uri':uri})
            assert 'result' in reply,reply

    def expect_resource_updates(self,stream,uris):
        expected=set(uris)
        deadline=time.monotonic()+10
        while expected and time.monotonic()<deadline:
            line=stream.readline()
            assert line,expected
            if line.startswith(b'data:') and line[5:].strip():
                message=json.loads(line[5:])
                if message.get('method')=='notifications/resources/updated':
                    expected.discard(message.get('params',{}).get('uri'))
        assert not expected,expected

    def location(self):
        _, answer = self.request('resources/read', {'uri':'nms://player/location'})
        return json.loads(answer['result']['contents'][0]['text'])

    def wait_location(self, x):
        end = time.monotonic() + 8
        while time.monotonic() < end:
            location = self.location()
            if location['voxel_x'] == x:
                return location
            time.sleep(0.1)
        raise AssertionError((x, location))


def input_line(write, line):
    write((line+'\r').encode())


def ready(expect):
    expect('] 🚀')
    expect('\x1b[?25h')


def command(expect, write, line):
    ready(expect)
    input_line(write,line)


def marker(path, name, native, x, galaxy, base, sec):
    physical(path, name, native, x, sec * 10**9)
    data = json.loads(path.read_bytes())
    state = data['BaseContext']['PlayerStateData']
    state['UniverseAddress']['RealityIndex'] = galaxy
    state['PersistentPlayerBases'][0]['Name'] = base
    path.write_text(json.dumps(data, ensure_ascii=False))
    os.utime(path, ns=(sec*10**9, sec*10**9))


def switching(f):
    f.config.write_text(
        '[display]\nshow_banner=false\nshow_system_banner=false\ncolor=false\n'
        '[watch]\nenabled=true\ndebounce_ms=120\n'
        '[defaults]\nwarp_range=1942.0\n[mcp]\nport=0\n')
    marker(f.a, 'Gravitino Primary', 1793, 101, 0, 'Aurora Foundry', 1700000010)
    marker(f.b, 'Galactic Second', 1794, 202, 9, 'Boreal Shelter', 1700000050)
    f.nms('profiles','use','Gravitino Primary')
    config_before = f.config.read_bytes()
    state_before = f.registry_bytes()

    def activate(expect,write):
        expect('Using save: Gravitino Primary')
        endpoint = expect(re.compile(rb'MCP endpoint: (http://127\.0\.0\.1:\d+/mcp)'))[1].decode()
        rpc = Rpc(endpoint)
        assert rpc.location()['voxel_x'] == 101
        time.sleep(0.2)
        ready(expect)
        write(b'sav\t')
        expect('saves')
        write(b'\r')
        expect(re.compile(rb'(?is)(?:Galactic Second[^\n]*.*?Gravitino Primary|Gravitino Primary[^\n]*.*?Galactic Second)'))
        expect('Euclid')
        assert f.registry_bytes() == state_before

        command(expect,write,'show base "Aurora Foundry"')
        expect('BASE DETAIL')
        expect('Aurora Foundry')
        command(expect,write,'last')
        expect('Last successful query result')
        expect('Aurora Foundry')
        command(expect,write,'set position "Aurora Foundry"')
        expect('Position set to Aurora Foundry')
        command(expect,write,'set biome Toxic')
        expect('Biome filter set to Toxic')
        command(expect,write,'set warp-range 999.0')
        expect('Warp range set to 999 ly')
        command(expect,write,'use')
        expect('Choose a save')
        expect('then Enter:')
        time.sleep(0.08)
        write(b'\x03')
        expect('Save selection cancelled')
        expect('Gravitino Primary')
        assert rpc.location()['voxel_x'] == 101
        assert f.registry_bytes() == state_before

        with (f.app/'profiles.lock').open('r+b') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
            command(expect,write,'use "Galactic Second"')
            expect(re.compile(rb'(?i)(busy|lock[ -]contention)'))
            expect('Gravitino Primary')
            assert rpc.location()['voxel_x'] == 101
            assert f.registry_bytes() == state_before
        command(expect,write,'status')
        expect('Aurora Foundry')
        expect('Toxic')
        expect('999')

        original_mode = f.app.stat().st_mode & 0o777
        f.app.chmod(0o555)
        try:
            command(expect,write,'use "Galactic Second"')
            expect(re.compile(rb'(?i)(permission denied|registry.{0,70}(write|replace|temporary|could not)|error:)'))
            expect('Gravitino Primary')
            assert rpc.location()['voxel_x'] == 101
            assert f.registry_bytes() == state_before
        finally:
            f.app.chmod(original_mode)

        original = f.b.read_bytes()
        mtime = f.b.stat().st_mtime_ns
        f.b.write_bytes(b'{corrupt fixture')
        command(expect,write,'use "Galactic Second"')
        expect(re.compile(rb'(?i)(error|failed|unavailable|invalid)'))
        expect('Gravitino Primary')
        assert rpc.location()['voxel_x'] == 101
        assert f.registry_bytes() == state_before
        f.b.write_bytes(original)
        os.utime(f.b,ns=(mtime,mtime))
        restored = f.snapshot()

        watched_resources = ('nms://player/location','nms://galaxy/stats','nms://bases')
        with rpc.event_stream() as stream:
            rpc.subscribe(watched_resources)
            command(expect,write,'use "Galactic Second"')
            expect(re.compile(rb'(?i)(reset|cleared)'))
            expect('Galactic Second')
            rpc.expect_resource_updates(stream,watched_resources)
        assert f.snapshot() == restored
        location = rpc.location()
        assert (location['voxel_x'],location['galaxy']) == (202,'Eissentam'),location
        assert f.registry_bytes()!=state_before
        command(expect,write,'status')
        expect('Active save:')
        expect('Galactic Second')
        expect('Eissentam')
        expect('player position')
        expect('1942')
        command(expect,write,'last')
        expect('No successful query result in this session yet')
        ready(expect)
        write(b'show base Bor\t')
        expect('Boreal Shelter')
        write(b'\r')
        expect('BASE DETAIL')
        expect('Boreal Shelter')
        command(expect,write,'show base "Aurora Foundry"')
        expect(re.compile(rb'(?i)(not found|no base)'))

        marker(f.a,'Gravitino Primary',1793,111,0,'Aurora Foundry',1700000071)
        marker(f.b,'Galactic Second',1794,222,9,'Boreal Shelter',1700000072)
        live = rpc.wait_location(222)
        assert live['galaxy'] == 'Eissentam'
        accounts = {a['relative_path']:a['id'] for a in json.loads(
            f.nms('profiles','list','--json').stdout)['accounts']}
        for account,label,voxel in [(f.first.name,'Gravitino Primary',111),
                                    (f.second.name,'Galactic Second',222)]:
            command(expect,write,f'use --account {accounts[account]} --slot 1')
            expect(re.compile(rb'(?i)(reset|cleared)'))
            expect(label)
            assert rpc.location()['voxel_x']==voxel

        command(expect,write,f'use --account {accounts[f.first.name]} --slot 1')
        expect(re.compile(rb'(?i)(reset|cleared)'))
        expect('Gravitino Primary')
        marker(f.a_auto,'Gravitino Autosave',1793,131,0,'Auto Landing',1700000100)
        command(expect,write,f'use --account {accounts[f.first.name]} --slot 1')
        expect(re.compile(rb'(?i)(reset|cleared)'))
        expect('Gravitino Autosave')
        assert rpc.location()['voxel_x']==131
        marker(f.a_auto,'Gravitino Autosave',1793,132,0,'Auto Landing',1700000101)
        assert rpc.wait_location(132)['galaxy']=='Euclid'
        command(expect,write,f'use --account {accounts[f.second.name]} --slot 1')
        expect(re.compile(rb'(?i)(reset|cleared)'))
        expect('Galactic Second')
        assert rpc.location()['voxel_x']==222
        command(expect,write,'quit')
        expect('Goodbye!')

    drive(f,['--no-cache'],activate)
    assert f.config.read_bytes()==config_before
    history_file=f.app/'history.txt'
    history=history_file.read_text()
    assert 'set warp-range 999.0' in history and 'Galactic Second' in history
    location,_ = headless_location(f)
    assert json.loads(location['contents'][0]['text'])['voxel_x']==222
    print('PASS: native REPL inventory, cancel, lock/corrupt retention, complete switch, same HTTP session and live new save, remembered restart')

def cache_switch(f):
    common = f.home/'cache-files'/'custom.rkyv'
    f.config.write_text(
        '[display]\nshow_banner=false\nshow_system_banner=false\ncolor=false\n'
        '[watch]\nenabled=true\ndebounce_ms=120\n[mcp]\nport=0\n'
        f'[cache]\npath={json.dumps(str(common))}\n')
    f.nms('profiles','use','Gravitino Primary')
    committed = f.registry_bytes()
    starting_cache = []

    def cache_files():
        return sorted(path for path in f.home.rglob('*.rkyv') if path.is_file())

    def activate(expect,write):
        expect('Using save: Gravitino Primary')
        endpoint = expect(re.compile(rb'MCP endpoint: (http://127\.0\.0\.1:\d+/mcp)'))[1].decode()
        rpc = Rpc(endpoint)
        assert rpc.location()['voxel_x']==101
        time.sleep(0.2)
        old = {path: path.read_bytes() for path in cache_files()}
        assert len(old)==1,old.keys()
        starting_cache.extend(old)
        with (f.app/'profiles.lock').open('r+b') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
            command(expect,write,'use "Galactic Second"')
            expect(re.compile(rb'(?i)(busy|lock[ -]contention)'))
            expect('Gravitino Primary')
            assert {path:path.read_bytes() for path in cache_files()}==old
            assert f.registry_bytes()==committed
        command(expect,write,'use "Galactic Second"')
        expect(re.compile(rb'(?i)(reset|cleared)'))
        expect('Galactic Second')
        assert rpc.location()['voxel_x']==202
        marker(f.b,'Galactic Second',1794,222,9,'Boreal Shelter',1700000072)
        rpc.wait_location(222)
        end=time.monotonic()+8
        while len(cache_files())!=2 and time.monotonic()<end:
            time.sleep(0.1)
        assert len(cache_files())==2,cache_files()
        assert {path:path.read_bytes() for path in old}==old
        command(expect,write,'quit')
        expect('Goodbye!')

    drive(f,[],activate)
    initial,_=headless_location(f,['--profile','Gravitino Primary'],cache=True)
    current,_=headless_location(f,cache=True)
    assert json.loads(initial['contents'][0]['text'])['voxel_x']==101
    assert json.loads(current['contents'][0]['text'])['voxel_x']==222
    assert len(cache_files())==2 and starting_cache[0] in cache_files()
    print('PASS: shared config cache override isolates replicas and survives failed and successful switches/restarts')

def physical_cache_choice(f, *, configured):
    if configured:
        common=f.home/'cache-files'/'custom.rkyv'
        with f.config.open('a') as conf:
            conf.write(f'\n[cache]\npath = {json.dumps(str(common))}\n')
    f.nms('profiles','use','Gravitino Primary')
    before_state=f.registry_bytes()
    before_config=f.config.read_bytes()
    initial,_=headless_location(f,cache=True)
    assert json.loads(initial['contents'][0]['text'])['voxel_x']==101
    caches_before={path:path.read_bytes() for path in f.home.rglob('*.rkyv')}
    assert len(caches_before)==1,caches_before.keys()

    # Both physical files retain historical mtimes, so the existing manual
    # cache is newer than both. The new autosave is still the slot's preference.
    marker(f.a_auto,'Gravitino Autosave',1793,132,0,'Auto Landing',1700000100)
    warm,diagnostic=headless_location(f,cache=True)
    cold,_=headless_location(f)
    assert b'Gravitino Autosave' in diagnostic,diagnostic
    assert json.loads(warm['contents'][0]['text'])['voxel_x']==132,warm
    assert json.loads(cold['contents'][0]['text'])['voxel_x']==132,cold
    assert len(list(f.home.rglob('*.rkyv')))==2
    assert all(path.read_bytes()==data for path,data in caches_before.items())
    assert f.registry_bytes()==before_state and f.config.read_bytes()==before_config


def inventory_freshness(f):
    f.nms('profiles','use','Gravitino Primary')
    registry = f.registry_bytes()
    original = f.b.read_bytes()
    stamp = f.b.stat().st_mtime_ns
    physical(f.c,'星 Before\x1b[31mAfter\nLast',1795,303,1700000061*10**9)

    def verify(expect,write):
        expect('Using save: Gravitino Primary')
        f.b.unlink()
        command(expect,write,'saves')
        expect(re.compile(rb'(?mi)^.*Galactic Second[^\r\n]*\bunavailable\b[^\r\n]*'))
        expect('星 Before�[31mAfter�Last')
        assert f.registry_bytes()==registry
        f.b.write_bytes(original)
        os.utime(f.b,ns=(stamp,stamp))
        marker(f.b,'Galactic Second Restored',1794,202,0,'Restored Base',1700000065)
        command(expect,write,'saves')
        expect(re.compile(rb'(?mi)^.*Galactic Second Restored[^\r\n]*\b(?:current|available)\b[^\r\n]*'))
        assert f.registry_bytes()==registry
        command(expect,write,'quit')
        expect('Goodbye!')

    drive(f,['--no-cache'],verify)
    print('PASS: REPL inventory reports a removed replica unavailable, fresh restored names and safe Unicode without rewriting registry')


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='nms-slice04-native.') as directory:
        switching(Fixture(directory))
    with tempfile.TemporaryDirectory(prefix='nms-slice04-cache.') as directory:
        cache_switch(Fixture(directory))
    for configured in (False,True):
        with tempfile.TemporaryDirectory(prefix='nms-slice04-variant-cache.') as directory:
            physical_cache_choice(Fixture(directory), configured=configured)
    print('PASS: a newer preferred autosave reads its own model on cached startup under both layouts')
    with tempfile.TemporaryDirectory(prefix='nms-slice04-current-inventory.') as directory:
        inventory_freshness(Fixture(directory))
