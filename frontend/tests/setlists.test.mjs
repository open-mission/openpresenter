import test from 'node:test';
import assert from 'node:assert/strict';
import { createSetlistController } from '../src/lib/api/setlists.ts';

const summary = { id: 'a', title: 'A', item_count: 0, updated_at: '', is_active: true };
function setup(t, fetch) {
  t.mock.method(globalThis, 'fetch', fetch);
  const updates = [], errors = [];
  const controller = createSetlistController(items => updates.push(items), error => errors.push(error));
  return { controller, updates, errors };
}

test('a leitura mais recente prevalece mesmo se o transporte ignorar cancelamento', async t => {
  const resolvers = [];
  const { controller, updates } = setup(t, () => new Promise(resolve => resolvers.push(resolve)));
  const first = controller.refresh();
  const last = controller.refresh();
  resolvers[1](Response.json([summary]));
  await last;
  resolvers[0](Response.json([]));
  await first;
  assert.deepEqual(updates, [[summary]]);
});

test('exclusão confirmada recarrega sem segunda ativação', async t => {
  const calls = [];
  const { controller, updates } = setup(t, (url, init) => {
    calls.push([url, init.method ?? 'GET']);
    return init.method === 'DELETE' ? new Response(null, { status: 204 }) : Response.json([summary]);
  });
  await controller.remove('b');
  assert.deepEqual(calls, [['/api/setlists/b', 'DELETE'], ['/api/setlists', 'GET']]);
  assert.deepEqual(updates, [[summary]]);
});

test('falhas de mutação preservam a seleção e não repetem requisições', async t => {
  const responses = [
    () => new Response('Última setlist', {status:409}),
    () => Response.json({code:'database_unavailable',message:'Banco indisponível.',request_id:2},{status:503}),
    () => { throw new Error('offline'); },
  ];
  const { controller, updates } = setup(t, () => responses.shift()());
  await assert.rejects(controller.remove('a'), /Última setlist/);
  await assert.rejects(controller.activate('b'), /Banco indisponível/);
  await assert.rejects(controller.remove('a'), /offline/);
  assert.equal(fetch.mock.callCount(),3);
  assert.deepEqual(updates, []);
});

test('respostas inválidas não apagam a programação', async t => {
  const { controller, updates, errors } = setup(t, () => Response.json([{}]));
  await controller.refresh();
  assert.deepEqual(updates, []);
  assert.match(errors[0], /inválida/);
});
