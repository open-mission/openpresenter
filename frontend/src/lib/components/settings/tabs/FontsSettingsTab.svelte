<script lang="ts">
  import { Check, Globe, HardDrive, Trash2, Type, Upload } from 'lucide-svelte';
  import { toast } from 'svelte-sonner';
  import {
    installedFontsStore,
    publicSettingsStore,
    saveInstalledFonts,
    savePublicDisplaySettings,
  } from '$lib/displaySettings';
  import {
    DEFAULT_FONT_PROVIDERS,
    FONT_CATEGORY_LABELS,
    SYSTEM_FONTS,
    deleteFontFiles,
    fontStackFor,
    getFontDisplayName,
    uploadLocalFontFile,
    type FontCategory,
    type FontEntry,
    type FontProviderConfig,
  } from '$lib/fonts';

  let fileInputEl = $state<HTMLInputElement | null>(null);
  let isUploading = $state(false);
  let isDragging = $state(false);
  let uploadCategory = $state<FontCategory>('sans-serif');
  let busyId = $state<string | null>(null);

  const installedList = $derived($installedFontsStore?.installed ?? []);
  const providers = $derived<FontProviderConfig[]>(
    $installedFontsStore?.providers?.length
      ? $installedFontsStore.providers
      : DEFAULT_FONT_PROVIDERS
  );
  const activeFamily = $derived($publicSettingsStore?.presentation_font_family ?? '');

  async function applyFont(family: string) {
    try {
      await savePublicDisplaySettings({
        ...$publicSettingsStore,
        presentation_font_family: family,
      });
      toast.success(
        family ? `Fonte ativa: ${family}` : 'Fonte restaurada para o padrão do sistema'
      );
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao aplicar fonte');
    }
  }

  async function removeFont(font: FontEntry) {
    busyId = font.id;
    try {
      await deleteFontFiles(font.files);
      const next = installedList.filter((f) => f.id !== font.id);
      await saveInstalledFonts({
        ...$installedFontsStore,
        installed: next,
        providers,
      });
      if (activeFamily.toLowerCase() === font.family.toLowerCase()) {
        await applyFont('');
      }
      toast.success(`Fonte "${font.family}" removida`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao remover fonte');
    } finally {
      busyId = null;
    }
  }

  async function toggleProvider(id: string) {
    const nextProviders = providers.map((p) =>
      p.id === id && p.available ? { ...p, enabled: !p.enabled } : p
    );
    try {
      await saveInstalledFonts({
        ...$installedFontsStore,
        installed: installedList,
        providers: nextProviders,
      });
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao salvar provedor');
    }
  }

  async function handleFiles(fileList: FileList | File[]) {
    const valid = Array.from(fileList).filter((f) => /\.(woff2?|ttf|otf)$/i.test(f.name));
    if (valid.length === 0) {
      toast.error('Selecione ou solte arquivos .ttf, .otf, .woff ou .woff2.');
      return;
    }
    isUploading = true;
    const next = [...installedList];
    try {
      for (const file of valid) {
        const entry = await uploadLocalFontFile(file, uploadCategory);
        const idx = next.findIndex((f) => f.id === entry.id);
        if (idx >= 0) next[idx] = entry;
        else next.push(entry);
      }
      await saveInstalledFonts({
        ...$installedFontsStore,
        installed: next,
        providers,
      });
      toast.success(`${valid.length} fonte(s) importada(s) para uso offline`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao importar fontes');
    } finally {
      isUploading = false;
    }
  }
</script>

<div class="flex flex-col gap-0 border border-border bg-card rounded-none">
  <!-- Cabeçalho -->
  <div class="p-4 border-b border-border flex items-start justify-between gap-4 flex-wrap">
    <div>
      <h3 class="text-sm font-bold text-foreground flex items-center gap-2">
        <Type size={16} class="text-primary" />
        Fontes & Provedores
      </h3>
      <p class="text-xs text-muted-foreground mt-1">
        Gerencie fontes instaladas offline e configure os provedores remotos de download.
      </p>
    </div>
    <div class="text-xs border border-border px-2.5 py-1.5 bg-background text-muted-foreground">
      Ativa: <strong class="text-foreground">{activeFamily || 'Padrão do Sistema'}</strong>
    </div>
  </div>

  <!-- Bento Grid: Importação Local + Provedores -->
  <div class="grid grid-cols-1 lg:grid-cols-12 gap-0 border-b border-border">
    <!-- Importação de fontes locais -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="lg:col-span-6 p-4 border-b lg:border-b-0 lg:border-r border-border flex flex-col gap-3 transition-colors {isDragging ? 'bg-primary/10 ring-1 ring-inset ring-primary' : ''}"
      ondragenter={(e) => {
        if (!e.dataTransfer?.types.includes('Files')) return;
        e.preventDefault();
        isDragging = true;
      }}
      ondragover={(e) => {
        if (!e.dataTransfer?.types.includes('Files')) return;
        e.preventDefault();
      }}
      ondragleave={() => (isDragging = false)}
      ondrop={(e) => {
        if (!e.dataTransfer?.files?.length) {
          isDragging = false;
          return;
        }
        e.preventDefault();
        isDragging = false;
        void handleFiles(e.dataTransfer.files);
      }}
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-bold uppercase tracking-wider text-muted-foreground">
          Importar Fontes Locais (Offline)
        </span>
        <select
          bind:value={uploadCategory}
          aria-label="Categoria padrão ao importar"
          class="h-7 px-2 border border-border bg-background text-xs rounded-none"
        >
          <option value="sans-serif">Sans</option>
          <option value="serif">Serif</option>
          <option value="display">Display</option>
          <option value="handwriting">Manuscrita</option>
          <option value="monospace">Mono</option>
        </select>
      </div>

      <input
        bind:this={fileInputEl}
        type="file"
        accept=".ttf,.otf,.woff,.woff2"
        multiple
        class="hidden"
        onchange={(e) => {
          const input = e.currentTarget as HTMLInputElement;
          if (input.files?.length) void handleFiles(input.files);
          input.value = '';
        }}
      />

      <button
        type="button"
        disabled={isUploading}
        onclick={() => fileInputEl?.click()}
        class="w-full min-h-24 border border-dashed border-border bg-background/60 hover:bg-muted/50 flex flex-col items-center justify-center gap-1.5 cursor-pointer rounded-none disabled:opacity-50"
      >
        <Upload size={18} class="text-primary" />
        <span class="text-xs font-semibold text-foreground">
          {isUploading ? 'Importando...' : 'Clique ou arraste arquivos .ttf, .otf, .woff ou .woff2'}
        </span>
        <span class="text-[11px] text-muted-foreground">
          Armazenadas localmente na pasta de mídias do app
        </span>
      </button>
    </div>

    <!-- Provedores de Fontes -->
    <div class="lg:col-span-6 flex flex-col">
      <div class="px-4 py-2.5 border-b border-border bg-muted/20">
        <span class="text-xs font-bold uppercase tracking-wider text-muted-foreground flex items-center gap-1.5">
          <Globe size={13} />
          Provedores de Fontes
        </span>
      </div>
      {#each providers as provider (provider.id)}
        <div class="px-4 py-3 border-b last:border-b-0 border-border flex items-center justify-between gap-3">
          <div class="min-w-0">
            <div class="flex items-center gap-2">
              <span class="text-xs font-semibold text-foreground">{provider.name}</span>
              {#if !provider.available}
                <span class="text-[11px] px-1.5 py-0.5 border border-border text-muted-foreground">
                  Em breve
                </span>
              {/if}
            </div>
            <p class="text-[11px] text-muted-foreground mt-0.5">{provider.description}</p>
          </div>
          <button
            type="button"
            disabled={!provider.available}
            aria-pressed={provider.enabled}
            onclick={() => toggleProvider(provider.id)}
            class="min-h-7 px-3 border border-border text-xs font-semibold cursor-pointer rounded-none shrink-0 disabled:opacity-40 disabled:cursor-not-allowed {provider.enabled
              ? 'bg-primary text-primary-foreground'
              : 'bg-background text-muted-foreground hover:text-foreground'}"
          >
            {provider.enabled ? 'Ativo' : 'Desativado'}
          </button>
        </div>
      {/each}
    </div>
  </div>

  <!-- Fontes Instaladas -->
  <div class="px-4 py-2.5 border-b border-border bg-muted/20 flex items-center justify-between">
    <span class="text-xs font-bold uppercase tracking-wider text-muted-foreground">
      Fontes Instaladas ({SYSTEM_FONTS.length + installedList.length})
    </span>
    <span class="text-[11px] text-muted-foreground inline-flex items-center gap-1">
      <HardDrive size={11} />
      Todas funcionam 100% offline
    </span>
  </div>

  <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-0">
    {#each [...SYSTEM_FONTS, ...installedList] as font (font.id)}
      {@const isActive = activeFamily.toLowerCase() === font.family.toLowerCase()}
      {@const displayName = getFontDisplayName(font)}
      {@const stack = fontStackFor(font.family, font.category)}
      <div class="border-b border-r border-border flex flex-col bg-card {isActive ? 'ring-1 ring-inset ring-primary bg-accent/40 z-10' : ''}">
        <div class="p-3 flex flex-col gap-1.5 flex-1">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-semibold text-foreground truncate">{displayName}</span>
            <span class="text-[11px] px-1.5 py-0.5 border border-border text-muted-foreground shrink-0">
              {font.source === 'google' ? 'Google (Offline)' : font.source === 'local' ? 'Local' : 'Sistema'}
            </span>
          </div>
          <p class="text-base font-bold text-foreground truncate" style={stack ? `font-family: ${stack};` : ''}>
            Nenhuma condenação há
          </p>
          <span class="text-[11px] text-muted-foreground">{FONT_CATEGORY_LABELS[font.category]}</span>
        </div>

        <div class="border-t border-border flex items-stretch gap-0">
          <button
            type="button"
            onclick={() => applyFont(font.family)}
            aria-pressed={isActive}
            class="flex-1 min-h-7 px-2 text-[11px] font-semibold inline-flex items-center justify-center gap-1 cursor-pointer rounded-none {isActive ? 'bg-primary text-primary-foreground' : 'hover:bg-muted text-foreground'}"
          >
            {#if isActive}<Check size={12} />{/if}
            <span>{isActive ? 'Ativa' : 'Aplicar'}</span>
          </button>
          {#if font.source !== 'system'}
            <button
              type="button"
              disabled={busyId === font.id}
              onclick={() => removeFont(font)}
              aria-label={`Remover fonte ${font.family}`}
              class="min-h-7 w-8 border-l border-border inline-flex items-center justify-center text-muted-foreground hover:text-destructive hover:bg-destructive/10 cursor-pointer rounded-none"
            >
              <Trash2 size={12} />
            </button>
          {/if}
        </div>
      </div>
    {/each}
  </div>
</div>
