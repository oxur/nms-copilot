"""Reproduce a Darwin durability warning after an already committed replace."""
import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--expect-disagreement', action='store_true')
args = parser.parse_args()
artifacts = Path(__file__).resolve().parent
if sys.platform != 'darwin':
    raise SystemExit('This native fault replay requires macOS.')

from scope import Fixture, prepare_four, Rpc, command, drive
from switch import input_line, ready

with tempfile.TemporaryDirectory(prefix='nms-arc-post-rename.') as path:
    injectable = Path(path) / 'directory-sync.dylib'
    subprocess.run(['clang','-dynamiclib','-O2','-Wall','-Wextra','-o',
                    str(injectable),str(artifacts/'directory-sync.c')],check=True)
    fixture = Fixture(path)
    _, b, _, _ = prepare_four(fixture)
    old_registry = fixture.registry_bytes()
    old_config = fixture.config.read_bytes()
    old_sources = fixture.snapshot()
    fixture.info('show', 'base', 'Aster Annex', name='Aster Annex')
    fixture.env['DYLD_INSERT_LIBRARIES'] = str(injectable)

    def operate(expect, write):
        endpoint = expect(re.compile(rb'MCP endpoint: (http://127\.0\.0\.1:\d+/mcp)'))[1].decode()
        rpc = Rpc(endpoint)
        assert rpc.location()['voxel_x'] == 101
        command(expect, write, 'use ' + b)
        expect('injected directory sync failure')
        if args.expect_disagreement:
            expect('Could not switch saves: could not remember selected save: profile registry was committed, but directory durability sync failed')
        else:
            expect('Now using Twin name')
            expect(re.compile(rb'(?i)(reset|cleared)'))
            expect(re.compile(rb'(?i)directory durability sync failed'))
        ready(expect)
        actual = rpc.location()['voxel_x']
        assert fixture.registry_bytes() != old_registry
        fixture.info('show', 'base', 'Branched Bay', name='Branched Bay')
        assert fixture.config.read_bytes() == old_config and fixture.snapshot() == old_sources
        print(f'Reopened CLI uses B; live MCP voxel is {actual}.')
        assert actual == (101 if args.expect_disagreement else 202), actual
        input_line(write, 'quit')
        expect('Goodbye!')

    drive(fixture, ['--no-cache'], operate)
