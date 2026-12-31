#!/usr/bin/env python3
"""Run the actual updater against isolated release metadata and Git tags."""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tarfile
import tempfile
import textwrap
import unittest

ROOT = Path(__file__).resolve().parents[1]


class UpdateMenuTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='lay update $(literal) ')
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.home = self.base / 'home'
        self.bin = self.home / '.local/bin'
        self.bin.mkdir(parents=True)
        self.repo = self.base / 'source with spaces'
        self.repo.mkdir()
        self.api = self.base / 'release.json'
        self.api.write_text(json.dumps(dict(tag_name='v0.0.2', draft=False, prerelease=False)))
        self.env = dict(os.environ, HOME=str(self.home),
                        XDG_STATE_HOME=str(self.home / '.state'),
                        XDG_DATA_HOME=str(self.home / '.data'),
                        XDG_CURRENT_DESKTOP='', XDG_SESSION_DESKTOP='', DESKTOP_SESSION='',
                        PATH=str(self.bin) + os.pathsep + os.environ['PATH'],
                        GIT_CONFIG_GLOBAL='/dev/null', GIT_CONFIG_NOSYSTEM='1', GIT_DEFAULT_HASH='sha1',
                        LAY_UPDATE_RELEASE_API=self.api.as_uri())
        self.env.pop('INVOCATION_ID', None)
        self.env.pop('XRDP_SESSION', None)
        self.env.pop('XDG_SESSION_ID', None)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.name', 'lay-test')
        self.git('config', 'user.email', 'lay@example.invalid')
        shutil.copy2(ROOT / 'update.sh', self.repo / 'update.sh')
        (self.repo / 'Cargo.toml').write_text('[package]\nname = "lay"\nversion = "0.0.1"\n')
        self.git('add', '.')
        self.git('commit', '-qm', 'old developer branch')
        self.origin = self.base / 'origin.git'
        self.git('clone', '-q', '--bare', str(self.repo), str(self.origin))
        self.git('remote', 'add', 'origin', str(self.origin))
        self.git('fetch', '-q', 'origin')
        self.git('branch', '--set-upstream-to=origin/main')
        self.env['LAY_UPDATE_REPOSITORY_URL'] = str(self.origin)
        seed = self.base / 'release-seed'
        self.git('clone', '-q', str(self.origin), str(seed))
        (seed / 'scripts').mkdir()
        (seed / 'scripts/lay-runtime-control.sh').write_text('#!/bin/bash\nexit 0\n')
        (seed / 'scripts/lay-runtime-control.sh').chmod(0o755)
        shutil.copy2(ROOT / 'scripts/lay_session.py', seed / 'scripts')
        (seed / 'scripts/compat').mkdir()
        for helper in (ROOT / 'scripts/compat').glob('lay_xrdp_*.py'):
            shutil.copy2(helper, seed / 'scripts/compat')
        (seed / 'scripts/check-gnome-extension-runtime.sh').write_text(
            'if [[ "$1" == --check-locked ]]; then\n'
            '  test -f "$HOME/positive-lock" || exit 1\n'
            '  echo locked; test ! -f "$HOME/failed-probe"; exit $?\n'
            'fi\n'
            'test -f "$HOME/unlocked" || exit 75\n'
            'echo refreshed >> "$HOME/extension-log"\n')
        (seed / 'Cargo.toml').write_text('[package]\nname = "lay"\nversion = "0.0.2"\n')
        # This fake release has no binaries or desktop. Exercise the real
        # updater/receipt phases with an independently failing process witness.
        (seed / 'scripts/lay_update_runtime.py').write_text(textwrap.dedent("""\
            from pathlib import Path
            import subprocess, sys
            home = Path.home()
            stale = home / "stale"
            action = sys.argv[1]
            if (home / "bad-files").exists():
                sys.exit(75)
            if action == "repair" and stale.exists():
                result = subprocess.call(["systemctl", "--user", "try-restart", "lay-daemon"])
                if result:
                    sys.exit(result)
                if not (home / "stuck").exists():
                    stale.unlink()
            if action == "check" and stale.exists():
                sys.exit(75)
        """))
        (seed / 'install.sh').write_text(
            'test "$1" = --update || exit 66\n'
            'printf "%s" "$1" > "$HOME/installed"\n'
            'mkdir -p "$HOME/.local/lib/lay/verify"\n'
            'cp scripts/lay_update_runtime.py "$HOME/.local/lib/lay/verify/"\n'
            'rm -f "$HOME/bad-files"; touch "$HOME/stale"\n'
            'printf \'#!/bin/bash\\necho "lay 0.0.2"\\n\' > "$HOME/.local/bin/lay"\n'
            'chmod +x "$HOME/.local/bin/lay"\n')
        self.git('add', '.', cwd=seed)
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'commit', '-qm', 'stable release', cwd=seed)
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'tag', '-a', 'v0.0.2', '-m', 'stable', cwd=seed)
        self.git('push', '-q', 'origin', 'refs/tags/v0.0.2', cwd=seed)
        self.script('lay', 'echo "lay 0.0.1"')
        self.script('systemctl', 'printf "%s\\n" "$*" >> "$HOME/runtime-calls"\n'
                    'case "$*" in\n'
                    '*ActiveState*) cat "$HOME/timer-active" 2>/dev/null || echo inactive ;;\n'
                    '*show*) cat "$HOME/timer-state" 2>/dev/null || echo disabled ;;\n'
                    '*enable*) echo enabled > "$HOME/timer-state"; echo active > "$HOME/timer-active" ;;\n'
                    '*disable*) echo disabled > "$HOME/timer-state"; echo inactive > "$HOME/timer-active" ;;\n'
                    '*is-active*) exit 3 ;;\n'
                    'esac')
        (self.bin / 'lay-update').symlink_to(self.repo / 'update.sh')
        self.cache = self.home / '.data/lay/update-source'

    def git(self, *args, cwd=None):
        return subprocess.check_output(['git', *args], cwd=cwd or self.repo,
                                       env=self.env, stderr=subprocess.DEVNULL, text=True).strip()

    def script(self, name, body):
        path = self.bin / name
        path.write_text('#!/bin/bash\n' + body + '\n')
        path.chmod(0o755)

    def update(self, *args, input='\n', expected=0):
        result = subprocess.run(['bash', str(self.bin / 'lay-update'), *args], env=self.env,
                                cwd=self.base, input=input, text=True, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
        return result

    def test_old_upstream_with_zero_new_commits_still_discovers_public_release(self):
        self.assertEqual(self.git('rev-parse', 'HEAD'), self.git('rev-parse', '@{u}'))
        result = self.update('--check')
        self.assertIn('0.0.1 → 0.0.2', result.stdout)
        self.assertNotIn('обновлений нет', result.stdout)
        self.assertFalse(self.cache.exists())
        self.assertFalse((self.home / 'installed').exists())
        self.assertFalse((self.home / 'runtime-calls').exists())

    def test_current_and_newer_versions_do_not_install(self):
        for version in ('0.0.2', '0.0.10'):
            with self.subTest(version=version):
                self.script('lay', f'echo "lay {version}"')
                self.update('--automatic')
                self.assertFalse((self.home / 'installed').exists())

    def test_network_error_never_reports_no_updates(self):
        self.env['LAY_UPDATE_RELEASE_API'] = (self.base / 'missing.json').as_uri()
        result = self.update('--check', expected=1)
        self.assertIn('Ошибка проверки', result.stderr)
        self.assertNotIn('обновлений нет', result.stdout)

    def rate_limited_http(self, *, code=403, final_url=None, latest_code=200):
        """Execute the actual shell/inline Python with only HTTP substituted."""
        self.env.pop('LAY_UPDATE_RELEASE_API', None)
        (self.home / 'http-fixture.json').write_text(json.dumps(dict(
            api_code=code, latest_code=latest_code,
            final_url=final_url or
            'https://github.com/radislabus-star/lay-public/releases/tag/v0.0.2')))
        (self.home / 'http-calls').write_text('')
        wrapper = self.bin / 'python3'
        wrapper.write_text(f'#!{sys.executable}\n' + textwrap.dedent(r'''
            import io, json, os, socket, sys, urllib.error, urllib.request
            from pathlib import Path
            from unittest.mock import patch
            home = Path(os.environ['HOME'])
            fixture = json.loads((home / 'http-fixture.json').read_text())
            latest = 'https://github.com/radislabus-star/lay-public/releases/latest'
            class Response(io.BytesIO):
                def geturl(self):
                    return fixture['final_url']
            def open_http(request, timeout):
                url = request.full_url
                with (home / 'http-calls').open('a') as log:
                    log.write(json.dumps([url, request.get_method()]) + '\n')
                code = fixture['latest_code'] if url == latest else fixture['api_code']
                if isinstance(code, list):
                    code = code.pop(0)
                if code == 'interrupted-body':
                    from http.client import IncompleteRead
                    class Truncated(Response):
                        def read(self, *args):
                            raise IncompleteRead(b'{"tag_n', 32)
                    return Truncated()
                if code == 'refused':
                    raise urllib.error.URLError(ConnectionRefusedError('Connection refused'))
                if code in ('temporary', 'unknown'):
                    errno = socket.EAI_AGAIN if code == 'temporary' else socket.EAI_NONAME
                    raise urllib.error.URLError(socket.gaierror(errno, 'lookup failed'))
                if code != 200:
                    raise urllib.error.HTTPError(url, code, 'fixture', {}, None)
                return Response(b'{"tag_name":"v0.0.2","draft":false,"prerelease":false}')
            source = sys.stdin.read()
            assert sys.argv[1] == '-'
            sys.argv = sys.argv[1:]
            with patch('urllib.request.urlopen', side_effect=open_http):
                exec(compile(source, '<actual updater>', 'exec'), {'__name__': '__main__'})
        '''))
        wrapper.chmod(0o755)

    def http_calls(self):
        return [json.loads(line) for line in (self.home / 'http-calls').read_text().splitlines()]

    def test_release_regression_dropped_response_after_headers(self):
        self.rate_limited_http(code=['interrupted-body', 200])
        result = self.update('--check')
        self.assertIn('0.0.1 → 0.0.2', result.stdout)
        first, second = self.http_calls()
        self.assertEqual(first, second)
        self.assertFalse(self.cache.exists())

    def test_release_lookup_retries_transient_dns_on_the_same_url(self):
        for code, latest, methods in ((['temporary', 200], 200, ['GET', 'GET']),
                                       (403, ['temporary', 200], ['GET', 'HEAD', 'HEAD'])):
            with self.subTest(methods=methods):
                self.rate_limited_http(code=code, latest_code=latest)
                result = self.update('--check')
                self.assertIn('0.0.1 → 0.0.2', result.stdout)
                calls = self.http_calls()
                self.assertEqual([call[1] for call in calls], methods)
                self.assertEqual(calls[-2], calls[-1])
                self.assertFalse(self.cache.exists())

    def test_release_lookup_fails_closed_after_dns_error(self):
        for code, count in (('temporary', 4), ('unknown', 1)):
            with self.subTest(code=code):
                self.rate_limited_http(code=code, latest_code=503)
                result = self.update('--automatic', expected=1)
                self.assertEqual(len(self.http_calls()), count)
                self.assertNotIn('обновлений нет', result.stdout)
                self.assertIn('Ошибка проверки', result.stderr)
                self.assertFalse(self.cache.exists())
                self.assertFalse((self.home / 'runtime-calls').exists())

    def test_transient_connection_refusal_at_discovery_stays_on_same_origin(self):
        self.rate_limited_http(code=['refused', 200])
        result = self.update('--check')
        self.assertIn('0.0.1 → 0.0.2', result.stdout)
        calls = self.http_calls()
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0], calls[1])
        self.assertNotIn('DNS', result.stderr)

    def test_repeated_connection_refusal_stops_before_install(self):
        self.rate_limited_http(code='refused', latest_code='refused')
        result = self.update('--automatic', expected=1)
        self.assertEqual([call[1] for call in self.http_calls()], ['GET'] * 3 + ['HEAD'] * 3)
        self.assertIn('Connection refused', result.stderr)
        self.assertFalse(self.cache.exists())
        self.assertFalse((self.home / 'installed').exists())
        self.assertFalse((self.home / 'runtime-calls').exists())

    def test_api_rate_limit_uses_official_latest_release_without_installing(self):
        for code in (403, 429):
            with self.subTest(code=code):
                self.rate_limited_http(code=code)
                result = self.update('--check')
                self.assertIn('0.0.1 → 0.0.2', result.stdout)
                self.assertIn('источник: https://github.com/radislabus-star/lay-public/releases/latest',
                              result.stdout)
                self.assertEqual(self.http_calls(), [
                    ['https://api.github.com/repos/radislabus-star/lay-public/releases/latest', 'GET'],
                    ['https://github.com/radislabus-star/lay-public/releases/latest', 'HEAD']])
                self.assertFalse(self.cache.exists())
                self.assertFalse((self.home / 'installed').exists())
                self.assertFalse((self.home / 'runtime-calls').exists())

    def test_transient_api_failure_uses_official_latest_release(self):
        for code in (502, 503, 504):
            with self.subTest(code=code):
                self.rate_limited_http(code=code)
                result = self.update('--check')
                self.assertIn('0.0.1 → 0.0.2', result.stdout)
                self.assertEqual(self.http_calls(), [
                    ['https://api.github.com/repos/radislabus-star/lay-public/releases/latest', 'GET'],
                    ['https://github.com/radislabus-star/lay-public/releases/latest', 'HEAD']])
                self.assertFalse(self.cache.exists())
                self.assertFalse((self.home / 'installed').exists())

    def test_rate_limit_fallback_applies_the_exact_verified_tag(self):
        self.rate_limited_http()
        self.update('--automatic', input='')
        self.assertEqual('--update', (self.home / 'installed').read_text())
        self.assertEqual(self.git('rev-parse', 'v0.0.2^{}', cwd=self.origin),
                         self.git('rev-parse', 'HEAD', cwd=self.cache))

    def test_rate_limit_fallback_never_downgrades(self):
        for version in ('0.0.2', '0.0.10'):
            with self.subTest(version=version):
                self.rate_limited_http()
                self.script('lay', f'echo "lay {version}"')
                self.update('--automatic', input='')
                self.assertFalse((self.home / 'installed').exists())
                self.assertFalse((self.home / 'runtime-calls').exists())

    def test_rate_limit_fallback_rejects_untrusted_or_unresolved_redirects(self):
        for url in (
            'https://github.com/radislabus-star/lay-public/releases/latest',
            'http://github.com/radislabus-star/lay-public/releases/tag/v0.0.2',
            'https://github.com.evil.invalid/radislabus-star/lay-public/releases/tag/v0.0.2',
            'https://github.com/another-owner/lay-public/releases/tag/v0.0.2',
            'https://github.com/radislabus-star/another-repo/releases/tag/v0.0.2',
            'https://github.com/radislabus-star/lay-public/releases/tag/v0.0.2-beta',
            'https://github.com/radislabus-star/lay-public/releases/tag/v0.0.2?tag=v9.9.9',
            'https://github.com/radislabus-star/lay-public/releases/tag/v0.0.2#other',
        ):
            with self.subTest(url=url):
                self.rate_limited_http(final_url=url)
                result = self.update('--automatic', expected=1)
                self.assertNotIn('обновлений нет', result.stdout)
                self.assertFalse(self.cache.exists())
                self.assertFalse((self.home / 'installed').exists())

    def test_custom_api_error_cannot_switch_to_the_official_repository(self):
        self.rate_limited_http()
        self.env['LAY_UPDATE_RELEASE_API'] = 'https://example.invalid/custom/releases/latest'
        self.update('--check', expected=1)
        self.assertEqual(len(self.http_calls()), 1)

    def test_unrelated_api_error_does_not_hide_failure(self):
        for code in (401, 404, 500):
            with self.subTest(code=code):
                self.rate_limited_http(code=code)
                result = self.update('--check', expected=1)
                self.assertNotIn('обновлений нет', result.stdout)
                self.assertEqual(len(self.http_calls()), 1)

    def test_unavailable_fallback_never_reports_a_current_release(self):
        self.rate_limited_http(latest_code=503)
        result = self.update('--check', expected=1)
        self.assertNotIn('обновлений нет', result.stdout)
        self.assertFalse(self.cache.exists())

    def test_rate_limit_fallback_is_usable_from_both_desktop_menus(self):
        for desktop in ('GNOME', 'KDE'):
            with self.subTest(desktop=desktop):
                self.rate_limited_http()
                self.terminal(desktop)
                result = self.update('--menu', input='n\n')
                self.assertIn('0.0.1 → 0.0.2', result.stdout)
                self.assertFalse((self.home / 'installed').exists())

    def test_invalid_release_and_installed_versions_are_errors(self):
        for data in (dict(tag_name='v0.0.2', draft=True, prerelease=False),
                     dict(tag_name='v0.0.2', draft=False, prerelease=True),
                     dict(tag_name='v0.0.2;touch bad', draft=False, prerelease=False), []):
            self.api.write_text(json.dumps(data))
            self.update('--check', expected=1)
        self.api.write_text(json.dumps(dict(tag_name='v0.0.2', draft=False, prerelease=False)))
        self.script('lay', 'echo broken-version')
        self.update('--check', expected=1)

    def test_declining_preserves_dirty_developer_work(self):
        head = self.git('rev-parse', 'HEAD')
        (self.repo / 'Cargo.toml').write_text('user edits')
        result = self.update('--interactive', input='n\n')
        self.assertIn('Обновление отменено', result.stdout)
        self.assertEqual(head, self.git('rev-parse', 'HEAD'))
        self.assertEqual('', self.git('stash', 'list'))
        self.assertEqual('user edits', (self.repo / 'Cargo.toml').read_text())
        self.assertFalse(self.cache.exists())

    def test_interactive_confirmation_matches_only_whole_answers_in_any_case(self):
        installed = self.home / 'installed'
        for reply in ('', '\n', 'НЕТ\n', 'давайте\n', 'yesterday\n'):
            with self.subTest(reply=reply):
                result = self.update('--interactive', input=reply)
                self.assertIn('Обновление отменено', result.stdout)
                self.assertFalse(installed.exists())
                self.assertFalse(self.cache.exists())
        for locale, reply in (('C.UTF-8', 'ДА'), ('C', 'дА'), ('C', 'Yes')):
            with self.subTest(locale=locale, reply=reply):
                self.env['LC_ALL'] = locale
                self.script('lay', 'echo "lay 0.0.1"')
                result = self.update('--interactive', input=reply + '\n')
                self.assertNotIn('Обновление отменено', result.stdout)
                self.assertEqual('--update', installed.read_text())
                installed.unlink()

    def fail_git_fetch(self, error, failures):
        self.script('git', textwrap.dedent(f"""\
            if [[ "$3" = fetch ]]; then
                echo "$*" >>"$HOME/fetches"
                if [[ $(wc -l <"$HOME/fetches") -le {failures} ]]; then
                    echo 'fatal: {error}' >&2
                    exit 128
                fi
            fi
            exec /usr/bin/git "$@"
        """))

    def test_https_connect_timeout_retries_the_identical_release(self):
        self.fail_git_fetch("Failed to connect to github.com port 443 after 15122 ms: Could not connect to server", 1)
        result = self.update("--interactive", input="y\n")
        calls = (self.home / "fetches").read_text().splitlines()
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0], calls[1])
        self.assertTrue(calls[0].endswith("origin refs/tags/v0.0.2"))
        self.assertIn("github.com:443", result.stderr)
        self.assertEqual(self.git("rev-parse", "v0.0.2^{}", cwd=self.origin),
                         self.git("rev-parse", "HEAD", cwd=self.cache))
        self.assertEqual("--update", (self.home / "installed").read_text())

    def test_exhausted_https_retries_leave_install_and_runtime_alone(self):
        self.fail_git_fetch("Failed to connect to github.com port 443 after 15122 ms: Could not connect to server", 9)
        result = self.update("--automatic", expected=128)
        self.assertEqual(3, len((self.home / "fetches").read_text().splitlines()))
        self.assertIn("github.com:443", result.stderr)
        self.assertIn("Could not connect to server", result.stderr)
        self.assertNotIn("DNS", result.stderr)
        for file in ("installed", "runtime-calls", ".state/lay/pending-release"):
            self.assertFalse((self.home / file).exists())

    def test_https_certificate_error_does_not_retry_or_change_remote(self):
        self.fail_git_fetch("SSL certificate problem: unable to get local issuer certificate", 3)
        result = self.update("--automatic", expected=128)
        self.assertEqual(1, len((self.home / "fetches").read_text().splitlines()))
        self.assertIn("SSL certificate problem", result.stderr)
        self.assertEqual(str(self.origin), self.git("remote", "get-url", "origin", cwd=self.cache))
        self.assertFalse((self.home / "installed").exists())

    def simulate_official_archive(self, *, variant="ok", error=None):
        """Use Git's own archive format. Substitute HTTPS only at the opener."""
        commit = self.git("rev-parse", "v0.0.2^{}", cwd=self.origin)
        tree = self.git("rev-parse", "v0.0.2^{tree}", cwd=self.origin)
        subprocess.run(["git", "archive", "--format=tar.gz", "--prefix=lay-public-" + commit + "/",
                        "--output=" + str(self.home / "release.tgz"), commit],
                       cwd=self.origin, env=self.env, check=True)
        if variant in ("link", "escape"):
            with tarfile.open(self.home / "release.tgz", "w:gz") as archive:
                item = tarfile.TarInfo("lay-public-" + commit + "/" +
                                       ("../../../escape" if variant == "escape" else "linked"))
                if variant == "link":
                    item.type = tarfile.SYMTYPE
                    item.linkname = "/tmp"
                archive.addfile(item)
        self.env.pop("LAY_UPDATE_REPOSITORY_URL")
        self.env.pop("LAY_UPDATE_RELEASE_API")
        self.env.update(TEST_COMMIT=commit, TEST_TREE=tree if variant != "corrupt" else "0" * 40)
        self.fail_git_fetch(error or "Failed to connect to github.com port 443 after 15122 ms: Could not connect to server", 20)
        wrapper = self.bin / "python3"
        wrapper.write_text(f"#!{sys.executable}\n" + textwrap.dedent(r'''
            import io, json, os, sys, urllib.request
            from pathlib import Path
            from unittest.mock import patch
            home = Path(os.environ["HOME"])
            oid = os.environ["TEST_COMMIT"]
            prefix = "https://api.github.com/repos/radislabus-star/lay-public/"
            def open_http(request, timeout):
                url = request.full_url
                with (home / "http-calls").open("a") as log:
                    print(url, file=log)
                if url == prefix + "releases/latest":
                    return io.BytesIO(b'{"tag_name":"v0.0.2","draft":false,"prerelease":false}')
                if url == prefix + "commits/refs/tags/v0.0.2":
                    data = {"sha": oid, "commit": {"tree": {"sha": os.environ["TEST_TREE"]}}}
                    return io.BytesIO(json.dumps(data).encode())
                if url == "https://codeload.github.com/radislabus-star/lay-public/tar.gz/" + oid:
                    return (home / "release.tgz").open("rb")
                raise AssertionError(url)
            sys.argv = sys.argv[sys.argv.index("-"):]
            with patch("urllib.request.urlopen", side_effect=open_http), \
                    patch("urllib.request.OpenerDirector.open", side_effect=open_http):
                exec(compile(sys.stdin.read(), "<actual updater>", "exec"), {"__name__": "__main__"})
        '''))
        wrapper.chmod(0o755)
        return commit

    def test_official_archive_installs_only_the_verified_tag(self):
        commit = self.simulate_official_archive()
        result = self.update("--interactive", input="y\n")
        self.assertIn("codeload.github.com", result.stderr)
        self.assertIn(commit, result.stdout)
        self.assertEqual(1, len((self.home / "fetches").read_text().splitlines()))
        self.assertEqual(3, len((self.home / "http-calls").read_text().splitlines()))
        self.assertEqual("v0.0.2 " + commit, (self.home / ".state/lay/installed-release").read_text().strip())
        self.assertEqual("--update", (self.home / "installed").read_text())
        self.assertTrue((Path(str(self.cache) + "-archive-" + commit) / "install.sh").is_file())
        self.assertFalse((self.cache / "install.sh").exists())

    def test_official_archive_rejects_bad_tree_escape_or_link_before_install(self):
        for variant in ("corrupt", "escape", "link"):
            with self.subTest(variant=variant):
                self.env["LAY_UPDATE_REPOSITORY_URL"] = str(self.origin)
                self.env["LAY_UPDATE_RELEASE_API"] = self.api.as_uri()
                self.simulate_official_archive(variant=variant)
                result = self.update("--automatic", expected=1)
                self.assertIn("деревом Git" if variant == "corrupt" else "недопустимая запись", result.stderr)
                for name in ("installed", "runtime-calls", ".state/lay/pending-release", ".data/lay/escape"):
                    self.assertFalse((self.home / name).exists())
                self.assertFalse(list(self.cache.parent.glob(".lay-download-*")))
                self.assertFalse(list(self.cache.parent.glob("update-source-archive-*")))

    def test_official_archive_never_follows_a_moved_pending_tag(self):
        self.simulate_official_archive()
        saved = self.home / ".state/lay/pending-release"
        saved.parent.mkdir(parents=True)
        previous = "install v0.0.2 " + "1" * 40
        saved.write_text(previous + "\n")
        result = self.update("--automatic", expected=1)
        self.assertIn("изменился коммит", result.stderr)
        self.assertEqual(previous, saved.read_text().strip())
        self.assertEqual(2, len((self.home / "http-calls").read_text().splitlines()))
        self.assertFalse((self.home / "installed").exists())

    def test_bad_certificate_cannot_enter_the_official_archive_path(self):
        self.simulate_official_archive(error="SSL certificate problem: certificate has expired")
        result = self.update("--automatic", expected=128)
        self.assertIn("SSL certificate", result.stderr)
        self.assertEqual(1, len((self.home / "http-calls").read_text().splitlines()))
        self.assertFalse((self.home / "installed").exists())

    def test_resume_uses_pinned_local_archive_and_stops_on_edits(self):
        commit = self.simulate_official_archive()
        self.update("--automatic")
        saved = self.home / ".state/lay/pending-release"
        saved.write_text("install v0.0.2 " + commit + "\n")
        (self.home / "installed").unlink()
        (self.home / "http-calls").unlink()
        self.update("--resume", input="y\n")
        self.assertTrue((self.home / "installed").exists())
        self.assertFalse((self.home / "http-calls").exists())
        saved.write_text("install v0.0.2 " + commit + "\n")
        (self.home / "installed").unlink()
        (Path(str(self.cache) + "-archive-" + commit) / "install.sh").write_text("exit 66\n")
        result = self.update("--resume", input="y\n", expected=1)
        self.assertIn("деревом Git", result.stderr)
        self.assertFalse((self.home / "installed").exists())

    def test_initial_fetch_rejects_an_effective_origin_changed_by_git_config(self):
        alias = self.base / "different-path"
        alias.symlink_to(self.origin, target_is_directory=True)
        self.env.update(GIT_CONFIG_COUNT="1", GIT_CONFIG_KEY_0=f"url.{alias}.insteadOf",
                        GIT_CONFIG_VALUE_0=str(self.origin))
        self.fail_git_fetch("must refuse before fetch", 0)
        self.update("--automatic", expected=1)
        self.assertFalse((self.home / "fetches").exists())
        self.assertFalse((self.home / "installed").exists())

    def test_resume_rejects_hidden_local_changes_in_a_managed_checkout(self):
        self.update("--automatic")
        (self.home / "installed").unlink()
        commit = self.git("rev-parse", "HEAD", cwd=self.cache)
        pending = self.home / ".state/lay/pending-release"
        pending.write_text("install v0.0.2 " + commit + "\n")
        for flag in ("assume-unchanged", "skip-worktree"):
            with self.subTest(flag=flag):
                self.git("update-index", "--" + flag, "install.sh", cwd=self.cache)
                script = self.cache / "install.sh"
                contents = script.read_bytes()
                script.write_text("touch \"$HOME/unsafe\"\nexit 12\n")
                try:
                    self.update("--resume", input="y\n", expected=1)
                    self.assertFalse((self.home / "unsafe").exists())
                    self.assertFalse((self.home / "installed").exists())
                    self.assertTrue(pending.exists())
                finally:
                    script.write_bytes(contents)
                    self.git("update-index", "--no-" + flag, "install.sh", cwd=self.cache)

    def test_resume_rejects_failed_head_lookup_with_plausible_output(self):
        self.update("--automatic")
        (self.home / "installed").unlink()
        commit = self.git("rev-parse", "HEAD", cwd=self.cache)
        pending = self.home / ".state/lay/pending-release"
        pending.write_text("install v0.0.2 " + commit + "\n")
        self.script("git", 'if [[ "$3" = rev-parse && "${!#}" = HEAD ]]; then echo ' + commit +
                    '; exit 9; fi\nexec /usr/bin/git "$@"')
        self.update("--resume", input="y\n", expected=1)
        self.assertFalse((self.home / "installed").exists())
        self.assertTrue(pending.exists())

    def test_resume_requires_local_pending_commit_and_fresh_confirmation(self):
        self.update("--resume", input="y\n", expected=1)
        self.assertFalse(self.cache.exists())
        self.update("--automatic")
        installed = self.home / "installed"
        installed.unlink()
        self.script("lay", "echo 'lay 0.0.1'")
        self.api.unlink()
        self.fail_git_fetch("no network allowed", 5)
        commit = self.git("rev-parse", "HEAD", cwd=self.cache)
        pending = self.home / ".state/lay/pending-release"
        pending.write_text("install v0.0.2 " + "1" * 40 + "\n")
        self.update("--resume", input="y\n", expected=1)
        pending.write_text("install v0.0.2 " + commit + "\n")
        self.update("--resume", input="n\n")
        self.assertFalse(installed.exists())
        self.update("--resume", input="y\n")
        self.assertEqual("--update", installed.read_text())
        self.assertFalse(pending.exists())
        self.assertFalse((self.home / "fetches").exists())

    def test_repeated_api_refusal_uses_official_release_page(self):
        self.rate_limited_http(code="refused")
        result = self.update("--check")
        self.assertIn("0.0.1 → 0.0.2", result.stdout)
        self.assertEqual(["GET", "GET", "GET", "HEAD"], [call[1] for call in self.http_calls()])
        self.assertFalse(self.cache.exists())

    def test_temporary_dns_failure_retries_the_same_release_only(self):
        self.fail_git_fetch("Could not resolve host: github.com", 1)
        self.update('--interactive', input='y\n')
        fetches = (self.home / 'fetches').read_text().splitlines()
        self.assertEqual(fetches, [fetches[0]] * 2)
        self.assertTrue(fetches[0].endswith('origin refs/tags/v0.0.2'))
        self.assertEqual(self.git('rev-parse', 'v0.0.2^{}', cwd=self.origin),
                         self.git('rev-parse', 'HEAD', cwd=self.cache))
        self.assertEqual('--update', (self.home / 'installed').read_text())

    def test_persistent_dns_failure_keeps_install_unmodified(self):
        self.fail_git_fetch("Could not resolve host: github.com", 5)
        result = self.update('--automatic', expected=128)
        self.assertEqual(3, len((self.home / 'fetches').read_text().splitlines()))
        self.assertIn('DNS', result.stderr)
        self.assertFalse((self.home / 'installed').exists())
        self.assertFalse((self.home / 'runtime-calls').exists())

    def test_git_permission_error_is_not_retried(self):
        self.fail_git_fetch("access denied", 5)
        result = self.update('--automatic', expected=128)
        self.assertIn('access denied', result.stderr)
        self.assertEqual(1, len((self.home / 'fetches').read_text().splitlines()))
        self.assertFalse((self.home / 'installed').exists())

    def test_automatic_fetches_exact_tag_and_calls_restricted_installer(self):
        head = self.git('rev-parse', 'HEAD')
        self.update('--automatic', input='')
        self.assertEqual('--update', (self.home / 'installed').read_text())
        self.assertEqual(head, self.git('rev-parse', 'HEAD'))
        self.assertEqual(self.git('rev-parse', 'v0.0.2^{}', cwd=self.origin),
                         self.git('rev-parse', 'HEAD', cwd=self.cache))
        self.assertTrue((self.home / '.state/lay/installed-release').read_text().startswith('v0.0.2 '))
        self.assertEqual(['--user try-restart lay-daemon'],
                         (self.home / 'runtime-calls').read_text().splitlines())

    def test_update_waits_for_the_local_tray_only(self):
        self.tray_replacement('--automatic')

    def test_direct_xrdp_installation_replaces_only_its_own_tray_without_network(self):
        self.api.unlink()
        self.env.update(XRDP_SESSION='5000', XDG_SESSION_ID='c123', XDG_SESSION_TYPE='x11')
        (self.repo / 'scripts').mkdir()
        shutil.copy2(ROOT / 'scripts/lay_session.py', self.repo / 'scripts')
        self.tray_replacement('--install-xrdp-tray')
        self.assertFalse((self.home / 'installed').exists())
        self.assertFalse((self.home / '.state/lay/installed-release').exists())
        self.assertFalse((self.home / 'runtime-calls').exists())

    def test_direct_installation_tray_entry_refuses_other_desktops(self):
        self.env.update(XDG_CURRENT_DESKTOP='GNOME', DISPLAY=':602', XRDP_SESSION='5000',
                        XDG_SESSION_TYPE='x11', XDG_SESSION_ID='c123', WAYLAND_DISPLAY='')
        (self.repo / 'scripts').mkdir()
        shutil.copy2(ROOT / 'scripts/lay_session.py', self.repo / 'scripts')
        self.script('pgrep', 'touch "$HOME/inspected"; exit 1')
        self.script('lay-kde-tray', 'touch "$HOME/launched"; exit 1')
        self.update('--install-xrdp-tray', expected=75)
        self.env.update(XDG_CURRENT_DESKTOP='KDE', WAYLAND_DISPLAY='wayland-0')
        self.update('--install-xrdp-tray', expected=75)
        self.assertFalse((self.home / 'inspected').exists())
        self.assertFalse((self.home / 'launched').exists())

    def tray_replacement(self, mode):
        self.env.update(XDG_CURRENT_DESKTOP='KDE', DISPLAY=':602', WAYLAND_DISPLAY='',
                        DBUS_SESSION_BUS_ADDRESS='unix:path=/private-update-test')
        self.script('pkill', 'touch "$HOME/foreign-stop"')
        program = self.bin / 'lay-kde-tray'
        program.write_text(textwrap.dedent("""\
            #!/usr/bin/env python3
            from pathlib import Path
            import os, signal, sys
            home = Path.home()
            if not os.environ.get('OLD_TRAY'):
                with (home / 'replacement').open('w') as result:
                    print('ready' if (home / 'stopped').exists() else 'overlap', file=result)
                if 'LAY_UPDATE_TRAY_READY_DIR' in os.environ:
                    (Path(os.environ['LAY_UPDATE_TRAY_READY_DIR']) / 'ready').touch()
                sys.exit(0)
            def stop(*args):
                print('stopping', flush=True)
                if sys.stdin.readline().strip() == 'release':
                    (home / 'stopped').touch()
                sys.exit(0)
            signal.signal(signal.SIGTERM, stop)
            print('ready', flush=True)
            signal.pause()
        """))
        program.chmod(0o755)
        decoy = self.bin / 'another-lay-kde-tray'
        shutil.copy2(program, decoy)
        result = self.home / 'replacement'
        os.mkfifo(result)
        receiver = os.open(result, os.O_RDWR | os.O_NONBLOCK)
        self.addCleanup(os.close, receiver)
        old = dict(self.env, OLD_TRAY='1')
        def line(peer):
            self.assertTrue(select.select([peer.stdout], [], [], 4)[0])
            return peer.stdout.readline().strip()
        with subprocess.Popen([program], env=old, text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as own, \
                subprocess.Popen([program], env=dict(old, DISPLAY=':603'), text=True,
                                 stdin=subprocess.PIPE, stdout=subprocess.PIPE) as other, \
                subprocess.Popen([decoy], env=old, text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as similar:
            try:
                children = (own, other, similar)
                for child in children:
                    self.assertEqual(line(child), 'ready')
                self.script('pgrep', '\n'.join(f'echo {child.pid}' for child in children))
                with ThreadPoolExecutor(max_workers=1) as executor:
                    updating = executor.submit(self.update, mode, input='')
                    self.assertEqual(line(own), 'stopping')
                    self.assertFalse(updating.done())
                    own.stdin.write('release\n')
                    own.stdin.flush()
                    updating.result(timeout=10)
                self.assertEqual(own.wait(timeout=2), 0)
                self.assertFalse((self.home / 'foreign-stop').exists())
                self.assertIsNone(other.poll())
                self.assertIsNone(similar.poll())
                self.assertTrue(select.select([receiver], [], [], 4)[0])
                self.assertEqual(os.read(receiver, 120), b'ready\n')
            finally:
                for child in (own, other, similar):
                    if child.poll() is None:
                        child.kill()

    def test_failed_runtime_refresh_does_not_replace_installed_release_receipt(self):
        receipt = self.home / '.state/lay/installed-release'
        receipt.parent.mkdir(parents=True)
        previous = 'v0.0.1 previous-verified-commit\n'
        receipt.write_text(previous)
        self.script('systemctl', 'test "$*" != "--user try-restart lay-daemon" || exit 7')
        result = self.update('--automatic', expected=7)
        self.assertEqual('--update', (self.home / 'installed').read_text())
        self.assertEqual(previous, receipt.read_text())
        self.assertNotIn('✓ установлен стабильный Lay', result.stdout)

    def test_incomplete_refresh_is_visible_and_resumes_without_a_second_install(self):
        self.script('systemctl', 'exit 7')
        self.update('--automatic', expected=7)
        (self.home / 'installed').unlink()
        self.script('systemctl', 'echo "$*" >> "$HOME/runtime-calls"')
        result = self.update('--check', expected=1)
        self.assertIn('не завершено', result.stderr)
        self.assertNotIn('обновлений нет', result.stdout)
        self.assertFalse((self.home / 'runtime-calls').exists())
        self.update('--interactive', input='n\n')
        self.assertFalse((self.home / 'runtime-calls').exists())
        self.update('--automatic')
        self.assertEqual((self.home / 'runtime-calls').read_text().splitlines(),
                         ['--user try-restart lay-daemon'])
        self.assertFalse((self.home / 'installed').exists())
        self.assertIn('обновлений нет', self.update('--check').stdout)
        self.assertEqual((self.home / '.state/lay/installed-release').read_text().split(),
                         ['v0.0.2', self.git('rev-parse', 'HEAD', cwd=self.cache)])

    def test_offline_resume_refresh_keeps_the_session_and_does_not_reinstall(self):
        self.env.update(DISPLAY=':602', WAYLAND_DISPLAY='')
        self.script('systemctl', 'exit 7')
        self.update('--automatic', expected=7)
        (self.home / 'installed').unlink()
        self.script('systemctl', 'echo "$*" >> "$HOME/recovered"')
        self.api.unlink()
        self.env['DISPLAY'] = ':603'
        self.update('--resume', input='y\n', expected=75)
        self.assertFalse((self.home / 'recovered').exists())
        self.env['DISPLAY'] = ':602'
        self.update('--resume', input='y\n')
        self.assertEqual((self.home / 'recovered').read_text(), '--user try-restart lay-daemon\n')
        self.assertFalse((self.home / 'installed').exists())
        self.assertFalse((self.home / '.state/lay/pending-release').exists())

    def test_offline_resume_desktop_does_not_repeat_the_runtime_restart(self):
        self.env.update(XDG_CURRENT_DESKTOP='GNOME', DISPLAY=':602', WAYLAND_DISPLAY='')
        self.update('--automatic', expected=75)
        (self.home / 'unlocked').touch()
        self.api.unlink()
        self.update('--resume', input='y\n')
        self.assertEqual((self.home / 'extension-log').read_text(), 'refreshed\n')
        self.assertEqual((self.home / 'runtime-calls').read_text().count('try-restart'), 1)

    def test_offline_resume_after_cli_change_refuses_to_replace_newer_or_older_files(self):
        self.script('systemctl', 'exit 7')
        self.update('--automatic', expected=7)
        pending = self.home / '.state/lay/pending-release'
        original = pending.read_bytes()
        (self.home / 'installed').unlink()
        self.api.unlink()
        for version in ('0.0.1', '0.0.3'):
            self.script('lay', f'echo lay {version}')
            result = self.update('--resume', input='y\n', expected=1)
            self.assertIn('Версия Lay изменилась', result.stderr)
            self.assertEqual(original, pending.read_bytes())
            self.assertFalse((self.home / 'installed').exists())

    def test_matching_cli_stale_runtime_is_not_current_and_recovers_without_build(self):
        self.update('--automatic')
        (self.home / 'installed').unlink()
        stale = self.home / 'stale'
        stale.touch()
        result = self.update('--check', expected=1)
        self.assertNotIn('обновлений нет', result.stdout)
        self.update('--interactive', input='n\n')
        self.assertTrue(stale.exists())
        self.update('--automatic')
        self.assertFalse(stale.exists())
        self.assertFalse((self.home / 'installed').exists())

    def test_zero_exit_with_old_process_cannot_finish_update_or_desktop_retry(self):
        (self.home / 'stuck').touch()
        self.update('--automatic', expected=75)
        pending = self.home / '.state/lay/pending-release'
        self.assertTrue(pending.exists())
        self.assertFalse((pending.parent / 'installed-release').exists())
        (self.home / 'installed').unlink()
        (self.home / 'stuck').unlink()
        self.update('--automatic')
        self.assertFalse(pending.exists())
        self.assertFalse((self.home / 'installed').exists())

    def test_same_version_damaged_files_force_install_even_after_desktop_failure(self):
        self.env.update(XDG_CURRENT_DESKTOP='GNOME', DISPLAY=':602')
        self.update('--automatic', expected=75)
        (self.home / 'installed').unlink()
        (self.home / 'bad-files').touch()
        (self.home / 'unlocked').touch()
        self.update('--automatic')
        self.assertTrue((self.home / 'installed').exists())
        (self.home / 'bad-files').touch()
        self.update('--check', expected=1)
        self.update('--automatic')
        self.assertFalse((self.home / 'bad-files').exists())

    def test_first_interrupted_binary_install_identifies_from_next_manifest(self):
        lib = self.home / '.local/lib/lay'
        binaries = lib / 'bin'
        verifier = lib / 'verify'
        binaries.mkdir(parents=True)
        verifier.mkdir()
        for helper in ('lay_update_runtime.py', 'lay_session.py'):
            shutil.copy2(ROOT / 'scripts' / helper, verifier / helper)
        manifest = []
        for name in ('lay', 'lay-daemon', 'lay-ibus-engine'):
            binary = binaries / name
            binary.write_text(f'#!/bin/sh\necho "{name} 0.0.2"\n')
            binary.chmod(0o755)
            manifest.append(f'{hashlib.sha256(binary.read_bytes()).hexdigest()}  {name}\n')
        provisional = binaries / '.next-release-sha256'
        provisional.write_text(''.join(manifest))
        (self.bin / 'lay').unlink()

        result = self.update('--check', expected=1)
        self.assertIn('установлено: 0.0.2', result.stdout)
        self.assertIn('незавершённая замена файлов Lay', result.stderr)
        self.assertIn('требуют восстановления', result.stderr)
        self.assertEqual(provisional.read_text(), ''.join(manifest))
        self.assertFalse((binaries / '.release-sha256').exists())
        self.assertFalse(self.cache.exists())
        self.assertFalse((self.home / 'installed').exists())
        self.assertFalse((self.home / 'runtime-calls').exists())

    def test_partial_binary_install_retries_the_installer(self):
        seed = self.base / 'release-seed'
        for name in ('install.sh', 'Cargo.toml'):
            path = seed / name
            path.write_text(path.read_text().replace('0.0.2', '0.0.3'))
        with (seed / 'install.sh').open('a') as stream:
            stream.write('if test ! -f "$HOME/retry"; then touch "$HOME/retry"; exit 33; fi\n')
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'commit', '-qam', 'fail once after replacing CLI', cwd=seed)
        self.git('tag', 'v0.0.3', cwd=seed)
        self.git('push', '-q', 'origin', 'refs/tags/v0.0.3', cwd=seed)
        self.api.write_text(json.dumps(dict(tag_name='v0.0.3', draft=False, prerelease=False)))
        self.update('--automatic', expected=33)
        (self.home / 'installed').unlink()
        self.update('--automatic')
        self.assertTrue((self.home / 'installed').exists())

    def test_legacy_receipt_mismatch_is_not_silently_current(self):
        self.update('--automatic')
        (self.bin / 'lay-runtime-control').symlink_to(self.cache / 'scripts/lay-runtime-control.sh')
        receipt = self.home / '.state/lay/installed-release'
        receipt.write_text('v0.0.1 ' + 'a' * 40 + '\n')
        self.assertIn('не завершено', self.update('--check', expected=1).stderr)
        self.update('--automatic')
        self.assertTrue(receipt.read_text().startswith('v0.0.2 '))

    def test_first_cache_init_failure_can_be_retried(self):
        self.script('git', 'if [[ "$*" == *" remote add origin "* ]]; then exit 35; fi\n'
                           'exec /usr/bin/git "$@"')
        self.update('--automatic', expected=35)
        (self.bin / 'git').unlink()
        self.update('--automatic')
        self.assertTrue((self.home / 'installed').exists())

    def test_automatic_kde_tray_leaves_the_oneshot_unit(self):
        self.env.update(XDG_CURRENT_DESKTOP='KDE', INVOCATION_ID='a' * 32)
        self.script('pgrep', 'exit 1')
        self.script('lay-kde-tray', 'exit 0')
        self.script('systemd-run', 'printf "%s\\n" "$@" > "$HOME/launch"; exit 61')
        self.update('--automatic', expected=61)
        args = (self.home / 'launch').read_text().splitlines()
        self.assertIn('--user', args)
        self.assertIn('--service-type=exec', args)
        self.assertEqual(args[-1], str(self.bin / 'lay-kde-tray'))
        self.assertFalse((self.home / '.state/lay/installed-release').exists())

    def test_owner_timer_retains_verified_locked_desktop_until_unlock(self):
        self.env.update(XDG_CURRENT_DESKTOP="GNOME", WAYLAND_DISPLAY="wayland-0", DISPLAY=":0")
        (self.home / "positive-lock").touch()
        self.update("--automatic", expected=75)  # The first activation still failed.
        pending = self.home / ".state/lay/pending-release"
        receipt = pending.with_name("installed-release")
        receipt.write_text("v0.0.1 " + self.git("rev-parse", "HEAD") + "\n")
        saved = [(p.read_bytes(), p.stat().st_ino) for p in (pending, receipt)]
        (self.home / "installed").unlink()
        (self.home / "runtime-calls").unlink()
        verifier = self.home / ".local/lib/lay/verify/lay_update_runtime.py"
        with verifier.open("a") as out:
            out.write('with (home / "inspect").open("a") as log: print(action, file=log)\n')
        for _ in range(2):
            result = self.update("--automatic")
            self.assertIn("GNOME заблокирован", result.stdout)
            self.assertNotIn("не завершено", result.stderr)
            self.assertNotIn("Повторный запуск", result.stderr)
            self.assertNotIn("установлен стабильный", result.stdout)
            self.assertNotIn("обновлений нет", result.stdout)
            self.assertEqual(saved, [(p.read_bytes(), p.stat().st_ino) for p in (pending, receipt)])
            self.assertFalse((self.home / "installed").exists())
            self.assertFalse((self.home / "runtime-calls").exists())
            self.assertFalse((self.home / "extension-log").exists())
        self.assertEqual((self.home / "inspect").read_text().splitlines(), ["files", "check"] * 2)
        (self.home / "positive-lock").unlink()
        (self.home / "unlocked").touch()
        self.update("--automatic")
        self.assertFalse(pending.exists())
        self.assertEqual(receipt.read_text().split(), saved[0][0].decode().split()[1:3])
        self.assertEqual((self.home / "extension-log").read_text(), "refreshed\n")

    def test_timer_does_not_quietly_wait_with_ambiguous_activation_records(self):
        self.env.update(XDG_CURRENT_DESKTOP="GNOME", WAYLAND_DISPLAY="wayland-0", DISPLAY=":0")
        self.update("--automatic", expected=75)
        (self.home / "positive-lock").touch()
        pending = self.home / ".state/lay/pending-release"
        receipt = pending.with_name("installed-release")
        deferred = pending.with_name("xrdp-deferred-desktop")
        saved = pending.read_text()
        for bad in ("", "damaged"):
            receipt.write_text(bad)
            self.update("--automatic", expected=75)
            self.assertEqual(receipt.read_text(), bad)
            self.assertEqual(pending.read_text(), saved)
        receipt.unlink()
        stage, tag, commit, owner = saved.split()
        claimant = "a" * 64
        self.assertNotEqual(owner, claimant)
        held = f"{stage} {tag} {commit} {owner} | refresh {tag} {commit} {claimant}\n"
        deferred.write_text(held)
        self.update("--automatic", expected=75)
        self.assertEqual(deferred.read_text(), held)
        self.assertEqual(pending.read_text(), saved)
        self.assertFalse(receipt.exists())

    def test_timer_lock_does_not_hide_unconfirmed_probe_or_stale_process(self):
        self.env.update(XDG_CURRENT_DESKTOP="GNOME", WAYLAND_DISPLAY="wayland-0", DISPLAY=":0")
        self.update("--automatic", expected=75)
        (self.home / "positive-lock").touch()
        pending = self.home / ".state/lay/pending-release"
        before = pending.read_bytes()
        (self.home / "failed-probe").touch()
        self.update("--automatic", expected=75)
        (self.home / "failed-probe").unlink()
        (self.home / "stale").touch()
        (self.home / "stuck").touch()
        self.update("--automatic", expected=75)
        self.assertEqual(pending.read_bytes(), before)
        self.assertFalse(pending.with_name("installed-release").exists())
        self.assertFalse((self.home / "extension-log").exists())
        self.assertTrue((self.home / "stale").exists())

    def test_locked_desktop_cannot_be_acknowledged_from_another_session(self):
        self.env.update(XDG_CURRENT_DESKTOP='ubuntu:GNOME', DISPLAY=':602', WAYLAND_DISPLAY='')
        self.update('--automatic', expected=75)
        (self.home / 'unlocked').touch()
        for desktop, display in [('', ':602'), ('GNOME', ':603'), ('KDE', ':602')]:
            self.env.update(XDG_CURRENT_DESKTOP=desktop, DISPLAY=display)
            self.script('pgrep', 'exit 1')
            self.script('lay-kde-tray', 'exit 1')
            self.update('--automatic', expected=75)
            self.assertFalse((self.home / '.state/lay/installed-release').exists())
        self.env.update(XDG_CURRENT_DESKTOP='ubuntu:GNOME', DISPLAY=':602')
        self.update('--automatic')
        self.assertEqual((self.home / 'extension-log').read_text(), 'refreshed\n')
        self.assertEqual((self.home / 'runtime-calls').read_text().count('try-restart'), 1)

    def pending_desktop_in_another_login(self, *, stub_refresh=False):
        self.env.update(XDG_CURRENT_DESKTOP="GNOME", WAYLAND_DISPLAY="wayland-0", DISPLAY=":0")
        original_env = self.env.copy()
        self.update("--automatic", expected=75)
        verify = self.home / ".local/lib/lay/verify"
        helper = verify / "compat/lay_xrdp_refresh.py"
        helper.parent.mkdir()
        shutil.copy2(ROOT / "scripts/lay_session.py", verify)
        shutil.copy2(ROOT / "scripts/compat/lay_xrdp_refresh.py", helper)
        if stub_refresh:
            helper.write_text(textwrap.dedent("""\
                from pathlib import Path
                import sys
                assert sys.argv[1:] == ["--existing"]
                (Path.home() / "calls").open("a").write("refresh\\n")
                (Path.home() / "xr-stale").unlink()
            """))
        pending = self.home / ".state/lay/pending-release"
        self.assertTrue(pending.read_text().startswith("desktop v0.0.2 "))
        receipt = pending.with_name("installed-release")
        receipt.write_text("v0.0.1 " + self.git("rev-parse", "HEAD") + "\n")
        (self.home / "installed").unlink()
        (self.home / "runtime-calls").unlink()
        (self.bin / "lay-runtime-control").symlink_to(self.cache / "scripts/lay-runtime-control.sh")
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XRDP_SESSION="5012", XDG_SESSION_ID="c123",
                        DISPLAY=":652", WAYLAND_DISPLAY="", XDG_SESSION_TYPE="x11",
                        DBUS_SESSION_BUS_ADDRESS="unix:path=/tmp/test-private",
                        LAY_CONFIG_PATH=str(self.home / ".config/lay/xrdp.json"))
        self.fail_git_fetch("network not expected", 7)
        return original_env, pending, receipt

    def test_xrdp_current_while_gnome_desktop_pending_preserves_both_receipts(self):
        original_env, pending, receipt = self.pending_desktop_in_another_login()
        saved = pending.read_bytes(), receipt.read_bytes()
        for mode in ("--check", "--interactive"):
            result = self.update(mode, input="y\n")
            self.assertIn("XRDP", result.stdout)
            self.assertIn("другом сеансе", result.stdout + result.stderr)
            self.assertIn("Для этого сеанса XRDP обновлений нет", result.stdout)
            self.assertIn("Повторять установку здесь не нужно", result.stdout)
            self.assertNotIn("установлен стабильный", result.stdout)
            self.assertEqual((pending.read_bytes(), receipt.read_bytes()), saved)
            self.assertFalse((self.home / "installed").exists())
            self.assertFalse((self.home / "runtime-calls").exists())
        self.env = original_env
        (self.home / "unlocked").touch()
        self.update("--resume", input="y\n")
        self.assertFalse(pending.exists())
        self.assertEqual(receipt.read_text().split(), ["v0.0.2", self.git("rev-parse", "HEAD", cwd=self.cache)])

    def test_xrdp_stale_during_foreign_desktop_refuses_missing_pair(self):
        _, pending, receipt = self.pending_desktop_in_another_login()
        saved = pending.read_bytes(), receipt.read_bytes()
        verifier = self.home / ".local/lib/lay/verify/lay_update_runtime.py"
        with verifier.open("a") as helper:
            helper.write('if action == "xrdp-check": sys.exit(75)\n')
        self.update("--check", expected=1)
        self.update("--interactive", input="n\n")
        calls = self.home / "runtime-calls"
        self.assertFalse(calls.exists())
        self.script("systemctl", 'echo "$*" >> "$HOME/runtime-calls"; echo LoadState=not-found')
        result = self.update("--interactive", input="y\n", expected=75)
        self.assertIn("неполная пара", result.stderr)
        self.assertNotIn("Повторять установку здесь не нужно", result.stdout)
        self.assertIn("lay-xrdp-c123-daemon.service", calls.read_text())
        self.assertNotIn("try-restart lay-daemon", calls.read_text())
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), saved)
        self.assertFalse((self.home / "installed").exists())

    def test_xrdp_stale_during_foreign_desktop_rechecks_after_repair(self):
        _, pending, receipt = self.pending_desktop_in_another_login(stub_refresh=True)
        saved = pending.read_bytes(), receipt.read_bytes()
        (self.home / "xr-stale").touch()
        verifier = self.home / ".local/lib/lay/verify/lay_update_runtime.py"
        with verifier.open("a") as helper:
            helper.write('import os\n'
                         'if action == "xrdp-check":\n'
                         '    (home / "calls").open("a").write("verify\\n")\n'
                         '    if (home / "xr-stale").exists(): sys.exit(75)\n'
                         '    if os.environ.get("LAY_UPDATE_XRDP_COMPLETION") == "1":\n'
                         '        print("XRDP-completion-observation", file=sys.stderr)\n')
        result = self.update("--interactive", input="y\n")
        self.assertEqual(result.stderr.count("XRDP-completion-observation"), 1)
        self.assertEqual((self.home / "calls").read_text().splitlines(), ["verify", "refresh", "verify"])
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), saved)
        self.assertFalse((self.home / "installed").exists())
        self.assertFalse((self.home / "fetches").exists())

    def test_xrdp_foreign_revalidates_launcher_before_repair(self):
        _, pending, receipt = self.pending_desktop_in_another_login(stub_refresh=True)
        saved = pending.read_bytes(), receipt.read_bytes()
        verifier = self.home / ".local/lib/lay/verify/lay_update_runtime.py"
        with verifier.open("a") as helper:
            helper.write('if action == "xrdp-check":\n'
                         '    (home / ".local/bin/lay-runtime-control").unlink()\n'
                         '    sys.exit(75)\n')
        self.update("--interactive", input="y\n", expected=75)
        self.assertFalse((self.home / "calls").exists())
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), saved)

    def test_xrdp_foreign_desktop_requires_exact_tree_and_files(self):
        _, pending, receipt = self.pending_desktop_in_another_login()
        saved = pending.read_bytes(), receipt.read_bytes()
        (self.home / "bad-files").touch()
        self.update("--interactive", input="y\n", expected=75)
        (self.home / "bad-files").unlink()
        self.git("-c", "user.name=test", "-c", "user.email=test@example.invalid",
                 "commit", "--allow-empty", "-qm", "wrong same-version tree", cwd=self.cache)
        self.update("--interactive", input="y\n", expected=75)
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), saved)
        self.assertFalse((self.home / "runtime-calls").exists())
        self.assertFalse((self.home / "installed").exists())

    def test_tray_process_failure_does_not_record_an_update(self):
        self.env.update(XDG_CURRENT_DESKTOP='plasmawayland')
        self.script('pgrep', 'exit 1')
        self.script('lay-kde-tray', 'sleep 0.75; exit 42')
        self.update('--automatic', expected=42)
        self.assertFalse((self.home / '.state/lay/installed-release').exists())
        self.env['INVOCATION_ID'] = 'b' * 32
        self.script('systemd-run', 'exit 0')
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / '.state/lay/installed-release').exists())

    def test_tray_early_clean_exit_cannot_certify_initialization(self):
        self.env.update(XDG_CURRENT_DESKTOP='KDE')
        self.script('pgrep', 'exit 1')
        self.script('lay-kde-tray', 'exit 0')
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / '.state/lay/installed-release').exists())
        self.assertFalse(list((self.home / '.state/lay').glob('.tray-*')))

    def test_unowned_source_directory_is_not_overwritten(self):
        self.cache.mkdir(parents=True)
        (self.cache / 'important').write_text('keep')
        self.update('--automatic', expected=1)
        self.assertEqual('keep', (self.cache / 'important').read_text())

    def test_dirty_owned_source_is_not_reset(self):
        self.update('--automatic')
        self.script('lay', 'echo "lay 0.0.1"')
        (self.cache / 'Cargo.toml').write_text('local changes')
        self.update('--automatic', expected=1)
        self.assertEqual('local changes', (self.cache / 'Cargo.toml').read_text())

    def test_checking_out_new_release_preserves_ignored_local_file(self):
        self.update('--automatic')
        baseline = self.git('rev-parse', 'HEAD', cwd=self.cache)
        private_name = 'local-report.txt'
        private_file = self.cache / private_name
        (self.cache / '.git/info/exclude').write_text(f'/{private_name}\n')
        private_file.write_text('keep this local report\n')
        self.git('check-ignore', private_name, cwd=self.cache)

        seed = self.base / 'second-release'
        self.git('clone', '-q', str(self.origin), str(seed))
        self.git('checkout', '-q', '--detach', 'v0.0.2', cwd=seed)
        (seed / 'Cargo.toml').write_text('[package]\nname = "lay"\nversion = "0.0.3"\n')
        (seed / private_name).write_text('tracked release report\n')
        (seed / 'install.sh').write_text('touch "$HOME/second-install"\nexit 1\n')
        self.git('add', '.', cwd=seed)
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'commit', '-qm', 'second stable release', cwd=seed)
        self.git('tag', 'v0.0.3', cwd=seed)
        self.git('push', '-q', 'origin', 'refs/tags/v0.0.3', cwd=seed)
        self.api.write_text(json.dumps(dict(tag_name='v0.0.3', draft=False, prerelease=False)))

        self.update('--automatic', expected=1)
        self.assertEqual('keep this local report\n', private_file.read_text())
        self.assertEqual(baseline, self.git('rev-parse', 'HEAD', cwd=self.cache))
        self.assertFalse((self.home / 'second-install').exists())

    def test_missing_tag_and_wrong_manifest_are_errors(self):
        self.api.write_text(json.dumps(dict(tag_name='v0.0.3', draft=False, prerelease=False)))
        self.update('--automatic', expected=128)
        self.git('tag', 'v0.0.3', 'v0.0.2^{}', cwd=self.origin)
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'installed').exists())

    def terminal(self, desktop):
        self.env['XDG_CURRENT_DESKTOP'] = desktop
        name = 'konsole' if desktop == 'KDE' else 'gnome-terminal'
        self.script(name, 'printf "%s\\n" "$@" > "$HOME/terminal-args"\n'
                         'shift; shift; exec "$@"')

    def test_both_desktops_launch_same_owner_with_quoted_arguments(self):
        for desktop, prefix in [('GNOME', ['--wait', '--']), ('KDE', ['--separate', '-e'])]:
            with self.subTest(desktop=desktop):
                self.terminal(desktop)
                self.update('--menu', input='n\n')
                argv = (self.home / 'terminal-args').read_text().splitlines()
                self.assertEqual(argv[:2], prefix)
                self.assertEqual(argv[-1], str(self.repo / 'update.sh'))
                self.assertIn('--interactive', argv[-3])
                self.assertFalse((self.home / 'installed').exists())

    def test_missing_terminal_fails_clearly(self):
        limited = self.base / 'limited-bin'
        limited.mkdir()
        for binary in ['bash', 'readlink']:
            (limited / binary).symlink_to(shutil.which(binary))
        self.env['PATH'] = str(limited)
        self.assertIn('Не найден терминал', self.update('--menu', expected=1).stderr)

    def test_terminal_fallbacks_keep_the_existing_supported_clients(self):
        limited = self.base / 'terminal-bin'
        limited.mkdir()
        for binary in ['bash', 'readlink']:
            (limited / binary).symlink_to(shutil.which(binary))
        self.env['PATH'] = str(limited)
        for name, prefix in [('kgx', ['--']), ('wezterm', ['start', '--']),
                             ('kitty', ['-e']), ('xterm', ['-e'])]:
            with self.subTest(terminal=name):
                terminal = limited / name
                terminal.write_text('#!/bin/bash\nprintf "%s\\n" "$@"\n')
                terminal.chmod(0o755)
                argv = self.update('--menu').stdout.splitlines()
                self.assertEqual(prefix, argv[:len(prefix)])
                self.assertEqual(str(self.repo / 'update.sh'), argv[-1])
                terminal.unlink()

    def test_terminal_keeps_check_failure_exit_code(self):
        self.terminal('GNOME')
        self.env['LAY_UPDATE_RELEASE_API'] = (self.base / 'missing.json').as_uri()
        result = self.update('--menu', expected=1)
        self.assertIn('Нажми Enter', result.stdout)
        self.assertNotIn('обновлений нет', result.stdout)

    def test_timer_switches_share_state_without_input_restart(self):
        self.assertIn('disabled', self.update('--auto-status').stdout)
        self.update('--auto-enable')
        self.assertIn('enabled', self.update('--auto-status').stdout)
        self.update('--auto-disable')
        self.assertIn('disabled', self.update('--auto-status').stdout)
        calls = (self.home / 'runtime-calls').read_text()
        self.assertNotIn('restart', calls)
        self.assertNotIn('lay-daemon', calls)

    def test_timer_control_failure_is_an_error(self):
        self.script('systemctl', 'echo "bus unavailable" >&2; exit 1')
        self.assertIn('bus unavailable', self.update('--auto-enable', expected=1).stderr)
        self.update('--auto-status', expected=1)

    def test_stopped_timer_is_not_reported_as_running(self):
        (self.home / 'timer-state').write_text('enabled\n')
        (self.home / 'timer-active').write_text('inactive\n')
        self.assertEqual(self.update('--auto-status').stdout.strip(), 'disabled')
        self.assertEqual(self.update('--auto-enable').stdout.strip(), 'enabled')
        self.assertEqual(self.update('--auto-status').stdout.strip(), 'enabled')

    def test_running_timer_without_autostart_and_incomplete_disable(self):
        (self.home / 'timer-active').write_text('active\n')
        self.assertEqual(self.update('--auto-status').stdout.strip(), 'enabled')
        self.script('systemctl', 'case "$*" in\n'
                    '*ActiveState*) echo inactive ;;\n'
                    '*UnitFileState*) echo enabled ;;\n'
                    'esac')
        self.update('--auto-disable', expected=1)

    def test_plasma_session_alias_prefers_konsole(self):
        self.script('gnome-terminal', 'exit 41')
        self.script('konsole', 'test "$1" = --separate && test "$2" = -e')
        for key in ('XDG_CURRENT_DESKTOP', 'XDG_SESSION_DESKTOP', 'DESKTOP_SESSION'):
            with self.subTest(key=key):
                self.env[key] = 'plasmax11'
                self.update('--menu')
                self.env[key] = ''

    def test_source_only_is_explicit_and_never_installs(self):
        self.update('--source-only')
        self.assertFalse((self.home / 'installed').exists())

    def test_auto_enable_needs_persistent_timer_not_a_runtime_link(self):
        self.script('systemctl', 'case "$*" in\n'
                    '*ActiveState*) echo active ;;\n'
                    '*UnitFileState*) echo enabled-runtime ;;\n'
                    'esac')
        self.assertEqual(self.update('--auto-status').stdout.strip(), 'enabled')
        self.update('--auto-enable', expected=1)

    def test_invalid_pending_does_not_claim_current_or_start_an_install(self):
        self.script('lay', 'echo "lay 0.0.2"')
        path = self.home / '.state/lay/pending-release'
        path.parent.mkdir(parents=True)
        for data in ('', 'refresh v0.0.2', 'unrelated', 'install v0.0.2 bad', 'install v00.0.2 ' + 'c' * 40):
            with self.subTest(data=data):
                path.write_text(data)
                answer = self.update('--check', expected=1)
                self.assertNotIn('обновлений нет', answer.stdout)
                self.update('--automatic', expected=1)
                self.assertFalse((self.home / 'installed').exists())
                self.assertEqual(path.read_text(), data)

    def test_retry_does_not_replace_a_release_with_a_different_commit_under_the_same_tag(self):
        self.script('systemctl', 'exit 19')
        self.update('--automatic', expected=19)
        (self.home / 'installed').unlink()
        self.assert_moved_tag_rejected()

    def test_moved_tag_after_interrupted_install_with_old_cli_is_rejected(self):
        seed = self.base / 'release-seed'
        script = seed / 'install.sh'
        script.write_text('test -e "$HOME/retry" || exit 33\n' + script.read_text())
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'commit', '-qam', 'interrupted before changing CLI', cwd=seed)
        self.git('tag', '-f', 'v0.0.2', cwd=seed)
        self.git('push', '-q', '--force', 'origin', 'refs/tags/v0.0.2', cwd=seed)
        self.update('--automatic', expected=33)
        (self.home / 'retry').touch()
        self.assert_moved_tag_rejected()

    def assert_moved_tag_rejected(self):
        old = self.home / '.state/lay/installed-release'
        previous = 'v0.0.1 ' + 'b' * 40 + '\n'
        old.write_text(previous)
        saved = self.home / '.state/lay/pending-release'
        prior = saved.read_text()
        original = self.git('rev-parse', 'HEAD', cwd=self.cache)
        seed = self.base / 'release-seed'
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'commit', '--allow-empty', '-qm', 'retagged', cwd=seed)
        self.git('tag', '-f', 'v0.0.2', cwd=seed)
        self.git('push', '-q', '--force', 'origin', 'refs/tags/v0.0.2', cwd=seed)
        self.update('--automatic', expected=1)
        self.assertEqual(self.git('rev-parse', 'HEAD', cwd=self.cache), original)
        self.assertFalse((self.home / 'installed').exists())
        self.assertEqual(saved.read_text(), prior)
        self.assertEqual(old.read_text(), previous)

    def test_user_git_environment_cannot_redirect_release_checkout(self):
        before = self.git('rev-parse', 'HEAD')
        self.env.update(GIT_DIR=str(self.repo / '.git'), GIT_WORK_TREE=str(self.repo))
        self.update('--automatic')
        self.assertEqual(self.git('rev-parse', 'HEAD'), before)
        self.assertTrue((self.home / 'installed').is_file())

    def test_update_does_not_build_with_untracked_cargo_inputs(self):
        self.update('--automatic')
        self.script('lay', 'echo "lay 0.0.1"')
        (self.home / 'installed').unlink()
        extra = self.cache / '.cargo/config.toml'
        extra.parent.mkdir()
        extra.write_text('[build]\njobs=1\n')
        self.update('--automatic', expected=1)
        self.assertTrue(extra.exists())
        self.assertFalse((self.home / 'installed').exists())

        (self.cache / '.git/info/exclude').write_text('/.cargo/\n')
        self.git('check-ignore', '.cargo/config.toml', cwd=self.cache)
        self.update('--automatic', expected=1)
        self.assertTrue(extra.exists())
        self.assertFalse((self.home / 'installed').exists())

    def test_unavailable_git_file_list_is_not_evidence_of_a_clean_source(self):
        self.update('--automatic')
        self.script('lay', 'echo "lay 0.0.1"')
        (self.home / 'installed').unlink()
        self.script('git', 'if [[ "$*" == *" ls-files "* ]]; then exit 13; fi\n'
                           'exec /usr/bin/git "$@"')
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'installed').exists())

    def test_source_only_never_merges_an_enclosing_repository(self):
        installed = self.repo / 'unrelated'
        installed.mkdir()
        shutil.copy2(ROOT / 'update.sh', installed / 'update.sh')
        (self.bin / 'lay-update').unlink()
        (self.bin / 'lay-update').symlink_to(installed / 'update.sh')
        self.script('git', 'if [[ "$1" == fetch ]]; then touch "$HOME/fetched"; fi\n'
                           'exec /usr/bin/git "$@"')
        self.update('--source-only', expected=1)
        self.assertFalse((self.home / 'fetched').exists())

    def test_noncanonical_numeric_tags_are_not_matching_releases(self):
        self.script('lay', 'echo "lay 0.0.2"')
        for tag in ('v00.0.2', 'v0.0.02', 'v0.00.2'):
            self.api.write_text(json.dumps(dict(tag_name=tag, draft=False, prerelease=False)))
            result = self.update('--check', expected=1)
            self.assertNotIn('обновлений нет', result.stdout)

    def test_manifest_validation_uses_lay_package_identity(self):
        seed = self.base / 'release-seed'
        manifest = seed / 'Cargo.toml'
        manifest.write_text('[workspace.package]\nversion = "0.0.3"\n'
                            '[package]\nname = "lay"\nversion = "0.0.2"\n')
        self.git('-c', 'user.name=test', '-c', 'user.email=test@example.invalid',
                 'commit', '-qam', 'workspace differs', cwd=seed)
        self.git('tag', 'v0.0.3', cwd=seed)
        self.git('push', '-q', 'origin', 'refs/tags/v0.0.3', cwd=seed)
        self.api.write_text(json.dumps(dict(tag_name='v0.0.3', draft=False, prerelease=False)))
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'installed').exists())

    def test_check_lock_does_not_truncate_an_existing_holder(self):
        lock = self.home / '.state/lay/update.lock'
        lock.parent.mkdir(parents=True)
        lock.write_text('current holder\n')
        with lock.open('r') as handle:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
            self.update('--check', expected=75)
            self.assertEqual(lock.read_text(), 'current holder\n')

    def test_check_lock_never_follows_a_different_file(self):
        lock = self.home / '.state/lay/update.lock'
        lock.parent.mkdir(parents=True)
        original = self.home / 'preferences'
        original.write_text('original\n')
        lock.symlink_to(original)
        self.update('--check', expected=1)
        self.assertEqual(original.read_text(), 'original\n')
        self.assertTrue(lock.is_symlink())

    def test_release_identity_requires_the_lay_executable_format(self):
        self.script('lay', 'echo 0.0.2')
        result = self.update('--check', expected=1)
        self.assertNotIn('обновлений нет', result.stdout)
        self.assertFalse((self.home / 'installed').exists())

    def test_pending_link_is_never_an_empty_installation_history(self):
        self.script('lay', 'echo "lay 0.0.2"')
        path = self.home / '.state/lay/pending-release'
        path.parent.mkdir(parents=True)
        path.symlink_to('lost-pending')
        result = self.update('--check', expected=1)
        self.assertNotIn('обновлений нет', result.stdout)
        self.assertTrue(path.is_symlink())

    def test_current_receipt_requires_complete_commit_not_a_tag_prefix(self):
        self.update('--automatic')
        receipt = self.home / '.state/lay/installed-release'
        original = receipt.read_bytes()
        for data in ['v0.0.2 short', 'v0.0.2 ' + 'c' * 40 + '\nextra', '']:
            with self.subTest(data=data):
                receipt.write_text(data)
                result = self.update('--check', expected=1)
                self.assertNotIn('обновлений нет', result.stdout)
                self.assertEqual(receipt.read_text(), data)
        receipt.write_bytes(original)
        self.update('--check')

    def test_nested_cache_does_not_switch_an_enclosing_repository(self):
        self.cache.mkdir(parents=True)
        (self.cache / '.lay-updater-owner').write_text('lay-stable-updater-v1\n')
        parent = self.cache.parent
        self.git('init', '-q', '-b', 'main', cwd=parent)
        self.git('remote', 'add', 'origin', str(self.origin), cwd=parent)
        self.git('-c', 'user.name=fixture', '-c', 'user.email=test@example.invalid', 'commit', '--allow-empty', '-qm', 'owner', cwd=parent)
        original = self.git('rev-parse', 'HEAD', cwd=parent)
        self.update('--automatic', expected=1)
        self.assertEqual(self.git('rev-parse', 'HEAD', cwd=parent), original)
        self.assertFalse((parent / 'install.sh').exists())

    def test_an_existing_cache_link_is_not_a_private_source_directory(self):
        self.update('--automatic')
        moved = self.cache.with_name('saved-source')
        self.cache.rename(moved)
        self.cache.symlink_to(moved)
        self.script('lay', 'echo "lay 0.0.1"')
        (self.home / 'installed').unlink()
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'installed').exists())
        self.assertTrue(self.cache.is_symlink())

    def test_kde_process_query_error_cannot_start_a_duplicate_tray(self):
        self.env.update(XDG_CURRENT_DESKTOP='KDE', DISPLAY=':602', WAYLAND_DISPLAY='')
        self.script('lay-kde-tray', 'touch "$HOME/unexpected-start" "$LAY_UPDATE_TRAY_READY_DIR/ready"')
        for status in (2, 3):
            with self.subTest(status=status):
                self.script('pgrep', f'exit {status}')
                answer = self.update('--automatic', expected=1)
                self.assertNotIn('✓ установлен стабильный', answer.stdout)
                self.assertFalse((self.home / 'unexpected-start').exists())
                self.assertFalse((self.home / '.state/lay/installed-release').exists())
                self.assertTrue((self.home / '.state/lay/pending-release').read_text().startswith('desktop '))

    def test_kde_log_does_not_clobber_a_link_target(self):
        self.env.update(XDG_CURRENT_DESKTOP='KDE', DISPLAY=':602', WAYLAND_DISPLAY='')
        self.script('pgrep', 'exit 1')
        self.script('lay-kde-tray', 'touch "$LAY_UPDATE_TRAY_READY_DIR/ready"')
        log = self.home / '.state/lay/kde-tray.log'
        log.parent.mkdir(parents=True)
        target = self.home / 'notes'
        target.write_text('important')
        log.symlink_to(target)
        self.update('--automatic', expected=1)
        self.assertEqual(target.read_text(), 'important')
        self.assertFalse((self.home / 'installed').exists())

    def test_failed_autoupdate_timer_is_not_a_normal_disabled_state(self):
        (self.home / 'timer-state').write_text('enabled\n')
        (self.home / 'timer-active').write_text('failed\n')
        result = self.update('--auto-status', expected=1)
        self.assertNotIn('disabled', result.stdout)
        self.assertIn('failed', result.stderr)

    def test_new_cache_git_must_not_use_another_worktree(self):
        other = self.home / "other files"
        other.mkdir()
        (other / "original").write_text("keep")
        self.script('git', '''
if [[ "$1" == -C && "$3" == init ]]; then
    /usr/bin/git "$@" || exit $?
    /usr/bin/git -C "$2" config --local core.worktree "$HOME/other files"
    exit $?
fi
if [[ "$1" == -C && "$3" == fetch ]]; then touch "$HOME/fetched"; fi
exec /usr/bin/git "$@"''')
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'fetched').exists())
        self.assertEqual(list(other.iterdir()), [other / 'original'])

    def test_cache_root_probe_must_also_exit_successfully(self):
        self.update('--automatic')
        self.script('lay', 'echo "lay 0.0.1"')
        self.script('git', '''
if [[ "$1" == -C && "$3" == rev-parse && "$4" == --show-toplevel ]]; then
    /usr/bin/git "$@"
    exit 3
fi
if [[ "$1" == -C && "$3" == fetch ]]; then touch "$HOME/fetched"; fi
exec /usr/bin/git "$@"''')
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'fetched').exists())

    def test_kde_tray_log_rejects_a_hard_link_before_install(self):
        self.env.update(XDG_CURRENT_DESKTOP='KDE', DISPLAY=':602', WAYLAND_DISPLAY='')
        self.script('pgrep', 'exit 1')
        self.script('lay-kde-tray', 'touch "$LAY_UPDATE_TRAY_READY_DIR/ready"')
        log = self.home / '.state/lay/kde-tray.log'
        log.parent.mkdir(parents=True)
        target = self.home / 'notes'
        target.write_text('important')
        os.link(target, log)
        self.update('--automatic', expected=1)
        self.assertFalse((self.home / 'installed').exists())
        self.assertEqual(target.read_text(), 'important')

    def test_conflicting_xrdp_endpoint_never_restarts_the_global_service(self):
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XDG_SESSION_TYPE="x11",
                        XRDP_SESSION="5012", XDG_SESSION_ID="c123", DISPLAY=":652", WAYLAND_DISPLAY="wayland-0")
        self.update("--automatic", expected=75)
        calls = self.home / "runtime-calls"
        if calls.exists():
            self.assertNotIn("try-restart", calls.read_text())
        # No Wayland identity or installation may be recorded for an X11 login.
        self.assertFalse((self.home / "installed").exists())
        self.assertFalse((self.home / ".state/lay/pending-release").exists())
        self.env["WAYLAND_DISPLAY"] = ""
        self.update("--automatic", expected=75)
        self.assertTrue((self.home / ".state/lay/pending-release").read_text().startswith("refresh "))
        self.assertIn("lay-xrdp-c123-daemon.service", calls.read_text())

    def test_xrdp_layout_unit_alone_still_protects_the_global_daemon(self):
        runtime = self.base / "run"
        transient = runtime / "systemd/transient"
        transient.mkdir(parents=True)
        (transient / "lay-xrdp-c123-layout.service").touch()
        self.env.update(XDG_RUNTIME_DIR=str(runtime), XDG_CURRENT_DESKTOP="KDE",
                        XDG_SESSION_TYPE="x11", XDG_SESSION_ID="c123",
                        DISPLAY=":652", WAYLAND_DISPLAY="")
        self.update("--automatic", expected=75)
        calls = (self.home / "runtime-calls").read_text()
        self.assertIn("lay-xrdp-c123-daemon.service", calls)
        self.assertNotIn("try-restart lay-daemon", calls)
        self.assertFalse((self.home / ".state/lay/installed-release").exists())

    def test_xrdp_requires_its_own_units_even_when_the_ordinary_daemon_is_running(self):
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XDG_SESSION_TYPE="x11",
                        XRDP_SESSION="5012", XDG_SESSION_ID="c123", DISPLAY=":652", WAYLAND_DISPLAY="")
        self.update("--automatic", expected=75)
        calls = (self.home / "runtime-calls").read_text()
        self.assertIn("lay-xrdp-c123-daemon.service", calls)
        self.assertNotIn("try-restart lay-daemon", calls)
        self.assertTrue((self.home / ".state/lay/pending-release").read_text().startswith("refresh "))
        self.assertFalse((self.home / ".state/lay/installed-release").exists())
        # With a vanished XRDP service or different session ID the same DISPLAY
        # and bus must never authorize the global service.
        for marker, sid in [("", ""), ("5012", "c321")]:
            self.env.update(XRDP_SESSION=marker, XDG_SESSION_ID=sid)
            self.update("--automatic", expected=75)
            self.assertEqual((self.home / "runtime-calls").read_text(), calls)

    def test_xrdp_refresh_is_bounded_to_the_proven_pair_and_checks_reloaded_files(self):
        import runpy
        from types import SimpleNamespace
        from unittest.mock import patch
        with patch.object(sys, "path", list(sys.path)):
            module = runpy.run_path(str(ROOT / "scripts/compat/lay_xrdp_refresh.py"), run_name="fixture")
        refresh = module["refresh"]
        daemon, ime = "lay-xrdp-c6-daemon.service", "lay-xrdp-c6-ime.service"
        env = dict(DISPLAY=":62", XDG_SESSION_TYPE="x11", WAYLAND_DISPLAY="", XDG_SESSION_ID="c6", XRDP_SESSION="5012",
                   DBUS_SESSION_BUS_ADDRESS="unix:path=/tmp/lay-test-bus", HOME=str(self.home))
        loaded = {}
        restarted = []

        def proc(pid, unit, name, stale):
            folder = self.base / str(pid)
            folder.mkdir(exist_ok=True)
            file = self.bin / name
            file.touch()
            binary = folder / "exe"
            binary.unlink(missing_ok=True)
            if stale:
                file.rename(str(file) + " (deleted)")
                file.touch()
            binary.symlink_to(str(file) + (" (deleted)" if stale else ""))
            peer = dict(env, DISPLAY=":62.0")
            (folder / "environ").write_bytes(b"".join(os.fsencode(k+"="+v)+b"\0" for k,v in peer.items()))
            (folder / "cgroup").write_text("0::/user.slice/test/app.slice/" + unit + "\n")
            loaded[unit] = str(pid)
            return folder

        def control(command, *args):
            if command == "show":
                unit = args[0]
                if unit not in loaded:
                    return "LoadState=not-found"
                return (f"Id={unit}\nLoadState=loaded\nActiveState=active\nSubState=running\n"
                        f"Transient=yes\nMainPID={loaded[unit]}")
            self.assertEqual("try-restart", command)
            restarted.extend(args)
            if repaired:
                for unit in args:
                    proc(444 if unit == daemon else 445, unit,
                         "lay-daemon" if unit == daemon else "lay-ibus-engine", False)
            return ""

        d = proc(111, daemon, "lay-daemon", True)
        proc(112, ime, "lay-ibus-engine", True)
        repaired = False
        login = SimpleNamespace(verify_session=lambda: (1, 2), installer_focused=lambda: False,
                                output=lambda *args: "xkb:de::ger", HANDOFF={},
                                select_engine=lambda name: self.fail("unexpected engine change"))
        with patch.dict(sys.modules, {"lay_xrdp_install": login}), \
                patch.dict(os.environ, env, clear=True), patch.dict(refresh.__globals__, {
                "manager": control, "PROC": self.base, "ime_ready": lambda pid, **kw: False,
                "time": type("Clock", (), {"sleep": staticmethod(lambda _: None)})}):
            with self.assertRaises(RuntimeError):
                refresh()
            self.assertEqual([], restarted)
            refresh.__globals__["ime_ready"] = lambda pid, **kw: str(pid) == loaded[ime]
            with self.assertRaises(RuntimeError):
                refresh()
            self.assertCountEqual([daemon, ime], restarted)
            restarted.clear()
            repaired = True
            refresh()
            self.assertCountEqual([daemon, ime], restarted)
            restarted.clear()
            refresh()
            self.assertEqual([], restarted)
            proc(113, daemon, "lay-daemon", True)
            refresh()
            self.assertEqual([daemon], restarted)
            restarted.clear()
            with patch.dict(os.environ, {"LAY_CONFIG_PATH": "/session/other.json"}):
                with self.assertRaisesRegex(RuntimeError, "профил"):
                    refresh()
            self.assertEqual([], restarted)
            for key, wrong in [("DISPLAY", ":63"), ("XDG_SESSION_ID", "c4"),
                               ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/other")]:
                with self.subTest(key=key):
                    loaded[daemon] = "111"
                    with patch.dict(os.environ, {key: wrong}):
                        with self.assertRaises(RuntimeError):
                            refresh()
                    self.assertEqual([], restarted)
            (d / "cgroup").write_text("0::/user.slice/lay-daemon.service\n")
            with self.assertRaises(RuntimeError):
                refresh()
            self.assertEqual([], restarted)

    def test_xrdp_waits_for_the_same_activating_unit_only_after_its_own_restart(self):
        import runpy
        from unittest.mock import patch
        with patch.object(sys, "path", list(sys.path)):
            refresh = runpy.run_path(str(ROOT / "scripts/compat/lay_xrdp_refresh.py"),
                                     run_name="fixture")["refresh"]
        state = refresh.__globals__
        before = state["inspect_unit"]
        actions = []
        starting = set()
        daemon = "lay-xrdp-c1-daemon.service"

        def inspect(unit, name):
            if name == "lay-ibus-engine":
                return 102, True
            if starting:
                starting.clear()
                return before(unit, name)
            return (103, True) if actions else (101, False)

        def manager(command, *args):
            if command == "show":
                return (f"Id={args[0]}\nLoadState=loaded\nTransient=yes\nMainPID=0\n"
                        "ActiveState=activating\nSubState=start")
            actions.append((command, args))
            starting.add(daemon)

        with patch.dict(os.environ, {"XDG_SESSION_ID": "c1", "DISPLAY": ":10"}, clear=True), \
                patch.dict(state, {"manager": manager, "inspect_unit": inspect,
                                   "ime_ready": lambda pid, **kw: pid == 102}), \
                patch.object(state["time"], "sleep"):
            starting.add(daemon)
            with self.assertRaises(RuntimeError):
                refresh()
            self.assertEqual(actions, [])
            self.assertTrue(refresh())
            self.assertEqual(actions, [("try-restart", (daemon,))])

    def test_xrdp_refuses_missing_or_ambiguous_live_input(self):
        import runpy
        from unittest.mock import patch
        from types import SimpleNamespace
        with patch.object(sys, "path", list(sys.path)):
            module = runpy.run_path(str(ROOT / "scripts/compat/lay_xrdp_refresh.py"), run_name="fixture")
        ready = module["ime_ready"]
        from unittest.mock import Mock
        bus = Mock()
        fake = SimpleNamespace(
            Gio=SimpleNamespace(bus_get_sync=lambda kind: bus, BusType=SimpleNamespace(SESSION=1),
                                DBusCallFlags=SimpleNamespace(NO_AUTO_START=2)),
            GLib=SimpleNamespace(Variant=lambda sig, args: args, Error=OSError))
        replies = {"GetNameOwner": ":1.181", "GetConnectionUnixProcessID": 78,
                   "OwnsActiveText": False, "InputState": "passive:no-focus"}
        bus.call_sync.side_effect = lambda dest, path, interface, method, *args: SimpleNamespace(
            unpack=lambda: (replies[method],))
        with patch.dict(sys.modules, {"gi.repository": fake}):
            self.assertTrue(ready(78, idle=True))
            self.assertFalse(ready(77, idle=True))
            for state in ("passive:unknown-context", "passive:committed-tail",
                          "passive:daemon-word-buffer", "active:composition", ""):
                with patch.dict(replies, InputState=state):
                    self.assertFalse(ready(78, idle=True))
                    self.assertEqual(ready(78, idle=True, updater_focused=True),
                                     state == "passive:daemon-word-buffer")
            with patch.dict(replies, OwnsActiveText=True):
                self.assertFalse(ready(78, idle=True))
                with patch.dict(replies, InputState="passive:daemon-word-buffer"):
                    self.assertFalse(ready(78, idle=True, updater_focused=True))
            bus.call_sync.side_effect = OSError("no bus")
            self.assertFalse(ready(78, idle=True))

    def test_same_version_xrdp_retry_rechecks_services_without_installing_or_fetching(self):
        self.update("--automatic")
        (self.home / "installed").unlink()
        (self.home / "runtime-calls").unlink()
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XDG_SESSION_TYPE="x11",
                        XRDP_SESSION="5012", XDG_SESSION_ID="c123", DISPLAY=":652", WAYLAND_DISPLAY="")
        self.fail_git_fetch("network not expected", 7)
        self.update("--check")
        self.assertFalse((self.home / "runtime-calls").exists())
        self.update("--automatic", expected=75)
        calls = (self.home / "runtime-calls").read_text()
        self.assertIn("lay-xrdp-c123-daemon.service", calls)
        self.assertNotIn("try-restart", calls)
        self.assertFalse((self.home / "installed").exists())
        self.assertFalse((self.home / "fetches").exists())

    def test_release_regression_unreachable_network_before_git_connect(self):
        commit = self.simulate_official_archive(
            error="Failed to connect to github.com port 443 after 0 ms: Network is unreachable")
        self.update("--automatic")
        self.assertEqual((self.home / ".state/lay/installed-release").read_text().strip(),
                         "v0.0.2 " + commit)
        self.assertTrue(Path(str(self.cache) + "-archive-" + commit, "install.sh").is_file())

    def test_git_disconnect_during_pack_uses_verified_archive(self):
        error = ("error: RPC failed; curl 56 Recv failure: Connection reset by peer\n"
                 "error: 10492 bytes of body are still expected\n"
                 "fetch-pack: unexpected disconnect while reading sideband packet\n"
                 "fatal: early EOF\nfatal: fetch-pack: invalid index-pack output")
        commit = self.simulate_official_archive(error=error)
        self.update("--automatic")
        self.assertEqual((self.home / ".state/lay/installed-release").read_text().strip(),
                         "v0.0.2 " + commit)

    def test_git_index_error_alone_does_not_allow_archive_fallback(self):
        self.simulate_official_archive(error="early EOF, invalid index-pack output")
        self.update("--automatic", expected=128)
        self.assertEqual(1, len((self.home / "http-calls").read_text().splitlines()))
        self.assertFalse((self.home / "installed").exists())

    def test_release_regression_stale_discovery_cannot_discard_a_later_pending_release(self):
        pending = self.home / ".state/lay/pending-release"
        pending.parent.mkdir(parents=True, exist_ok=True)
        receipt = "install v0.0.10 " + "c" * 40 + "\n"
        pending.write_text(receipt)
        self.update("--automatic", expected=75)
        self.assertEqual(pending.read_text(), receipt)
        self.assertFalse((self.home / "installed").exists())
        self.assertFalse(self.cache.exists())

    def test_release_regression_check_rejects_source_drift_behind_runtime_launcher(self):
        self.update("--automatic")
        (self.bin / "lay-runtime-control").symlink_to(self.cache / "scripts/lay-runtime-control.sh")
        self.update("--check")
        self.git("-c", "user.name=test", "-c", "user.email=test@example.invalid",
                 "commit", "--allow-empty", "-qm", "different checkout", cwd=self.cache)
        changed = self.git("rev-parse", "HEAD", cwd=self.cache)
        result = self.update("--check", expected=1)
        self.assertNotIn("обновлений нет", result.stdout)
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), changed)

    def test_release_regression_repair_rejects_retargeting_a_completed_release(self):
        self.update("--automatic")
        previous = self.git("rev-parse", "HEAD", cwd=self.cache)
        (self.home / "installed").unlink()
        (self.home / "bad-files").touch()
        seed = self.base / "release-seed"
        self.git("-c", "user.name=test", "-c", "user.email=test@example.invalid",
                 "commit", "--allow-empty", "-qm", "different server source", cwd=seed)
        self.git("tag", "-f", "v0.0.2", cwd=seed)
        self.git("push", "-q", "--force", "origin", "refs/tags/v0.0.2", cwd=seed)
        self.update("--automatic", expected=1)
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), previous)
        self.assertFalse((self.home / "installed").exists())

    def test_release_regression_rejected_manifest_does_not_replace_active_sources(self):
        self.update("--automatic")
        old = self.git("rev-parse", "HEAD", cwd=self.cache)
        seed = self.base / "release-seed"
        script = seed / "scripts/lay_session.py"
        script.write_text("raise RuntimeError('invalid release')\n")
        self.git("-c", "user.name=test", "-c", "user.email=test@example.invalid",
                 "commit", "-qam", "version bump missing", cwd=seed)
        self.git("tag", "v0.0.3", cwd=seed)
        self.git("push", "-q", "origin", "refs/tags/v0.0.3", cwd=seed)
        self.api.write_text(json.dumps(dict(tag_name="v0.0.3", draft=False, prerelease=False)))
        self.update("--automatic", expected=1)
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), old)
        self.assertNotEqual(script.read_bytes(), (self.cache / "scripts/lay_session.py").read_bytes())

    def test_release_regression_filemode_setting_cannot_mask_changed_executable(self):
        self.update("--automatic")
        (self.home / "installed").unlink()
        self.git("config", "core.filemode", "false", cwd=self.cache)
        script = self.cache / "scripts/lay-runtime-control.sh"
        (self.bin / "lay-runtime-control").symlink_to(script)
        script.chmod(0o644)
        self.update("--automatic", expected=1)
        self.assertFalse((self.home / "installed").exists())
        self.assertFalse(os.access(script, os.X_OK))

    def test_release_regression_refresh_cannot_finish_in_another_profile(self):
        self.env["LAY_CONFIG_PATH"] = str(self.home / "work profile.json")
        self.env["XDG_CURRENT_DESKTOP"] = "GNOME"
        self.update("--automatic", expected=75)
        pending = self.home / ".state/lay/pending-release"
        before = pending.read_bytes()
        (self.home / "unlocked").touch()
        self.env["LAY_CONFIG_PATH"] = str(self.home / "other.json")
        self.update("--resume", input="y\n", expected=75)
        self.assertEqual(pending.read_bytes(), before)
        self.assertFalse((self.home / "extension-log").exists())
        self.env["LAY_CONFIG_PATH"] = str(self.home / "work profile.json")
        self.update("--resume", input="y\n")
        self.assertFalse(pending.exists())

    def test_release_regression_first_fetch_with_different_user_object_format(self):
        self.env["GIT_DEFAULT_HASH"] = "sha256"
        self.update("--automatic")
        self.assertEqual(self.git("rev-parse", "--show-object-format", cwd=self.cache), "sha1")
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache),
                         self.git("rev-parse", "v0.0.2^{}", cwd=self.origin))

    def test_repair_does_not_skip_modified_current_launcher(self):
        self.update("--automatic")
        script = self.cache / "scripts/lay-runtime-control.sh"
        (self.bin / "lay-runtime-control").symlink_to(script)
        current = script.read_bytes()
        self.update("--check")
        script.write_bytes(current + b"# changed")
        self.update("--check", expected=1)
        self.update("--automatic", expected=1)
        self.assertEqual(script.read_bytes(), current + b"# changed")

    def publish_next_release(self):
        seed = self.base / "release-seed"
        for name in ("install.sh", "Cargo.toml"):
            path = seed / name
            path.write_text(path.read_text().replace("0.0.2", "0.0.3"))
        self.git("-c", "user.name=test", "-c", "user.email=test@example.invalid",
                 "commit", "-qam", "new release", cwd=seed)
        self.git("tag", "v0.0.3", cwd=seed)
        self.git("push", "-q", "origin", "refs/tags/v0.0.3", cwd=seed)
        self.api.write_text(json.dumps(dict(tag_name="v0.0.3", draft=False, prerelease=False)))
        return self.git("rev-parse", "HEAD", cwd=seed)

    def test_timer_cannot_discard_pending_profile_on_newer_version(self):
        self.env.update(XDG_CURRENT_DESKTOP="GNOME", LAY_CONFIG_PATH=str(self.home / "a.json"))
        self.update("--automatic", expected=75)
        pending = self.home / ".state/lay/pending-release"
        previous = pending.read_bytes()
        old = self.git("rev-parse", "HEAD", cwd=self.cache)
        self.publish_next_release()
        (self.home / "unlocked").touch()
        self.env["LAY_CONFIG_PATH"] = str(self.home / "b.json")
        self.update("--automatic", expected=75)
        self.assertEqual(pending.read_bytes(), previous)
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), old)
        self.env["LAY_CONFIG_PATH"] = str(self.home / "a.json")
        self.update("--automatic")
        self.assertFalse(pending.exists())
        self.assertTrue((self.home / ".state/lay/installed-release").read_text().startswith("v0.0.3 "))

    def xrdp_upgrade_while_locked(self, *, stub_refresh=False):
        owner, pending, receipt = self.pending_desktop_in_another_login(stub_refresh=stub_refresh)
        (self.bin / "git").unlink()
        seed = self.base / "release-seed"
        (seed / "scripts/compat/lay_xrdp_refresh.py").write_text(
            'from pathlib import Path\n'
            '(Path.home() / "calls").open("a").write("refresh\\n")\n')
        (seed / "install.sh").write_text(
            'test ! -e "$HOME/fail-install" || exit 33\n' + (seed / "install.sh").read_text())
        with (seed / "scripts/lay_update_runtime.py").open("a") as helper:
            helper.write('import os\n'
                         'if action == "xrdp-check":\n'
                         '    assert len(sys.argv) == 3\n'
                         '    (home / "calls").open("a").write("verified " + sys.argv[2] + "\\n")\n'
                         '    if os.environ.get("LAY_UPDATE_XRDP_COMPLETION") == "1":\n'
                         '        print("XRDP-completion-observation", file=sys.stderr)\n'
                         '        daemon, _, xrdp = os.environ.get("LAY_UPDATE_REPORTED_FILES", "").partition(":")\n'
                         '        if daemon != "a" * 64:\n'
                         '            print("daemon-observation", file=sys.stderr)\n'
                         '        if xrdp != "b" * 64:\n'
                         '            print("xrdp-files-observation", file=sys.stderr)\n')
        self.script("pgrep", "exit 1")
        self.script("lay-kde-tray", 'test ! -f "$HOME/fail-tray" || exit 41\n'
                    'touch "$LAY_UPDATE_TRAY_READY_DIR/ready"')
        return owner, pending, receipt, self.publish_next_release()

    def test_discovery_requests_passive_reports_once_without_touching_pending(self):
        owner, pending, receipt = self.pending_desktop_in_another_login()
        before = [(path.read_bytes(), path.stat().st_ino) for path in (pending, receipt)]
        self.env.update(LAY_UPDATE_XRDP_COMPLETION="1", LAY_UPDATE_DISCOVERY_FD="3")
        lib = self.home / ".local/lib/lay"
        (lib / "bin").mkdir(exist_ok=True)
        (lib / "bin/.release-sha256").touch()
        helper = lib / "verify/lay_update_runtime.py"
        with helper.open("a") as out:
            out.write(textwrap.dedent("""\
                import os
                if action == "identify":
                    assert sys.argv[1:] == ["identify"]
                    print("lay 0.0.2")
                    mode = os.environ.get("LAY_UPDATE_DISCOVERY_MODE")
                    has_side_channel = mode == "--interactive" and bool(os.environ.get("XRDP_SESSION"))
                    assert (os.environ.get("LAY_UPDATE_DISCOVERY_FD") == "3") == has_side_channel
                    assert os.path.lexists("/proc/self/fd/3") == has_side_channel
                    if mode in ("--check", "--interactive"):
                        print("XRDP-observation", mode, file=sys.stderr)
                        print("daemon-observation", file=sys.stderr)
                if action == "xrdp-check":
                    assert sys.argv[1:] == ["xrdp-check", "0.0.2"]
                    (home / "pair-check").touch()
                    if os.environ.get("LAY_UPDATE_XRDP_COMPLETION") == "1":
                        print("daemon-observation", file=sys.stderr)
            """))
        current = self.update("--check")
        self.assertIn("XRDP-observation --check", current.stderr)
        self.assertEqual(current.stderr.count("daemon-observation"), 1)
        self.assertIn("В сеансе XRDP работают", current.stdout)
        self.assertTrue((self.home / "pair-check").exists())
        (self.home / "pair-check").unlink()
        (self.bin / "git").unlink()
        self.publish_next_release()
        for mode in ("--check", "--interactive"):
            result = self.update(mode, input="n\n")
            self.assertIn("XRDP-observation " + mode, result.stderr)
            self.assertEqual(result.stderr.count("daemon-observation"), 1)
            self.assertIn("0.0.2 → 0.0.3", result.stdout)
            self.assertFalse((self.home / "pair-check").exists())
        automatic = self.update("--automatic", expected=75)
        self.assertNotIn("XRDP-observation", automatic.stderr)
        self.assertNotIn("daemon-observation", automatic.stderr)
        self.env = dict(owner, LAY_UPDATE_DISCOVERY_FD="3")
        ordinary = self.update("--interactive", input="n\n")
        self.assertEqual(ordinary.stderr.count("daemon-observation"), 1)
        self.assertEqual([(path.read_bytes(), path.stat().st_ino) for path in (pending, receipt)], before)
        for marker in ("pair-check", "runtime-calls", "installed", "extension-log"):
            self.assertFalse((self.home / marker).exists())

    def test_xrdp_new_tag_keeps_original_desktop_until_its_own_activation(self):
        owner, pending, receipt, new = self.xrdp_upgrade_while_locked()
        before, previous = pending.read_bytes(), receipt.read_bytes()
        endpoint = pending.read_text().split()[-1]
        self.update("--check")
        self.update("--interactive", input="n\n")
        self.update("--automatic", expected=75)
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), (before, previous))
        self.assertFalse((self.home / "installed").exists())
        result = self.update("--interactive", input="y\n")
        self.assertIn("XRDP", result.stdout)
        self.assertIn("другом сеансе", result.stdout)
        self.assertEqual(result.stderr.count("XRDP-completion-observation"), 1)
        self.assertEqual(result.stderr.count("daemon-observation"), 1)
        self.assertEqual(result.stderr.count("xrdp-files-observation"), 1)
        self.assertEqual((self.home / "calls").read_text().splitlines(), ["refresh", "verified 0.0.3"])
        self.assertEqual(pending.read_text().split(), ["desktop", "v0.0.3", new, endpoint])
        self.assertEqual(receipt.read_bytes(), previous)
        self.assertFalse((self.home / "runtime-calls").exists())
        self.assertFalse((self.home / "extension-log").exists())
        (self.home / "installed").unlink()
        self.update("--check")
        self.env = owner
        (self.home / "unlocked").touch()
        self.update("--resume", input="y\n")
        self.assertFalse(pending.exists())
        self.assertFalse((self.home / "installed").exists())
        self.assertEqual(receipt.read_text().split(), ["v0.0.3", new])
        self.assertEqual((self.home / "extension-log").read_text(), "refreshed\n")
        self.assertIn("try-restart lay-daemon", (self.home / "runtime-calls").read_text())

    def test_xrdp_upgrade_does_not_repeat_the_same_file_warnings_after_confirmation(self):
        _, pending, receipt, new = self.xrdp_upgrade_while_locked()
        previous = receipt.read_bytes()
        lib = self.home / ".local/lib/lay"
        (lib / "bin").mkdir()
        (lib / "bin/.release-sha256").touch()
        with (lib / "verify/lay_update_runtime.py").open("a") as helper:
            helper.write(textwrap.dedent("""\
                import os
                if action == "identify":
                    assert sys.argv[1:] == ["identify"]
                    assert os.environ.get("LAY_UPDATE_DISCOVERY_FD") == "3"
                    if (home / "failed-identify").exists():
                        print("identify failed", file=sys.stderr)
                        sys.exit(75)
                    print("lay 0.0.2", flush=True)
                    print("daemon-observation", file=sys.stderr)
                    print("xrdp-files-observation", file=sys.stderr)
                    report = "a" * 64 + ":" + "b" * 64
                    os.write(3, ("LAY_UPDATE_REPORTED_FILES=" + report + "\\n").encode("ascii"))
            """))
        failure = self.home / "failed-identify"
        failure.touch()
        failed = self.update("--interactive", input="y\n", expected=75)
        self.assertEqual(failed.stderr, "identify failed\n")
        self.assertFalse((self.home / "calls").exists())
        failure.unlink()
        result = self.update("--interactive", input="y\n")
        self.assertEqual(result.stderr.count("daemon-observation"), 1)
        self.assertEqual(result.stderr.count("xrdp-files-observation"), 1)
        self.assertEqual(result.stderr.count("XRDP-completion-observation"), 1)
        self.assertNotIn("LAY_UPDATE_REPORTED_FILES", result.stdout)
        self.assertEqual((self.home / "calls").read_text().splitlines(), ["refresh", "verified 0.0.3"])
        self.assertEqual(pending.read_text().split()[:3], ["desktop", "v0.0.3", new])
        self.assertEqual(receipt.read_bytes(), previous)

    def test_automatic_xrdp_completion_does_not_request_a_passive_report(self):
        _, pending, receipt, new = self.xrdp_upgrade_while_locked()
        pending.unlink()
        self.env["LAY_UPDATE_XRDP_COMPLETION"] = "1"
        result = self.update("--automatic")
        self.assertNotIn("XRDP-completion-observation", result.stderr)
        self.assertEqual((self.home / "calls").read_text().splitlines(), ["refresh", "verified 0.0.3"])
        self.assertFalse(pending.exists())
        self.assertEqual(receipt.read_text().split(), ["v0.0.3", new])

    def test_xrdp_new_tag_repairs_only_existing_stale_pair_before_checkout(self):
        _, pending, receipt, new = self.xrdp_upgrade_while_locked(stub_refresh=True)
        # A Plasma tray may inherit only the transient units and session ID.
        self.env.pop("XRDP_SESSION")
        runtime = self.home / "run"
        units = runtime / "systemd/transient"
        units.mkdir(parents=True)
        for role in ("daemon", "ime"):
            (units / f"lay-xrdp-c123-{role}.service").touch()
        self.env["XDG_RUNTIME_DIR"] = str(runtime)
        before, previous = pending.read_bytes(), receipt.read_bytes()
        endpoint = pending.read_text().split()[-1]
        stale = self.home / "xr-stale"
        stale.touch()
        calls = self.home / "calls"
        verifier = self.home / ".local/lib/lay/verify/lay_update_runtime.py"
        with verifier.open("a") as helper:
            helper.write('if action == "xrdp-check":\n'
                         '    (home / "calls").open("a").write("checking " + sys.argv[2] + "\\n")\n'
                         '    if (home / "xr-stale").exists(): sys.exit(75)\n')
        self.update("--check")
        self.update("--interactive", input="n\n")
        self.update("--automatic", expected=75)
        self.assertTrue(stale.exists())
        self.assertFalse(calls.exists())
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), (before, previous))
        self.update("--interactive", input="y\n")
        self.assertEqual(calls.read_text().splitlines(), [
            "checking 0.0.2", "refresh", "checking 0.0.2", "refresh", "verified 0.0.3"])
        self.assertEqual(pending.read_text().split(), ["desktop", "v0.0.3", new, endpoint])
        self.assertEqual(receipt.read_bytes(), previous)
        self.assertFalse((self.home / "runtime-calls").exists())
        self.assertFalse((self.home / "extension-log").exists())

    def test_xrdp_new_tag_stops_if_pair_stays_stale_or_owner_changes_during_repair(self):
        _, pending, receipt, _ = self.xrdp_upgrade_while_locked(stub_refresh=True)
        before, previous = pending.read_bytes(), receipt.read_bytes()
        old = self.git("rev-parse", "HEAD", cwd=self.cache)
        verify = self.home / ".local/lib/lay/verify"
        with (verify / "lay_update_runtime.py").open("a") as helper:
            helper.write('if action == "xrdp-check" and (home / "failed-probe").exists(): sys.exit(2)\n'
                         'if action == "xrdp-check" and (home / ".state/lay/pending-release").exists(): sys.exit(75)\n')
        calls = self.home / "calls"
        stale = self.home / "xr-stale"
        repair = verify / "compat/lay_xrdp_refresh.py"
        saved = repair.read_bytes()
        repair.write_text('import sys\nassert sys.argv[1:] == ["--existing"]\nsys.exit(75)\n')
        stale.touch()
        self.update("--interactive", input="y\n", expected=75)
        self.assertTrue(stale.exists())
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), (before, previous))
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), old)
        repair.write_bytes(saved)
        (self.home / "failed-probe").touch()
        self.update("--interactive", input="y\n", expected=2)
        self.assertFalse(calls.exists())
        (self.home / "failed-probe").unlink()
        self.update("--interactive", input="y\n", expected=75)
        self.assertTrue(calls.exists(), "stale active pair was never checked for repair")
        self.assertEqual(calls.read_text().splitlines(), ["refresh"])
        self.assertEqual(pending.read_bytes(), before)
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), old)
        with repair.open("a") as helper:
            helper.write('(Path.home() / ".state/lay/pending-release").unlink()\n')
        stale.touch()
        self.update("--interactive", input="y\n", expected=75)
        self.assertEqual(calls.read_text().splitlines(), ["refresh", "refresh"])
        self.assertFalse(pending.exists())
        self.assertEqual(receipt.read_bytes(), previous)
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), old)
        self.assertFalse((self.home / "installed").exists())
        self.assertFalse((self.home / "runtime-calls").exists())

    def test_xrdp_new_tag_retry_keeps_activation_through_install_and_tray_failure(self):
        owner, pending, receipt, new = self.xrdp_upgrade_while_locked()
        endpoint, previous = pending.read_text().split()[-1], receipt.read_bytes()
        (self.home / "fail-install").touch()
        self.update("--interactive", input="y\n", expected=33)
        self.assertEqual(pending.read_text().split(), ["install", "v0.0.3", new])
        (self.home / "fail-install").unlink()
        xrdp = self.env
        for self.env in (owner, dict(xrdp, XDG_SESSION_ID="c345")):
            self.update("--resume", input="y\n", expected=75)
            self.assertFalse((self.home / "installed").exists())
        self.env = xrdp
        (self.home / "fail-tray").touch()
        result = self.update("--resume", input="y\n", expected=41)
        self.assertNotIn("XRDP-completion-observation", result.stderr)
        self.assertNotEqual(pending.read_text().split()[-1], endpoint)
        self.assertEqual(receipt.read_bytes(), previous)
        (self.home / "fail-tray").unlink()
        (self.home / "installed").unlink()
        result = self.update("--resume", input="y\n")
        self.assertEqual(result.stderr.count("XRDP-completion-observation"), 1)
        self.assertFalse((self.home / "installed").exists())
        self.assertEqual(pending.read_text().split(), ["desktop", "v0.0.3", new, endpoint])
        self.assertEqual(receipt.read_bytes(), previous)
        self.assertFalse(pending.with_name("xrdp-deferred-desktop").exists())

    def test_xrdp_new_tag_refuses_unverified_pair_files_and_incomplete_other_login(self):
        _, pending, receipt, _ = self.xrdp_upgrade_while_locked()
        before, previous = pending.read_bytes(), receipt.read_bytes()
        old = self.git("rev-parse", "HEAD", cwd=self.cache)
        for phase in ("refresh", "desktop"):
            pending.write_bytes(before.replace(b"desktop", phase.encode()))
            if phase == "desktop":
                (self.home / "bad-files").touch()
            self.update("--interactive", input="y\n", expected=75)
            self.assertEqual(pending.read_bytes(), before.replace(b"desktop", phase.encode()))
        (self.home / "bad-files").unlink()
        with (self.home / ".local/lib/lay/verify/lay_update_runtime.py").open("a") as helper:
            helper.write('if action == "xrdp-check": sys.exit(75)\n')
        self.update("--interactive", input="y\n", expected=75)
        self.assertEqual((pending.read_bytes(), receipt.read_bytes()), (before, previous))
        self.assertEqual(self.git("rev-parse", "HEAD", cwd=self.cache), old)
        self.assertFalse((self.home / "installed").exists())

    def test_release_regression_timer_cannot_certify_unverified_direct_xrdp_install(self):
        self.update("--automatic")
        (self.home / ".state/lay/installed-release").unlink()
        (self.home / "installed").unlink()
        self.env.update(XDG_CURRENT_DESKTOP="KDE", XDG_SESSION_TYPE="x11",
                        XRDP_SESSION="5012", XDG_SESSION_ID="c123", DISPLAY=":652", WAYLAND_DISPLAY="")
        verifier = self.home / ".local/lib/lay/verify/lay_update_runtime.py"
        verifier.write_text("import sys\nif sys.argv[1] == 'xrdp-check': sys.exit(75)\n")
        result = self.update("--automatic", expected=75)
        self.assertNotIn("обновлений нет", result.stdout)
        self.assertFalse((self.home / "installed").exists())

    def test_concurrent_update_is_excluded(self):
        state = self.home / '.state/lay'
        state.mkdir(parents=True)
        with (state / 'update.lock').open('w') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            self.assertIn('уже выполняется', self.update('--check', expected=75).stderr)


class KdeTrayConfigTests(unittest.TestCase):
    def test_recent_action_with_invalid_duration_can_be_displayed(self):
        import runpy
        tray = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))
        label = tray['recent_action_label']
        for bad_value in (None, '', 'not measured', {}, float('inf')):
            with self.subTest(value=bad_value):
                action = {'kind': 'auto-replace', 'from': 'from', 'to': 'to',
                          'elapsed_ms': bad_value}
                self.assertEqual('Автозамена: from → to', label(action))
        self.assertEqual('Автозамена: from → to · 12мс', label({
            'kind': 'auto-replace', 'from': 'from', 'to': 'to', 'elapsed_ms': 12}))

    def test_parallel_config_writes_use_distinct_temporary_files(self):
        from concurrent.futures import ThreadPoolExecutor
        import runpy
        from threading import Barrier
        from unittest.mock import patch

        tray = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))
        save = tray['save_config']
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / 'config.json'
            save.__globals__['CONFIG_PATH'] = target
            original = Path.replace
            barrier = Barrier(2, timeout=4)

            def simultaneous_replace(source, destination):
                if destination == target:
                    barrier.wait()
                return original(source, destination)

            configs = [{'marker': 'first'}, {'marker': 'second'}]
            with patch.object(Path, 'replace', simultaneous_replace):
                with ThreadPoolExecutor(max_workers=2) as pool:
                    futures = [pool.submit(save, data) for data in configs]
                    for future in futures:
                        future.result(timeout=6)
            self.assertIn(json.loads(target.read_text()), configs)
            self.assertEqual([target], list(target.parent.iterdir()))

    def test_tray_reads_and_writes_the_config_selected_by_runtime(self):
        with tempfile.TemporaryDirectory(prefix='lay-kde-config-') as directory:
            home = Path(directory)
            default = home / '.config/lay/config.json'
            default.parent.mkdir(parents=True)
            default.write_text('{"typing_assist": false, "preserve": "default"}\n')
            selected = home / 'session/config.json'
            selected.parent.mkdir()
            selected.write_text('{"typing_assist": false, "preserve": "session"}\n')
            for override in [False, True]:
                with self.subTest(override=override):
                    env = dict(os.environ, HOME=str(home))
                    env.pop('LAY_CONFIG_PATH', None)
                    if override:
                        env['LAY_CONFIG_PATH'] = str(selected)
                    other = default if override else selected
                    other_contents = other.read_bytes()
                    code = '''
import runpy, sys
tray = runpy.run_path(sys.argv[1])
cfg = tray['load_config']()
cfg['typing_assist'] = True
tray['save_config'](cfg)
print(tray['CONFIG_PATH'])
'''
                    result = subprocess.run(
                        [sys.executable, '-c', code, str(ROOT / 'scripts/lay-kde-tray.py')],
                        env=env, text=True, capture_output=True, timeout=10)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    target = selected if override else default
                    self.assertEqual(result.stdout.strip(), str(target))
                    saved = json.loads(target.read_text())
                    self.assertTrue(saved['typing_assist'])
                    self.assertEqual(saved['preserve'], 'session' if override else 'default')
                    self.assertEqual(other.read_bytes(), other_contents)


if __name__ == '__main__':
    unittest.main()
