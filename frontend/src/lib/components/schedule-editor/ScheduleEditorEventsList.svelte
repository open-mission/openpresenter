<script lang="ts">
  import { Image as ImageIcon, Plus } from 'lucide-svelte';
  import type { ScheduleEvent } from '$lib/types';
  import ScheduleEditorEventCard from './ScheduleEditorEventCard.svelte';

  interface Props {
    events: ScheduleEvent[];
    selectedIndex: number;
    onaddevent: () => void;
    onselect: (index: number) => void;
    onmoveup: (index: number) => void;
    onmovedown: (index: number) => void;
    onreorder: (fromIndex: number, toIndex: number) => void;
    onremove: (index: number) => void;
  }

  let {
    events = $bindable([]),
    selectedIndex,
    onaddevent,
    onselect,
    onmoveup,
    onmovedown,
    onreorder,
    onremove,
  }: Props = $props();

  let draggedIndex = $state<number | null>(null);
  let dragOverIndex = $state<number | null>(null);

  function handleDragStart(e: DragEvent, index: number) {
    draggedIndex = index;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', String(index));
    }
  }

  function handleDragOver(e: DragEvent, index: number) {
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
    dragOverIndex = index;
  }

  function handleDrop(e: DragEvent, targetIndex: number) {
    e.preventDefault();
    const from = draggedIndex;
    draggedIndex = null;
    dragOverIndex = null;
    if (from !== null && from !== targetIndex) {
      onreorder(from, targetIndex);
    }
  }

  function handleDragEnd() {
    draggedIndex = null;
    dragOverIndex = null;
  }
</script>

<div class="space-y-3">
  <div class="flex items-center justify-between text-xs text-muted-foreground select-none">
    <span class="font-semibold uppercase tracking-wider">Cultos e Eventos da Agenda (arraste para ordenar):</span>
    <button
      type="button"
      onclick={onaddevent}
      class="inline-flex items-center gap-1 min-h-[28px] text-amber-700 dark:text-amber-400 hover:text-amber-800 dark:hover:text-amber-300 font-semibold cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-none px-1.5 border border-border bg-muted/40 hover:bg-muted"
      aria-label="Adicionar novo evento à agenda"
    >
      <Plus size={14} aria-hidden="true" />
      <span>Novo Evento</span>
    </button>
  </div>

  <!-- Formulário focado apenas do evento selecionado -->
  {#if events[selectedIndex]}
    <ScheduleEditorEventCard
      bind:event={events[selectedIndex]}
      index={selectedIndex}
      isSelected={true}
      isFirst={selectedIndex === 0}
      isLast={selectedIndex === events.length - 1}
      onselect={() => onselect(selectedIndex)}
      onmoveup={() => onmoveup(selectedIndex)}
      onmovedown={() => onmovedown(selectedIndex)}
      onremove={() => onremove(selectedIndex)}
    />
  {/if}

  <!-- Miniaturas clicáveis e arrastáveis para navegar e reordenar -->
  <div
    class="grid grid-cols-2 sm:grid-cols-3 gap-0 border border-border bg-muted/20"
    role="group"
    aria-label="Miniaturas dos slides da agenda"
  >
    {#each events as event, index (event.id)}
      {@const active = selectedIndex === index}
      {@const isDropTarget = dragOverIndex === index && draggedIndex !== index}
      <button
        type="button"
        aria-pressed={active}
        draggable="true"
        ondragstart={(e) => handleDragStart(e, index)}
        ondragover={(e) => handleDragOver(e, index)}
        ondragleave={() => {
          if (dragOverIndex === index) dragOverIndex = null;
        }}
        ondrop={(e) => handleDrop(e, index)}
        ondragend={handleDragEnd}
        onclick={() => onselect(index)}
        class="p-2 text-left flex flex-col justify-between gap-1.5 border border-border rounded-none transition-colors cursor-grab active:cursor-grabbing relative min-h-[72px] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring {active
          ? 'z-10 bg-amber-500/12 border-amber-500'
          : 'bg-card/80 hover:bg-muted/60'} {isDropTarget ? 'z-20 ring-2 ring-inset ring-primary' : ''}"
        title="Clique para editar ou arraste para reordenar"
      >
        <div class="flex items-center justify-between gap-1 w-full">
          <span class="text-[11px] font-mono font-bold text-amber-700 dark:text-amber-300">
            #{index + 1}
          </span>
          <div class="flex items-center gap-1 min-w-0">
            {#if event.publicImageUrl}
              <span
                class="text-amber-700 dark:text-amber-300 shrink-0"
                title="Possui imagem/arte para o Public"
              >
                <ImageIcon size={11} />
              </span>
            {/if}
            {#if event.time}
              <span class="text-[11px] font-mono text-muted-foreground truncate">
                {event.time}
              </span>
            {/if}
          </div>
        </div>

        <div class="min-w-0 w-full">
          <div class="text-xs font-bold text-foreground truncate leading-tight">
            {event.dayOrDate || 'Sem dia'}
          </div>
          <div class="text-[11px] text-muted-foreground truncate mt-0.5 leading-tight">
            {event.title || 'Sem título'}
          </div>
        </div>
      </button>
    {/each}
  </div>
</div>
