<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { isWsConnected } from '$lib/ws';
  import { fetchAuthSession } from '$lib/remoteAuth';
  let { children }: { children: Snippet } = $props();
  let ready = $state(false);
  let allowed = $state(false);
  let enabled = $state(false);
  let key = $state('');
  let error = $state('');
  let busy = $state(false);
  const local = ['localhost', '127.0.0.1', '[::1]'].includes(location.hostname);

  async function check() {
    error = '';
    try {
      const session = await fetchAuthSession();
      enabled = Boolean(session.panel_enabled);
      if (allowed && session.role !== 'admin') {
        location.reload();
        return;
      }
      allowed = session.role === 'admin';
    } catch {
      error = 'Não foi possível consultar a mesa.';
    } finally {
      ready = true;
    }
  }
  onMount(() => {
    void check();
    return isWsConnected.subscribe(connected => {
      if (connected && allowed && !local) void check();
    });
  });

  async function unlock(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    busy = true;
    try {
      const result = await fetch(local ? '/api/auth/local' : '/api/auth/panel', {
        method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(local ? { key } : { pin: key }),
      });
      if (result.status === 429) {
        error = 'Muitas tentativas. Aguarde alguns minutos antes de tentar novamente.';
        return;
      }
      if (!result.ok) throw new Error();
      await check();
    } catch {
      error = local ? 'Não foi possível validar a chave de administração.' : 'Não foi possível entrar. Confira o PIN e a conexão.';
    } finally {
      busy = false;
      key = '';
    }
  }
</script>

{#if allowed}
  {@render children()}
{:else if ready}
  <main class="min-h-dvh grid place-items-center bg-background text-foreground p-5">
    <section class="max-w-md space-y-4 rounded-xl border border-border bg-card p-6 text-sm">
      <h1 class="text-lg font-semibold">Acesso à mesa</h1>
      {#if local || enabled}
        <p>{local ? 'Informe a chave configurada no servidor.' : 'Digite o PIN definido na mesa para abrir o painel neste computador.'}</p>
        <form onsubmit={unlock} class="space-y-3">
          <label for="admin-key" class="block">{local ? 'Chave de administração do contêiner' : 'PIN da mesa'}</label>
          <input id="admin-key" type="password" required autocomplete="off" bind:value={key}
            inputmode={local ? 'text' : 'numeric'} pattern={local ? undefined : '[0-9]{3,12}'}
            maxlength={local ? undefined : 12} class="w-full rounded-md border border-border bg-background p-2" />
          <button class="min-h-10 rounded-md bg-primary text-primary-foreground px-4" disabled={busy}>{local ? 'Autorizar mesa' : 'Entrar na mesa'}</button>
        </form>
      {:else}
        <p>No computador que executa o OpenPresenter, abra <strong>localhost:18080</strong> e defina o PIN em <strong>Configurações → Acesso em rede</strong>.</p>
        <button onclick={check} class="min-h-10 underline">Já configurei o PIN</button>
      {/if}
      <a class="block py-2 underline" href="/remote">Abrir controle remoto do celular</a>
      {#if error}
        <p role="alert" class="text-destructive">{error}</p>
        <button onclick={check} class="min-h-9 underline">Tentar novamente</button>
      {/if}
    </section>
  </main>
{/if}
