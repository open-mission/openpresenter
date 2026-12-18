import type {
  AuthSessionResponse,
  AuthSessionRole,
  RemoteAuthSession,
  TeamMember,
} from '$lib/types';
import { writable } from 'svelte/store';
import { HttpStatusError, fetchJsonWithError, parseHttpErrorMessage } from '$lib/remoteData';

const LEGACY_STORAGE_KEY = 'openpresenter:remote-auth-session';
const LEGACY_OPERATOR_UNLOCKED_KEY = 'openpresenter:remote-operator-unlocked';

function purgeLegacyStorage(): void {
  if (typeof window === 'undefined') return;
  try {
    localStorage.removeItem(LEGACY_STORAGE_KEY);
    localStorage.removeItem(LEGACY_OPERATOR_UNLOCKED_KEY);
  } catch {
    // Ignorado quando storage estiver bloqueado
  }
}

export const remoteAuthStore = writable<RemoteAuthSession | null>(null);
export const remoteOperatorUnlockedStore = writable<boolean>(false);
export const remoteSessionCheckedStore = writable<boolean>(false);

export function saveRemoteSession(
  member: TeamMember,
  authRole: AuthSessionRole = 'member'
): RemoteAuthSession {
  const session: RemoteAuthSession = {
    member_id: member.id,
    name: member.name,
    role: member.role,
    auth_role: authRole,
    // Perfis de membro nunca concedem controle remoto sem pareamento explícito.
    can_control_remote: false,
    color: member.color,
    department_ids: member.department_ids || member.departments || [],
    logged_at: Date.now(),
  };
  purgeLegacyStorage();
  remoteAuthStore.set(session);
  return session;
}

export function createGuestOperatorSession(
  authRole: 'operator' | 'admin' = 'operator'
): RemoteAuthSession {
  const session: RemoteAuthSession = {
    member_id: 'operator-guest',
    name: authRole === 'admin' ? 'Administrador da Mesa' : 'Operador da Mesa',
    role: 'leader',
    auth_role: authRole,
    can_control_remote: true,
    color: '#047857',
    department_ids: ['projecao'],
    logged_at: Date.now(),
  };
  purgeLegacyStorage();
  remoteAuthStore.set(session);
  remoteOperatorUnlockedStore.set(true);
  return session;
}

export function clearRemoteSession(): void {
  purgeLegacyStorage();
  remoteAuthStore.set(null);
  remoteOperatorUnlockedStore.set(false);
}

export function setOperatorUnlocked(unlocked: boolean): void {
  purgeLegacyStorage();
  remoteOperatorUnlockedStore.set(unlocked);
}

export async function fetchAuthSession(signal?: AbortSignal): Promise<AuthSessionResponse> {
  const res = await fetch('/api/auth/session', {
    credentials: 'same-origin',
    cache: 'no-store',
    signal,
  });

  if (res.status === 401) {
    return { role: 'anonymous', member_id: null };
  }

  if (!res.ok) {
    throw new HttpStatusError(
      await parseHttpErrorMessage(res, 'Não foi possível verificar a sessão atual.'),
      res.status
    );
  }

  return (await res.json()) as AuthSessionResponse;
}

export async function loginWithMember(memberId: string, pin: string): Promise<TeamMember> {
  const res = await fetch('/api/auth/member', {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ id: memberId, pin }),
  });

  if (!res.ok) {
    throw new HttpStatusError(
      await parseHttpErrorMessage(res, 'Não foi possível validar o acesso do voluntário.'),
      res.status
    );
  }

  const member = (await res.json()) as TeamMember;
  saveRemoteSession(member, 'member');
  setOperatorUnlocked(false);
  remoteSessionCheckedStore.set(true);
  return member;
}

export async function logoutRemoteSession(): Promise<void> {
  try {
    await fetch('/api/auth/logout', {
      method: 'POST',
      credentials: 'same-origin',
    });
  } catch {
    // Mesmo offline, garante limpeza da sessão local em memória.
  } finally {
    clearRemoteSession();
    remoteSessionCheckedStore.set(true);
  }
}

export interface RestoreSessionResult {
  authenticated: boolean;
  session: AuthSessionResponse | null;
  networkError?: boolean;
}

export async function restoreRemoteSession(options?: {
  signal?: AbortSignal;
  preserveLocalLock?: boolean;
}): Promise<RestoreSessionResult> {
  purgeLegacyStorage();

  try {
    const serverSession = await fetchAuthSession(options?.signal);

    if (serverSession.role === 'anonymous' || serverSession.role === 'viewer') {
      clearRemoteSession();
      remoteSessionCheckedStore.set(true);
      return { authenticated: false, session: serverSession };
    }

    const isElevated = serverSession.role === 'operator' || serverSession.role === 'admin';

    if (serverSession.member_id) {
      const members = await fetchJsonWithError<TeamMember[]>(
        '/api/auth/members',
        'Não foi possível carregar os perfis de voluntários.',
        { signal: options?.signal }
      );
      const matched = members.find((m) => m.id === serverSession.member_id && m.is_active);

      if (matched) {
        saveRemoteSession(matched, serverSession.role);
        if (isElevated) {
          if (!options?.preserveLocalLock) {
            setOperatorUnlocked(true);
          }
        } else {
          setOperatorUnlocked(false);
        }
        remoteSessionCheckedStore.set(true);
        return { authenticated: true, session: serverSession };
      }

      if (!isElevated) {
        await logoutRemoteSession();
        return { authenticated: false, session: null };
      }

      createGuestOperatorSession(serverSession.role as 'operator' | 'admin');
      remoteSessionCheckedStore.set(true);
      return { authenticated: true, session: serverSession };
    }

    if (serverSession.role === 'operator' || serverSession.role === 'admin') {
      createGuestOperatorSession(serverSession.role);
      remoteSessionCheckedStore.set(true);
      return { authenticated: true, session: serverSession };
    }

    clearRemoteSession();
    remoteSessionCheckedStore.set(true);
    return { authenticated: false, session: null };
  } catch {
    remoteSessionCheckedStore.set(true);
    return { authenticated: false, session: null, networkError: true };
  }
}
