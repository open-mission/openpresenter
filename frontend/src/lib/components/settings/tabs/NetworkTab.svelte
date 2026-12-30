<script lang="ts">
  import { onMount } from 'svelte';
  import QRCode from 'qrcode';
  import {
    Check,
    Copy,
    KeyRound,
    Monitor,
    Plus,
    ShieldCheck,
    Smartphone,
    Trash2,
    X,
  } from 'lucide-svelte';
  import { fetchAuthSession } from '$lib/remoteAuth';
  import type {
    AuthSessionResponse,
    NetworkInfoResponse,
    TrustedDeviceSummary,
  } from '$lib/types';

  let session = $state<AuthSessionResponse>();
  let address = $state('');
  let pin = $state('');
  let repeat = $state('');
  let busy = $state(false);
  let removing = $state(false);
  let error = $state('');
  let notice = $state('');

  // Senha Master do Controle Remoto
  let masterPass = $state('');
  let masterRepeat = $state('');
  let masterBusy = $state(false);
  let masterRemoving = $state(false);
  let masterNotice = $state('');
  let masterError = $state('');

  // Aparelhos Seguros (sem QR code após pareamento inicial)
  let devices = $state<TrustedDeviceSummary[]>([]);
  let newDeviceName = $state('');
  let deviceBusy = $state(false);
  let deviceError = $state('');
  let deviceNotice = $state('');
  let newlyCreatedLink = $state<{
    name: string;
    url: string;
    qrDataUrl: string;
  } | null>(null);
  let copiedLink = $state(false);

  const baseUrl = $derived(address || `${location.protocol}//${location.host}`);

  onMount(() => {
    void fetchAuthSession()
      .then((value) => {
        session = value;
        if (value.local_admin) {
          void loadAddress();
          void loadTrustedDevices();
        }
      })
      .catch(() => {
        error = 'Não foi possível consultar a mesa.';
      });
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
      // A configuração também funciona sem detecção do IP.
    }
  }

  async function loadTrustedDevices() {
    try {
      const res = await fetch('/api/auth/trusted-devices');
      if (!res.ok) return;
      devices = await res.json();
    } catch {
      deviceError = 'Não foi possível listar aparelhos seguros.';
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
      const response = await fetch(
        logout ? '/api/auth/logout' : '/api/auth/panel-pin',
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: logout
            ? undefined
            : JSON.stringify({ pin: action === 'remove' ? '' : pin }),
        }
      );
      if (!response.ok) throw new Error();
      if (logout) {
        location.reload();
        return;
      }
      session.panel_enabled = action === 'save';
      pin = repeat = '';
      removing = false;
      notice = session.panel_enabled
        ? 'PIN salvo. Use o novo PIN nos outros computadores.'
        : 'Acesso à mesa em rede desativado.';
    } catch {
      error = 'Não foi possível atualizar o acesso. Confira a conexão.';
    } finally {
      busy = false;
    }
  }

  async function saveMasterPassword(action: 'save' | 'remove') {
    if (masterBusy || !session) return;
    masterError = masterNotice = '';
    if (action === 'save') {
      if (masterPass.length < 4) {
        masterError = 'Use pelo menos 4 caracteres para a senha master.';
        return;
      }
      if (masterPass !== masterRepeat) {
        masterError = 'As senhas master precisam ser iguais.';
        return;
      }
    }
    masterBusy = true;
    try {
      const res = await fetch('/api/auth/master-password', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          password: action === 'remove' ? '' : masterPass,
        }),
      });
      if (!res.ok) throw new Error();
      session.master_enabled = action === 'save';
      masterPass = masterRepeat = '';
      masterRemoving = false;
      masterNotice = session.master_enabled
        ? 'Senha master salva. Agora você pode destravar o controle remoto de qualquer lugar.'
        : 'Senha master removida.';
    } catch {
      masterError = 'Não foi possível salvar a senha master.';
    } finally {
      masterBusy = false;
    }
  }

  async function createTrustedDevice(e: SubmitEvent) {
    e.preventDefault();
    const clean = newDeviceName.trim();
    if (!clean || deviceBusy) return;
    deviceError = deviceNotice = '';
    deviceBusy = true;
    try {
      const res = await fetch('/api/auth/trusted-devices', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name: clean }),
      });
      if (!res.ok) throw new Error();
      const data: {
        device: TrustedDeviceSummary;
        token: string;
        pairing_path: string;
      } = await res.json();
      const fullUrl = `${baseUrl}${data.pairing_path}`;
      const qrDataUrl = await QRCode.toDataURL(fullUrl, {
        width: 220,
        margin: 1,
      });
      newlyCreatedLink = {
        name: data.device.name,
        url: fullUrl,
        qrDataUrl,
      };
      copiedLink = false;
      newDeviceName = '';
      devices = [...devices, data.device];
      deviceNotice = `Aparelho "${data.device.name}" cadastrado. Escaneie o QR code ou abra o link uma única vez neste aparelho.`;
    } catch {
      deviceError = 'Não foi possível cadastrar o aparelho seguro.';
    } finally {
      deviceBusy = false;
    }
  }

  async function revokeDevice(device: TrustedDeviceSummary) {
    if (deviceBusy) return;
    deviceError = deviceNotice = '';
    deviceBusy = true;
    try {
      const res = await fetch(
        `/api/auth/trusted-devices/${encodeURIComponent(device.id)}`,
        { method: 'DELETE' }
      );
      if (!res.ok) throw new Error();
      devices = devices.filter((d) => d.id !== device.id);
      deviceNotice = `Acesso de "${device.name}" revogado.`;
    } catch {
      deviceError = 'Não foi possível revogar o aparelho.';
    } finally {
      deviceBusy = false;
    }
  }

  async function copyPairingUrl() {
    if (!newlyCreatedLink) return;
    try {
      await navigator.clipboard.writeText(newlyCreatedLink.url);
      copiedLink = true;
      setTimeout(() => (copiedLink = false), 2000);
    } catch {
      deviceError = 'Não foi possível copiar automaticamente. Selecione e copie o link.';
    }
  }

  function formatDate(iso: string | null): string {
    if (!iso) return 'Ainda não usado';
    try {
      return new Intl.DateTimeFormat('pt-BR', {
        day: '2-digit',
        month: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
      }).format(new Date(iso));
    } catch {
      return iso;
    }
  }
</script>

<div class="grid grid-cols-1 lg:grid-cols-12 gap-0 border border-border bg-card rounded-none text-sm text-foreground">
  <!-- Bloco 1: PIN da Mesa em outros computadores -->
  <section class="lg:col-span-6 p-4 border-b lg:border-r border-border space-y-3">
    <div class="flex items-center justify-between gap-2">
      <h3 class="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5">
        <Monitor size={14} class="text-primary" />
        Mesa em outros computadores
      </h3>
      {#if session}
        <span class="text-[11px] px-1.5 py-0.5 border border-border {session.panel_enabled ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40' : 'text-muted-foreground'}">
          {session.panel_enabled ? 'PIN ativo' : 'Desativado'}
        </span>
      {/if}
    </div>

    {#if session?.local_admin}
      <p class="text-xs text-muted-foreground leading-relaxed">
        No outro computador, abra {#if address}<strong class="select-all font-mono text-foreground">{address}</strong>{:else}o IP deste computador na porta {location.port || 'padrão'}{/if} no navegador.
      </p>

      <form
        class="space-y-2.5"
        onsubmit={(event) => {
          event.preventDefault();
          void save('save');
        }}
      >
        <p id="pin-help" class="text-[11px] text-muted-foreground">
          Use de 3 a 12 dígitos. Trocar o PIN desconecta as outras mesas.
        </p>
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-0 border border-border">
          <input
            id="panel-pin"
            aria-label="Novo PIN da mesa"
            aria-describedby="pin-help"
            placeholder="Novo PIN"
            class="w-full h-9 px-3 bg-background text-xs rounded-none focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring"
            type="password"
            inputmode="numeric"
            autocomplete="new-password"
            pattern={'[0-9]{3,12}'}
            maxlength="12"
            required
            bind:value={pin}
          />
          <input
            id="panel-repeat"
            aria-label="Confirmar PIN"
            placeholder="Confirmar PIN"
            class="w-full h-9 px-3 bg-background border-t sm:border-t-0 sm:border-l border-border text-xs rounded-none focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring"
            type="password"
            inputmode="numeric"
            autocomplete="new-password"
            pattern={'[0-9]{3,12}'}
            maxlength="12"
            required
            bind:value={repeat}
          />
        </div>
        <div class="flex items-center gap-0 border border-border w-fit">
          <button
            class="min-h-8 px-3 bg-primary text-primary-foreground text-xs font-semibold cursor-pointer rounded-none disabled:opacity-50"
            disabled={busy}
          >
            Salvar PIN
          </button>
          {#if session.panel_enabled}
            {#if removing}
              <button
                type="button"
                class="min-h-8 px-3 border-l border-border text-xs cursor-pointer hover:bg-muted rounded-none"
                onclick={() => (removing = false)}
              >
                Cancelar
              </button>
              <button
                type="button"
                class="min-h-8 px-3 border-l border-border text-xs font-semibold text-destructive hover:bg-destructive/10 cursor-pointer rounded-none"
                disabled={busy}
                onclick={() => save('remove')}
              >
                Confirmar desativação
              </button>
            {:else}
              <button
                type="button"
                class="min-h-8 px-3 border-l border-border text-xs text-destructive hover:bg-destructive/10 cursor-pointer rounded-none"
                disabled={busy}
                onclick={() => (removing = true)}
              >
                Desativar PIN
              </button>
            {/if}
          {/if}
        </div>
      </form>
    {:else if session}
      <p class="text-xs text-muted-foreground">
        Para trocar o PIN ou gerenciar aparelhos seguros, abra as configurações no computador que executa o OpenPresenter.
      </p>
      <button
        class="min-h-9 border border-border px-4 text-xs font-semibold cursor-pointer rounded-none"
        disabled={busy}
        onclick={() => save('logout')}
      >
        Sair da mesa neste computador
      </button>
    {/if}
    {#if notice}<p role="status" class="text-xs text-emerald-700 dark:text-emerald-300">{notice}</p>{/if}
    {#if error}<p role="alert" class="text-xs text-destructive">{error}</p>{/if}
  </section>

  <!-- Bloco 2: Senha Master do Controle Remoto -->
  <section class="lg:col-span-6 p-4 border-b border-border space-y-3">
    <div class="flex items-center justify-between gap-2">
      <h3 class="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5">
        <KeyRound size={14} class="text-amber-600 dark:text-amber-400" />
        Senha Master do Remote
      </h3>
      {#if session}
        <span class="text-[11px] px-1.5 py-0.5 border border-border {session.master_enabled ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40' : 'text-muted-foreground'}">
          {session.master_enabled ? 'Ativa' : 'Não definida'}
        </span>
      {/if}
    </div>

    <p class="text-xs text-muted-foreground leading-relaxed">
      Permite liberar o controle remoto ao vivo mesmo longe do computador, sem precisar gerar QR code ou código temporário de 6 dígitos.
    </p>

    {#if session?.local_admin}
      <form
        class="space-y-2.5"
        onsubmit={(e) => {
          e.preventDefault();
          void saveMasterPassword('save');
        }}
      >
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-0 border border-border">
          <input
            id="master-pass"
            type="password"
            aria-label="Nova senha master"
            placeholder="Nova senha master (mín. 4)"
            autocomplete="new-password"
            minlength="4"
            maxlength="64"
            required
            bind:value={masterPass}
            class="w-full h-9 px-3 bg-background text-xs rounded-none focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring"
          />
          <input
            id="master-pass-repeat"
            type="password"
            aria-label="Confirmar senha master"
            placeholder="Confirmar senha master"
            autocomplete="new-password"
            minlength="4"
            maxlength="64"
            required
            bind:value={masterRepeat}
            class="w-full h-9 px-3 bg-background border-t sm:border-t-0 sm:border-l border-border text-xs rounded-none focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring"
          />
        </div>

        <div class="flex items-center gap-0 border border-border w-fit">
          <button
            type="submit"
            disabled={masterBusy}
            class="min-h-8 px-3 bg-primary text-primary-foreground text-xs font-semibold cursor-pointer rounded-none disabled:opacity-50"
          >
            {session.master_enabled ? 'Atualizar Senha Master' : 'Salvar Senha Master'}
          </button>
          {#if session.master_enabled}
            {#if masterRemoving}
              <button
                type="button"
                class="min-h-8 px-3 border-l border-border text-xs cursor-pointer hover:bg-muted rounded-none"
                onclick={() => (masterRemoving = false)}
              >
                Cancelar
              </button>
              <button
                type="button"
                class="min-h-8 px-3 border-l border-border text-xs font-semibold text-destructive hover:bg-destructive/10 cursor-pointer rounded-none"
                disabled={masterBusy}
                onclick={() => saveMasterPassword('remove')}
              >
                Confirmar remoção
              </button>
            {:else}
              <button
                type="button"
                class="min-h-8 px-3 border-l border-border text-xs text-destructive hover:bg-destructive/10 cursor-pointer rounded-none"
                disabled={masterBusy}
                onclick={() => (masterRemoving = true)}
              >
                Remover
              </button>
            {/if}
          {/if}
        </div>
      </form>
    {:else}
      <p class="text-xs text-muted-foreground">
        Configure a senha master diretamente no computador principal da mesa.
      </p>
    {/if}
    {#if masterNotice}<p role="status" class="text-xs text-emerald-700 dark:text-emerald-300">{masterNotice}</p>{/if}
    {#if masterError}<p role="alert" class="text-xs text-destructive">{masterError}</p>{/if}
  </section>

  <!-- Bloco 3: Aparelhos Seguros (Acesso Direto sem QR Code) -->
  {#if session?.local_admin}
    <section class="lg:col-span-12 p-4 space-y-4">
      <div class="flex items-start justify-between gap-3 flex-wrap">
        <div>
          <h3 class="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5">
            <ShieldCheck size={14} class="text-emerald-600 dark:text-emerald-400" />
            Aparelhos Seguros (Remote sem QR Code)
          </h3>
          <p class="text-xs text-muted-foreground mt-1">
            Autorize celulares ou tablets de confiança uma única vez. Ao abrir o remote novamente, o acesso ao vivo é liberado automaticamente — mesmo após reiniciar o servidor.
          </p>
        </div>

        <form
          onsubmit={createTrustedDevice}
          class="flex items-stretch gap-0 border border-border"
        >
          <input
            type="text"
            bind:value={newDeviceName}
            maxlength="64"
            placeholder="Ex.: iPhone do Pastor"
            aria-label="Nome do aparelho seguro"
            class="h-8 w-52 px-3 bg-background text-xs rounded-none focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring"
          />
          <button
            type="submit"
            disabled={!newDeviceName.trim() || deviceBusy}
            class="h-8 px-3 bg-primary text-primary-foreground text-xs font-semibold inline-flex items-center gap-1 cursor-pointer rounded-none disabled:opacity-40 border-l border-border"
          >
            <Plus size={13} />
            <span>Adicionar aparelho</span>
          </button>
        </form>
      </div>

      {#if newlyCreatedLink}
        <div class="border border-emerald-500/50 bg-emerald-500/5 p-4 flex flex-col sm:flex-row items-center gap-4">
          <img
            src={newlyCreatedLink.qrDataUrl}
            alt={`QR Code para ativar ${newlyCreatedLink.name}`}
            class="w-36 h-36 bg-white p-1 border border-border shrink-0"
          />
          <div class="flex-1 min-w-0 space-y-2">
            <div class="flex items-center justify-between gap-2">
              <p class="text-xs font-bold text-foreground">
                Ativar "{newlyCreatedLink.name}" (exibido uma única vez)
              </p>
              <button
                type="button"
                onclick={() => (newlyCreatedLink = null)}
                aria-label="Fechar QR code"
                class="w-7 h-7 border border-border hover:bg-muted inline-flex items-center justify-center cursor-pointer rounded-none"
              >
                <X size={13} />
              </button>
            </div>
            <p class="text-xs text-muted-foreground">
              Escaneie o QR code no celular/tablet ou envie o link abaixo. Depois de abrir uma vez, esse aparelho não pedirá mais QR code nem PIN.
            </p>
            <div class="flex items-stretch gap-0 border border-border">
              <input
                type="text"
                readonly
                value={newlyCreatedLink.url}
                aria-label="Link de ativação do aparelho seguro"
                class="flex-1 h-8 px-2.5 bg-background font-mono text-[11px] rounded-none select-all"
              />
              <button
                type="button"
                onclick={copyPairingUrl}
                class="h-8 px-3 border-l border-border bg-muted/60 hover:bg-muted text-xs font-semibold inline-flex items-center gap-1 cursor-pointer rounded-none shrink-0"
              >
                {#if copiedLink}<Check size={12} /><span>Copiado</span>{:else}<Copy size={12} /><span>Copiar</span>{/if}
              </button>
            </div>
          </div>
        </div>
      {/if}

      {#if devices.length === 0}
        <div class="border border-border bg-muted/15 p-4 text-xs text-muted-foreground flex items-center gap-2">
          <Smartphone size={16} class="opacity-50 shrink-0" />
          <span>Nenhum aparelho seguro cadastrado ainda.</span>
        </div>
      {:else}
        <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-0 border-t border-l border-border">
          {#each devices as dev (dev.id)}
            <div class="border-r border-b border-border bg-background/60 p-3 flex items-center justify-between gap-2">
              <div class="min-w-0">
                <p class="text-xs font-semibold text-foreground truncate flex items-center gap-1.5">
                  <Smartphone size={13} class="text-emerald-600 dark:text-emerald-400 shrink-0" />
                  <span class="truncate">{dev.name}</span>
                </p>
                <p class="text-[11px] text-muted-foreground mt-0.5">
                  Último uso: {formatDate(dev.last_used_at)}
                </p>
              </div>
              <button
                type="button"
                disabled={deviceBusy}
                onclick={() => revokeDevice(dev)}
                class="min-h-7 px-2.5 border border-border text-[11px] font-semibold text-destructive hover:bg-destructive/10 inline-flex items-center gap-1 cursor-pointer rounded-none shrink-0 disabled:opacity-50"
                title={`Revogar acesso de ${dev.name}`}
              >
                <Trash2 size={12} />
                <span>Revogar</span>
              </button>
            </div>
          {/each}
        </div>
      {/if}

      {#if deviceNotice}<p role="status" class="text-xs text-emerald-700 dark:text-emerald-300">{deviceNotice}</p>{/if}
      {#if deviceError}<p role="alert" class="text-xs text-destructive">{deviceError}</p>{/if}
    </section>
  {/if}
</div>
