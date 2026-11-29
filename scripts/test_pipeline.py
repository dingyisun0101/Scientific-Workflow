"""Qualify frozen Python with site-packages nested inside its standard library.

Uses an isolated prefix assembled from the selected interpreter and installed
scientific packages. No global Python installation or authored example is edited.
"""
import hashlib
import importlib
import importlib.metadata
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import sysconfig
import tempfile

from scientific_workflow import RunClient, open_run

ROOT = Path(__file__).resolve().parents[1]


def digest_tree(root):
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob('*') if p.is_file()}


def nested_prefix(root):
    """Create a real prefix layout, not a venv with external site-packages."""
    prefix = root / 'python-prefix'
    stdlib = prefix / 'lib' / f'python{sys.version_info.major}.{sys.version_info.minor}'
    stdlib.mkdir(parents=True)
    for child in Path(sysconfig.get_path('stdlib')).iterdir():
        if child.name not in ('site-packages', 'dist-packages', '__pycache__', 'sitecustomize.py'):
            (stdlib / child.name).symlink_to(child, target_is_directory=child.is_dir())
    packages = stdlib / 'site-packages'
    packages.mkdir()
    # Some Linux distributions discover dist-packages instead. Explicit site
    # initialization gives this disposable prefix the hosted-Python layout.
    (stdlib / 'sitecustomize.py').write_text(
        "import os,sys\nsys.path.append(os.path.join(os.path.dirname(__file__),'site-packages'))\n")
    for name, distribution in (('scientific_workflow', 'scientific-workflow'),
                               ('numpy', 'numpy'), ('threadpoolctl', 'threadpoolctl')):
        source = Path(importlib.import_module(name).__file__).resolve()
        if source.name == '__init__.py':
            shutil.copytree(source.parent, packages / name,
                            ignore=shutil.ignore_patterns('__pycache__'))
            libraries = source.parent.parent / f'{name}.libs'
            if libraries.is_dir():
                shutil.copytree(libraries, packages / libraries.name)
        else:
            shutil.copy2(source, packages / source.name)
        installed = importlib.metadata.distribution(distribution)
        metadata = next(p for p in installed.files if str(p).endswith('.dist-info/METADATA'))
        directory = Path(installed.locate_file(metadata)).parent
        shutil.copytree(directory, packages / directory.name)
    (prefix / 'bin').mkdir()
    executable = prefix / 'bin/python3'
    shutil.copy2(Path(sys.executable).resolve(), executable)
    probe = subprocess.check_output([str(executable), '-c',
        "import json,sys,sysconfig,scientific_workflow,numpy,threadpoolctl; "
        "print(json.dumps({'stdlib':sysconfig.get_path('stdlib'),'paths':sys.path}))"], text=True)
    info = json.loads(probe)
    assert Path(info['stdlib']) == stdlib, info
    assert str(packages) in info['paths'], info
    return executable


def main():
    with tempfile.TemporaryDirectory(prefix='workflow-pipeline-regression-') as temporary:
        root = Path(temporary)
        python = nested_prefix(root)
        environment = dict(os.environ, PATH=str(python.parent) + os.pathsep + os.environ['PATH'])
        environment.pop('PYTHONPATH', None)
        environment.pop('PYTHONHOME', None)
        authored = root / 'input'
        shutil.copytree(ROOT / 'examples/dependency_pipeline', authored)
        runtime_path = authored / 'wf_configs/runtime.json'
        runtime = json.loads(runtime_path.read_text())
        runtime['storage'] = {'backend': 'filesystem', 'root': str(root / 'store')}
        runtime['workspace']['root'] = str(root / 'work')
        runtime_path.write_text(json.dumps(runtime))
        before = digest_tree(authored)
        cli = ROOT / 'target/debug/workflow'
        runner = ROOT / 'target/debug/workflow-dependency-pipeline'
        handles = []

        def command(*args):
            result = subprocess.run([str(cli), *map(str, args)], env=environment,
                                    capture_output=True, text=True, timeout=240)
            if args[0] == 'start' and result.stdout.strip():
                handles.append(json.loads(result.stdout.splitlines()[0]))
            assert result.returncode == 0, result.stderr
            return result.stdout

        try:
            command('check', authored, '--runner', runner)
            command('start', authored, '--runner', runner, '--wait')
            handle = handles[-1]
            status = json.loads((root / 'store' / handle['run_id'] / 'records/status.json').read_text())
            assert status['outcome'] == 'completed', status
            assert digest_tree(authored) == before
            archive = open_run(runtime['storage'], handle['run_id'])
            key = next(k for k in archive.manifest['artifacts'] if k.endswith('/artifacts/summary.json'))
            summary = json.loads(b''.join(archive.artifact(key).chunks()))
            assert summary == [{'iterations': list(range(6)), 'values': list(range(7, 13))}], summary
            seal = json.loads(command('seal', runtime_path, handle['run_id'], root / 'maintenance', '--apply'))
            assert len(seal['plan']['remove']) == 9, seal
            shutil.rmtree(root / 'work')
            # Remove the selected interpreter too: processed readback is independent.
            shutil.rmtree(python.parent.parent)
            sealed = open_run(runtime['storage'], handle['run_id'])
            assert json.loads(b''.join(sealed.artifact(key).chunks())) == summary
            assert set(seal['plan']['remove']).issubset(set(sealed.manifest['removed']))
            print(json.dumps({'outcome': 'completed', 'python_layout': 'nested site-packages',
                              'observations': 6, 'sealed_raw_keys': 9, 'input_unchanged': True,
                              'processed_readback_after_workspace_and_interpreter_removal': True}))
        finally:
            for handle in handles:
                try:
                    client = RunClient(handle['socket'])
                    if client.status()['outcome'] not in ('completed', 'failed', 'cancelled'):
                        client.cancel()
                        client.wait()
                except OSError:
                    pass


if __name__ == '__main__':
    main()
