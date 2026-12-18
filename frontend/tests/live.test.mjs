import test from 'node:test';
import assert from 'node:assert/strict';
import { createLiveDispatcher } from '../src/lib/api/live.ts';

test('uma seleção e uma parada usam somente o socket aberto', async t => {
  const http = t.mock.method(globalThis, 'fetch', async () => Response.json({}));
  const sent = [];
  const dispatch = createLiveDispatcher(msg => { sent.push(msg.type); return true; }, assert.fail);
  await Promise.all([dispatch({type:'select_slide'}, '/live', 'seleção'), dispatch({type:'stop_presentation'}, '/stop', 'parada')]);
  assert.deepEqual(sent, ['select_slide','stop_presentation']);
  assert.equal(http.mock.callCount(),0);
});

test('HTTP mantém a ordem e uma falha não repete o gesto', async t => {
  const sent = [], failures = [];
  let release;
  t.mock.method(globalThis, 'fetch', async (url, init) => {
    sent.push([url,init.body]);
    if(url === '/live') await new Promise(resolve => { release = resolve; });
    if(url === '/stop') throw new Error('offline');
    return Response.json({});
  });
  const dispatch = createLiveDispatcher(() => false, label => failures.push(label));
  const select = dispatch({type:'select_slide',payload:{slide_index:1}}, '/live', 'seleção');
  const stop = dispatch({type:'stop_presentation'}, '/stop', 'parada');
  assert.equal(sent.length,1);
  release();
  await Promise.all([select, stop]);
  assert.deepEqual(sent,[['/live','{"slide_index":1}'],['/stop',undefined]]);
  assert.deepEqual(failures,['parada']);
});
