"""Content checks and publication lock for disposable site-build caches."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import tempfile


def fingerprint(paths, exclude_dirs=()):
    """Hash names, directory structure and file bytes; skip caching special files."""
    digest = hashlib.sha256()

    def visit(path, name, entry):
        digest.update(os.fsencode(name) + b'\0')
        if entry.is_symlink():
            return False
        if entry.is_dir():
            digest.update(b'd')
            with os.scandir(path) as children:
                for entry in sorted(children, key=lambda item: item.name):
                    if entry.name in exclude_dirs and entry.is_dir(follow_symlinks=False):
                        continue
                    if not visit(entry.path, name + '/' + entry.name, entry):
                        return False
        elif entry.is_file():
            with open(path, 'rb') as stream:
                digest.update(b'f' + hashlib.sha256(stream.read()).digest())
        else:
            return False
        return True

    for name, path in sorted(paths):
        if not path.exists() and not path.is_symlink():
            digest.update(os.fsencode(name) + b'\0-')
        elif not visit(path, name, path):
            return None
    return digest.hexdigest()


def load_record(path):
    try:
        record = json.loads(path.read_bytes())
    except (FileNotFoundError, ValueError):
        return {}
    return record if isinstance(record, dict) else {}


def save_record(path, record):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        temporary = Path(stream.name)
        stream.write(json.dumps(record).encode('utf-8'))
    try:
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


@contextmanager
def build_lock(path):
    """Keep concurrent invocations from replacing the same staged tree."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('a+b') as lock:
        if os.name == 'nt':
            import msvcrt
            if not lock.tell():
                lock.write(b'\0')
                lock.flush()
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        yield
