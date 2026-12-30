<script lang="ts">
  import { AlertTriangle, Eye, EyeOff, Loader2, ShieldCheck } from 'lucide-svelte';
  import RemoteDialog from './RemoteDialog.svelte';
  import { triggerHaptic } from '$lib/remoteData';

  interface Props {
    open: boolean;
    inputPin: string;
    errorMessage: string;
    isVerifying: boolean;
    masterEnabled?: boolean;
    onPinChange: (value: string) => void;
    onSubmit: () => void;
    onSubmitMaster?: (password: string) => void;
    onClose: () => void;
  }

  let {
    open,
    inputPin,
    errorMessage,
    isVerifying,
    masterEnabled = false,
    onPinChange,
    onSubmit,
    onSubmitMaster,
    onClose,
  }: Props = $props();

  let mode = $state<'code' | 'master'>('code');
  let masterPassword = $state('');
  let showPin = $state(false);

  $effect(() => {
    if (!open) {
      mode = 'code';
      masterPassword = '';
      showPin = false;
    }
  });

  function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    triggerHaptic('light');
    if (mode === 'master' && onSubmitMaster) {
      onSubmitMaster(masterPassword);
    } else {
      onSubmit();
    }
  }
</script>

<RemoteDialog
  {open}
  title="Parear Controle ao Vivo"
  description={mode === 'master'
    ? 'Digite a senha master configurada nas Configurações da mesa para liberar o controle da projeção neste aparelho.'
    : 'Insira o código temporário de 6 dígitos gerado na mesa do OpenPresenter para liberar o controle da projeção neste aparelho.'}
  closeLabel="Fechar modal de pareamento"
  onclose={onClose}
>
  <form onsubmit={handleSubmit} class="p-4 space-y-4">
    {#if masterEnabled && onSubmitMaster}
      <div class="grid grid-cols-2 gap-0 border border-border rounded-xl overflow-hidden" role="group" aria-label="Método de liberação">
        <button
          type="button"
          aria-pressed={mode === 'code'}
          onclick={() => (mode = 'code')}
          class="min-h-9 text-xs font-semibold cursor-pointer transition-colors {mode === 'code'
            ? 'bg-emerald-700 text-white'
            : 'bg-background text-muted-foreground hover:text-foreground'}"
        >
          Código (6 dígitos)
        </button>
        <button
          type="button"
          aria-pressed={mode === 'master'}
          onclick={() => (mode = 'master')}
          class="min-h-9 text-xs font-semibold border-l border-border cursor-pointer transition-colors {mode === 'master'
            ? 'bg-emerald-700 text-white'
            : 'bg-background text-muted-foreground hover:text-foreground'}"
        >
          Senha Master
        </button>
      </div>
    {/if}

    <div class="flex items-center gap-2 text-xs text-emerald-800 dark:text-emerald-300 bg-emerald-500/15 border border-emerald-600/35 dark:border-emerald-500/40 rounded-xl p-3">
      <ShieldCheck size={16} class="shrink-0" aria-hidden="true" />
      <span>
        {mode === 'master'
          ? 'Use a senha master da mesa quando estiver longe do computador.'
          : 'Solicite o código temporário exibido no compartilhamento da mesa técnica.'}
      </span>
    </div>

    <div class="space-y-1.5">
      {#if mode === 'master'}
        <label for="remote-unlock-master" class="block text-xs font-semibold text-foreground">
          Senha Master
        </label>
        <div class="relative">
          <input
            id="remote-unlock-master"
            data-autofocus
            type={showPin ? 'text' : 'password'}
            bind:value={masterPassword}
            placeholder="Digite a senha master"
            autocomplete="current-password"
            class="w-full h-12 bg-background border border-border rounded-xl px-4 pr-12 text-center text-base text-foreground placeholder:text-xs focus:outline-none focus:border-ring focus-visible:ring-2 focus-visible:ring-ring"
          />
          <button
            type="button"
            onclick={() => {
              showPin = !showPin;
              triggerHaptic('light');
            }}
            aria-label={showPin ? 'Ocultar senha master' : 'Mostrar senha master'}
            class="h-10 w-10 rounded-lg absolute right-1 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground hover:bg-muted flex items-center justify-center transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
          >
            {#if showPin}
              <EyeOff size={18} aria-hidden="true" />
            {:else}
              <Eye size={18} aria-hidden="true" />
            {/if}
          </button>
        </div>
      {:else}
        <label for="remote-unlock-pin" class="block text-xs font-semibold text-foreground">
          Código de Pareamento (6 dígitos)
        </label>
        <div class="relative">
          <input
            id="remote-unlock-pin"
            data-autofocus
            type={showPin ? 'text' : 'password'}
            inputmode="numeric"
            maxlength="6"
            value={inputPin}
            oninput={(e) => onPinChange(e.currentTarget.value.replace(/\D/g, '').slice(0, 6))}
            placeholder="Digite os 6 dígitos"
            autocomplete="one-time-code"
            class="w-full h-12 bg-background border border-border rounded-xl px-4 pr-12 text-center text-base sm:text-lg tracking-widest text-foreground font-mono placeholder:text-xs placeholder:tracking-normal focus:outline-none focus:border-ring focus-visible:ring-2 focus-visible:ring-ring"
          />
          <button
            type="button"
            onclick={() => {
              showPin = !showPin;
              triggerHaptic('light');
            }}
            aria-label={showPin ? 'Ocultar código de pareamento' : 'Mostrar código de pareamento'}
            class="h-10 w-10 rounded-lg absolute right-1 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground hover:bg-muted flex items-center justify-center transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
          >
            {#if showPin}
              <EyeOff size={18} aria-hidden="true" />
            {:else}
              <Eye size={18} aria-hidden="true" />
            {/if}
          </button>
        </div>
      {/if}

      {#if errorMessage}
        <p
          role="alert"
          class="text-xs text-red-700 dark:text-red-300 flex items-center gap-1.5 pt-1 font-medium"
        >
          <AlertTriangle size={14} aria-hidden="true" />
          <span>{errorMessage}</span>
        </p>
      {/if}
    </div>

    <div class="flex items-center gap-2 pt-1">
      <button
        type="button"
        onclick={onClose}
        disabled={isVerifying}
        class="flex-1 min-h-11 rounded-xl bg-secondary hover:bg-muted border border-border text-foreground text-xs font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer disabled:opacity-50"
      >
        Cancelar
      </button>
      <button
        type="submit"
        disabled={isVerifying}
        class="flex-1 min-h-11 rounded-xl bg-emerald-700 hover:bg-emerald-800 disabled:opacity-50 text-white text-xs font-bold flex items-center justify-center gap-2 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring cursor-pointer"
      >
        {#if isVerifying}
          <Loader2 size={15} class="animate-spin" aria-hidden="true" />
        {/if}
        <span>{mode === 'master' ? 'Desbloquear' : 'Parear e Liberar'}</span>
      </button>
    </div>
  </form>
</RemoteDialog>
