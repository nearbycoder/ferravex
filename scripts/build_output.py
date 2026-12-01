"""Shared controls for the first-party static builders."""
import os
import shutil


def cargo_jobs():
    """Let Cargo use its configured parallelism unless the site build overrides it."""
    value = os.environ.get("FERRAVEX_BUILD_JOBS")
    if value is None:
        return []
    if not value.isascii() or not value.isdecimal() or int(value) < 1:
        raise ValueError("FERRAVEX_BUILD_JOBS must be a positive integer")
    return ["--jobs", value]


def publish(staged, output, backup):
    if output.is_symlink() or (output.exists() and not output.is_dir()):
        raise ValueError(f"expected an output directory (no symlinks): {output}")
    had_output = output.exists()
    if had_output:
        if backup.exists() or backup.is_symlink():
            raise ValueError(f"output backup already exists: {backup}")
        output.rename(backup)
    try:
        staged.rename(output)
    except OSError as error:
        if had_output:
            try:
                backup.rename(output)
            except OSError as rollback:
                raise OSError(f"publication failed; previous output retained at {backup}: {rollback}") from error
        raise
    if had_output:
        shutil.rmtree(backup)
