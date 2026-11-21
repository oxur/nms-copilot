"""Independent selector checks for conflicting copies and retired identifiers."""
import json
import tempfile

from witness import Fixture, headless_location, physical


def report(f):
    return json.loads(f.nms('profiles','list','--json').stdout)


def replica(rows, account, slot):
    account_id = next(a['id'] for a in rows['accounts'] if a['relative_path'] == account)
    return next(r for r in rows['replicas'] if r['account_id']==account_id
                and r['slot']==slot and not r['retired'])


def identity(f):
    rows = report(f)
    a = replica(rows, f.first.name, 1)
    b = replica(rows, f.second.name, 1)
    f.nms('profiles','alias',a['home_profile_id'],'Shared name')
    f.nms('profiles','alias',b['home_profile_id'],'Shared name')
    assert b'ambiguous' in f.nms('--profile','Shared name','info',expected=None).stderr.lower()
    f.nms('--profile','shared name','info',expected=None)
    f.info('--profile',a['id'],'info',name='Gravitino Primary')
    f.info('--profile',b['id'],'info',name='Galactic Second')
    physical(f.c,'星 Before\x1b[31mAfter\nLast',1795,303,1700000061*10**9)
    c = replica(rows,f.second.name,2)
    _, terminal = headless_location(f,argv=['--profile',c['id']])
    assert '星 Before�[31mAfter�Last'.encode() in terminal,terminal
    assert b'Before\x1b[31m' not in terminal,terminal

    physical(f.a_auto,'Conflicting Auto',1799,108,1700000008*10**9)
    f.nms('--profile',a['id'],'info',expected=None)
    f.info('info','--save',f.a,name='Gravitino Primary')
    physical(f.a_auto,'Another physical file',1793,109,1700000005*10**9)
    f.info('--profile',a['id'],'info',name='Gravitino Primary')

    other_root = f.home / 'Alternate Root'
    folder = other_root / 'st_833333'
    folder.mkdir(parents=True)
    copied = folder / 'save.hg'
    physical(copied,'Replica Copy',1793,211,1700000009*10**9)
    f.nms('profiles','register',other_root)
    copy = replica(report(f),folder.name,1)
    f.info('--profile','Replica Copy','info',name='Replica Copy')
    f.nms('profiles','link',copy['id'],a['home_profile_id'])
    f.nms('profiles','alias',b['home_profile_id'],copy['home_profile_id'])
    f.nms('--profile',copy['home_profile_id'],'info',expected=None)
    ambiguous = f.nms('--profile',a['home_profile_id'],'info',expected=None)
    assert a['id'].encode() in ambiguous.stderr and copy['id'].encode() in ambiguous.stderr
    f.info('--profile',copy['id'],'info',name='Replica Copy')
    f.nms('profiles','use',a['id'])

    physical(f.a,'New Occupant',1801,111,1700000010*10**9)
    physical(f.a_auto,'Newer Auto',1801,121,1700000011*10**9)
    f.nms('profiles','refresh')
    f.nms('profiles','alias',b['home_profile_id'],a['id'])
    before = f.registry_bytes()
    f.nms('--profile',a['id'],'info',expected=None)
    f.nms('info',expected=None)
    f.info('--profile',copy['id'],'info',name='Replica Copy')
    assert f.registry_bytes()==before
    print('PASS: duplicate/case-sensitive aliases, manual tie, conflict, linked copies and retired identity shadowing')


if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='nms-slice03-identity.') as d:
        identity(Fixture(d))
