import { readHttpError } from './media';
import { parseRawLyrics } from './songParser';
import type { AudioPlaybackState, MediaItem, Slide } from './types';

export const REMOTE_SAFE_DISPATCH_KEY = 'openpresenter:remote-safe-dispatch';

export class HttpStatusError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = 'HttpStatusError';
    this.status = status;
  }
}

export async function parseHttpErrorMessage(res: Response, fallbackError: string): Promise<string> {
  const raw = await readHttpError(res, fallbackError);
  try {
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    const extracted = parsed.error ?? parsed.message ?? parsed.detail;
    if (typeof extracted === 'string' && extracted.trim()) {
      return extracted.trim();
    }
  } catch {
    // Corpo não é JSON; mantém texto normalizado por readHttpError.
  }
  return raw;
}

export async function fetchJsonWithError<T>(
  url: string,
  fallbackError: string,
  init?: RequestInit
): Promise<T> {
  const res = await fetch(url, { credentials: 'same-origin', ...init });
  if (!res.ok) {
    throw new HttpStatusError(await parseHttpErrorMessage(res, fallbackError), res.status);
  }
  return (await res.json()) as T;
}

export async function pairRemoteOperator(
  inputCode: string
): Promise<{ ok: boolean; error?: string; status?: number }> {
  const cleanCode = inputCode.replace(/\D/g, '').trim();
  if (!cleanCode) {
    return { ok: false, error: 'Digite o código de pareamento de 6 dígitos.' };
  }
  if (!/^\d{6}$/.test(cleanCode)) {
    return { ok: false, error: 'O código de pareamento deve conter exatamente 6 dígitos numéricos.' };
  }

  try {
    const res = await fetch('/api/auth/pair', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code: cleanCode }),
    });

    if (!res.ok) {
      const error = await parseHttpErrorMessage(
        res,
        'Código inválido ou expirado. Gere um novo código na tela de compartilhamento da mesa.'
      );
      return { ok: false, error, status: res.status };
    }

    const data = (await res.json()) as { ok?: boolean };
    if (data?.ok !== true) {
      return {
        ok: false,
        error: 'Não foi possível concluir o pareamento. Solicite um novo código na mesa.',
      };
    }

    return { ok: true };
  } catch {
    return {
      ok: false,
      error: 'Servidor da mesa inacessível para validar o código. Verifique a conexão Wi-Fi.',
    };
  }
}

export async function unlockWithMasterPassword(
  password: string
): Promise<{ ok: boolean; error?: string; status?: number }> {
  const clean = password.trim();
  if (clean.length < 4) {
    return { ok: false, error: 'Digite a senha master (mínimo 4 caracteres).' };
  }
  try {
    const res = await fetch('/api/auth/master', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password }),
    });
    if (!res.ok) {
      const error = await parseHttpErrorMessage(
        res,
        'Senha master inválida. Confira nas Configurações → Acesso em rede.'
      );
      return { ok: false, error, status: res.status };
    }
    return { ok: true };
  } catch {
    return {
      ok: false,
      error: 'Servidor da mesa inacessível. Verifique a conexão Wi-Fi.',
    };
  }
}

export async function activateTrustedDevice(
  token: string
): Promise<{ ok: boolean; deviceName?: string }> {
  const clean = token.trim();
  if (clean.length < 32) return { ok: false };
  try {
    const res = await fetch('/api/auth/trusted-device/activate', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token: clean }),
    });
    if (!res.ok) return { ok: false };
    const data = (await res.json()) as { ok?: boolean; device?: { name?: string } };
    return { ok: data?.ok === true, deviceName: data?.device?.name };
  } catch {
    return { ok: false };
  }
}

export function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return 'OP';
  if (parts.length === 1) return parts[0].substring(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

export function formatMediaTime(seconds?: number): string {
  if (!seconds || isNaN(seconds) || seconds < 0) return '00:00';
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export function isSameAudioTrack(
  playback: AudioPlaybackState | null | undefined,
  item: Pick<MediaItem, 'title' | 'artist_or_ref' | 'audio_url'>
): boolean {
  if (!playback) return false;
  if (playback.url && item.audio_url) {
    return playback.url === item.audio_url;
  }
  if (playback.title !== item.title) return false;
  if (playback.artist_or_ref && item.artist_or_ref) {
    return playback.artist_or_ref === item.artist_or_ref;
  }
  return true;
}

export function getStoredSafeDispatch(): boolean {
  if (typeof window === 'undefined') return true;
  const raw = localStorage.getItem(REMOTE_SAFE_DISPATCH_KEY);
  return raw === null ? true : raw !== 'false';
}

export function setStoredSafeDispatch(enabled: boolean): void {
  if (typeof window === 'undefined') return;
  localStorage.setItem(REMOTE_SAFE_DISPATCH_KEY, String(enabled));
}

/**
 * Dispara vibração tátil suave no dispositivo móvel para confirmação física de toques.
 */
export function triggerHaptic(type: 'light' | 'medium' | 'warning' = 'light'): void {
  if (typeof window === 'undefined' || !('vibrate' in navigator)) return;
  try {
    if (type === 'light') {
      navigator.vibrate(12);
    } else if (type === 'medium') {
      navigator.vibrate([18, 20, 18]);
    } else if (type === 'warning') {
      navigator.vibrate([35, 30, 45]);
    }
  } catch {
    // Ignorado em ambientes sem suporte
  }
}

/**
 * Extrai de forma resiliente os slides de uma música retornada pela API ou setlist,
 * suportando `slides`, `lyrics_raw`, `sections` e `lyrics`.
 */
export function extractSongSlides(song: unknown, fallbackId = 'song'): Slide[] {
  if (!song || typeof song !== 'object') return [];

  const candidate = song as {
    id?: string;
    slides?: Slide[];
    lyrics_raw?: string;
    lyrics?: string;
    sections?: Array<{
      label?: string;
      section_type?: string;
      lines?: string[];
    }>;
  };

  const idPrefix = candidate.id || fallbackId;

  // 1. Já possui slides previamente mapeados
  if (Array.isArray(candidate.slides) && candidate.slides.length > 0) {
    return candidate.slides;
  }

  // 2. Possui texto raw em Markdown (lyrics_raw ou lyrics)
  const rawText = candidate.lyrics_raw || candidate.lyrics;
  if (rawText && typeof rawText === 'string' && rawText.trim() !== '') {
    const parsed = parseRawLyrics(rawText);
    if (parsed.slides.length > 0) {
      return parsed.slides.map((s, idx) => ({
        ...s,
        id: s.id || `${idPrefix}-s-${idx}`,
      }));
    }
  }

  // 3. Possui array estruturado de seções
  if (Array.isArray(candidate.sections) && candidate.sections.length > 0) {
    const slides: Slide[] = [];
    let slideIdx = 0;
    for (const sec of candidate.sections) {
      const lines = Array.isArray(sec.lines) ? sec.lines : [];
      if (lines.length > 0) {
        slides.push({
          id: `${idPrefix}-sec-${slideIdx}`,
          label: sec.label || (sec.section_type ? sec.section_type.toUpperCase() : `Estrofe ${slideIdx + 1}`),
          content: lines.join('\n'),
        });
        slideIdx += 1;
      }
    }
    if (slides.length > 0) return slides;
  }

  return [];
}
