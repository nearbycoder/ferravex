#!/usr/bin/env python3
"""Build the complete workspace API with dependency links ready before their users."""
import argparse
from graphlib import TopologicalSorter
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from build_cache import build_lock, fingerprint, load_record, save_record
from build_output import cargo_jobs, publish

ROOT = Path(__file__).resolve().parent.parent
CACHE = ROOT / 'target/site-cache'


def dependency_waves(metadata):
    members = set(metadata['workspace_members'])
    names = {pkg['id']: pkg['name'] for pkg in metadata['packages']}
    graph = {}
    for node in metadata['resolve']['nodes']:
        if node['id'] in members:
            graph[names[node['id']]] = {
                names[dep['pkg']] for dep in node['deps']
                if dep['pkg'] in members and any(kind['kind'] in (None, 'build') for kind in dep['dep_kinds'])
            }
    sorter = TopologicalSorter(graph)
    sorter.prepare()
    waves = []
    while sorter.is_active():
        ready = sorted(sorter.get_ready())
        waves.append(ready)
        sorter.done(*ready)
    # The last writer emits rustdoc's shared search index, help and settings.
    # Pick one leaf, preferring the public facade. Never move a dependency later.
    leaves = set(graph).difference(*(dependencies for dependencies in graph.values()))
    last = 'ferravex' if 'ferravex' in leaves else max(leaves)
    return [[name for name in wave if name != last] for wave in waves if wave != [last]] + [[last]]


def source_key(metadata, waves):
    # A checkout/archive can replace an input while retaining its size and mtime.
    # Include whole member trees (Rust include! also reads non-Rust assets).
    paths = {Path(pkg['manifest_path']).parent for pkg in metadata['packages']}
    paths.update(ROOT / name for name in ('Cargo.toml', 'Cargo.lock', '.cargo', 'rust-toolchain',
                                         'rust-toolchain.toml', 'web', 'scripts/build-rustdoc.py',
                                         'scripts/build_cache.py', 'scripts/build_output.py'))
    targets = sorted((pkg['id'], sorted((t['name'], t['kind']) for t in pkg['targets']))
                     for pkg in metadata['packages'])
    content = fingerprint([(str(p.relative_to(ROOT)), p) for p in paths],
                          exclude_dirs={'.git', 'target', 'dist', '__pycache__'})
    return json.dumps([waves, targets, content]) if content else None


def build_docs(force=False):
    target = ROOT / 'target'
    doc = target / 'doc'
    private = CACHE / 'rustdoc-cargo'
    record = CACHE / 'rustdoc.json'
    if any(path.is_symlink() for path in (target, doc, CACHE, private)):
        raise ValueError(f'refusing to replace symlinked Rustdoc output: {doc}')
    with build_lock(CACHE / 'rustdoc.lock'):
        meta = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--format-version=1', '--all-features', '--offline', '--locked'], cwd=ROOT))
        waves = dependency_waves(meta)
        commands = [['cargo', 'doc', '--all-features', '--no-deps', '--offline', '--locked',
                     '--target-dir', str(private), *cargo_jobs(),
                     *(arg for name in wave for arg in ('-p', name))] for wave in waves]
        source = source_key(meta, waves)
        prior = load_record(record)
        if (not force and source and source == prior.get('source') and prior.get('tree')
            and doc.is_dir() and fingerprint([('doc', doc)]) == prior['tree']):
            # A probe may update Cargo's private artifacts before we can tell
            # whether they were fresh. Invalidate the receipt before probing.
            record.unlink(missing_ok=True)
            # Let Cargo detect changes to compiler flags, standard library, and
            # toolchain. If a probe writes anything, regenerate a clean tree.
            for command in commands:
                messages = subprocess.check_output([*command, '--message-format=json-render-diagnostics'], cwd=ROOT)
                if any(not item['fresh'] for item in map(json.loads, messages.splitlines())
                       if item['reason'] == 'compiler-artifact'):
                    break
            else:
                save_record(record, prior)
                return
        # Clear the receipt before changing the private build. A failed or
        # interrupted probe/build must never authorize publication on retry.
        record.unlink(missing_ok=True)
        if private.exists():
            shutil.rmtree(private)
        for command in commands:
            subprocess.run(command, cwd=ROOT, check=True)
        if source != source_key(meta, waves):
            raise SystemExit('Rustdoc inputs changed while building; retry with stable sources')
        # Keep Cargo's artifacts intact for future freshness probes. Publish a
        # separate tree so other cargo doc invocations can use target/doc.
        with tempfile.TemporaryDirectory(prefix='.rustdoc-', dir=target) as temporary:
            staged = Path(temporary) / 'staged'
            shutil.copytree(private / 'doc', staged)
            tree = fingerprint([('doc', staged)])
            publish(staged, doc, Path(temporary + '-previous'))
        save_record(record, {'source': source, 'tree': tree})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--no-cache', action='store_true', help='regenerate the entire API tree')
    build_docs(parser.parse_args().no_cache)
