import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import ts from 'typescript';
import { writable, get } from 'svelte/store';

const source = readFileSync(new URL('../src/lib/ws.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});

function setup() {
  const sent = [];
  const posts = [];
  const api = {};
  class Socket {
    static OPEN = 1;
    readyState = 1;
    constructor() { api.socket = this; }
    send(data) { sent.push(JSON.parse(data)); }
    close() {}
  }
  runInNewContext(outputText, {
    exports: api,
    require: () => ({ writable }),
    window: { location: { protocol: 'http:', host: 'localhost' } },
    WebSocket: Socket,
    fetch: async (url) => { posts.push(url); return { ok: true }; },
  });
  api.initWebSocket();
  return { api, sent, posts };
}

test('cada comando usa um transporte, inclusive com WebSocket indisponível', () => {
  const { api, sent, posts } = setup();
  function dispatch() {
    api.selectSlide('song', 1);
    api.setDisplayMode('blackout');
    api.stopPresentation();
    api.setPresentationWallpaper('bg');
    api.startTimer();
    api.pauseTimer();
    api.resetTimer();
    api.setTimer(30);
    api.setTimerOvertime(true);
    api.quickPresentMedia({ id: 'quick' });
    api.setStageMessage('teste');
    api.updateAudioPlayback(true, 0, 90, 'teste');
    api.clearAudioPlayback();
  }
  dispatch();
  assert.equal(sent.length, 13);
  assert.equal(posts.length, 0);
  api.socket.send = () => { throw new Error('offline'); };
  dispatch();
  assert.equal(posts.length, 13);
  api.closeWebSocket();
  dispatch();
  assert.equal(posts.length, 26);
  assert.equal(sent.length, 13);
});

test('pulso do timer preserva a apresentação atual', () => {
  const { api } = setup();
  const before = get(api.presentationState);
  const timer = { ...before.timer, remaining_seconds: 42 };
  api.socket.onmessage({ data: JSON.stringify({ type: 'timer_updated', payload: { timer } }) });
  const after = get(api.presentationState);
  assert.equal(after.timer.remaining_seconds, 42);
  assert.deepEqual({ ...after, timer: before.timer }, { ...before });
});
