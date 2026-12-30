<script lang="ts">
  import { Check, Download, HardDrive, Plus, Search, Trash2, Type, Upload } from 'lucide-svelte';
  import { toast } from 'svelte-sonner';
  import {
    installedFontsStore,
    publicSettingsStore,
    saveInstalledFonts,
    savePublicDisplaySettings,
  } from '$lib/displaySettings';
  import {
    FONT_CATEGORY_LABELS,
    GOOGLE_FONTS_CATALOG,
    SYSTEM_FONTS,
    deleteFontFiles,
    fontSlug,
    fontStackFor,
    getFontDisplayName,
    installGoogleFontOffline,
    loadGoogleFontStylesheet,
    loadLocalCssStylesheet,
    loadLocalFontFace,
    uploadLocalFontFile,
    type FontCategory,
    type FontEntry,
  } from '$lib/fonts';

  interface Props {
    active?: boolean;
    oncountchange?: (count: number) => void;
  }

  let { active = false, oncountchange }: Props = $props();

  let subTab = $state<'installed' | 'catalog'>('installed');
  let searchQuery = $state('');
  let categoryFilter = $state<FontCategory | 'all'>('all');
  let customFamilyInput = $state('');
  let customCategory = $state<FontCategory>('sans-serif');
  let sampleText = $state('Nenhuma condenação há para quem está em Ti');
  let busyFamily = $state<string | null>(null);
  let isDragging = $state(false);
  let dragDepth = 0;
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let isImportingFiles = $state(false);

  const installedList = $derived($installedFontsStore?.installed ?? []);
  const activeFamily = $derived($publicSettingsStore?.presentation_font_family ?? '');

  const allInstalledWithSystem = $derived<FontEntry[]>([...SYSTEM_FONTS, ...installedList]);

  $effect(() => {
    oncountchange?.(allInstalledWithSystem.length);
  });

  // Na aba Google Fonts, carrega preview remoto enquanto o usuário navega; ao instalar, baixa offline para disco
  $effect(() => {
    if (active && subTab === 'catalog') {
      for (const font of filteredCatalogFonts.slice(0, 32)) {
        if (!isInstalled(font.family)) {
          loadGoogleFontStylesheet(font.family, font.weights);
        }
      }
    }
  });

  function isInstalled(family: string): boolean {
    const target = family.trim().toLowerCase();
    return (
      SYSTEM_FONTS.some((f) => f.family.toLowerCase() === target) ||
      installedList.some((f) => f.family.toLowerCase() === target)
    );
  }

  const normalizedQuery = $derived(searchQuery.trim().toLowerCase());

  const filteredInstalledFonts = $derived(
    allInstalledWithSystem.filter((f) => {
      const catOk = categoryFilter === 'all' || f.category === categoryFilter;
      const qOk =
        !normalizedQuery ||
        getFontDisplayName(f).toLowerCase().includes(normalizedQuery) ||
        f.category.toLowerCase().includes(normalizedQuery);
      return catOk && qOk;
    })
  );

  const filteredCatalogFonts = $derived(
    GOOGLE_FONTS_CATALOG.filter((f) => {
      const catOk = categoryFilter === 'all' || f.category === categoryFilter;
      const qOk = !normalizedQuery || f.family.toLowerCase().includes(normalizedQuery);
      return catOk && qOk;
    })
  );

  async function applyPresentationFont(family: string) {
    if (activeFamily === family) return;
    if (family) {
      const match = installedList.find(
        (f) => f.family.toLowerCase() === family.toLowerCase()
      );
      if (match?.localCssUrl) {
        loadLocalCssStylesheet(fontSlug(match.family || match.id), match.localCssUrl);
      } else if (match?.localFileUrl) {
        loadLocalFontFace(match);
      }
    }
    try {
      await savePublicDisplaySettings({
        ...$publicSettingsStore,
        presentation_font_family: family,
      });
      toast.success(
        family ? `Fonte aplicada: ${family}` : 'Fonte restaurada para o padrão do sistema'
      );
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao aplicar fonte');
    }
  }

  async function installGoogleFont(font: FontEntry, applyAfter = false) {
    if (isInstalled(font.family)) {
      if (applyAfter) await applyPresentationFont(font.family);
      return;
    }
    busyFamily = font.family;
    try {
      // Baixa os arquivos .woff2 + CSS local para funcionar 100% offline!
      const downloaded = await installGoogleFontOffline(font.family, font.weights);
      const entry: FontEntry = {
        ...font,
        localCssUrl: downloaded.css_url,
        files: [...downloaded.files, `${fontSlug(font.family)}.css`],
        offline: true,
      };
      loadLocalCssStylesheet(fontSlug(entry.family), downloaded.css_url);
      const nextInstalled = [...installedList, entry];
      await saveInstalledFonts({
        ...$installedFontsStore,
        installed: nextInstalled,
      });
      if (applyAfter) {
        await applyPresentationFont(entry.family);
      } else {
        toast.success(`Fonte "${entry.family}" instalada localmente (offline)`);
      }
    } catch (err) {
      toast.error(
        err instanceof Error
          ? err.message
          : 'Erro ao baixar fonte do Google Fonts para uso offline'
      );
    } finally {
      busyFamily = null;
    }
  }

  async function uninstallFont(font: FontEntry) {
    if (font.source === 'system') return;
    busyFamily = font.family;
    try {
      await deleteFontFiles(font.files);
      const nextInstalled = installedList.filter((f) => f.id !== font.id);
      await saveInstalledFonts({
        ...$installedFontsStore,
        installed: nextInstalled,
      });
      if (activeFamily.toLowerCase() === font.family.toLowerCase()) {
        await applyPresentationFont('');
      }
      toast.success(`Fonte "${font.family}" removida`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao remover fonte');
    } finally {
      busyFamily = null;
    }
  }

  async function installCustomGoogleFont() {
    const clean = customFamilyInput.trim();
    if (!clean) return;
    const known = GOOGLE_FONTS_CATALOG.find(
      (f) => f.family.toLowerCase() === clean.toLowerCase()
    );
    const entry: FontEntry = known ?? {
      id: `gf-custom-${fontSlug(clean)}`,
      family: clean,
      category: customCategory,
      source: 'google',
      weights: ['400', '600', '700', '900'],
    };
    await installGoogleFont(entry, true);
    customFamilyInput = '';
    subTab = 'installed';
  }

  async function handleImportFiles(fileList: FileList | File[]) {
    const valid = Array.from(fileList).filter((f) =>
      /\.(woff2?|ttf|otf)$/i.test(f.name)
    );
    if (valid.length === 0) {
      toast.error('Solte ou selecione arquivos .ttf, .otf, .woff ou .woff2.');
      return;
    }
    isImportingFiles = true;
    let addedCount = 0;
    const nextList = [...installedList];
    try {
      for (const file of valid) {
        const entry = await uploadLocalFontFile(file, customCategory);
        const idx = nextList.findIndex((f) => f.id === entry.id);
        if (idx >= 0) nextList[idx] = entry;
        else nextList.push(entry);
        addedCount += 1;
      }
      await saveInstalledFonts({
        ...$installedFontsStore,
        installed: nextList,
      });
      subTab = 'installed';
      toast.success(
        addedCount === 1
          ? `Fonte "${valid[0].name}" importada para uso offline`
          : `${addedCount} fontes importadas para uso offline`
      );
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Erro ao importar fontes');
    } finally {
      isImportingFiles = false;
    }
  }

  function handleDragEnter(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    dragDepth += 1;
    isDragging = true;
  }

  function handleDragOver(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  }

  function handleDragLeave() {
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) isDragging = false;
  }

  function handleDrop(e: DragEvent) {
    if (!e.dataTransfer?.files?.length) {
      isDragging = false;
      dragDepth = 0;
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    isDragging = false;
    dragDepth = 0;
    void handleImportFiles(e.dataTransfer.files);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="relative flex flex-col h-full min-h-0 bg-background text-foreground"
  ondragenter={handleDragEnter}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={handleDrop}
>
  {#if isDragging}
    <div class="absolute inset-0 z-30 bg-background/90 border-2 border-dashed border-primary flex flex-col items-center justify-center gap-2 pointer-events-none">
      <Upload size={28} class="text-primary" />
      <p class="text-sm font-bold text-foreground">Solte os arquivos de fonte para instalar offline</p>
      <p class="text-xs text-muted-foreground">Suporta .ttf, .otf, .woff e .woff2</p>
    </div>
  {/if}

  <!-- Barra superior compacta -->
  <div class="flex items-stretch justify-between border-b border-border bg-card shrink-0 flex-wrap">
    <div class="flex items-stretch gap-0 border-r border-border" role="group" aria-label="Origem das fontes">
      <button
        type="button"
        aria-pressed={subTab === 'installed'}
        onclick={() => (subTab = 'installed')}
        class="min-h-8 px-3 text-xs font-semibold rounded-none border-r border-border cursor-pointer transition-colors {subTab === 'installed'
          ? 'bg-primary text-primary-foreground'
          : 'text-muted-foreground hover:text-foreground hover:bg-muted/60'}"
      >
        Instaladas ({allInstalledWithSystem.length})
      </button>
      <button
        type="button"
        aria-pressed={subTab === 'catalog'}
        onclick={() => (subTab = 'catalog')}
        class="min-h-8 px-3 text-xs font-semibold rounded-none cursor-pointer transition-colors {subTab === 'catalog'
          ? 'bg-primary text-primary-foreground'
          : 'text-muted-foreground hover:text-foreground hover:bg-muted/60'}"
      >
        Google Fonts ({GOOGLE_FONTS_CATALOG.length})
      </button>
    </div>

    <div class="relative flex-1 min-w-[160px] flex items-center border-r border-border">
      <Search size={13} class="absolute left-2.5 text-muted-foreground pointer-events-none" />
      <input
        type="search"
        bind:value={searchQuery}
        placeholder="Buscar fonte..."
        aria-label="Buscar fontes por nome"
        class="w-full h-8 pl-8 pr-2.5 bg-transparent text-xs text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring rounded-none"
      />
    </div>

    <div class="hidden xl:flex items-center border-r border-border min-w-[220px]">
      <input
        type="text"
        bind:value={sampleText}
        aria-label="Texto de prévia das fontes"
        placeholder="Texto de prévia..."
        class="w-full h-8 px-2.5 bg-transparent text-xs text-muted-foreground focus:text-foreground focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring rounded-none"
      />
    </div>

    <input
      bind:this={fileInputEl}
      type="file"
      accept=".ttf,.otf,.woff,.woff2"
      multiple
      onchange={(e) => {
        const input = e.currentTarget as HTMLInputElement;
        if (input.files?.length) void handleImportFiles(input.files);
        input.value = '';
      }}
      class="hidden"
    />

    <button
      type="button"
      disabled={isImportingFiles}
      onclick={() => fileInputEl?.click()}
      class="min-h-8 px-3 border-r border-border bg-muted/40 hover:bg-muted text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer rounded-none disabled:opacity-50"
      title="Importar fontes locais (.ttf, .otf, .woff, .woff2)"
    >
      <Upload size={12} />
      <span>{isImportingFiles ? 'Importando...' : 'Importar (.ttf/.woff2)'}</span>
    </button>

    <div class="flex items-center gap-1.5 px-3 text-[11px] text-muted-foreground shrink-0">
      <Type size={12} class="text-primary shrink-0" />
      <span>Ativa:</span>
      <strong class="text-foreground truncate max-w-[130px]">
        {activeFamily || 'Padrão'}
      </strong>
    </div>
  </div>

  <!-- Filtros de Categoria + Instalação manual de Google Font -->
  <div class="flex items-stretch justify-between border-b border-border bg-muted/20 shrink-0 flex-wrap">
    <div class="flex items-stretch gap-0 overflow-x-auto" role="group" aria-label="Filtrar por categoria">
      {#each Object.entries(FONT_CATEGORY_LABELS) as [cat, label] (cat)}
        <button
          type="button"
          aria-pressed={categoryFilter === cat}
          onclick={() => (categoryFilter = cat as FontCategory | 'all')}
          class="min-h-7 px-2.5 text-[11px] font-medium border-r border-border cursor-pointer whitespace-nowrap rounded-none transition-colors {categoryFilter === cat
            ? 'bg-accent text-accent-foreground font-semibold'
            : 'text-muted-foreground hover:text-foreground hover:bg-muted/60'}"
        >
          {label}
        </button>
      {/each}
    </div>

    <form
      onsubmit={(e) => {
        e.preventDefault();
        void installCustomGoogleFont();
      }}
      class="flex items-stretch gap-0 border-l border-border ml-auto"
    >
      <input
        type="text"
        bind:value={customFamilyInput}
        placeholder="Google Font (ex.: Barlow)"
        aria-label="Nome de fonte do Google Fonts para instalar offline"
        class="h-7 w-44 px-2.5 bg-background text-[11px] text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring rounded-none"
      />
      <select
        bind:value={customCategory}
        aria-label="Categoria da fonte personalizada"
        class="h-7 px-2 bg-card border-l border-border text-[11px] text-foreground focus:outline-none rounded-none"
      >
        <option value="sans-serif">Sans</option>
        <option value="serif">Serif</option>
        <option value="display">Display</option>
        <option value="handwriting">Manuscrita</option>
        <option value="monospace">Mono</option>
      </select>
      <button
        type="submit"
        disabled={!customFamilyInput.trim() || busyFamily !== null}
        class="h-7 px-2.5 bg-primary text-primary-foreground text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer disabled:opacity-40 rounded-none border-l border-border"
      >
        <Plus size={12} />
        <span>Instalar</span>
      </button>
    </form>
  </div>

  <!-- Grade Bento flat de previews -->
  <div class="flex-1 overflow-y-auto min-h-0">
    {#if subTab === 'installed'}
      {#if filteredInstalledFonts.length === 0}
        <div class="h-full flex flex-col items-center justify-center p-6 text-center text-muted-foreground gap-2">
          <Type size={24} class="opacity-40" />
          <p class="text-xs">Nenhuma fonte instalada encontrada para esse filtro.</p>
          <p class="text-[11px]">Arraste arquivos .ttf, .otf, .woff ou .woff2 aqui ou explore o Google Fonts.</p>
        </div>
      {:else}
        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-0">
          {#each filteredInstalledFonts as font (font.id)}
            {@const isActive = activeFamily.toLowerCase() === font.family.toLowerCase()}
            {@const displayName = getFontDisplayName(font)}
            {@const stack = fontStackFor(font.family, font.category)}
            {@const isOfflineReady = Boolean(font.offline || font.localCssUrl || font.localFileUrl || font.source === 'system')}
            <div
              class="border-b border-r border-border flex flex-col bg-card transition-colors relative {isActive
                ? 'bg-accent/55 ring-1 ring-inset ring-primary z-10'
                : 'hover:bg-muted/40'}"
            >
              <button
                type="button"
                onclick={() => applyPresentationFont(font.family)}
                aria-pressed={isActive}
                class="flex-1 p-3 text-left flex flex-col justify-between gap-2 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring rounded-none"
                title={`Clique para aplicar "${displayName}" nas apresentações`}
              >
                <div class="flex items-center justify-between gap-2 w-full">
                  <span class="text-xs font-semibold text-foreground truncate">{displayName}</span>
                  <div class="flex items-center gap-1 shrink-0">
                    {#if isOfflineReady}
                      <span
                        class="text-[10px] uppercase tracking-wider px-1 py-0.5 border border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 inline-flex items-center gap-0.5"
                        title="Disponível localmente sem internet"
                      >
                        <HardDrive size={9} />
                        Offline
                      </span>
                    {/if}
                    <span class="text-[10px] uppercase tracking-wider px-1.5 py-0.5 border border-border bg-background/70 text-muted-foreground">
                      {font.source === 'google' ? 'Google' : font.source === 'local' ? 'Local' : 'Sistema'}
                    </span>
                  </div>
                </div>

                <div
                  class="text-lg font-bold leading-snug text-foreground line-clamp-2 min-h-[2.75rem]"
                  style={stack ? `font-family: ${stack};` : ''}
                >
                  {sampleText || 'Nenhuma condenação há para quem está em Ti'}
                </div>

                <div class="flex items-center justify-between text-[11px] text-muted-foreground">
                  <span>{FONT_CATEGORY_LABELS[font.category]}</span>
                  {#if isActive}
                    <span class="inline-flex items-center gap-1 text-primary font-semibold">
                      <Check size={12} />
                      Aplicada
                    </span>
                  {:else}
                    <span>Clique para aplicar</span>
                  {/if}
                </div>
              </button>

              {#if font.source !== 'system'}
                <div class="border-t border-border flex items-stretch gap-0">
                  <button
                    type="button"
                    disabled={busyFamily === font.family}
                    onclick={() => applyPresentationFont(font.family)}
                    class="flex-1 min-h-7 px-2 text-[11px] font-semibold cursor-pointer hover:bg-muted/70 text-foreground rounded-none"
                  >
                    {isActive ? 'Em uso' : 'Usar fonte'}
                  </button>
                  <button
                    type="button"
                    disabled={busyFamily === font.family}
                    onclick={() => uninstallFont(font)}
                    aria-label={`Remover fonte ${font.family}`}
                    title={`Remover fonte ${font.family} e apagar arquivos locais`}
                    class="min-h-7 w-8 border-l border-border inline-flex items-center justify-center text-muted-foreground hover:text-destructive hover:bg-destructive/10 cursor-pointer rounded-none"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else}
      <!-- Catálogo Google Fonts (ao instalar, baixa os .woff2 localmente para uso offline) -->
      {#if filteredCatalogFonts.length === 0}
        <div class="h-full flex flex-col items-center justify-center p-6 text-center text-muted-foreground gap-2">
          <p class="text-xs">Nenhuma fonte encontrada no catálogo rápido.</p>
          <p class="text-[11px]">Use o campo "Google Font" acima para baixar qualquer fonte pelo nome exato.</p>
        </div>
      {:else}
        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-0">
          {#each filteredCatalogFonts as font (font.id)}
            {@const installed = isInstalled(font.family)}
            {@const isActive = activeFamily.toLowerCase() === font.family.toLowerCase()}
            {@const isBusy = busyFamily === font.family}
            {@const stack = fontStackFor(font.family, font.category)}
            <div
              class="border-b border-r border-border flex flex-col bg-card transition-colors relative {isActive
                ? 'bg-accent/55 ring-1 ring-inset ring-primary z-10'
                : 'hover:bg-muted/40'}"
            >
              <div class="flex-1 p-3 flex flex-col justify-between gap-2">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-xs font-semibold text-foreground truncate">{font.family}</span>
                  <span class="text-[11px] text-muted-foreground shrink-0">
                    {FONT_CATEGORY_LABELS[font.category]}
                  </span>
                </div>

                <div
                  class="text-lg font-bold leading-snug text-foreground line-clamp-2 min-h-[2.75rem]"
                  style={stack ? `font-family: ${stack};` : ''}
                >
                  {sampleText || 'Nenhuma condenação há para quem está em Ti'}
                </div>
              </div>

              <div class="border-t border-border flex items-stretch gap-0">
                {#if installed}
                  <button
                    type="button"
                    onclick={() => applyPresentationFont(font.family)}
                    aria-pressed={isActive}
                    class="flex-1 min-h-7 px-2 text-[11px] font-semibold inline-flex items-center justify-center gap-1 cursor-pointer rounded-none {isActive
                      ? 'bg-primary text-primary-foreground'
                      : 'text-foreground hover:bg-muted'}"
                  >
                    <Check size={12} />
                    <span>{isActive ? 'Aplicada' : 'Usar'}</span>
                  </button>
                {:else}
                  <button
                    type="button"
                    disabled={isBusy}
                    onclick={() => installGoogleFont(font, false)}
                    class="flex-1 min-h-7 px-2 text-[11px] font-semibold inline-flex items-center justify-center gap-1 cursor-pointer hover:bg-muted text-foreground rounded-none disabled:opacity-50"
                    title="Baixa os arquivos localmente para funcionar sem internet"
                  >
                    <Download size={12} />
                    <span>{isBusy ? 'Baixando...' : 'Instalar offline'}</span>
                  </button>
                  <button
                    type="button"
                    disabled={isBusy}
                    onclick={() => installGoogleFont(font, true)}
                    class="flex-1 min-h-7 px-2 border-l border-border text-[11px] font-semibold cursor-pointer bg-accent/60 hover:bg-accent text-accent-foreground rounded-none disabled:opacity-50"
                  >
                    Usar agora
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</div>
