<script lang="ts">
  import { onMount } from 'svelte';
  import { fetchAuthSession } from '$lib/remoteAuth';
  import type { AuthSessionResponse, NetworkInfoResponse } from '$lib/types';

  let session = $state<AuthSessionResponse>();
  let address = $state('');
  let pin = $state('');
  let repeat = $state('');
  let busy = $state(false);
  let removing = $state(false);
  let error = $state('');
  let notice = $state('');

  onMount(() => {
    void fetchAuthSession().then(value => {
      session = value;
      if (value.local_admin) void loadAddress();
    })
      .catch(() => { error = 'Não foi possível consultar a mesa.'; });
  });

  async function loadAddress() {
    try {
      const response = await fetch('/api/system/network-info');
      if (!response.ok) return;
      const info: NetworkInfoResponse = await response.json();
      const ip = info.lan_ip || info.local_ip;
      if (ip && !['127.0.0.1', '0.0.0.0'].includes(ip)) {
        address = `${location.protocol}//${ip}:${info.port}`;
      }
    } catch {
      // A configuração do PIN também funciona sem detecção do IP.
    }
  }

  async function save(action: 'save' | 'remove' | 'logout') {
    if (busy || !session) return;
    error = notice = '';
    if (action === 'save' && pin !== repeat) {
      error = 'Os PINs precisam ser iguais.';
      return;
    }
    busy = true;
    try {
      const logout = action === 'logout';
      const response = await fetch(logout ? '/api/auth/logout' : '/api/auth/panel-pin', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: logout ? undefined : JSON.stringify({ pin: action === 'remove' ? '' : pin }),
      });
      if (!response.ok) throw new Error();
      if (logout) { location.reload(); return; }
      session.panel_enabled = action === 'save';
      pin = repeat = '';
      removing = false;
      notice = session.panel_enabled ? 'PIN salvo. Use o novo PIN nos outros computadores.' : 'Acesso à mesa em rede desativado.';
    } catch {
      error = 'Não foi possível atualizar o acesso. Confira a conexão.';
    } finally { busy = false; }
  }
</script>

<section class="max-w-lg space-y-4 text-sm text-foreground">
  <h3 class="font-semibold">Mesa em outros computadores</h3>
  {#if session?.local_admin}
    <p>No outro computador, abra {#if address}<strong class="select-all font-mono">{address}</strong>{:else}o IP deste computador na porta {location.port || 'padrão'}{/if} no navegador. O controle do celular continua usando o código de pareamento.</p>
    <p class="font-medium">{session.panel_enabled ? 'Acesso por PIN ativado' : 'Acesso por PIN desativado'}</p>
    <form class="space-y-3" onsubmit={(event) => { event.preventDefault(); void save('save'); }}>
      <p id="pin-help" class="text-muted-foreground">Use de 3 a 12 dígitos. Prefira pelo menos 6 e use apenas em uma rede confiável. Trocar o PIN desconecta as outras mesas.</p>
      <label class="block" for="panel-pin">Novo PIN da mesa</label>
      <input id="panel-pin" aria-describedby="pin-help" class="w-full rounded-md border border-border bg-background p-2" type="password" inputmode="numeric" autocomplete="new-password" pattern={'[0-9]{3,12}'} maxlength="12" required bind:value={pin} />
      <label class="block" for="panel-repeat">Confirmar PIN</label>
      <input id="panel-repeat" class="w-full rounded-md border border-border bg-background p-2" type="password" inputmode="numeric" autocomplete="new-password" pattern={'[0-9]{3,12}'} maxlength="12" required bind:value={repeat} />
      <button class="min-h-10 rounded-md bg-primary text-primary-foreground px-4" disabled={busy}>Salvar PIN</button>
    </form>
    {#if session.panel_enabled}
      {#if removing}
        <p>Desconectar as outras mesas e impedir novos acessos por PIN?</p>
        <button class="min-h-9 px-3" onclick={() => removing = false}>Cancelar</button>
        <button class="min-h-9 text-destructive" disabled={busy} onclick={() => save('remove')}>Confirmar desativação</button>
      {:else}
        <button class="min-h-9 text-destructive" disabled={busy} onclick={() => removing = true}>Desativar acesso por PIN</button>
      {/if}
    {/if}
  {:else if session}
    <p>Para trocar o PIN, abra as configurações no computador que executa o OpenPresenter.</p>
    <button class="min-h-10 rounded-md border border-border px-4" disabled={busy} onclick={() => save('logout')}>Sair da mesa neste computador</button>
  {/if}
  <p role="status">{notice}</p>
  {#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
</section>
