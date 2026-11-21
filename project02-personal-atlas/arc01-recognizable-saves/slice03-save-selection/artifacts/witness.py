"""Isolated selection and startup witness. Run from the source worktree."""
import argparse
import errno
import fcntl
import hashlib
import json
import os
import pty
import re
import select
import signal
import subprocess
import struct
import sys
import termios
import tempfile
import time
from pathlib import Path

BASE = Path.cwd()
NMS = BASE / 'target/debug/nms'
COPILOT = BASE / 'target/debug/nms-copilot'
SEED = json.loads((BASE / 'data/test/save56_minimal.json').read_bytes())


def physical(path, name, native, x, time_ns):
    data = json.loads(json.dumps(SEED))
    data['CommonStateData'].update(SaveName=name, SaveUniversalId=native)
    data['BaseContext']['PlayerStateData']['UniverseAddress']['GalacticAddress']['VoxelX'] = x
    path.write_text(json.dumps(data, ensure_ascii=False))
    os.utime(path, ns=(time_ns, time_ns))


class Fixture:
    def __init__(self, temporary, *, conventional=False):
        self.home = Path(temporary).resolve()
        self.env = {k:v for k,v in os.environ.items() if not k.startswith('NMS_SAVE_')}
        self.env.update(HOME=str(self.home), TERM='xterm-256color', CLICOLOR='0', NO_COLOR='1')
        self.app = self.home / '.nms-copilot'
        self.config = self.app / 'config.toml'
        self.registry = self.app / 'profiles.json'
        if conventional and sys.platform == 'darwin':
            self.root = self.home / 'Library/Application Support/HelloGames/NMS'
        elif conventional and sys.platform.startswith('linux'):
            self.root = self.home / (
                '.local/share/Steam/steamapps/compatdata/275850/pfx/drive_c/'
                'users/steamuser/AppData/Roaming/HelloGames/NMS')
        else:
            self.root = self.home / 'Synced Saves'
        self.first = self.root / 'st_811111'
        self.second = self.root / 'st_822222'
        for path in (self.app, self.first, self.second):
            path.mkdir(parents=True, exist_ok=True)
        self.a, self.a_auto = self.first / 'save.hg', self.first / 'save2.hg'
        self.b, self.c = self.second / 'save.hg', self.second / 'save3.hg'
        for path, name, key, x, seconds in (
            (self.a, 'Gravitino Primary', '0x701', 101, 1700000005),
            (self.a_auto, 'Gravitino Auto', 1793, 102, 1700000004),
            (self.b, 'Galactic Second', '1794', 202, 1700000050),
            (self.c, '星 Third', '0x703', 303, 1700000060),
        ):
            physical(path, name, key, x, seconds * 10**9)
        self.config.write_text('[display]\nshow_banner = false\nshow_system_banner = false\n[mcp]\nport = 0\n[watch]\nenabled = false\n')
        if not conventional:
            self.nms('profiles', 'register', self.root)

    def nms(self, *args, expected=0, overlay=None):
        return self.run(NMS, *args, expected=expected, overlay=overlay)

    def snapshot(self):
        return {p.relative_to(self.root):(p.stat().st_mtime_ns,hashlib.sha256(p.read_bytes()).digest())
                for p in self.root.rglob('*') if p.is_file()}

    def run(self, exe, *args, expected=0, overlay=None, stdin=subprocess.DEVNULL):
        before = self.snapshot()
        result = subprocess.run([exe,*args], cwd=self.home,
                                env=self.env | (overlay or {}),
                                stdin=stdin,capture_output=True,timeout=15)
        assert (result.returncode == expected if isinstance(expected,int) else result.returncode != 0), (
            args, result.returncode, result.stdout, result.stderr)
        assert self.snapshot()==before, (args,"CLI modified game fixture")
        return result

    def info(self, *args, name, overlay=None):
        result=self.nms(*args,overlay=overlay)
        assert name in result.stdout.decode(), (args,result.stdout,result.stderr)
        return result

    def registry_bytes(self):
        return self.registry.read_bytes()


def drive(f, args, interaction, *, expected_status=0):
    pid, master = pty.fork()
    if pid == 0:
        os.chdir(f.home)
        os.execve(str(COPILOT), [str(COPILOT), *args], f.env)
    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", 32, 140, 0, 0))
    data = bytearray()
    offset = 0

    def expect(text, limit=12):
        nonlocal offset
        mark = time.monotonic() + limit
        pattern = re.compile(re.escape(text.encode())) if isinstance(text, str) else text
        while True:
            match = pattern.search(bytes(data), offset)
            if match:
                offset = match.end()
                return match
            wait = mark-time.monotonic()
            assert wait > 0 and select.select([master],[],[],wait)[0], (text,bytes(data))
            try:
                block = os.read(master, 8192)
            except OSError as err:
                if err.errno != errno.EIO:
                    raise
                block = b''
            assert block, (text,bytes(data))
            data.extend(block)

    try:
        interaction(expect,lambda b: os.write(master,b))
        limit = time.monotonic()+10
        while time.monotonic() < limit:
            ready,status = os.waitpid(pid,os.WNOHANG)
            if ready:
                pid=0
                assert os.waitstatus_to_exitcode(status)==expected_status, bytes(data)
                return bytes(data)
            if select.select([master],[],[],0.1)[0]:
                try:
                    data.extend(os.read(master,8192))
                except OSError as e:
                    if e.errno != errno.EIO:
                        raise
        raise AssertionError(('child did not exit',bytes(data)))
    finally:
        if pid:
            os.kill(pid,signal.SIGKILL)
            os.waitpid(pid,0)
        os.close(master)


def headless_location(f, argv=(), cache=False):
    """Read one actual stdio MCP resource in the fresh startup process."""
    cmd = [str(COPILOT), '--headless', *([] if cache else ['--no-cache']), *argv]
    proc = subprocess.Popen(cmd, cwd=f.home, env=f.env, stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    buffer = bytearray()

    def send(message):
        proc.stdin.write((json.dumps(dict(jsonrpc='2.0', **message)) + '\n').encode())
        proc.stdin.flush()

    def read_for(identifier):
        end = time.monotonic()+15
        while time.monotonic() < end:
            if b'\n' in buffer:
                line, rest = buffer.split(b'\n', 1)
                buffer[:] = rest
                message = json.loads(line)
                if message.get('id') == identifier:
                    assert 'error' not in message, message
                    return message['result']
                continue
            active, _, _ = select.select([proc.stdout], [], [], max(0, end-time.monotonic()))
            if not active:
                break
            chunk = os.read(proc.stdout.fileno(), 8192)
            assert chunk, ('MCP stdout closed', proc.poll())
            buffer.extend(chunk)
        raise AssertionError(('MCP timeout', identifier, bytes(buffer)))

    try:
        send(dict(id=1, method='initialize', params=dict(protocolVersion='2024-11-05',
             capabilities={}, clientInfo=dict(name='cdc-witness',version='1'))))
        assert 'protocolVersion' in read_for(1)
        send(dict(method='notifications/initialized'))
        send(dict(id=2, method='resources/read', params={'uri':'nms://player/location'}))
        result = read_for(2)
        proc.stdin.close()
        proc.wait(timeout=10)
        assert proc.returncode == 0
        return result, proc.stderr.read()
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


def native(f, physical_cache_namespace):
    before=f.registry_bytes()
    def cancel(expect,write):
        expect('Choose a save')
        expect('then Enter:')
        time.sleep(0.08)
        write(b'\x1b')
    text=drive(f,['--no-cache'],cancel)
    assert b'Using save:' not in text and f.registry_bytes()==before

    def interrupt(expect,write):
        expect('Choose a save')
        expect('then Enter:')
        time.sleep(0.08)
        write(b'\x03')
    text=drive(f,['--no-cache','--setup'],interrupt)
    assert b'Using save:' not in text and f.registry_bytes()==before

    before_source = f.b.read_bytes()
    before_stamp = f.b.stat().st_mtime_ns

    def stale_confirmation(expect,write):
        expect('Choose a save')
        expect('then Enter:')
        time.sleep(0.08)
        write(b'\x1b[B')
        expect('Selected: 1. Galactic Second')
        physical(f.b,'Swapped While Open',1888,510,1700000100*10**9)
        write(b'\r')
        expect('Save selection failed:')
    drive(f,['--no-cache'],stale_confirmation,expected_status=1)
    assert f.registry_bytes()==before
    f.b.write_bytes(before_source)
    os.utime(f.b,ns=(before_stamp,before_stamp))

    def choose(expect,write):
        expect('Choose a save')
        expect('then Enter:')
        time.sleep(0.08)
        write(b'\r')
        expect('No save selected yet')
        write(b'\x1b[B')
        expect('Selected: 1. Galactic Second')
        write(b'\r')
        expect('Using save: Galactic Second')
        expect('MCP endpoint:')
        time.sleep(0.25)
        write(b'quit\r')
    drive(f,['--no-cache'],choose)
    assert f.registry_bytes()!=before
    f.info('info',name='Galactic Second')
    region,stderr=headless_location(f)
    text=region['contents'][0]['text']
    assert json.loads(text)['voxel_x']==202 and b'Galactic Second' in stderr,(text,stderr)
    override,stderr=headless_location(f,['--save',str(f.a)])
    assert json.loads(override['contents'][0]['text'])['voxel_x']==101
    f.info('info',name='Galactic Second')
    selected=f.registry_bytes()
    f.b.unlink()
    try:
        f.run(COPILOT,'--headless','--no-cache',expected=None)
    finally:
        assert f.registry_bytes()==selected
    f.nms('profiles','use','Gravitino Primary')
    copy_root=f.home/'Same Folder Names'
    copy_account=copy_root/f.first.name
    copy_account.mkdir(parents=True)
    collision=copy_account/f.a.name
    physical(collision, 'Collision Copy',0x750,515,1700000005*10**9)
    f.nms('profiles','register',copy_root)
    source,_=headless_location(f,cache=True)
    copied,_=headless_location(f,argv=['--profile','Collision Copy'],cache=True)
    assert json.loads(source['contents'][0]['text'])['voxel_x']==101
    assert json.loads(copied['contents'][0]['text'])['voxel_x']==515
    if physical_cache_namespace:
        paths=sorted(f.app.glob('profiles-cache/*/save.hg/galaxy.rkyv'))
        replica_namespaces={path.parent.parent.name for path in paths}
    else:
        paths=sorted(f.app.glob('profiles-cache/*/galaxy.rkyv'))
        replica_namespaces={path.parent.name for path in paths}
    assert len(paths)==2 and len(replica_namespaces)==2,paths
    print('PASS: native PTY Escape, Ctrl-C, blank Enter, stale confirmation, deliberate choice, remembered startup, and one-shot headless scope')


def population(f):
    for file in (f.a_auto, f.b, f.c):
        file.unlink()
    f.nms('profiles','register',f.root)
    f.info('info',name='Gravitino Primary')
    empty_root=f.home/'Empty Root'
    empty_root.mkdir()
    f.nms('profiles','register',empty_root)
    before=f.registry_bytes()
    empty_root.rmdir()
    for args in [('info',),('info','--slot','1')]:
        result=f.nms(*args,expected=None)
        assert b'incomplete' in result.stderr or b'partial' in result.stderr,result.stderr
    f.info('info','--profile','Gravitino Primary',name='Gravitino Primary')
    assert f.registry_bytes()==before
    print('PASS: incomplete population blocks automatic selection, exact profile remains available')


def legacy_variants(f):
    unchanged = f.config.read_bytes()
    keys = [
        ({'path':f.a, 'dir':f.second}, 'Gravitino Primary'),
        ({'path':f.second, 'dir':f.first}, 'Gravitino Primary'),
        ({'file':f.b, 'path':f.a, 'dir':f.first}, 'Galactic Second'),
        ({'path':f.first}, 'Gravitino Primary'),
        ({'dir':f.second}, '星 Third'),
    ]
    for settings,name in keys:
        text = '\n[save]\n' + ''.join(
            f'{key} = {json.dumps(str(value))}\n' for key,value in settings.items())
        written = unchanged + text.encode()
        f.config.write_bytes(written)
        f.info('info',name=name)
        assert f.config.read_bytes() == written
    f.config.write_bytes(unchanged)
    f.info('info',name='星 Third')
    print('PASS: all historical file/directory forms and configured selection after removing keys')


def run(physical_cache_namespace=False):
    with tempfile.TemporaryDirectory(prefix='nms-slice03-cdc.') as d:
        f=Fixture(d)
        orig_config=f.config.read_bytes()
        before=f.registry_bytes()
        f.nms('info',expected=None)
        assert f.registry_bytes()==before
        f.info('--profile','Gravitino Primary','info',name='Gravitino Primary')
        assert f.registry_bytes()==before
        profiles = json.loads(f.nms('profiles','list','--json').stdout)
        accounts = {x['relative_path']:x['id'] for x in profiles['accounts']}
        first = accounts['st_811111']
        second = accounts['st_822222']
        b_replica = next(r for r in profiles['replicas'] if r['account_id']==second and r['slot']==1)
        f.info('--account',second,'--slot','1','info',name='Galactic Second')
        f.nms('info','--account',second,expected=None)
        f.nms('info','--slot','1',expected=None)
        f.nms('profiles','account-alias',first,second)
        f.info('--account',second,'--slot','1','info',name='Galactic Second')
        f.nms('profiles','account-unalias',first)
        f.info('--profile',b_replica['home_profile_id'],'info',name='Galactic Second')
        f.info('--profile',b_replica['id'],'info',name='Galactic Second')
        f.nms('profiles','use','Gravitino Primary')
        f.info('info',name='Gravitino Primary')
        f.nms('info','--slot','2',expected=None)
        remember_a=f.registry_bytes()
        f.info('info','--save',f.b,name='Galactic Second')
        f.info('info',name='Galactic Second',overlay={'NMS_SAVE_FILE':str(f.b)})
        assert f.registry_bytes()==remember_a and f.config.read_bytes()==orig_config
        f.info('info',name='Gravitino Primary')
        physical(f.a_auto,'Auto Echo',1793,102,1700000021*10**9)
        f.info('info',name='Auto Echo')
        f.a_auto.write_bytes(b'{incomplete')
        f.nms('info',expected=None)
        assert f.registry_bytes()==remember_a
        physical(f.a_auto,'Gravitino Auto',1793,102,1700000004*10**9)
        f.nms('info','--profile','Gravitino Primary','--save',f.b,expected=None)
        config_new=orig_config+f'\n[save]\nfile = {json.dumps(str(f.b))}\nunknown_future_setting = "retained"\n'.encode()
        f.config.write_bytes(config_new)
        migration_prior=f.registry_bytes()
        with (f.app / 'profiles.lock').open('r+b') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX | fcntl.LOCK_NB)
            busy=f.nms('info',expected=None)
            assert b'busy' in busy.stderr.lower() and f.registry_bytes()==migration_prior
            assert f.config.read_bytes()==config_new
        f.info('info',name='Galactic Second')
        assert f.config.read_bytes()==config_new
        migrated=f.registry_bytes()
        f.info('info',name='Galactic Second')
        assert f.registry_bytes()==migrated
        f.nms('profiles','use','星 Third')
        b_bytes=f.b.read_bytes()
        b_stamp=f.b.stat().st_mtime_ns
        f.b.unlink()
        with (f.app / 'profiles.lock').open('r+b') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX | fcntl.LOCK_NB)
            f.info('info',name='星 Third')
        f.b.write_bytes(b_bytes)
        os.utime(f.b,ns=(b_stamp,b_stamp))
        f.info('info',name='星 Third')
        previous=f.registry_bytes()
        f.config.write_bytes(orig_config+b'\n[save]\nfile = "/definitely/not/a/save.hg"\n')
        f.nms('info',expected=None)
        assert f.registry_bytes()==previous
        f.config.write_bytes(orig_config+b'\n[save]\nfile = 42\n')
        f.nms('info',expected=None)
        assert f.registry_bytes()==previous
        f.info('info','--save',f.a,name='Gravitino Primary')
        f.config.write_bytes(orig_config)
        f.info('info',name='星 Third')
        candidate_before=f.registry_bytes()
        physical(f.c,'Reused Slot',0x704,304,1700000061*10**9)
        f.nms('info',expected=None)
        assert f.registry_bytes()==candidate_before
        f.info('info','--save',f.c,name='Reused Slot')
        print('PASS: one-shot, deliberate and legacy priority; invalid legacy and replaced remembered occupant preserve state')
    with tempfile.TemporaryDirectory(prefix='nms-slice03-legacy-paths.') as d:
        legacy_variants(Fixture(d))

    with tempfile.TemporaryDirectory(prefix='nms-slice03-partial-root.') as d:
        population(Fixture(d,conventional=True))

    with tempfile.TemporaryDirectory(prefix='nms-slice03-native.') as d:
        native(Fixture(d), physical_cache_namespace)

    with tempfile.TemporaryDirectory(prefix='nms-slice03-host.') as d:
        f = Fixture(d, conventional=True)
        assert not f.registry.exists()
        f.nms('info', expected=None)
        assert not f.registry.exists()

        def choose_host(expect, write):
            expect('Choose a save')
            expect('then Enter:')
            time.sleep(0.08)
            write(b'\x1b[B')
            expect('Selected: 1. Galactic Second')
            write(b'\r')
            expect('Using save: Galactic Second')
            expect('MCP endpoint:')
            time.sleep(0.25)
            write(b'quit\r')

        source_before=f.snapshot()
        drive(f, ['--no-cache'], choose_host)
        assert f.snapshot()==source_before
        profile_data=json.loads(f.nms('profiles','list','--json').stdout)
        assert len(profile_data['roots'])==1 and len(profile_data['replicas'])==3,profile_data
        f.info('info',name='Galactic Second')
        print('PASS: cold native conventional chooser registers and remembers a native-key replica')

    with tempfile.TemporaryDirectory(prefix='nms-slice03-cold-legacy.') as d:
        f = Fixture(d, conventional=True)
        inline='{ save = { file = '+json.dumps(str(f.c))+' }, unknown = 8 }'
        f.config.write_text(inline)
        f.info('info',name='星 Third')
        assert f.config.read_text()==inline
        profile_data=json.loads(f.nms('profiles','list','--json').stdout)
        assert len(profile_data['roots'])==1 and len(profile_data['replicas'])==3,profile_data
        f.nms('profiles','use','Gravitino Primary')
        f.info('info',name='Gravitino Primary')
        print('PASS: inline legacy config registers a conventional replica and retains original bytes')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--physical-cache-namespace', action='store_true',
                        help='assert the Slice04 cache layout when replaying composed Arc01')
    run(parser.parse_args().physical_cache_namespace)
