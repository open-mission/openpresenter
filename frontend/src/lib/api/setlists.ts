import { request } from './http.ts';
import type { Setlist, SetlistSummary } from '../types';

const base = '/api/setlists';
const path = (id: string) => `${base}/${encodeURIComponent(id)}`;

function hasIdentity(value: unknown): value is Pick<Setlist, 'id' | 'title' | 'is_active'> {
  return !!value && typeof value === 'object' && 'id' in value && typeof value.id === 'string'
    && 'title' in value && typeof value.title === 'string'
    && 'is_active' in value && typeof value.is_active === 'boolean';
}

export async function getSetlist(id: string): Promise<Setlist> {
  const data = await request(path(id));
  if (!hasIdentity(data) || data.id !== id || !('items' in data) || !Array.isArray(data.items)) {
    throw new Error('O servidor devolveu uma setlist inválida.');
  }
  return data as Setlist;
}

export function createSetlistController(
  update: (items: SetlistSummary[]) => void,
  report: (message: string | null) => void,
) {
  let pending: AbortController | undefined;
  function cancel() {
    pending?.abort();
    pending = undefined;
  }
  async function refresh() {
    cancel();
    const current = new AbortController();
    pending = current;
    try {
      const data = await request(base, { signal: current.signal });
      if (current.signal.aborted) return;
      if (!Array.isArray(data) || !data.every(item => hasIdentity(item)
        && 'item_count' in item && Number.isInteger(item.item_count)
        && 'updated_at' in item && typeof item.updated_at === 'string')) {
        throw new Error('O servidor devolveu uma lista inválida.');
      }
      update(data);
      report(null);
    } catch (error) {
      if (!current.signal.aborted) report(error instanceof Error ? error.message : 'Erro ao carregar setlists.');
    } finally {
      if (pending === current) pending = undefined;
    }
  }
  async function mutate(url: string, method: 'POST' | 'DELETE') {
    cancel();
    await request(url, { method });
    await refresh();
  }
  return {
    refresh, cancel,
    activate: (id: string) => mutate(path(id) + '/active', 'POST'),
    remove: (id: string) => mutate(path(id), 'DELETE'),
  };
}
