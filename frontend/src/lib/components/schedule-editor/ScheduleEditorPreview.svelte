<script lang="ts">
  import { Eye, MonitorPlay, Tv } from 'lucide-svelte';
  import PublicPreviewBox from '../PublicPreviewBox.svelte';
  import StagePreviewBox from '../StagePreviewBox.svelte';
  import {
    publicSettingsStore,
    churchBrandStore,
    stageSettingsStore,
  } from '$lib/displaySettings';
  import { presentationState } from '$lib/ws';
  import type { MediaItem, ScheduleEvent, Slide } from '$lib/types';

  interface Props {
    events: ScheduleEvent[];
    selectedIndex: number;
    activeEvent?: ScheduleEvent;
  }

  let { events, selectedIndex, activeEvent }: Props = $props();

  let previewMode = $state<'both' | 'public' | 'stage'>('both');

  function toSlide(ev?: ScheduleEvent): Slide | undefined {
    if (!ev) return undefined;
    const parts: string[] = [];
    if (ev.time?.trim()) parts.push(ev.time.trim());
    parts.push(ev.title?.trim() || 'Nome do Culto');
    if (ev.details?.trim()) parts.push(ev.details.trim());
    return {
      id: ev.id,
      label: ev.dayOrDate?.trim() || 'Agenda',
      content: parts.join('\n'),
      align_h: 'center',
      align_v: 'center',
      lower_content: ev.publicImageUrl?.trim() || undefined,
    };
  }

  const previewSlide = $derived(toSlide(activeEvent));
  const previewNextSlide = $derived(toSlide(events[selectedIndex + 1]));
  const previewMedia = $derived<MediaItem | undefined>(
    previewSlide
      ? {
          id: 'schedule-preview',
          title: 'Agenda',
          kind: 'schedule',
          slides: [previewSlide],
        }
      : undefined
  );
</script>

<div class="border border-border bg-card flex flex-col sticky top-0 select-none rounded-none overflow-hidden">
  <!-- Cabeçalho com seletor Public / Stage / Ambos -->
  <div class="flex items-stretch justify-between border-b border-border h-9 bg-muted/30">
    <span class="px-3 text-xs font-semibold text-foreground flex items-center gap-1.5 truncate">
      <Eye size={13} class="text-amber-700 dark:text-amber-400 shrink-0" aria-hidden="true" />
      <span class="truncate">Prévia ({selectedIndex + 1}/{events.length})</span>
    </span>

    <div class="flex items-stretch shrink-0 border-l border-border" role="tablist" aria-label="Modo de prévia da agenda">
      {#each [
        { id: 'both', label: 'Ambos' },
        { id: 'public', label: 'Public' },
        { id: 'stage', label: 'Stage' },
      ] as tab, i}
        {@const active = previewMode === tab.id}
        <button
          type="button"
          role="tab"
          aria-selected={active}
          onclick={() => (previewMode = tab.id as 'both' | 'public' | 'stage')}
          class="px-2.5 h-full text-[11px] font-semibold transition-colors cursor-pointer rounded-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring {i > 0 ? 'border-l border-border' : ''} {active
            ? 'bg-primary text-primary-foreground'
            : 'text-muted-foreground hover:text-foreground hover:bg-muted/60'}"
        >
          {tab.label}
        </button>
      {/each}
    </div>
  </div>

  <!-- Preview Real Public (respeita publicSettingsStore, logo, margens e wallpaper) -->
  {#if previewMode === 'both' || previewMode === 'public'}
    <div class="{previewMode === 'both' ? 'border-b border-border' : ''}">
      <div class="px-2.5 py-1 bg-muted/20 border-b border-border/60 flex items-center justify-between text-[11px] font-semibold text-muted-foreground">
        <span class="flex items-center gap-1.5">
          <MonitorPlay size={11} class="text-emerald-600 dark:text-emerald-400" />
          Public (Projetor)
        </span>
        {#if activeEvent?.publicImageUrl}
          <span class="text-amber-700 dark:text-amber-300 font-mono">Arte 100%</span>
        {:else}
          <span class="font-mono">Texto</span>
        {/if}
      </div>
      <PublicPreviewBox
        publicSettings={$publicSettingsStore}
        churchBrand={$churchBrandStore}
        activeSlide={previewSlide}
        activeMedia={previewMedia}
        displayMode="live"
        wallpaperPath={$presentationState.wallpaper_path}
        wallpaperMode={$presentationState.wallpaper_mode}
        timer={$presentationState.timer}
      />
    </div>
  {/if}

  <!-- Preview Real Stage (sempre mantém texto mesmo quando Public tem imagem) -->
  {#if previewMode === 'both' || previewMode === 'stage'}
    <div>
      <div class="px-2.5 py-1 bg-muted/20 border-b border-border/60 flex items-center justify-between text-[11px] font-semibold text-muted-foreground">
        <span class="flex items-center gap-1.5">
          <Tv size={11} class="text-emerald-600 dark:text-emerald-400" />
          Stage (Retorno Palco)
        </span>
        <span class="font-mono">Texto</span>
      </div>
      <StagePreviewBox
        stageSettings={$stageSettingsStore}
        activeSlide={previewSlide}
        nextSlide={previewNextSlide}
        activeMedia={previewMedia}
        timer={$presentationState.timer}
        stageClock=""
      />
    </div>
  {/if}
</div>
