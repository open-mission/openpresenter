<script lang="ts">
  import { onDestroy } from 'svelte';
  let code = $state('');
  let busy = $state(false);
  let error = $state('');
  let notice = $state('');
  let confirm = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(timer));

  async function issue(action: 'code' | 'revoke') {
    if (busy) return;
    busy = true;
    error = notice = code = '';
    confirm = false;
    clearTimeout(timer);
    try {
      const response = await fetch('/api/auth/' + action, { method: 'POST' });
      if (!response.ok) throw new Error();
      if (action === 'code') {
        code = (await response.json()).code;
        timer = setTimeout(() => { code = ''; notice = 'Código expirado.'; }, 300000);
      } else {
        notice = 'Sessões remotas encerradas e códigos cancelados.';
      }
    } catch {
      error = 'Não foi possível atualizar o acesso. Verifique a conexão com a mesa.';
    } finally {
      busy = false;
    }
  }
</script>

<div class="mx-4 mt-3 rounded-lg border border-border bg-muted/40 p-3 space-y-2 text-xs">
  <p class="font-semibold">Autorizar um controle remoto</p>
  <p class="text-muted-foreground">No celular, abra o link abaixo e informe o código. Cada código vale por 5 minutos e funciona uma vez.</p>
  <div aria-live="polite">
    {#if code}<output class="block text-center text-2xl font-mono tracking-widest">{code}</output>{/if}
    {notice}
  </div>
  {#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
  <div class="flex flex-wrap gap-2">
    {#if confirm}
      <p class="w-full">Encerrar todas as sessões remotas? As saídas continuarão exibindo a apresentação.</p>
      <button class="rounded-md border border-border px-3 min-h-9" onclick={() => confirm = false}>Cancelar</button>
      <button class="rounded-md text-destructive border border-destructive px-3 min-h-9" onclick={() => issue('revoke')}>Confirmar revogação</button>
    {:else}
      <button disabled={busy} class="rounded-md bg-primary text-primary-foreground px-3 min-h-9" onclick={() => issue('code')}>{code ? 'Substituir código' : 'Gerar código'}</button>
      <button disabled={busy} class="rounded-md border border-border px-3 min-h-9" onclick={() => confirm = true}>Revogar acessos</button>
    {/if}
  </div>
</div>
