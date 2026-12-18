<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { fetchAuthSession } from '$lib/remoteAuth';
  let { children }: { children: Snippet } = $props();
  let ready = $state(false);
  let allowed = $state(false);
  let key = $state('');
  let error = $state('');
  let busy = $state(false);
  const local = ['localhost', '127.0.0.1', '[::1]'].includes(location.hostname);

  async function check() {
    error = '';
    try {
      allowed = (await fetchAuthSession()).role === 'admin';
    } catch {
      error = 'Não foi possível consultar a mesa.';
    } finally {
      ready = true;
    }
  }
  onMount(() => { void check(); });

  async function unlock(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    try {
      const result = await fetch('/api/auth/local', {
        method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }),
      });
      if (!result.ok) throw new Error();
      await check();
    } catch {
      error = 'Não foi possível validar a chave de administração.';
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
      <p>Abra a mesa no computador que executa o OpenPresenter. Para operar pelo celular, solicite um código de pareamento.</p>
      <a class="inline-flex min-h-10 items-center underline" href="/remote">Abrir controle remoto</a>
      {#if local}
        <form onsubmit={unlock} class="space-y-3">
          <label for="admin-key" class="block">Chave de administração do contêiner</label>
          <input id="admin-key" type="password" required autocomplete="off" bind:value={key} class="w-full rounded-md border border-border bg-background p-2" />
          <button class="min-h-10 rounded-md bg-primary text-primary-foreground px-4" disabled={busy}>Autorizar mesa</button>
        </form>
      {/if}
      {#if error}
        <p role="alert" class="text-destructive">{error}</p>
        <button onclick={check} class="min-h-9 underline">Tentar novamente</button>
      {/if}
    </section>
  </main>
{/if}
