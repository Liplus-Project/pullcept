import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const artifactRoot = resolve('.artifacts/native-cli/node_modules');
const nativePackage = '@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe';
const native = process.env.CODEX_TEST_NATIVE ?? [
  join(artifactRoot, '@openai/codex/node_modules', nativePackage),
  join(artifactRoot, nativePackage),
].find(existsSync);
if (!native) throw new Error('Install the pinned @openai/codex fixture first.');

const build = spawnSync('cargo', [
  'test', '--manifest-path', 'src-tauri/Cargo.toml', '--target', 'x86_64-pc-windows-gnu',
  '--lib', '--no-run', '--message-format=json',
], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'],
  env: {...process.env, CARGO_TERM_PROGRESS_WHEN: 'never'} });
if (build.error) throw build.error;
const messages = build.stdout.split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line));
for (const message of messages) {
  if (message.reason === 'compiler-message' && message.message.rendered) {
    process.stderr.write(message.message.rendered);
  }
}
if (build.status !== 0) process.exit(build.status ?? 1);
const executable = messages.find(message => message.reason === 'compiler-artifact' &&
  message.target.name === 'pullcept_lib' && message.profile.test)?.executable;
if (!executable) throw new Error('The Pullcept unit test executable was not built.');

const dependencies = dirname(executable);
copyFileSync(join(dependencies, '..', 'WebView2Loader.dll'), join(dependencies, 'WebView2Loader.dll'));
// Like the native preview harness, the GNU test executable needs Common Controls 6.
writeFileSync(`${executable}.manifest`, `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency></assembly>
`);
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
  !/^(CODEX_HOME|OPENAI_API_KEY|CODEX_API_KEY|PULLCEPT_.*)$/i.test(key)));
const test = spawnSync(executable, ['requirements_tests::', '--test-threads=1'], {
  stdio: 'inherit', timeout: 120_000, windowsHide: true,
  env: {...env, CODEX_TEST_NATIVE: native},
});
if (test.error) throw test.error;
process.exitCode = test.status ?? 1;
// TEMPORARY (#736): repeat the flaky stopped-seat test with diagnostics. Removed before merge.
spawnSync(process.execPath, ['scripts/diag-736.mjs'], { stdio: 'inherit' });
