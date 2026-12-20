"""Install the release's optional V90 pair in one Linux directory exchange."""

from contextlib import contextmanager
import ctypes
import fcntl
import hashlib
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile


def verify(path, pin):
    size, digest = pin.split(":")
    meta = path.lstat()
    if not stat.S_ISREG(meta.st_mode) or meta.st_size != int(size):
        raise ValueError(f"неверный файл {path}")
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
    if sha.hexdigest() != digest:
        raise ValueError(f"не совпала контрольная сумма {path}")


def exchange(left, right):
    # Two independent renames can expose a mixed model to the next reader.
    rename = getattr(ctypes.CDLL(None, use_errno=True), "renameat2", None)
    if rename is None:
        raise RuntimeError("система не поддерживает атомарную замену каталога")
    at_fdcwd, rename_exchange = -100, 2
    if rename(at_fdcwd, os.fsencode(left), at_fdcwd, os.fsencode(right), rename_exchange):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error))


def inventory(directory):
    files = {}
    for path in directory.iterdir():
        info = path.lstat()
        if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid():
            raise ValueError(f"не меняю посторонний объект {path}")
        files[path.name] = (info.st_ino, info.st_size, info.st_mtime_ns)
    return files


@contextmanager
def repair(model, primary_pin, recovery_pin, *, check=False):
    """Keep the former directory until the component installer has confirmed."""
    if "LAY_L2_MODEL_DIR" in os.environ or "LAY_L2_PRODUCTIVE_V1_PACKAGE" in os.environ:
        raise ValueError("восстановление только в стандартном каталоге Lay")
    if Path(model).name != model or not model.endswith(".p2m"):
        raise ValueError("неверное имя модели")
    pins = {model: primary_pin, model[:-4] + ".p2r": recovery_pin}
    source = Path(__file__).resolve().parents[2] / "data/l2"
    live = Path.home()
    for part in (".local", "share", "lay", "nanda_wave", "l2"):
        live /= part
        info = live.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid():
            raise ValueError(f"не меняю чужой каталог или ссылку {live}")
    live_mode = stat.S_IMODE(info.st_mode)
    parent = os.open(live.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(parent, fcntl.LOCK_EX | fcntl.LOCK_NB)
        old = inventory(live)
        if pins.keys().isdisjoint(old):
            raise RuntimeError("установленный комплект исчез во время проверки")
        for name, pin in pins.items():
            verify(source / name, pin)
        if check:
            yield
            return
        stage = Path(tempfile.mkdtemp(prefix=".v90-", dir=live.parent))
        cleanup = True
        try:
            for name, pin in pins.items():
                with (source / name).open("rb") as src, (stage / name).open("xb") as dst:
                    shutil.copyfileobj(src, dst)
                    dst.flush()
                    os.fsync(dst.fileno())
                verify(stage / name, pin)
            # V13 and its index retain the same inodes and contents.
            for name in old.keys() - pins.keys():
                os.link(live / name, stage / name, follow_symlinks=False)
            stage.chmod(live_mode)
            stage_fd = os.open(stage, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
            try:
                os.fsync(stage_fd)
            finally:
                os.close(stage_fd)
            if inventory(live) != old:
                raise RuntimeError("содержимое каталога изменилось во время подготовки")
            exchange(stage, live)
            try:
                if inventory(stage) != old:
                    raise RuntimeError("изменился исходный комплект")
                for name, pin in pins.items():
                    verify(live / name, pin)
                resolver = Path(__file__).resolve().parents[1] / "resolve-l2-package.sh"
                subprocess.run([resolver, "--verify-restored-v90"], check=True,
                               stdout=subprocess.DEVNULL)
                os.fsync(parent)
                yield
            except BaseException:
                cleanup = False
                exchange(stage, live)
                os.fsync(parent)
                cleanup = True
                raise
        finally:
            if cleanup:
                try:
                    for name in old.keys() | pins.keys():
                        (stage / name).unlink(missing_ok=True)
                    stage.rmdir()
                except OSError as error:
                    print(f"Lay: оставлен каталог {stage} ({error})", file=sys.stderr)
    finally:
        os.close(parent)


if __name__ == "__main__":
    try:
        if sys.argv[1:2] == ["--check"]:
            with repair(*sys.argv[2:], check=True):
                pass
        else:
            with repair(*sys.argv[1:4]):
                if sys.argv[4:]:
                    subprocess.run(sys.argv[4:], check=True)
    except subprocess.CalledProcessError as error:
        print("Lay: восстановлен предыдущий комплект V90.", file=sys.stderr)
        sys.exit(error.returncode)
    except (OSError, ValueError, RuntimeError) as error:
        sys.exit(f"Lay: не удалось восстановить V90 из выпуска. {error}")
