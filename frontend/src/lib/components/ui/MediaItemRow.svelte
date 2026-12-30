<script lang="ts">
  import { cn } from '$lib/utils';
  import Badge from './Badge.svelte';
  import { resolveSectionColor } from '../quick-item/defaults';
  import {
    Music,
    BookOpen,
    Bell,
    Presentation,
    ChevronRight,
    ChevronDown,
    Bookmark,
    ImageIcon,
    FileText,
    CalendarDays,
    Video,
    Volume2,
    Timer,
  } from 'lucide-svelte';
  import type { MediaItem } from '$lib/types';

  interface Props {
    item: MediaItem;
    index?: number;
    selected?: boolean;
    isLive?: boolean;
    collapsed?: boolean;
    inSection?: boolean;
    isFirstInSection?: boolean;
    sectionColor?: string;
    ontogglecollapse?: () => void;
    onclick?: () => void;
    oncontextmenu?: (e: MouseEvent) => void;
    ondragstartitem?: (e: DragEvent, index: number) => void;
    ondragoveritem?: (e: DragEvent, index: number) => void;
    ondropitem?: (e: DragEvent, index: number) => void;
    onmoveup?: () => void;
    onmovedown?: () => void;
  }

  let {
    item,
    index = 0,
    selected = false,
    isLive = false,
    collapsed = false,
    inSection = false,
    isFirstInSection = false,
    sectionColor,
    ontogglecollapse,
    onclick,
    oncontextmenu,
    ondragstartitem,
    ondragoveritem,
    ondropitem,
    onmoveup,
    onmovedown,
  }: Props = $props();

  let isDragOver = $state(false);

  const kindIcons = {
    song: Music,
    scripture: BookOpen,
    announcement: Bell,
    media: Presentation,
    header: Bookmark,
    image: ImageIcon,
    text: FileText,
    schedule: CalendarDays,
    audio: Volume2,
    video: Video,
    timer: Timer,
  };

  const Icon = $derived(kindIcons[item.kind] ?? Presentation);
  const headerColor = $derived(resolveSectionColor(item.section_color));
  const itemSectionColor = $derived(inSection ? resolveSectionColor(sectionColor) : undefined);

  function handleDragStart(e: DragEvent) {
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', String(index));
    }
    ondragstartitem?.(e, index);
  }

  function handleDragOver(e: DragEvent) {
    e.preventDefault();
    if (e.dataTransfer) {
      e.dataTransfer.dropEffect = 'move';
    }
    isDragOver = true;
    ondragoveritem?.(e, index);
  }

  function handleDragLeave() {
    isDragOver = false;
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    isDragOver = false;
    ondropitem?.(e, index);
  }
</script>

{#if item.kind === 'header'}
  <!-- Divisor de Seção na Setlist -->
  <div
    draggable="true"
    ondragstart={handleDragStart}
    ondragover={handleDragOver}
    ondragleave={handleDragLeave}
    ondrop={handleDrop}
    class={cn(
      'px-2 py-1 border-b border-l-[3px] flex items-center gap-1 group select-none cursor-grab active:cursor-grabbing transition-colors rounded-none',
      isDragOver && 'border-t-2 border-primary bg-primary/10'
    )}
    style={`border-left-color: ${headerColor}; background-color: color-mix(in srgb, ${headerColor} 12%, transparent); border-bottom-color: color-mix(in srgb, ${headerColor} 30%, transparent);`}
    oncontextmenu={(e) => {
      e.preventDefault();
      oncontextmenu?.(e);
    }}
    role="group"
    aria-label={`Seção: ${item.title}`}
  >
    <button
      type="button"
      onclick={() => ontogglecollapse?.()}
      aria-expanded={!collapsed}
      aria-label={collapsed ? `Expandir seção ${item.title}` : `Recolher seção ${item.title}`}
      title={collapsed ? `Expandir seção ${item.title} (arraste para reordenar)` : `Recolher seção ${item.title} (arraste para reordenar)`}
      class="flex-1 min-w-0 min-h-6 flex items-center gap-1.5 text-left cursor-grab active:cursor-grabbing focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring rounded-none"
    >
      <span class="w-4 h-4 rounded flex items-center justify-center shrink-0" style={`color: ${headerColor}`}>
        <Bookmark size={13} />
      </span>
      <span class="text-[11px] font-bold uppercase tracking-wider text-muted-foreground group-hover:text-foreground truncate">
        {item.title}
      </span>
      <span class="h-[1px] flex-1 bg-border transition-colors" aria-hidden="true"></span>
      <span class="w-5 h-5 flex items-center justify-center text-muted-foreground group-hover:text-foreground shrink-0">
        {#if collapsed}
          <ChevronRight size={14} aria-hidden="true" />
        {:else}
          <ChevronDown size={14} aria-hidden="true" />
        {/if}
      </span>
    </button>
  </div>
{:else}
  <!-- Item Normal de Mídia com Drag Handle e Drop Zone -->
  <div
    draggable="true"
    ondragstart={handleDragStart}
    ondragover={handleDragOver}
    ondragleave={handleDragLeave}
    ondrop={handleDrop}
    role="listitem"
    oncontextmenu={(e) => {
      e.preventDefault();
      oncontextmenu?.(e);
    }}
    class={cn(
      'w-full rounded-none border-b border-r-0 border-t-0 transition-all duration-150 group relative overflow-hidden select-none',
      inSection ? 'border-l-[3px]' : 'border-l-0',
      isFirstInSection && 'border-t-0',
      isDragOver ? 'z-10 ring-2 ring-inset ring-primary/60 bg-muted' : '',
      isLive
        ? 'z-10 border-b-emerald-600 dark:border-b-emerald-500 ring-1 ring-inset ring-emerald-500/60 bg-emerald-500/12 text-foreground'
        : selected
          ? 'z-10 bg-muted border-b-primary/50 text-foreground ring-1 ring-inset ring-primary/45'
          : 'bg-card/70 border-b-border hover:bg-muted/60 text-foreground'
    )}
    style={itemSectionColor ? `border-left-color: color-mix(in srgb, ${itemSectionColor} 45%, transparent)` : undefined}
  >
    <button
      type="button"
      {onclick}
      aria-current={isLive ? 'true' : undefined}
      onkeydown={(e) => {
        if (e.altKey && e.key === 'ArrowUp' && onmoveup) {
          e.preventDefault();
          onmoveup();
        } else if (e.altKey && e.key === 'ArrowDown' && onmovedown) {
          e.preventDefault();
          onmovedown();
        }
      }}
      class="w-full text-left p-0 flex flex-col cursor-grab active:cursor-grabbing focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring rounded-none"
    >
      <!-- Linha 1: Ícone, Título/Artista e Indicador Ao Vivo + Chevron -->
      <div class="p-2.5 flex items-start justify-between gap-2 min-w-0 w-full">
        <div class="flex items-center gap-2 min-w-0 flex-1">

          <div
            class={cn(
              'w-7 h-7 rounded-md flex items-center justify-center shrink-0 border transition-colors',
              isLive
                ? 'bg-emerald-500/15 border-emerald-600/40 dark:border-emerald-500/40 text-emerald-700 dark:text-emerald-400'
                : selected
                  ? 'bg-primary/10 border-primary/30 text-primary'
                  : 'bg-muted border-border text-muted-foreground group-hover:text-foreground'
            )}
          >
            <Icon size={14} />
          </div>

          <div class="min-w-0 flex-1">
            <h4 class="text-xs font-bold truncate text-foreground leading-tight">
              {item.title}
            </h4>
            {#if item.artist_or_ref}
              <p class="text-[11px] text-muted-foreground truncate mt-0.5 leading-tight">
                {item.artist_or_ref}
              </p>
            {/if}
          </div>
        </div>

        <div class="flex items-center gap-1 shrink-0 pt-0.5">
          {#if isLive}
            <Badge variant="success" class="text-[11px] uppercase font-bold tracking-wider py-0.5 px-2">
              Ao Vivo
            </Badge>
          {/if}
          <ChevronRight
            size={14}
            class={cn(
              'transition-transform text-muted-foreground group-hover:text-foreground',
              isLive ? 'text-emerald-700 dark:text-emerald-400' : selected ? 'text-primary translate-x-0.5' : ''
            )}
          />
        </div>
      </div>

      <!-- Linha 2: Badges informativos em grade colada com cantos retos -->
      <div class="grid grid-flow-col auto-cols-fr gap-0 border-t border-border/60 w-full text-[11px]">
        {#if item.audio_url}
          <span
            class="px-2 py-1 bg-emerald-500/12 text-emerald-700 dark:text-emerald-300 flex items-center justify-center gap-1 font-medium border-r border-border/60 rounded-none truncate"
            title="Possui áudio / playback vinculado"
          >
            <Music size={11} class="shrink-0" />
            <span>Playback</span>
          </span>
        {/if}
        {#if item.lower_image_url}
          <span
            class="px-2 py-1 bg-emerald-500/12 text-emerald-700 dark:text-emerald-300 flex items-center justify-center gap-1 font-medium border-r border-border/60 rounded-none truncate"
            title="Possui imagem alternativa para Lower Third"
          >
            <ImageIcon size={11} class="shrink-0" />
            <span>Lower</span>
          </span>
        {/if}
        <span class="px-2 py-1 bg-muted/40 text-muted-foreground flex items-center justify-center font-mono rounded-none truncate">
          {item.slides.length} {item.slides.length === 1 ? 'slide' : 'slides'}
        </span>
      </div>
    </button>
  </div>
{/if}
