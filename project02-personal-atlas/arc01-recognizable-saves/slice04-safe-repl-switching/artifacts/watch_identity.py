"""Native watcher positive, foreign-identity rejection, restoration and exact-path control."""
import json
import os
import select
import signal
import subprocess
import tempfile
import time

from switch import Fixture, marker
from witness import COPILOT


class Session:
    def __init__(self, fixture, *args, cache=False):
        cache_flags = () if cache else ('--no-cache',)
        self.proc = subprocess.Popen([COPILOT, '--headless', *cache_flags, *args],
            cwd=fixture.home, env=fixture.env, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.next_id = 1
        self.send('initialize', {'protocolVersion': '2025-03-26', 'capabilities': {},
                  'clientInfo': {'name': 'cdc-scope-witness', 'version': '1'}})
        assert self.read()['result']['protocolVersion']
        self.send('notifications/initialized', notification=True)

    def send(self, method, params=None, *, notification=False):
        message = {'jsonrpc': '2.0', 'method': method}
        if params is not None:
            message['params'] = params
        if not notification:
            message['id'] = self.next_id
            self.next_id += 1
        self.proc.stdin.write(json.dumps(message) + '\n')
        self.proc.stdin.flush()
        return message.get('id')

    def read(self):
        while True:
            line = self.proc.stdout.readline()
            assert line, (self.proc.poll(), self.proc.stderr.read())
            response = json.loads(line)
            if 'id' in response:
                return response

    def request(self, method, params=None):
        identifier = self.send(method, params)
        result = self.read()
        assert identifier == result['id']
        return result

    def call(self, tool, arguments=None):
        message = {'name': tool}
        if arguments is not None:
            message['arguments'] = arguments
        return self.request('tools/call', message)

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=15)
        assert self.proc.returncode == 0, self.proc.stderr.read()


def payload(answer):
    assert 'error' not in answer and not answer['result'].get('isError'), answer
    entries = answer['result']['content']
    return json.loads(entries[0]['text'])


def active_x(client):
    return payload(client.call('where_am_i',{}))['voxel_x']


def wait_x(client, expected):
    deadline=time.monotonic()+8
    while time.monotonic()<deadline:
        seen=active_x(client)
        if seen==expected:
            return
        time.sleep(0.12)
    raise AssertionError((expected,seen))


def wait_identity_diagnostic(client):
    output=bytearray()
    deadline=time.monotonic()+8
    while time.monotonic()<deadline:
        pending,_,_=select.select([client.proc.stderr],[],[],max(0,deadline-time.monotonic()))
        if not pending:
            break
        got=os.read(client.proc.stderr.fileno(),8192)
        assert got,output
        output.extend(got)
        lowered=output.lower()
        if b'save identity changed' in lowered and b'update was ignored' in lowered:
            assert b'1888' not in output,output
            return
    raise AssertionError(('watcher did not identify the rejected occupant',bytes(output)))


def watch_config(f):
    f.config.write_text('[watch]\nenabled=true\ndebounce_ms=120\n')


def registered(f):
    watch_config(f)
    f.nms('profiles','use','Gravitino Primary')
    before_registry=f.registry_bytes()
    client=Session(f,cache=True)
    try:
        assert active_x(client)==101
        paths=list(f.app.rglob('*.rkyv'))
        assert len(paths)==1,paths
        original_cache=paths[0].read_bytes()
        marker(f.a,'Gravitino Primary','0x701',105,0,'Retained Base',1700000071)
        wait_x(client,105)
        deadline=time.monotonic()+6
        while paths[0].read_bytes()==original_cache and time.monotonic()<deadline:
            time.sleep(0.08)
        assert paths[0].read_bytes()!=original_cache
        initial={path:(path.stat().st_mtime_ns,path.read_bytes()) for path in paths}
        marker(f.a,'Unrelated occupant',1888,411,9,'Foreign Base',1700000080)
        wait_identity_diagnostic(client)
        assert active_x(client)==105
        assert all((p.stat().st_mtime_ns,p.read_bytes())==stamp
                   for p,stamp in initial.items())
        marker(f.a,'Gravitino Primary','1793',121,0,'Retained Base',1700000085)
        wait_x(client,121)
        assert f.registry_bytes()==before_registry
    finally:
        client.close()


def exact(f):
    watch_config(f)
    before_registry=f.registry_bytes()
    client=Session(f,'--save',str(f.a))
    try:
        assert active_x(client)==101
        marker(f.a,'Exact path adopts physical content',1888,411,9,'Exact File Base',1700000080)
        wait_x(client,411)
        assert f.registry_bytes()==before_registry
    finally:
        client.close()


if __name__=='__main__':
    signal.alarm(45)
    with tempfile.TemporaryDirectory(prefix='nms-slice04-pinned-watch.') as d:
        registered(Fixture(d))
    with tempfile.TemporaryDirectory(prefix='nms-slice04-exact-watch.') as d:
        exact(Fixture(d))
    print('PASS: foreign watcher identity rejected, cache remains stable, normalized identity resumes, and legacy exact-path watcher stays unrestricted')
