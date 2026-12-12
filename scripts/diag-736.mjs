// TEMPORARY (#736): repeat the stopped-seat test on the runner to catch the
// fixture timeout with its diagnostics. Removed before merge.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join, resolve } from 'node:path';

const build = spawnSync('cargo', [
  'test', '--manifest-path', 'src-tauri/Cargo.toml', '--target', 'x86_64-pc-windows-gnu',
  '--lib', '--no-run', '--message-format=json',
], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
const messages = build.stdout.split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line));
const executable = messages.find(m => m.reason === 'compiler-artifact' &&
  m.target.name === 'pullcept_lib' && m.profile.test)?.executable;
const artifactRoot = resolve('.artifacts/native-cli/node_modules');
const nativePackage = '@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe';
const native = [join(artifactRoot, '@openai/codex/node_modules', nativePackage), join(artifactRoot, nativePackage)].find(existsSync);
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
  !/^(CODEX_HOME|OPENAI_API_KEY|CODEX_API_KEY|PULLCEPT_.*)$/i.test(key)));
const tasks = () => spawnSync('tasklist', ['/FO', 'CSV'], { encoding: 'utf8' }).stdout
  .split(/\r?\n/).filter(l => /node|msedge|conhost|codex|cmd\.exe/i.test(l)).join('\n');
console.log('--- processes before\n' + tasks());
const run = (filter, n) => {
  let fail = 0;
  for (let i = 0; i < n; i++) {
    const t0 = Date.now();
    const r = spawnSync(executable, [filter, '--test-threads=1', '--nocapture'], {
      encoding: 'utf8', timeout: 180_000, windowsHide: true, env: { ...env, CODEX_TEST_NATIVE: native },
    });
    const out = (r.stdout ?? '') + (r.stderr ?? '');
    const ok = r.status === 0;
    if (!ok) fail++;
    const ready = out.match(/fixture ready after (\S+)/)?.[1] ?? '-';
    console.log(`${filter} #${i + 1} ${ok ? 'ok' : 'FAIL'} ${Date.now() - t0}ms ready=${ready}`);
    if (!ok) console.log(out);
  }
  console.log(`${filter}: ${fail}/${n} failed`);
};
run('requirements_tests::', 3);
run('stopped_seat_receives_room_input', 25);
console.log('--- processes after\n' + tasks());
process.exitCode = 0;
