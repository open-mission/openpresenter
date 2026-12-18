import { readHttpError } from '../media.ts';

export async function request(url: string, init?: RequestInit): Promise<unknown> {
  const res = await fetch(url, init);
  if (!res.ok) {
    if (res.headers.get('content-type')?.includes('application/json')) {
      const error = await res.json().catch(() => null);
      if (typeof error?.message === 'string') throw new Error(error.message);
      throw new Error(`Falha na solicitação (HTTP ${res.status})`);
    }
    throw new Error(await readHttpError(res, 'Falha na solicitação'));
  }
  if (res.status === 204) return;
  return res.json();
}
