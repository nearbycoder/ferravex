"""Targeted tests of site cache invalidation, gzip reuse and Rustdoc grouping."""
import gzip
import hashlib
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from build_cache import fingerprint, load_record, save_record


def load(name):
    path = Path(__file__).with_name(name + '.py')
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


site = load('build-site')
rustdoc = load('build-rustdoc')


class BuildCacheTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def test_fingerprints_cover_content_and_names_including_stale_outputs(self):
        key = [('site', self.root)]
        initial = fingerprint(key)
        self.root.joinpath('empty').mkdir()
        self.assertNotEqual(initial, fingerprint(key))
        page = self.root / 'index.html'
        page.write_bytes(b'one')
        before = fingerprint(key)
        stat = page.stat()
        page.write_bytes(b'two')
        os.utime(page, ns=(stat.st_atime_ns, stat.st_mtime_ns))
        self.assertNotEqual(before, fingerprint(key))
        page.write_bytes(b'one')
        self.assertEqual(before, fingerprint(key))
        page.rename(self.root / 'retired.html')
        self.assertNotEqual(before, fingerprint(key))

    def test_catalog_source_is_a_site_input_even_without_a_web_rebuild(self):
        source = self.root / 'examples/sample/src/lib.rs'
        source.parent.mkdir(parents=True)
        source.write_text('//! Before')
        games = [{'id': 'sample', 'source': 'examples/sample/src/lib.rs'}]
        with patch.object(site, 'ROOT', self.root), patch.object(site, 'DOCS', []), patch.object(site, 'GAMES', games):
            before = site.assembly_inputs()
            source.write_text('//! Edited')
            self.assertNotEqual(before, site.assembly_inputs())

    def test_registry_edit_between_import_and_packaging_rejects_cache_write(self):
        registry = self.root / 'features.json'
        registry.write_text('["old"]')
        with patch.object(site, 'LOADED_REGISTRIES', {}):
            self.assertEqual(site.read_registry(registry), ['old'])
            registry.write_text('["new"]')
            with self.assertRaisesRegex(SystemExit, 'registries changed'):
                site.assembly_inputs()

    def test_prior_sidecar_only_reused_for_identical_identity(self):
        output = self.root / 'stage'
        previous = self.root / 'previous'
        output.mkdir()
        previous.mkdir()
        path = output / 'index.html'
        path.write_bytes(b'a' * 1024)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        manifest = {path.name: digest}
        old = gzip.compress(path.read_bytes(), compresslevel=1, mtime=0)
        (previous / 'index.html.gz').write_bytes(old)
        with patch.object(site, 'OUT', output):
            site.precompress(path, previous=previous, manifest=manifest)
            self.assertEqual((output / 'index.html.gz').read_bytes(), old)
            path.write_bytes(b'b' * 1024)
            site.precompress(path, previous=previous, manifest=manifest)
            self.assertEqual(gzip.decompress((output / 'index.html.gz').read_bytes()), path.read_bytes())

    def test_missing_and_invalid_records_trigger_refresh(self):
        record = self.root / 'cache' / 'site.json'
        self.assertFalse(load_record(record))
        save_record(record, {'output': '123'})
        self.assertEqual(load_record(record), {'output': '123'})
        for content in ('[1]', '{'):
            record.write_text(content)
            self.assertFalse(load_record(record))

    @unittest.skipUnless(shutil.which('cargo'), 'Cargo unavailable')
    def test_backdated_dependency_edit_refreshes_reexport_and_damaged_publication(self):
        scripts = self.root / 'scripts'
        scripts.mkdir()
        for name in ('build-rustdoc.py', 'build_cache.py', 'build_output.py'):
            shutil.copyfile(Path(__file__).with_name(name), scripts / name)
        (self.root / 'Cargo.toml').write_text('[workspace]\nmembers=["dep","facade"]\nresolver="2"\n')
        for package, directory in [('dep', 'dep'), ('ferravex', 'facade')]:
            member = self.root / directory
            (member / 'src').mkdir(parents=True)
            dependency = '[dependencies]\ndep={path="../dep"}\n' if directory == 'facade' else ''
            (member / 'Cargo.toml').write_text(
                f'[package]\nname="{package}"\nversion="0.1.0"\nedition="2021"\n' + dependency)
        source = self.root / 'dep/src/lib.rs'
        source.write_text('/// Old stamp\npub struct Export;\n')
        (self.root / 'facade/src/lib.rs').write_text('#[doc(inline)] pub use dep::Export;\n')
        subprocess.run(['cargo', 'generate-lockfile', '--offline'], cwd=self.root, check=True, capture_output=True)
        command = [sys.executable, '-B', str(scripts / 'build-rustdoc.py')]
        def build():
            subprocess.run(command, cwd=self.root, check=True, capture_output=True)
        build()
        result = self.root / 'target/doc/ferravex/struct.Export.html'
        self.assertIn('Old stamp', result.read_text())
        stamp = source.stat()
        source.write_text('/// New stamp\npub struct Export;\n')
        os.utime(source, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
        build()
        self.assertIn('New stamp', result.read_text())
        mtime = result.stat().st_mtime_ns
        build()
        self.assertEqual(mtime, result.stat().st_mtime_ns)
        result.write_text('Damaged output')
        build()
        self.assertIn('New stamp', result.read_text())

    def test_docs_wait_for_normal_and_build_dependencies_and_leave_facade_last(self):
        deps = {'base': [], 'tool': [('base', 'build')], 'app': [('tool', None)],
                'ferravex': [('base', None), ('app', 'dev')]}
        meta = {'workspace_members': list(deps), 'packages': [{'id': p, 'name': p} for p in deps],
                'resolve': {'nodes': [{'id': p, 'deps': [{'pkg': d, 'dep_kinds': [{'kind': k}]}
                                                        for d,k in edges]} for p,edges in deps.items()]}}
        self.assertEqual(rustdoc.dependency_waves(meta), [['base'], ['tool'], ['app'], ['ferravex']])


if __name__ == '__main__':
    unittest.main()
