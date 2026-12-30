<script lang="ts">
  import { Check } from 'lucide-svelte';
  import { QUICK_ITEM_CONFIG, SECTION_HEADER_COLORS } from './defaults';
  import type { QuickItemMode } from './types';

  interface Props {
    mode: QuickItemMode;
    isMaximized: boolean;
    title: string;
    content: string;
    sectionColor: string;
    slideCount: number;
    onupdatetitle: (val: string) => void;
    onupdatecontent: (val: string) => void;
    onupdatesectioncolor: (val: string) => void;
  }

  let {
    mode,
    isMaximized,
    title,
    content,
    sectionColor,
    slideCount,
    onupdatetitle,
    onupdatecontent,
    onupdatesectioncolor,
  }: Props = $props();

  const config = $derived(QUICK_ITEM_CONFIG[mode]);

  function handleTitleInput(e: Event) {
    const target = e.target as HTMLInputElement;
    onupdatetitle(target.value);
  }

  function handleContentInput(e: Event) {
    const target = e.target as HTMLTextAreaElement;
    onupdatecontent(target.value);
  }
</script>

<div class="p-5 space-y-4 flex-1 flex flex-col min-h-0 overflow-y-auto">
  <div class="space-y-1.5 shrink-0">
    <label for="item-title" class="text-xs font-bold text-muted-foreground uppercase tracking-wider">
      {config.titleLabel}
    </label>
    <input
      id="item-title"
      type="text"
      value={title}
      oninput={handleTitleInput}
      placeholder={config.titlePlaceholder}
      class="w-full h-10 px-3.5 bg-background border border-border rounded-xl text-xs text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-2 focus:ring-ring focus:border-emerald-500/60 transition-colors"
    />
  </div>

  {#if mode === 'header'}
    <div class="space-y-2 shrink-0">
      <span class="text-xs font-bold text-muted-foreground uppercase tracking-wider block">
        Cor da Seção
      </span>
      <div class="flex flex-wrap items-center gap-2" role="group" aria-label="Cor da seção">
        {#each SECTION_HEADER_COLORS as preset (preset.id)}
          {@const active = sectionColor.toLowerCase() === preset.hex.toLowerCase()}
          <button
            type="button"
            onclick={() => onupdatesectioncolor(preset.hex)}
            aria-label={`Cor ${preset.label}`}
            aria-pressed={active}
            title={preset.label}
            style={`background-color: ${preset.hex}`}
            class="w-7 h-7 rounded-md flex items-center justify-center cursor-pointer transition-transform hover:scale-105 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-offset-card focus-visible:ring-ring {active ? 'ring-2 ring-offset-2 ring-offset-card ring-foreground scale-105' : ''}"
          >
            {#if active}
              <Check size={14} class="text-white drop-shadow-xs" aria-hidden="true" />
            {/if}
          </button>
        {/each}
      </div>
      <span class="text-[11px] text-muted-foreground block">
        Define a cor do ícone e da borda lateral desta seção e dos itens abaixo dela.
      </span>
    </div>
  {:else if mode === 'announcement'}
    <div class="space-y-1.5 flex-1 flex flex-col min-h-0">
      <div class="flex items-center justify-between">
        <label for="item-content" class="text-xs font-bold text-muted-foreground uppercase tracking-wider">
          Conteúdo dos Slides
        </label>
        <span class="text-xs text-muted-foreground font-mono bg-muted px-2 py-0.5 rounded border border-border">
          {slideCount} {slideCount === 1 ? 'slide' : 'slides'}
        </span>
      </div>
      <textarea
        id="item-content"
        value={content}
        oninput={handleContentInput}
        rows={isMaximized ? undefined : 6}
        placeholder="Digite o texto do slide. Uma linha em branco separa múltiplos slides..."
        class="w-full p-3.5 bg-background border border-border rounded-xl text-xs text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-2 focus:ring-ring focus:border-emerald-500/60 font-mono {isMaximized
          ? 'flex-1 h-full resize-none'
          : 'resize-none'}"
      ></textarea>
      <span class="text-xs text-muted-foreground shrink-0">
        Dica: Linhas em branco criam novos slides. Pressione ⌘↵ para salvar.
      </span>
    </div>
  {/if}
</div>
