<script lang="ts">
  import { ArrowDown, ArrowUp, Calendar, Clock, FolderOpen, Image as ImageIcon, Trash2, Upload, X } from 'lucide-svelte';
  import ImageSelectorModal from '../ImageSelectorModal.svelte';
  import { readFileAsBase64, uploadImage } from '$lib/media';
  import type { ScheduleEvent } from '$lib/types';

  interface Props {
    event: ScheduleEvent;
    index: number;
    isSelected: boolean;
    isFirst: boolean;
    isLast: boolean;
    onselect: () => void;
    onmoveup: () => void;
    onmovedown: () => void;
    onremove: () => void;
  }

  let {
    event = $bindable(),
    index,
    isSelected,
    isFirst,
    isLast,
    onselect,
    onmoveup,
    onmovedown,
    onremove,
  }: Props = $props();

  let fileInputEl = $state<HTMLInputElement | null>(null);
  let isUploading = $state(false);
  let isDraggingImage = $state(false);
  let isLibraryOpen = $state(false);
  let uploadError = $state<string | null>(null);

  const titleId = `ev-card-title-${event.id}`;
  const inputClass =
    'w-full px-2.5 py-1.5 rounded-none bg-background border border-border text-xs text-foreground placeholder:text-muted-foreground focus:outline-none focus:border-primary focus:ring-1 focus:ring-primary/40 transition-colors';

  async function uploadArtworkFile(file: File) {
    if (!file.type.startsWith('image/') && !/\.(png|jpe?g|webp|gif|svg|bmp|tiff?)$/i.test(file.name)) {
      uploadError = 'Selecione ou solte apenas um arquivo de imagem.';
      return;
    }
    uploadError = null;
    isUploading = true;
    try {
      const b64 = await readFileAsBase64(file);
      const uploaded = await uploadImage(file.name, b64, 'app');
      if (uploaded?.url) {
        event.publicImageUrl = uploaded.url;
      } else {
        uploadError = 'Resposta inválida ao enviar imagem.';
      }
    } catch {
      uploadError = 'Não foi possível enviar a imagem para a biblioteca.';
    } finally {
      isUploading = false;
    }
  }

  async function handleImageUpload(e: Event) {
    const target = e.currentTarget as HTMLInputElement;
    const file = target.files?.[0];
    if (!file) return;
    try {
      await uploadArtworkFile(file);
    } finally {
      target.value = '';
    }
  }

  function handleArtworkDrop(e: DragEvent) {
    if (!e.dataTransfer?.files?.length) {
      isDraggingImage = false;
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    isDraggingImage = false;
    const file = e.dataTransfer.files[0];
    if (file) void uploadArtworkFile(file);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="p-3.5 rounded-none border transition-colors duration-150 {isSelected
    ? 'bg-card border-amber-500/80'
    : 'bg-card/70 border-border hover:border-muted-foreground/40'}"
  onclick={onselect}
  onfocusin={onselect}
  role="group"
  aria-labelledby={titleId}
>
  <div class="flex items-center justify-between gap-2 mb-2.5 pb-2 border-b border-border/80">
    <div class="flex items-center gap-2 min-w-0">
      <span
        class="w-5 h-5 rounded-none bg-amber-500/15 text-amber-700 dark:text-amber-300 border border-amber-500/40 text-[11px] font-mono font-bold flex items-center justify-center shrink-0"
        aria-hidden="true"
      >
        {index + 1}
      </span>
      <span id={titleId} class="text-xs font-semibold text-foreground truncate">
        {event.dayOrDate || 'Sem dia definido'}
      </span>
    </div>

    <!-- Botões de Reordenação e Exclusão -->
    <div class="flex items-center gap-0 shrink-0 border border-border">
      <button
        type="button"
        disabled={isFirst}
        onclick={(e) => {
          e.stopPropagation();
          onmoveup();
        }}
        class="w-7 h-7 rounded-none text-muted-foreground hover:text-foreground hover:bg-muted disabled:opacity-30 disabled:hover:bg-transparent flex items-center justify-center cursor-pointer transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
        title="Mover para trás"
        aria-label={`Mover evento ${index + 1} (${event.dayOrDate || 'sem dia'}) para cima`}
      >
        <ArrowUp size={13} aria-hidden="true" />
      </button>
      <button
        type="button"
        disabled={isLast}
        onclick={(e) => {
          e.stopPropagation();
          onmovedown();
        }}
        class="w-7 h-7 rounded-none border-l border-border text-muted-foreground hover:text-foreground hover:bg-muted disabled:opacity-30 disabled:hover:bg-transparent flex items-center justify-center cursor-pointer transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
        title="Mover para frente"
        aria-label={`Mover evento ${index + 1} (${event.dayOrDate || 'sem dia'}) para baixo`}
      >
        <ArrowDown size={13} aria-hidden="true" />
      </button>
      <button
        type="button"
        onclick={(e) => {
          e.stopPropagation();
          onremove();
        }}
        class="w-7 h-7 rounded-none border-l border-border text-muted-foreground hover:text-red-700 dark:hover:text-red-400 hover:bg-red-500/10 flex items-center justify-center transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
        title="Remover evento"
        aria-label={`Remover evento ${index + 1} (${event.dayOrDate || 'sem dia'})`}
      >
        <Trash2 size={13} aria-hidden="true" />
      </button>
    </div>
  </div>

  <!-- Campos de Edição do Evento -->
  <div class="grid grid-cols-1 sm:grid-cols-12 gap-2.5">
    <div class="sm:col-span-5 space-y-1">
      <label
        for={`ev-day-${event.id}`}
        class="text-[11px] font-medium text-muted-foreground flex items-center gap-1"
      >
        <Calendar size={11} class="text-amber-700 dark:text-amber-400" aria-hidden="true" />
        <span>Dia da Semana / Data</span>
      </label>
      <input
        id={`ev-day-${event.id}`}
        type="text"
        bind:value={event.dayOrDate}
        placeholder="Ex: Quarta-feira, 20 de Dezembro"
        class={inputClass}
      />
    </div>

    <div class="sm:col-span-7 space-y-1">
      <label
        for={`ev-time-${event.id}`}
        class="text-[11px] font-medium text-muted-foreground flex items-center gap-1"
      >
        <Clock size={11} class="text-amber-700 dark:text-amber-400" aria-hidden="true" />
        <span>Horário</span>
      </label>
      <input
        id={`ev-time-${event.id}`}
        type="text"
        bind:value={event.time}
        placeholder="Ex: 19h30 ou 09h00 e 18h30"
        class={inputClass}
      />
    </div>

    <div class="sm:col-span-12 space-y-1">
      <label for={`ev-title-${event.id}`} class="text-[11px] font-medium text-muted-foreground block">
        Nome do Culto / Festividade
      </label>
      <input
        id={`ev-title-${event.id}`}
        type="text"
        bind:value={event.title}
        placeholder="Ex: Culto de Oração e Doutrina"
        class="{inputClass} font-medium"
      />
    </div>

    <div class="sm:col-span-12 space-y-1">
      <label for={`ev-det-${event.id}`} class="text-[11px] font-medium text-muted-foreground block">
        Detalhes / Local / Preletores (Opcional)
      </label>
      <input
        id={`ev-det-${event.id}`}
        type="text"
        bind:value={event.details}
        placeholder="Ex: Templo Central • Com Santa Ceia"
        class={inputClass}
      />
    </div>

    <!-- Arte / Convite (exibida 100% no Public, mantendo texto no Stage) -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sm:col-span-12 pt-2 border-t border-border/70 space-y-1.5 transition-colors {isDraggingImage ? 'bg-amber-500/10 ring-1 ring-inset ring-amber-500 p-2' : ''}"
      ondragenter={(e) => {
        if (!e.dataTransfer?.types.includes('Files')) return;
        e.preventDefault();
        isDraggingImage = true;
      }}
      ondragover={(e) => {
        if (!e.dataTransfer?.types.includes('Files')) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = 'copy';
      }}
      ondragleave={() => {
        isDraggingImage = false;
      }}
      ondrop={handleArtworkDrop}
    >
      <div class="flex items-center justify-between gap-2 flex-wrap">
        <label
          for={`ev-img-${event.id}`}
          class="text-[11px] font-medium text-muted-foreground flex items-center gap-1.5"
        >
          <ImageIcon size={12} class="text-amber-700 dark:text-amber-400" aria-hidden="true" />
          <span>Imagem / Arte do Convite (apenas Public)</span>
        </label>
        <div class="flex items-center gap-0 border border-border">
          <input
            bind:this={fileInputEl}
            type="file"
            accept="image/*"
            onchange={handleImageUpload}
            class="hidden"
          />
          <button
            type="button"
            onclick={() => (isLibraryOpen = true)}
            class="min-h-6 px-2 text-[11px] font-semibold bg-muted/60 hover:bg-muted text-foreground inline-flex items-center gap-1 cursor-pointer rounded-none"
            title="Selecionar imagem já importada na biblioteca"
          >
            <FolderOpen size={11} />
            <span>Biblioteca</span>
          </button>
          <button
            type="button"
            disabled={isUploading}
            onclick={() => fileInputEl?.click()}
            class="min-h-6 px-2 text-[11px] font-semibold border-l border-border bg-muted/60 hover:bg-muted text-foreground inline-flex items-center gap-1 cursor-pointer rounded-none disabled:opacity-50"
            title="Enviar imagem de arte/convite para exibir 100% no Public"
          >
            <Upload size={11} />
            <span>{isUploading ? 'Enviando...' : 'Enviar arte'}</span>
          </button>
          {#if event.publicImageUrl}
            <button
              type="button"
              onclick={() => (event.publicImageUrl = undefined)}
              aria-label="Remover imagem do evento"
              title="Remover imagem (voltar para texto no Public)"
              class="min-h-6 w-6 border-l border-border bg-muted/60 hover:bg-red-500/15 hover:text-red-700 dark:hover:text-red-300 text-muted-foreground inline-flex items-center justify-center cursor-pointer rounded-none"
            >
              <X size={12} />
            </button>
          {/if}
        </div>
      </div>

      <input
        id={`ev-img-${event.id}`}
        type="text"
        bind:value={event.publicImageUrl}
        placeholder="Arraste uma imagem aqui, escolha na biblioteca ou cole uma URL..."
        class={inputClass}
      />

      {#if uploadError}
        <p class="text-[11px] text-red-700 dark:text-red-300" role="alert">{uploadError}</p>
      {:else if isDraggingImage}
        <p class="text-[11px] text-amber-700 dark:text-amber-300 font-semibold">Solte a imagem para fazer o upload automaticamente.</p>
      {:else}
        <p class="text-[11px] text-muted-foreground">
          Arraste uma imagem, use a Biblioteca ou envie um arquivo. Ela preenche 100% do Public enquanto o Stage mantém o texto.
        </p>
      {/if}
    </div>
  </div>
</div>

<ImageSelectorModal
  open={isLibraryOpen}
  initialMode="single"
  allowFolders={false}
  onclose={() => (isLibraryOpen = false)}
  onselectimage={(url) => {
    event.publicImageUrl = url;
    isLibraryOpen = false;
  }}
/>
