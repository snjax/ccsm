import { spawn, type ChildProcess } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Options } from '@wdio/types';

const __dirname = dirname(fileURLToPath(import.meta.url));
const tauriBinary = resolve(__dirname, 'target/debug/ccsm');

let driverProcess: ChildProcess | null = null;
let frontendProcess: ChildProcess | null = null;
let fixtureHome: string | null = null;

function createFixtureHome(): string {
  const home = mkdtempSync(resolve(tmpdir(), 'ccsm-e2e-home-'));
  const projectDir = resolve(home, '.claude/projects/-tmp-project-a');
  mkdirSync(projectDir, { recursive: true });
  writeFileSync(
    resolve(projectDir, 'session-1.jsonl'),
    [
      JSON.stringify({
        type: 'summary',
        summary: 'First session',
        leafUuid: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
      }),
      JSON.stringify({
        type: 'user',
        sessionId: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
        uuid: 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',
        cwd: '/tmp/project-a',
        timestamp: '2026-05-01T10:00:00Z',
        message: { role: 'user', content: 'Hello world.' },
      }),
      JSON.stringify({
        type: 'assistant',
        sessionId: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
        uuid: 'cccccccc-cccc-4ccc-8ccc-cccccccccccc',
        parentUuid: 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',
        cwd: '/tmp/project-a',
        timestamp: '2026-05-01T11:00:00Z',
        message: {
          role: 'assistant',
          model: 'claude-test',
          content: [{ type: 'text', text: 'Hi.' }],
        },
      }),
    ].join('\n') + '\n',
    'utf8',
  );
  return home;
}

export const config: Options.Testrunner = {
  runner: 'local',
  port: 4444,
  hostname: '127.0.0.1',
  path: '/',
  specs: ['./tests/e2e/**/*.spec.ts'],
  maxInstances: 1,
  capabilities: [
    {
      'tauri:options': { application: tauriBinary },
    },
  ],
  framework: 'mocha',
  reporters: ['spec'],
  mochaOpts: { ui: 'bdd', timeout: 60000 },
  logLevel: 'warn',
  bail: 0,
  baseUrl: '',
  waitforTimeout: 10000,
  connectionRetryTimeout: 60000,
  connectionRetryCount: 3,
  onPrepare: () =>
    new Promise<void>((resolveFn, rejectFn) => {
      fixtureHome = createFixtureHome();
      frontendProcess = spawn('pnpm', ['preview', '--host', '127.0.0.1', '--port', '1420'], {
        stdio: 'ignore',
        detached: true,
      });
      frontendProcess.on('error', rejectFn);

      driverProcess = spawn('tauri-driver', [], {
        stdio: 'inherit',
        detached: true,
        env: {
          ...process.env,
          GDK_BACKEND: 'x11',
          HOME: fixtureHome,
          NO_AT_BRIDGE: '1',
          WEBKIT_DISABLE_COMPOSITING_MODE: '1',
        },
      });
      driverProcess.on('error', rejectFn);
      setTimeout(resolveFn, 2500);
    }),
  onComplete: () => {
    if (driverProcess?.pid) {
      try {
        process.kill(-driverProcess.pid, 'SIGTERM');
      } catch {
        driverProcess.kill();
      }
    }
    if (frontendProcess?.pid) {
      try {
        process.kill(-frontendProcess.pid, 'SIGTERM');
      } catch {
        frontendProcess.kill();
      }
    }
    if (fixtureHome) {
      rmSync(fixtureHome, { recursive: true, force: true });
      fixtureHome = null;
    }
  },
  autoCompileOpts: { tsNodeOpts: { transpileOnly: true } },
};
