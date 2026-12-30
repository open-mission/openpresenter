<script lang="ts">
  import type { MediaItem, Slide, StageDisplaySettings, TimerState } from '$lib/types';
  import { autoScale } from '$lib/autoScale';
  import { renderFormattedText } from '$lib/markdown';
  import { Clock, Hourglass, ArrowRight, MessageSquare, AlertTriangle } from 'lucide-svelte';

  let {
    stageSettings,
    activeSlide,
    nextSlide,
    activeMedia,
    timer,
    stageClock,
  }: {
    stageSettings: StageDisplaySettings;
    activeSlide?: Slide;
    nextSlide?: Slide;
    activeMedia?: MediaItem;
    timer: TimerState;
    stageClock: string;
  } = $props();

  const isCurrentMediaImage = $derived(
    activeMedia?.kind === 'image' ||
      (activeSlide?.content &&
        (activeSlide.content.startsWith('/media/') ||
          activeSlide.content.startsWith('/api/media/') ||
          activeSlide.content.startsWith('http://') ||
          activeSlide.content.startsWith('https://') ||
          activeSlide.content.startsWith('data:image/') ||
          /\.(jpg|jpeg|png|webp|gif|svg|bmp|tiff)$/i.test(activeSlide.content)))
  );

  const isNextMediaImage = $derived(
    nextSlide?.content &&
      (nextSlide.content.startsWith('/media/') ||
        nextSlide.content.startsWith('/api/media/') ||
        nextSlide.content.startsWith('http://') ||
        nextSlide.content.startsWith('https://') ||
        nextSlide.content.startsWith('data:image/') ||
        /\.(jpg|jpeg|png|webp|gif|svg|bmp|tiff)$/i.test(nextSlide.content))
  );

  const isScripture = $derived(activeMedia?.kind === 'scripture');
  const isSchedule = $derived(activeMedia?.kind === 'schedule');
  const isTimer = $derived(activeMedia?.kind === 'timer');
  const timerIsOvertime = $derived(
    !!timer &&
      (Boolean(timer.is_overtime) ||
        (timer.duration_seconds > 0 && timer.remaining_seconds <= 0))
  );
  const timerIsNearEnd = $derived(
    !!timer &&
      !timerIsOvertime &&
      timer.duration_seconds > 0 &&
      timer.remaining_seconds <= (timer.warning_threshold_seconds || 60) &&
      timer.remaining_seconds > 0
  );
  const timerRemaining = $derived(
    timer && timer.duration_seconds > 0
      ? timer.remaining_seconds
      : parseInt(activeSlide?.content || '300', 10) || 300
  );

  function parseScheduleContent(label: string, content: string) {
    const lines = (content || '').split('\n').map((l) => l.trim()).filter(Boolean);
    let time = '';
    let title = '';
    let details = '';

    if (lines.length >= 3) {
      time = lines[0];
      title = lines[1];
      details = lines.slice(2).join(' • ');
    } else if (lines.length === 2) {
      if (/\d+[:hH]/.test(lines[0])) {
        time = lines[0];
        title = lines[1];
      } else {
        title = lines[0];
        details = lines[1];
      }
    } else if (lines.length === 1) {
      title = lines[0];
    }

    return {
      day: label || 'Programação',
      time,
      title: title || label,
      details,
    };
  }

  // Proporções
  const currentRatio = $derived(stageSettings.current_slide_percent ?? 60);
  const nextRatio = $derived(stageSettings.next_slide_percent ?? 30);
  const footerRatio = $derived(stageSettings.footer_time_percent ?? 10);

  let containerWidth = $state<number>(320);
  const scale = $derived(containerWidth > 0 ? containerWidth / 1280 : 0.25);

  const currentDateLabel = $derived.by(() => {
    void stageClock;
    try {
      return new Intl.DateTimeFormat('pt-BR', {
        weekday: 'long',
        day: '2-digit',
        month: 'long',
      }).format(new Date());
    } catch {
      return '';
    }
  });

  // Escala 1:1 dentro do canvas virtual 1280x720 (espelha StageView)
  const displayClock = $derived.by(() => {
    if (!stageClock) return stageSettings.clock_show_seconds === false ? '00:00' : '00:00:00';
    if (stageSettings.clock_show_seconds === false) {
      return stageClock.length >= 5 ? stageClock.substring(0, 5) : stageClock;
    }
    return stageClock;
  });

  const previewClockSize = $derived(stageSettings.clock_font_size || 48);
  const previewTimerSize = $derived(stageSettings.timer_font_size || 56);
  const previewAlertSize = $derived(stageSettings.alert_font_size || 28);
  const previewStandbyAlertSize = $derived(
    stageSettings.standby_alert_font_size || stageSettings.alert_font_size || 36
  );

  const currentMinFont = $derived(
    isScripture
      ? (stageSettings.scripture_min_font_size || stageSettings.min_font_size || 24)
      : (stageSettings.lyrics_min_font_size || stageSettings.min_font_size || 24)
  );
  const nextMinFont = $derived(
    Math.max(14, Math.round(currentMinFont * 0.75))
  );

  function formatTime(sec: number, isOvertime = false): string {
    const isNeg = sec < 0 || isOvertime;
    const abs = Math.abs(sec);
    const m = Math.floor(abs / 60);
    const s = abs % 60;
    return `${isNeg ? '-' : ''}${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  }
</script>

<div
  bind:clientWidth={containerWidth}
  class="w-full aspect-video rounded-none bg-black border border-border p-0 relative overflow-hidden shadow-inner select-none font-sans"
>
  <!-- Canvas Virtual 1280x720 Espelhado via CSS Transform (1:1 com StageView) -->
  <div
    style="width: 1280px; height: 720px; transform: scale({scale}); transform-origin: top left; position: absolute; top: 0; left: 0; pointer-events: none;"
    class="bg-black text-white flex flex-col justify-between overflow-hidden select-none"
  >
    {#if !activeSlide || isTimer}
      <!-- MODO DE DESCANSO / TIMER EM TELA CHEIA NO PREVIEW (espelha StageView) -->
      <div class="flex-1 flex flex-col items-center justify-center p-8 text-center bg-black gap-2 select-none">
        {#if timer?.stage_message}
          <div
            class="px-5 py-2.5 rounded-xl bg-amber-500/15 border-2 border-amber-500/50 text-amber-100 font-bold flex items-center gap-3 max-w-[90%] mb-4 shadow-2xl"
            style="font-size: {previewStandbyAlertSize}px; line-height: 1.2;"
          >
            <AlertTriangle size={Math.max(16, Math.round(previewStandbyAlertSize * 0.9))} class="shrink-0 text-amber-300" />
            <span class="truncate">{timer.stage_message}</span>
          </div>
        {/if}
        <div
          class="font-mono font-black tracking-tight leading-none drop-shadow-2xl"
          style="font-size: 85px; color: {stageSettings.current_text_color || '#ffffff'};"
        >
          {displayClock}
        </div>
        {#if stageSettings.clock_show_date !== false && currentDateLabel}
          <span class="text-zinc-400 capitalize font-medium tracking-wide" style="font-size: 12px;">
            {currentDateLabel}
          </span>
        {/if}
        {#if (timer && (timer.running || timerIsOvertime || timer.duration_seconds > 0)) || isTimer}
          <div
            class="mt-4 px-6 py-3 rounded-2xl bg-zinc-900/70 border-2 flex flex-col items-center gap-1 shadow-2xl {timerIsOvertime ? 'border-rose-500/80 bg-rose-950/40' : timerIsNearEnd ? 'border-amber-500/80 bg-amber-950/40' : 'border-zinc-800'}"
          >
            <div class="text-[11px] uppercase tracking-widest font-bold flex items-center gap-1.5 {timerIsOvertime ? 'text-rose-300' : timerIsNearEnd ? 'text-amber-300' : 'text-zinc-400'}">
              <Hourglass size={12} />
              <span>{activeMedia?.title || timer?.label || 'Cronômetro'} {timer?.running ? '(Em andamento)' : ''}</span>
            </div>
            <div class="text-5xl font-mono font-black tracking-tight leading-none {timerIsOvertime ? 'text-rose-500' : timerIsNearEnd ? 'text-amber-400' : 'text-white'}">
              {formatTime(timerRemaining, timerIsOvertime)}
            </div>
            {#if timerIsOvertime}
              <div class="text-[10px] text-rose-300 font-bold uppercase tracking-wider mt-0.5">
                Tempo Excedido
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {:else if stageSettings.stage_layout === 'side-column'}
      <!-- PRESET: MODO COLUNA LATERAL -->
      <div class="flex-1 flex gap-0 min-h-0 w-full h-full">
        <!-- Coluna Principal (Atual em cima, Próximo embaixo) -->
        <div class="flex-1 flex flex-col gap-0 min-h-0 min-w-0 border-r border-zinc-800" style="flex: {100 - (footerRatio * 1.5)};">
          <!-- Atual -->
          <div
            class="relative border-b p-4 pt-9 overflow-hidden bg-zinc-900/70 flex flex-col justify-center min-h-0"
            style="flex: {isCurrentMediaImage ? (currentRatio + nextRatio) : currentRatio}; border-color: {isScripture ? (stageSettings.scripture_border_color || stageSettings.current_border_color || '#3b82f6') : (stageSettings.current_border_color || '#3b82f6')};"
          >
            <span class="absolute top-2.5 left-3.5 text-sm font-bold uppercase truncate opacity-85" style="color: {isScripture ? (stageSettings.scripture_text_color || stageSettings.current_text_color || '#ffffff') : (stageSettings.current_text_color || '#ffffff')};">
              ● {isScripture ? `${activeSlide?.label || 'Bíblia'}` : `Atual: ${activeSlide?.label || 'Slide'}`}
            </span>
            {#if isCurrentMediaImage && activeSlide}
              <div class="w-full h-full flex items-center justify-center my-auto p-1 min-h-0 overflow-hidden">
                <img src={activeSlide.content} alt="Atual" class="max-w-full max-h-full object-contain rounded" />
              </div>
            {:else if isSchedule && activeSlide}
              {@const ev = parseScheduleContent(activeSlide.label, activeSlide.content)}
              <div class="flex flex-col items-center justify-center my-auto px-3 text-center gap-1">
                <span
                  class="font-bold uppercase truncate"
                  style="color: {stageSettings.stage_schedule_day_color || '#fcd34d'}; font-size: {Math.max(16, Math.round((stageSettings.stage_schedule_day_font_size ?? 18) * 1.1))}px;"
                >
                  {ev.day} {#if ev.time}<span style="color: {stageSettings.stage_schedule_time_color || '#ffffff'};">• {ev.time}</span>{/if}
                </span>
                <p
                  class="font-black text-white leading-tight line-clamp-1 truncate"
                  style="font-size: {Math.max(22, Math.round((stageSettings.stage_schedule_title_min_font_size ?? 28) * 1.0))}px;"
                >
                  {ev.title}
                </p>
                {#if ev.details}
                  <span
                    class="text-zinc-300 font-medium truncate"
                    style="font-size: {Math.max(16, Math.round((stageSettings.stage_schedule_details_font_size ?? 18) * 0.95))}px;"
                  >
                    {ev.details}
                  </span>
                {/if}
              </div>
            {:else if activeSlide}
              <div
                class="w-full h-full flex items-center justify-center overflow-hidden min-h-0"
              >
                <div
                  use:autoScale={{
                    minSize: currentMinFont,
                    maxSize: 130,
                  }}
                  class="w-full font-black leading-tight text-center break-words select-none"
                  style="color: {isScripture ? (stageSettings.scripture_text_color || stageSettings.current_text_color || '#ffffff') : (stageSettings.current_text_color || '#ffffff')};"
                >
                  {@html renderFormattedText(activeSlide.content)}
                </div>
              </div>
            {:else}
              <span class="text-zinc-400 text-lg italic my-auto">Aguardando slide</span>
            {/if}
          </div>

          <!-- Próximo (Ocultado quando for imagem em tela cheia) -->
          {#if !isCurrentMediaImage}
            <div
              class="relative p-4 pt-9 overflow-hidden bg-zinc-900/40 flex flex-col justify-center min-h-0"
              style="flex: {nextRatio}; border-color: {stageSettings.next_border_color || '#eab308'};"
            >
              <span class="absolute top-2.5 left-3.5 text-sm font-bold uppercase truncate flex items-center gap-1.5 opacity-85" style="color: {stageSettings.next_text_color || '#facc15'};">
                <ArrowRight size={16} />
                {isScripture && nextSlide ? `${nextSlide.label}` : 'A Seguir:'}
              </span>
              {#if isNextMediaImage && nextSlide}
                <div class="w-full h-24 flex items-center justify-center my-auto opacity-85">
                  <img src={nextSlide.content} alt="Próximo" class="max-w-full max-h-full object-contain rounded" />
                </div>
              {:else if isSchedule && nextSlide}
                {@const nextEv = parseScheduleContent(nextSlide.label, nextSlide.content)}
                <div class="flex flex-col items-center justify-center my-auto px-3 text-center opacity-90 gap-1">
                  <span
                    class="text-yellow-300 font-bold uppercase truncate"
                    style="font-size: {Math.max(15, Math.round((stageSettings.stage_schedule_day_font_size ?? 18) * 0.95))}px;"
                  >
                    {nextEv.day} {nextEv.time ? `• ${nextEv.time}` : ''}
                  </span>
                  <p
                    class="font-extrabold text-white leading-tight line-clamp-1 truncate"
                    style="font-size: {Math.max(18, Math.round((stageSettings.stage_schedule_next_min_font_size ?? 18) * 1.0))}px;"
                  >
                    {nextEv.title}
                  </p>
                </div>
              {:else if nextSlide}
                <div
                  class="w-full h-full flex items-center justify-center overflow-hidden min-h-0"
                >
                  <div
                    use:autoScale={{
                      minSize: nextMinFont,
                      maxSize: 90,
                    }}
                    class="w-full font-black leading-tight opacity-95 text-center break-words select-none"
                    style="color: {stageSettings.next_text_color || '#facc15'};"
                  >
                    {@html renderFormattedText(nextSlide.content)}
                  </div>
                </div>
              {:else}
                <span class="text-zinc-400 text-lg italic my-auto">Fim</span>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Coluna Lateral (Aviso Sempre Visível, Relógio, Timer) -->
        <div
          class="border-l border-zinc-800 bg-zinc-900/50 p-0 flex flex-col gap-0 shrink-0 font-mono text-center overflow-hidden"
          style="width: {Math.max(190, Math.round(footerRatio * 14))}px;"
        >
          <!-- Aviso de Palco -->
          <div
            class="p-2 border-b border-zinc-800 flex flex-col justify-center overflow-hidden {timer.stage_message ? 'bg-emerald-500/20 text-emerald-200' : 'bg-zinc-950/60 text-zinc-400'}"
            style="flex: 40; min-height: 0;"
          >
            <span class="text-xs uppercase font-bold font-sans flex items-center justify-center gap-1 {timer.stage_message ? 'text-emerald-300' : 'text-zinc-400'}">
              <MessageSquare size={14} />
              Aviso
            </span>
            {#if timer.stage_message}
              <p class="font-black leading-tight text-white line-clamp-2 my-auto" style="font-size: {previewAlertSize}px;">
                {timer.stage_message}
              </p>
            {:else}
              <span class="text-sm text-zinc-400 italic my-auto">—</span>
            {/if}
          </div>

          <!-- Horário -->
          <div
            class="bg-zinc-900/80 p-2 border-b border-zinc-800 flex flex-col justify-center overflow-hidden"
            style="flex: 30; min-height: 0;"
          >
            <span class="text-xs text-zinc-400 uppercase block font-sans">Hora</span>
            <span class="font-bold block my-auto" style="color: {stageSettings.clock_color || '#ffffff'}; font-size: {previewClockSize}px;">
              {displayClock}
            </span>
          </div>

          <!-- Timer -->
          <div
            class="bg-zinc-900/80 p-2 flex flex-col justify-center overflow-hidden"
            style="flex: 30; min-height: 0;"
          >
            <span class="text-xs text-zinc-400 uppercase block font-sans truncate">{timer?.label || 'Timer'}</span>
            <span
              class="font-black block tracking-tight my-auto"
              style="color: {timer.remaining_seconds <= 0 && timer.running ? '#ef4444' : stageSettings.timer_color || '#ef4444'}; font-size: {previewTimerSize}px;"
            >
              {formatTime(timer.remaining_seconds)}
            </span>
          </div>
        </div>
      </div>
    {:else}
      <!-- MODO NOVO PADRÃO: 3 LINHAS EMPILHADAS (100% DA LARGURA) -->
      <div class="flex-1 flex flex-col gap-0 min-h-0 w-full h-full">
        <!-- Linha 1: Slide Atual -->
        <div
          class="relative border-b p-2 overflow-hidden bg-zinc-900/70 flex flex-col justify-center min-h-0"
          style="flex: {isCurrentMediaImage ? (currentRatio + nextRatio) : currentRatio}; border-color: {isScripture ? (stageSettings.scripture_border_color || stageSettings.current_border_color || '#3b82f6') : (stageSettings.current_border_color || '#3b82f6')};"
        >
          <div class="absolute top-2 left-3 right-3 flex items-center justify-between pointer-events-none z-10 opacity-85">
            <span
              class="text-xs font-bold uppercase tracking-widest flex items-center gap-1.5 px-2 py-0.5 rounded bg-black/40 border border-white/5"
              style="color: {isScripture ? (stageSettings.scripture_text_color || stageSettings.current_text_color || '#ffffff') : (stageSettings.current_text_color || '#ffffff')};"
            >
              <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
              Slide Atual
            </span>
            {#if isSchedule && activeSlide}
              <span class="text-xs font-bold bg-amber-500/20 text-amber-300 border border-amber-500/40 px-2.5 py-0.5 rounded">
                {activeSlide.label}
              </span>
            {:else if activeSlide?.label}
              <span class="text-xs font-semibold bg-zinc-900/80 text-zinc-300 border border-zinc-800 px-2 py-0.5 rounded">
                {activeSlide.label}
              </span>
            {/if}
          </div>
          {#if isCurrentMediaImage && activeSlide}
            <div class="w-full h-full flex items-center justify-center my-auto p-1 min-h-0 overflow-hidden">
              <img src={activeSlide.content} alt="Atual" class="max-w-full max-h-full object-contain rounded" />
            </div>
          {:else if isSchedule && activeSlide}
            {@const ev = parseScheduleContent(activeSlide.label, activeSlide.content)}
            {@const showBadgeBg = stageSettings.stage_schedule_badge_bg !== false}
            {@const dayColor = stageSettings.stage_schedule_day_color || '#fcd34d'}
            {@const timeColor = stageSettings.stage_schedule_time_color || '#ffffff'}
            <div class="w-full h-full flex flex-col items-center justify-center text-center gap-3 p-3 select-none">
              <div class="flex items-center gap-2.5 flex-wrap justify-center">
                <span
                  class="font-black uppercase tracking-wider {showBadgeBg ? 'px-4 py-1 rounded-full bg-amber-500/20 border border-amber-500/40 shadow' : 'drop-shadow-[0_2px_8px_rgba(0,0,0,0.8)]'}"
                  style="font-size: {stageSettings.stage_schedule_day_font_size ?? 18}px; color: {dayColor};"
                >
                  {ev.day}
                </span>
                {#if ev.time}
                  <span
                    class="font-mono font-bold flex items-center gap-1.5 {showBadgeBg ? 'px-3.5 py-1 rounded-full bg-zinc-800 border border-zinc-700 shadow' : 'drop-shadow-[0_2px_8px_rgba(0,0,0,0.8)]'}"
                    style="font-size: {stageSettings.stage_schedule_time_font_size ?? 16}px; color: {timeColor};"
                  >
                    <Clock size={Math.round((stageSettings.stage_schedule_time_font_size ?? 16) * 1.0)} style="color: {timeColor};" />
                    <span>{ev.time}</span>
                  </span>
                {/if}
              </div>

              <div class="w-full flex-1 min-h-0 flex items-center justify-center">
                <div
                  use:autoScale={{
                    minSize: stageSettings.stage_schedule_title_min_font_size ?? 28,
                    maxSize: stageSettings.stage_schedule_title_max_font_size ?? 180,
                  }}
                  class="w-full font-black leading-tight text-white drop-shadow-md text-center break-words"
                >
                  {ev.title}
                </div>
              </div>

              {#if ev.details}
                <p
                  class="text-zinc-400 font-medium max-w-2xl"
                  style="font-size: {stageSettings.stage_schedule_details_font_size ?? 18}px;"
                >
                  {ev.details}
                </p>
              {/if}
            </div>
          {:else if activeSlide}
            <div class="w-full h-full flex-1 min-h-0 flex items-center justify-center overflow-hidden p-4">
              <div
                use:autoScale={{
                  minSize: currentMinFont,
                  maxSize: 260,
                }}
                class="w-full font-black leading-tight text-center break-words select-none"
                style="color: {isScripture ? (stageSettings.scripture_text_color || stageSettings.current_text_color || '#ffffff') : (stageSettings.current_text_color || '#ffffff')};"
              >
                {@html renderFormattedText(activeSlide.content)}
              </div>
            </div>
          {:else}
            <span class="text-zinc-600 text-xl font-medium my-auto text-center">Aguardando seleção de slide</span>
          {/if}
        </div>

        <!-- Linha 2: Próximo Slide (Ocultado quando for imagem em tela cheia) -->
        {#if !isCurrentMediaImage}
          <div
            class="relative border-b p-4 overflow-hidden bg-zinc-900/40 flex flex-col justify-center min-h-0"
            style="flex: {nextRatio}; border-color: {stageSettings.next_border_color || '#eab308'};"
          >
            <div class="absolute top-1.5 left-2.5 right-2.5 flex items-center justify-between pointer-events-none z-10 opacity-80">
              <span
                class="text-[11px] font-bold uppercase tracking-wider flex items-center gap-1.5 px-2 py-0.5 rounded bg-black/40 border border-white/5"
                style="color: {stageSettings.next_text_color || '#facc15'};"
              >
                <ArrowRight size={12} />
                A Seguir (Próximo)
              </span>
              {#if isSchedule && nextSlide}
                <span class="text-[10px] font-bold bg-yellow-500/20 text-yellow-300 border border-yellow-500/40 px-2 py-0.5 rounded">
                  {nextSlide.label}
                </span>
              {:else if nextSlide?.label}
                <span class="text-[10px] bg-zinc-900/80 text-zinc-400 border border-zinc-800 px-1.5 py-0.5 rounded">
                  {nextSlide.label}
                </span>
              {/if}
            </div>
            {#if isNextMediaImage && nextSlide}
              <div class="w-full h-24 flex items-center justify-center my-auto opacity-85">
                <img src={nextSlide.content} alt="Próximo" class="max-w-full max-h-full object-contain rounded" />
              </div>
            {:else if isSchedule && nextSlide}
              {@const nextEv = parseScheduleContent(nextSlide.label, nextSlide.content)}
              {@const showBadgeBg = stageSettings.stage_schedule_badge_bg !== false}
              {@const dayColor = stageSettings.stage_schedule_day_color || '#fcd34d'}
              {@const timeColor = stageSettings.stage_schedule_time_color || '#ffffff'}
              <div class="w-full h-full flex flex-col items-center justify-center text-center gap-1.5 p-2 select-none">
                <div class="flex items-center gap-2 flex-wrap justify-center">
                  <span
                    class="text-sm font-black uppercase tracking-wider {showBadgeBg ? 'px-3 py-0.5 rounded-full bg-yellow-500/20 border border-yellow-500/40 shadow' : 'drop-shadow-[0_2px_8px_rgba(0,0,0,0.8)]'}"
                    style="color: {dayColor};"
                  >
                    {nextEv.day}
                  </span>
                  {#if nextEv.time}
                    <span
                      class="text-xs font-mono font-bold flex items-center gap-1 {showBadgeBg ? 'px-2.5 py-0.5 rounded-full bg-zinc-800 border border-zinc-700 shadow' : 'drop-shadow-[0_2px_8px_rgba(0,0,0,0.8)]'}"
                      style="color: {timeColor};"
                    >
                      <Clock size={12} style="color: {timeColor};" />
                      <span>{nextEv.time}</span>
                    </span>
                  {/if}
                </div>

                <div class="w-full flex-1 min-h-0 flex items-center justify-center">
                  <div
                    use:autoScale={{
                      minSize: stageSettings.stage_schedule_next_min_font_size ?? 18,
                      maxSize: stageSettings.stage_schedule_next_max_font_size ?? 120,
                    }}
                    class="w-full font-black leading-tight text-white text-center break-words opacity-95"
                  >
                    {nextEv.title}
                  </div>
                </div>

                {#if nextEv.details}
                  <p class="text-xs text-zinc-400 font-medium truncate max-w-md">
                    {nextEv.details}
                  </p>
                {/if}
              </div>
            {:else if nextSlide}
              <div class="w-full h-full flex-1 min-h-0 flex items-center justify-center overflow-hidden p-2">
                <div
                  use:autoScale={{
                    minSize: nextMinFont,
                    maxSize: 180,
                  }}
                  class="w-full font-black leading-tight opacity-95 text-center break-words select-none"
                  style="color: {stageSettings.next_text_color || '#facc15'};"
                >
                  {@html renderFormattedText(nextSlide.content)}
                </div>
              </div>
            {:else}
              <span class="text-zinc-600 text-xs text-center py-2">Fim da mídia</span>
            {/if}
          </div>
        {/if}

        <!-- Linha 3: Barra Inferior Horizontal (Aviso, Hora, Timer — 1:1 com StageView) -->
        <div
          class="bg-zinc-900/50 p-0 flex flex-row gap-0 shrink-0 font-mono text-center overflow-hidden min-h-[128px]"
          style="flex: {footerRatio};"
        >
          <!-- Aviso de Palco -->
          <div
            class="p-4 border-r border-zinc-800 flex flex-col justify-between overflow-hidden {timer.stage_message ? 'bg-emerald-950/40 text-emerald-300' : 'bg-zinc-950/40 text-zinc-500'}"
            style="flex: 40; min-height: 0; min-width: 0;"
          >
            <div class="flex items-center justify-between text-xs font-bold uppercase tracking-wider shrink-0 font-sans {timer.stage_message ? 'text-emerald-400' : 'text-zinc-500'}">
              <span class="flex items-center gap-1.5 truncate">
                <MessageSquare size={15} class="shrink-0" />
                <span>Aviso para o Palco</span>
              </span>
              {#if timer.stage_message}
                <span class="w-2 h-2 rounded-full bg-emerald-400 shrink-0"></span>
              {/if}
            </div>
            <div class="w-full flex-1 min-h-0 flex items-center justify-center overflow-hidden py-1">
              {#if timer.stage_message}
                <p class="line-clamp-2 font-black leading-tight text-white break-words text-center font-sans" style="font-size: {previewAlertSize}px; line-height: 1.15;">
                  {timer.stage_message}
                </p>
              {:else}
                <span class="text-xs font-medium italic text-zinc-600 font-sans">Nenhum aviso ativo</span>
              {/if}
            </div>
            <div class="text-[10px] font-mono uppercase tracking-wider shrink-0 text-right truncate {timer.stage_message ? 'text-emerald-400/80' : 'text-zinc-600'}">
              {timer.stage_message ? 'Mensagem do Operador' : 'Canal do Operador'}
            </div>
          </div>

          <!-- Horário -->
          <div
            class="bg-zinc-900/60 p-4 border-r border-zinc-800 flex flex-col items-center justify-center text-center overflow-hidden"
            style="flex: 30; min-height: 0; min-width: 0;"
          >
            <div class="text-[11px] text-zinc-400 uppercase tracking-widest font-semibold mb-1 flex items-center gap-1.5 shrink-0 font-sans">
              <Clock size={14} class="shrink-0" />
              Horário
            </div>
            <div
              class="font-mono font-bold tracking-tight my-auto truncate"
              style="color: {stageSettings.clock_color || '#ffffff'}; font-size: {previewClockSize}px; line-height: 1.05;"
            >
              {displayClock}
            </div>
            {#if stageSettings.clock_show_date !== false && currentDateLabel}
              <div class="text-xs text-zinc-500 capitalize mt-1 truncate shrink-0 font-sans">{currentDateLabel}</div>
            {/if}
          </div>

          <!-- Timer -->
          <div
            class="bg-zinc-900/60 p-4 flex flex-col items-center justify-center text-center relative overflow-hidden min-h-0 min-w-0"
            style="flex: 30;"
          >
            <div class="text-xs text-zinc-400 uppercase tracking-widest font-semibold mb-1 flex items-center gap-1.5 shrink-0 truncate font-sans">
              <Hourglass size={14} class="shrink-0" />
              {timer?.label || 'Cronômetro'}
            </div>
            {#if timer && timer.duration_seconds > 0}
              <div
                class="font-mono font-black tracking-tighter my-auto truncate {timerIsOvertime ? 'text-red-500' : timerIsNearEnd ? 'text-amber-400' : ''}"
                style="color: {timerIsOvertime ? '#ef4444' : timerIsNearEnd ? '#f59e0b' : stageSettings.timer_color || '#ef4444'}; font-size: {previewTimerSize}px; line-height: 1.05;"
              >
                {formatTime(timer.remaining_seconds, timerIsOvertime)}
              </div>
              {#if timerIsOvertime}
                <div class="mt-1 text-xs font-bold uppercase tracking-wider text-red-400 flex items-center gap-1 bg-red-500/20 px-2 py-0.5 rounded-full shrink-0 font-sans">
                  <AlertTriangle size={12} class="shrink-0" />
                  Tempo Excedido
                </div>
              {:else if timerIsNearEnd}
                <div class="mt-1 text-xs font-bold uppercase tracking-wider text-amber-400 bg-amber-500/20 px-2 py-0.5 rounded-full shrink-0 font-sans">
                  Último Minuto
                </div>
              {/if}
            {:else}
              <div
                class="font-mono font-bold text-zinc-600 my-auto truncate"
                style="font-size: {Math.round(previewTimerSize * 0.75)}px; line-height: 1.05;"
              >
                00:00
              </div>
            {/if}
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>
