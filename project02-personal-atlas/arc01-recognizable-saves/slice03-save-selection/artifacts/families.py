"""Independent oracle for every save-consuming one-shot CLI route."""
import json
import os
import re
import tempfile

from witness import Fixture


def named_save(path, system, planet, base, prefix, x, *, two_planets=False):
    timestamp = path.stat().st_mtime_ns
    data = json.loads(path.read_bytes())
    state = data['BaseContext']['PlayerStateData']
    state['PersistentPlayerBases'][0].update(Name=base, GalacticAddress=f'0x0{prefix:03x}0000000{x:03x}')
    records = data['DiscoveryManagerData']['DiscoveryData-v1']['Store']['Record']
    for record, (index, name) in zip(records, ((0, system), (1, planet)), strict=True):
        record['DD']['UA'] = f'0x{index}{prefix:03x}0000000{x:03x}'
        record['DM']['CN'] = name
    if two_planets:
        extra = json.loads(json.dumps(records[1]))
        extra['DD']['UA'] = f'0x2{prefix:03x}0000000{x:03x}'
        extra['DM']['CN'] = 'Violet Planet'
        records.append(extra)
    path.write_text(json.dumps(data, ensure_ascii=False))
    os.utime(path, ns=(timestamp, timestamp))


def family(f):
    named_save(f.a, 'Amber Relay', 'Amber Planet', 'Amber Annex', 1, 11)
    named_save(f.b, 'Blue Relay', 'Blue Planet', 'Blue Annex', 2, 22, two_planets=True)
    base = f.registry_bytes()
    sep = ['--profile', 'Galactic Second']
    expectations = [
        (('info',), 'Galactic Second'),
        (('find','--named'), 'Blue Planet'),
        (('show','system','Blue Relay'), 'Blue Relay'),
        (('show','base','Blue Annex'), 'Blue Annex'),
        (('route','--target','Blue Relay'), 'Blue Relay'),
        (('list','bases'), 'Blue Annex'),
        (('list','systems'), 'Blue Relay'),
        (('export','--named'), 'Blue Planet'),
    ]
    for command, target in expectations:
        result = f.nms(*sep,*command)
        assert target in result.stdout.decode(), (command, target, result.stdout, result.stderr)
    for label, count in [('Gravitino Primary', 1), ('Galactic Second', 2)]:
        stats = f.nms('--profile', label, 'stats').stdout.decode()
        plain = re.sub(r'\x1b\[[0-9;]*m', '', stats)
        assert re.search(rf'^\s*Planets\s+{count}\s*$', plain, re.M), plain
    catalog = f.home / 'catalog.csv'
    catalog.write_text('System Name,Galaxy,Portal Glyphs\nFixture,0,000200000016\n')
    hit = f.nms(*sep,'import',catalog)
    miss = f.nms('--profile','Gravitino Primary','import',catalog)
    assert b'Imported 0 systems (1 duplicates, 0 skipped)' in hit.stderr,hit.stderr
    assert b'Imported 1 systems (0 duplicates, 0 skipped)' in miss.stderr,miss.stderr
    f.info('show','--save',f.a,'base','Amber Annex',name='Amber Annex')
    f.info('list','--save',f.a,'bases',name='Amber Annex')
    assert f.registry_bytes() == base

    f.registry.write_bytes(b'corrupt registry fixture')
    f.config.write_text('[broken config')
    f.info('list','galaxies',name='Euclid')
    f.info('convert','--glyphs','000200000016',name='000200000016')
    result=f.nms('saves','--root',f.root)
    assert b'Gravitino Primary' in result.stdout and b'Galactic Second' in result.stdout
    f.info('info','--save',f.b,name='Galactic Second')
    assert f.registry.read_bytes() == b'corrupt registry fixture'
    assert f.config.read_text() == '[broken config'
    print('PASS: all save-backed CLI families, exact legacy flags, pure static commands and two-choice import duplicate oracle')


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='nms-slice03-command-routes.') as d:
        family(Fixture(d))
