<script lang="ts">
  import { onDestroy } from 'svelte';
  import { Check, Sparkles } from 'lucide-svelte';
  import { cn } from '$lib/utils';
  import { TimerEditorController } from './timer-editor/controller.svelte';
  import TimerEditorHeader from './timer-editor/TimerEditorHeader.svelte';
  import TimerDurationSelector from './timer-editor/TimerDurationSelector.svelte';
  import TimerSubtitleField from './timer-editor/TimerSubtitleField.svelte';
  import TimerAdvancedOptions from './timer-editor/TimerAdvancedOptions.svelte';
  import TimerEditorFooter from './timer-editor/TimerEditorFooter.svelte';
  import PublicPreviewBox from './PublicPreviewBox.svelte';
  import { encodeBackground, getAllBackgrounds, resolveBackground } from '$lib/backgrounds';
  import { backgroundStylesStore, churchBrandStore, publicSettingsStore } from '$lib/displaySettings';
  import { presentationState } from '$lib/ws';
  import type { MediaItem } from '$lib/types';
  import type { TimerEditorModalProps } from './timer-editor/types';

  let {
    open = false,
    initialItem = null,
    onclose,
    onsave,
    onaddtosetlist,
  }: TimerEditorModalProps = $props();

  const controller = new TimerEditorController({
    onclose: () => onclose(),
    onsave: (item) => onsave(item),
    onaddtosetlist: (item) => onaddtosetlist?.(item),
  });

  const allBackgrounds = $derived(getAllBackgrounds($backgroundStylesStore));
  const previewMedia = $derived<MediaItem>({
    id: 'timer-preview',
    title: controller.title || 'Contagem Regressiva',
    kind: 'timer',
    slides: [
      {
        id: 'timer-preview-slide',
        label: 'Contagem Regressiva',
        content: String(Math.max(1, controller.totalDurationSeconds)),
        lower_content: controller.subtitle,
      },
    ],
    lower_image_url: controller.backgroundUrl || undefined,
  });
  const effectiveWallpaperPath = $derived(
    controller.backgroundUrl || $presentationState.wallpaper_path || ''
  );
  const resolvedPreviewBg = $derived(
    resolveBackground(effectiveWallpaperPath, $backgroundStylesStore)
  );

  $effect(() => {
    controller.syncOpen(open, initialItem);
  });

  onDestroy(() => {
    controller.restoreFocus();
  });
</script>

{#if open}
  <div
    data-flat-dialog="true"
    role="presentation"
    class="fixed inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-xs animate-in fade-in duration-150 {controller.isMaximized
      ? 'p-0'
      : 'p-4'}"
    onclick={() => controller.close()}
  >
    <div
      bind:this={controller.dialogEl}
      role="dialog"
      aria-modal="true"
      aria-labelledby="timer-editor-title"
      aria-describedby="timer-editor-desc"
      tabindex="-1"
      onkeydown={(e) => controller.handleKeydown(e)}
      onclick={(e) => e.stopPropagation()}
      class={cn(
        'bg-card border border-border shadow-2xl flex flex-col text-card-foreground select-none overflow-hidden transition-all duration-150 focus:outline-none rounded-none',
        controller.isMaximized
          ? 'w-full h-full border-0'
          : 'w-full max-w-5xl max-h-[90vh]'
      )}
    >
      <!-- Cabeçalho -->
      <TimerEditorHeader
        isMaximized={controller.isMaximized}
        isEditing={controller.isEditing}
        ontogglemaximized={() => controller.toggleMaximized()}
        onclose={() => controller.close()}
      />

      <!-- Bento Grid: Controles à Esquerda / Preview + Fundos à Direita -->
      <div class="grid grid-cols-1 lg:grid-cols-12 gap-0 overflow-y-auto flex-1 min-h-0">
        <!-- Coluna Esquerda: Configurações do Timer -->
        <div class="lg:col-span-5 lg:border-r border-border flex flex-col overflow-y-auto">
          <div class="p-4 border-b border-border">
            <label
              for="timer-title"
              class="block text-[11px] font-bold text-muted-foreground uppercase tracking-wider mb-1.5"
            >
              Título / Identificação do Timer
            </label>
            <input
              id="timer-title"
              type="text"
              bind:value={controller.title}
              placeholder="Ex.: Contagem Regressiva — Início do Culto"
              class="w-full h-10 px-3.5 bg-background border border-border rounded-none text-xs text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-2 focus:ring-ring focus:border-amber-500 transition-colors"
            />
          </div>

          <div class="p-4 border-b border-border">
            <TimerDurationSelector
              formattedTime={controller.formattedDisplayTime}
              minutes={controller.minutes}
              seconds={controller.seconds}
              onselectpreset={(m, s) => controller.applyPreset(m, s)}
              onupdateminutes={(m) => controller.updateMinutes(m)}
              onupdateseconds={(s) => controller.updateSeconds(s)}
            />
          </div>

          <div class="p-4 border-b border-border">
            <TimerSubtitleField
              subtitle={controller.subtitle}
              onupdatesubtitle={(val) => (controller.subtitle = val)}
            />
          </div>

          <div class="p-4">
            <TimerAdvancedOptions
              allowOvertime={controller.allowOvertime}
              ontoggleovertime={() => controller.toggleOvertime()}
            />
          </div>
        </div>

        <!-- Coluna Direita: Prévia Real + Seletor de Fundo -->
        <div class="lg:col-span-7 flex flex-col min-h-0 overflow-y-auto bg-muted/15">
          <div class="border-b border-border">
            <div class="px-4 py-2 border-b border-border bg-card flex items-center justify-between text-xs font-semibold">
              <span>Prévia ao Vivo (Tela Pública)</span>
              <span class="text-[11px] font-mono text-muted-foreground">
                {controller.backgroundUrl ? 'Fundo personalizado' : 'Fundo padrão da setlist'}
              </span>
            </div>
            <PublicPreviewBox
              publicSettings={$publicSettingsStore}
              churchBrand={$churchBrandStore}
              activeSlide={previewMedia.slides[0]}
              activeMedia={previewMedia}
              displayMode="live"
              wallpaperPath={effectiveWallpaperPath}
              wallpaperMode={$presentationState.wallpaper_mode}
              resolvedWallpaper={resolvedPreviewBg}
              timer={{
                running: false,
                duration_seconds: Math.max(1, controller.totalDurationSeconds),
                remaining_seconds: Math.max(1, controller.totalDurationSeconds),
                label: controller.title,
                stage_message: controller.subtitle,
              }}
            />
          </div>

          <!-- Seletor de Fundo (Presets e Gradientes) -->
          <div class="flex flex-col">
            <div class="px-4 py-2.5 border-b border-border bg-card flex items-center justify-between gap-2">
              <span class="text-xs font-semibold text-foreground flex items-center gap-1.5">
                <Sparkles size={13} class="text-amber-600 dark:text-amber-400" />
                Fundo do Cronômetro
              </span>
              {#if controller.backgroundUrl}
                <button
                  type="button"
                  onclick={() => (controller.backgroundUrl = '')}
                  class="text-[11px] text-muted-foreground hover:text-foreground cursor-pointer underline"
                >
                  Usar padrão da setlist
                </button>
              {/if}
            </div>

            <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-0">
              <button
                type="button"
                onclick={() => (controller.backgroundUrl = '')}
                aria-pressed={!controller.backgroundUrl}
                class="aspect-video border border-border bg-background flex flex-col items-center justify-center gap-1 text-[11px] font-semibold cursor-pointer relative transition-colors hover:bg-muted/60 {!controller.backgroundUrl ? 'z-10 border-primary ring-1 ring-inset ring-primary text-primary' : 'text-muted-foreground'}"
              >
                <span>Padrão</span>
                <span class="text-[10px] opacity-75">Da setlist</span>
              </button>

              {#each allBackgrounds as preset (preset.id)}
                {@const encoded = encodeBackground(preset)}
                {@const isSelected = controller.backgroundUrl === encoded}
                <button
                  type="button"
                  onclick={() => (controller.backgroundUrl = encoded)}
                  aria-pressed={isSelected}
                  title={preset.name}
                  class="aspect-video border border-border relative overflow-hidden cursor-pointer group focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring {isSelected ? 'z-10 border-primary ring-1 ring-inset ring-primary' : ''}"
                >
                  <div
                    class="absolute inset-0 w-full h-full {preset.animationClass || ''}"
                    style="background: {preset.style};"
                  ></div>
                  <div class="absolute inset-x-0 bottom-0 bg-black/65 px-1.5 py-0.5 text-[11px] text-white font-medium truncate text-left">
                    {preset.name}
                  </div>
                  {#if isSelected}
                    <span class="absolute top-1 right-1 w-5 h-5 bg-primary text-primary-foreground flex items-center justify-center">
                      <Check size={12} />
                    </span>
                  {/if}
                </button>
              {/each}
            </div>
          </div>
        </div>
      </div>

      <!-- Rodapé com Ações -->
      <TimerEditorFooter
        hasAddToSetlist={Boolean(onaddtosetlist)}
        oncancel={() => controller.close()}
        onsave={() => controller.saveOnly()}
        onsaveandadd={() => controller.saveAndAddToSetlist()}
      />
    </div>
  </div>
{/if}
