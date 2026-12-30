<script lang="ts">
  import { fade } from 'svelte/transition';
  import type {
    Slide,
    MediaItem,
    PublicDisplaySettings,
    ChurchBrandSettings,
    DisplayMode,
  } from '$lib/types';
  import { renderFormattedText } from '$lib/markdown';
  import {
    resolveBackground,
    resolveMediaUrl,
    type ResolvedBackground,
  } from '$lib/backgrounds';
  import { backgroundStylesStore } from '$lib/displaySettings';
  import { fontStackFor } from '$lib/fonts';
  import { autoScale } from '$lib/autoScale';
  import { Clock, Hourglass, Volume2 } from 'lucide-svelte';

  let {
    publicSettings,
    churchBrand,
    activeSlide,
    activeMedia,
    displayMode = 'live',
    wallpaperPath = '',
    wallpaperMode = 'cover',
    resolvedWallpaper,
    timer = null,
  }: {
    publicSettings: PublicDisplaySettings;
    churchBrand?: ChurchBrandSettings;
    activeSlide?: Slide;
    activeMedia?: MediaItem;
    displayMode?: DisplayMode;
    wallpaperPath?: string;
    wallpaperMode?: string;
    resolvedWallpaper?: ResolvedBackground;
    timer?: {
      running: boolean;
      duration_seconds: number;
      remaining_seconds: number;
      label?: string;
      stage_message?: string;
      is_overtime?: boolean;
      warning_threshold_seconds?: number;
    } | null;
  } = $props();

  function formatPreviewTimer(remaining: number, isOvertime = false): string {
    const isNeg = remaining < 0 || isOvertime;
    const abs = Math.abs(remaining);
    const m = Math.floor(abs / 60);
    const s = abs % 60;
    return `${isNeg ? '-' : ''}${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  }

  let containerWidth = $state<number>(320);
  const scale = $derived(containerWidth > 0 ? containerWidth / 1920 : 0.16666);

  const isScripture = $derived(activeMedia?.kind === 'scripture');
  const isImageMedia = $derived(activeMedia?.kind === 'image');
  const imageFadeDuration = $derived.by(() => {
    if (publicSettings?.image_fade_enabled === false) return 0;
    return publicSettings?.image_fade_duration_ms ?? 500;
  });
  const isSchedule = $derived(activeMedia?.kind === 'schedule');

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

  const alignH = $derived.by<'left' | 'center' | 'right' | 'justify'>(() => {
    if (isScripture) {
      return publicSettings?.scripture_align_h || 'center';
    }
    return (activeSlide?.align_h || activeMedia?.align_h || publicSettings?.lyrics_align_h || 'center') as any;
  });

  const alignV = $derived.by<'top' | 'center' | 'bottom'>(() => {
    if (isScripture) {
      return publicSettings?.scripture_align_v || 'center';
    }
    return (activeSlide?.align_v || activeMedia?.align_v || publicSettings?.lyrics_align_v || 'center') as any;
  });

  const minFontSize = $derived(
    isScripture
      ? (publicSettings?.scripture_min_font_size ?? 28)
      : (publicSettings?.lyrics_min_font_size ?? publicSettings?.min_font_size ?? 24)
  );

  const maxFontSize = $derived(
    isScripture
      ? (publicSettings?.scripture_max_font_size ?? 140)
      : (publicSettings?.lyrics_max_font_size ?? publicSettings?.max_font_size ?? 128)
  );

  const fillSpace = $derived(
    isScripture
      ? (publicSettings?.scripture_fill_space !== false)
      : (publicSettings?.fill_space !== false)
  );

  const resolvedBg = $derived(
    activeMedia?.kind === 'timer' && activeMedia.lower_image_url
      ? resolveBackground(activeMedia.lower_image_url, $backgroundStylesStore)
      : (resolvedWallpaper ?? resolveBackground(wallpaperPath, $backgroundStylesStore))
  );
  const activeTextColor = $derived(resolvedBg.textColor || '#ffffff');
  const wallpaperFit = $derived(publicSettings?.wallpaper_fit || wallpaperMode || 'contain');

  const marginTop = $derived(Number(publicSettings?.margin_top ?? 32));
  const marginBottom = $derived(Number(publicSettings?.margin_bottom ?? 32));
  const marginHorizontal = $derived(Number(publicSettings?.margin_horizontal ?? 48));
  const applyMargins = $derived(
    (!isImageMedia || !publicSettings.ignore_margins_for_media) &&
    !(isSchedule && activeSlide?.lower_content)
  );

  const imageFitClass = $derived.by(() => {
    switch (publicSettings.image_fit) {
      case 'cover':
        return 'w-full h-full object-cover';
      case 'fill':
        return 'w-full h-full object-fill';
      case 'center':
        return 'max-w-full max-h-full object-none';
      case 'contain':
      default:
        return 'w-full h-full object-contain';
    }
  });

  const activeLogoUrl = $derived.by<string>(() => {
    if (!churchBrand?.show_logo_on_public) return '';
    const variant = churchBrand.logo_variant || 'primary';
    if (variant === 'primary' && churchBrand.logo_primary) return churchBrand.logo_primary;
    if (variant === 'dark' && churchBrand.logo_dark) return churchBrand.logo_dark;
    if (variant === 'light' && churchBrand.logo_light) return churchBrand.logo_light;
    if (variant === 'full' && churchBrand.logo_full) return churchBrand.logo_full;
    return (
      churchBrand.logo_primary ||
      churchBrand.logo_light ||
      churchBrand.logo_dark ||
      churchBrand.logo_full ||
      ''
    );
  });

  const logoPositionStyles = $derived.by<string>(() => {
    const mx = churchBrand?.logo_margin_horizontal ?? 24;
    const my = churchBrand?.logo_margin_vertical ?? 24;
    switch (churchBrand?.logo_position) {
      case 'top-left':
        return `top: ${my}px; left: ${mx}px;`;
      case 'bottom-left':
        return `bottom: ${my}px; left: ${mx}px;`;
      case 'bottom-right':
        return `bottom: ${my}px; right: ${mx}px;`;
      case 'top-right':
      default:
        return `top: ${my}px; right: ${mx}px;`;
    }
  });

  const presentationFontStack = $derived(fontStackFor(publicSettings?.presentation_font_family));

  function getScriptureInfo(label: string | undefined, artistOrRef: string | undefined) {
    let ref = label || activeMedia?.title || 'Bíblia';
    const version = artistOrRef?.trim() || '';
    if (version && ref.endsWith(version)) {
      ref = ref.slice(0, -version.length).trim();
    }
    return { ref, version };
  }
</script>

<div
  bind:clientWidth={containerWidth}
  class="w-full aspect-video rounded-none bg-black border border-neutral-800 flex flex-col items-center justify-center relative overflow-hidden shadow-inner select-none font-sans"
>
  <!-- Canvas Virtual 1920x1080 Espelhado 1:1 via CSS Transform -->
  <div
    style="width: 1920px; height: 1080px; transform: scale({scale}); transform-origin: top left; position: absolute; top: 0; left: 0; pointer-events: none;{presentationFontStack ? ` font-family: ${presentationFontStack};` : ''}"
    class="relative bg-black text-white overflow-hidden flex items-center justify-center select-none"
  >
    {#if displayMode === 'blackout'}
      <!-- Blackout total da projeção -->
      <div class="absolute inset-0 bg-black z-30 flex items-center justify-center">
        <span class="text-4xl font-black text-red-500 uppercase tracking-widest px-8 py-3 rounded-xl bg-red-950/80 border border-red-800/80 shadow-2xl">
          Blackout
        </span>
      </div>
    {:else}
      <!-- Fundo / Papel de Parede Ativo (Espelhando 100% o PublicView) -->
      {#if resolvedBg.isCss || resolvedBg.isImage || resolvedBg.isVideo}
        <div
          class="absolute inset-0 z-0 overflow-hidden flex items-center justify-center pointer-events-none"
          style={publicSettings?.wallpaper_safe_margins
            ? `box-sizing: border-box; padding-top: ${marginTop}px; padding-bottom: ${marginBottom}px; padding-left: ${marginHorizontal}px; padding-right: ${marginHorizontal}px;`
            : ''}
        >
          {#if resolvedBg.isCss}
            <div
              class="w-full h-full {resolvedBg.className}"
              style="{resolvedBg.style}; {publicSettings?.wallpaper_safe_margins ? 'border-radius: 1rem;' : ''}"
            ></div>
          {:else if resolvedBg.isVideo}
            <video
              src={resolvedBg.url}
              class="w-full h-full {wallpaperFit === 'contain' ? 'object-contain' : wallpaperFit === 'fill' ? 'object-fill' : 'object-cover'} {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl' : ''}"
              autoplay
              loop
              muted
              playsinline
            ></video>
          {:else if wallpaperFit === 'repeat'}
            <div
              class="w-full h-full {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl overflow-hidden' : ''}"
              style="background-image: url('{resolvedBg.url}'); background-repeat: repeat;"
            ></div>
          {:else if wallpaperFit === 'contain'}
            <img
              src={resolvedBg.url}
              alt="Fundo"
              class="w-full h-full object-contain {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl' : ''}"
            />
          {:else if wallpaperFit === 'fill'}
            <img
              src={resolvedBg.url}
              alt="Fundo"
              class="w-full h-full object-fill {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl' : ''}"
            />
          {:else if wallpaperFit === 'center'}
            <img
              src={resolvedBg.url}
              alt="Fundo"
              class="max-w-full max-h-full object-none {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl' : ''}"
            />
          {:else}
            <!-- cover -->
            <img
              src={resolvedBg.url}
              alt="Fundo"
              class="w-full h-full object-cover {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl' : ''}"
            />
          {/if}

          <!-- Backdrop opcional que escurece o fundo geral -->
          {#if publicSettings.darken_background && activeSlide && !isImageMedia}
            <div class="absolute inset-0 bg-black/60 backdrop-blur-[2px] transition-all duration-300 {publicSettings?.wallpaper_safe_margins ? 'rounded-2xl' : ''}"></div>
          {/if}
        </div>
      {/if}

      <!-- Logotipo da Igreja sobreposto no preview com posição real -->
      {#if activeLogoUrl}
        <div
          class="absolute pointer-events-none z-20"
          style="{logoPositionStyles} opacity: {(churchBrand?.logo_opacity ?? 85) / 100};"
        >
          <img
            src={resolveMediaUrl(activeLogoUrl)}
            alt={churchBrand?.name || 'Logo'}
            class="object-contain drop-shadow-[0_2px_12px_rgba(0,0,0,0.8)]"
            style="max-width: {churchBrand?.logo_size || 64}px; max-height: {churchBrand?.logo_size || 64}px;"
          />
        </div>
      {/if}

      <!-- Camada de Conteúdo do Slide com Margens Proporcionais e Auto-Scale Fiel -->
      <div
        class="relative z-10 w-full h-full box-border flex flex-col items-center justify-center overflow-hidden"
        style={applyMargins
          ? `box-sizing: border-box; padding-top: ${marginTop}px; padding-bottom: ${marginBottom}px; padding-left: ${marginHorizontal}px; padding-right: ${marginHorizontal}px;`
          : 'box-sizing: border-box;'}
      >
        {#if displayMode === 'cleartext'}
          <div class="text-3xl font-light text-neutral-400 italic bg-black/50 px-8 py-3 rounded-2xl border border-white/10 drop-shadow">
            Texto Oculto (Fundo Ativo)
          </div>
        {:else if activeSlide}
          {#if isImageMedia}
            {#key activeSlide.content}
              <div
                transition:fade={{ duration: imageFadeDuration }}
                class="w-full flex-1 min-h-0 flex items-center justify-center overflow-hidden pointer-events-none"
              >
                <img src={resolveMediaUrl(activeSlide.content)} alt={activeMedia?.title} class={imageFitClass} />
              </div>
            {/key}
          {:else if activeMedia?.kind === 'video'}
            <div class="w-full flex-1 min-h-0 flex items-center justify-center overflow-hidden">
              <video src={resolveMediaUrl(activeSlide.content)} class="w-full h-full object-contain" autoplay loop muted playsinline>
                <track kind="captions" label="Sem áudio no preview" />
              </video>
            </div>
          {:else if activeMedia?.kind === 'timer'}
            {@const remainingSecs = timer && timer.duration_seconds > 0 ? timer.remaining_seconds : parseInt(activeSlide.content || '0', 10) || 0}
            {#if remainingSecs > 0}
              {@const isNearEnd = !!timer && timer.duration_seconds > 0 && timer.remaining_seconds <= (timer.warning_threshold_seconds || 60)}
              {@const showTimerBox = publicSettings.timer_box_background ?? true}
              {@const timerBgOpacity = (publicSettings.timer_bg_opacity ?? 65) / 100}
              {@const digitsSize = Math.max(26, Math.round((publicSettings.timer_digits_font_size ?? 130) * 0.38))}
              {@const titleSize = Math.max(10, Math.round((publicSettings.timer_title_font_size ?? 22) * 0.5))}
              {@const msgSize = Math.max(9, Math.round((publicSettings.timer_message_font_size ?? 18) * 0.5))}
              {@const textColor = publicSettings.timer_text_color || '#ffffff'}
              <div class="w-full flex-1 h-full min-h-0 min-w-0 flex flex-col items-center justify-center select-none animate-in fade-in duration-150">
                <div
                  class="w-[85%] px-5 py-3 rounded-2xl flex flex-col items-center justify-center text-center gap-2 {showTimerBox ? (isNearEnd ? 'bg-amber-950/60 border border-amber-500/80 shadow-xl' : 'border border-white/20 shadow-xl backdrop-blur-md') : 'bg-transparent border-0 shadow-none'}"
                  style={showTimerBox && !isNearEnd ? `background-color: rgba(0, 0, 0, ${timerBgOpacity});` : ''}
                >
                  <div
                    class="flex items-center gap-1.5 font-bold uppercase tracking-wider {isNearEnd ? 'text-amber-300' : ''}"
                    style="font-size: {titleSize}px; color: {!isNearEnd ? textColor : undefined};"
                  >
                    <Hourglass size={Math.round(titleSize * 0.9)} />
                    <span>{activeMedia?.title || timer?.label || 'Cronômetro'}</span>
                  </div>
                  <div
                    class="font-mono font-black leading-none drop-shadow {isNearEnd ? 'text-amber-400' : ''}"
                    style="font-size: {digitsSize}px; color: {!isNearEnd ? textColor : undefined};"
                  >
                    {formatPreviewTimer(remainingSecs, false)}
                  </div>
                  {#if activeSlide.lower_content || timer?.stage_message}
                    <p
                      class="truncate max-w-full font-medium opacity-90"
                      style="font-size: {msgSize}px; color: {!isNearEnd ? textColor : undefined};"
                    >
                      {activeSlide.lower_content || timer?.stage_message}
                    </p>
                  {/if}
                </div>
              </div>
            {:else}
              <!-- Ao terminar o timer (00:00), oculta o card e exibe apenas o papel de parede ativo -->
              <div class="w-full flex-1 h-full min-h-0 min-w-0"></div>
            {/if}
          {:else if activeMedia?.kind === 'audio'}
            {#if publicSettings.audio_show_waveform_on_public}
              <div class="w-full flex-1 h-full min-h-0 min-w-0 flex flex-col items-center justify-center select-none animate-in fade-in duration-150">
                <div class="px-5 py-3 rounded-2xl bg-black/60 border border-white/20 backdrop-blur-md shadow-xl flex flex-col items-center gap-2 max-w-[80%] text-center">
                  <div class="w-8 h-8 rounded-lg bg-gradient-to-tr from-emerald-600 to-teal-400 flex items-center justify-center text-white shadow">
                    <Volume2 size={16} />
                  </div>
                  <div class="text-xs font-bold text-white truncate max-w-full">
                    {activeMedia?.title || 'Faixa de Áudio'}
                  </div>
                  <!-- Mini Waveforms -->
                  <div class="flex items-end justify-center gap-0.5 h-5 w-24">
                    {#each [40, 75, 55, 95, 30, 85, 60, 100, 45, 90, 70, 35] as baseH, i}
                      <div
                        class="w-1 rounded-full bg-emerald-400 animate-audio-bar"
                        style="height: {baseH}%; animation-delay: {(i % 4) * 0.16}s;"
                      ></div>
                    {/each}
                  </div>
                </div>
              </div>
            {:else}
              <!-- Modo limpo padrão de áudio: tela limpa com papel de parede -->
              <div class="w-full flex-1 h-full min-h-0 min-w-0"></div>
            {/if}
          {:else if isSchedule && activeSlide.lower_content}
            <!-- Agenda com arte/convite em tela cheia no Public (texto permanece no Stage) -->
            <div class="absolute inset-0 w-full h-full flex items-center justify-center bg-black overflow-hidden">
              <img
                src={resolveMediaUrl(activeSlide.lower_content)}
                alt={activeSlide.label || 'Agenda'}
                class="w-full h-full {publicSettings.image_fit === 'contain' ? 'object-contain' : publicSettings.image_fit === 'fill' ? 'object-fill' : 'object-cover'}"
              />
            </div>
          {:else if isSchedule}
            <!-- Agenda / Programação de Cultos e Festividades -->
            {@const ev = parseScheduleContent(activeSlide.label, activeSlide.content)}
            {@const showBoxBg = publicSettings.schedule_box_background ?? true}
            {@const boxOpacity = (publicSettings.schedule_bg_opacity ?? 65) / 100}
            {@const maxWidthPct = publicSettings.schedule_max_width_percent ?? 80}
            {@const padClass = publicSettings.schedule_padding === 'compact'
              ? 'p-5 sm:p-7 md:p-9 gap-4'
              : publicSettings.schedule_padding === 'spacious'
                ? 'p-10 sm:p-16 md:p-20 gap-8'
                : 'p-8 sm:p-12 md:p-16 gap-6'}
            {@const schedAlign = publicSettings.schedule_align_h ?? 'center'}
            <div class="w-full flex-1 h-full min-h-0 min-w-0 flex flex-col items-center justify-center overflow-hidden select-none">
              <div
                class="w-full rounded-3xl transition-all shadow-2xl flex flex-col justify-center {padClass} {schedAlign === 'left' ? 'items-start text-left' : schedAlign === 'right' ? 'items-end text-right' : 'items-center text-center'}"
                style="max-width: {maxWidthPct}%; {showBoxBg ? `background-color: rgba(0, 0, 0, ${boxOpacity}); backdrop-filter: blur(16px); -webkit-backdrop-filter: blur(16px); border: 1px solid rgba(255, 255, 255, 0.15);` : 'background: transparent; border: none; box-shadow: none;'}"
              >
                <!-- Badges de Topo: Dia da Semana e Horário -->
                {#if publicSettings.schedule_show_badges !== false}
                  {@const showBadgeBg = publicSettings.schedule_badge_bg !== false}
                  {@const dayColor = publicSettings.schedule_day_color || '#fcd34d'}
                  {@const timeColor = publicSettings.schedule_time_color || '#ffffff'}
                  <div class="flex items-center gap-3 flex-wrap {schedAlign === 'left' ? 'justify-start' : schedAlign === 'right' ? 'justify-end' : 'justify-center'}">
                    <span
                      class="font-black uppercase tracking-wider {showBadgeBg ? 'px-5 py-1.5 rounded-full bg-amber-500/25 border border-amber-500/50 shadow-lg' : 'drop-shadow-[0_2px_8px_rgba(0,0,0,0.8)]'}"
                      style="font-size: {publicSettings.schedule_day_font_size ?? 20}px; color: {dayColor};"
                    >
                      {ev.day}
                    </span>
                    {#if ev.time}
                      <span
                        class="font-mono font-bold flex items-center gap-2 {showBadgeBg ? 'px-4 py-1.5 rounded-full bg-white/10 border border-white/20 shadow-lg' : 'drop-shadow-[0_2px_8px_rgba(0,0,0,0.8)]'}"
                        style="font-size: {publicSettings.schedule_time_font_size ?? 18}px; color: {timeColor};"
                      >
                        <Clock size={Math.round((publicSettings.schedule_time_font_size ?? 18) * 1.0)} style="color: {timeColor};" />
                        <span>{ev.time}</span>
                      </span>
                    {/if}
                  </div>
                {/if}

                <!-- Título do Evento com Auto-Scale -->
                <div class="w-full flex-1 min-h-[100px] max-h-[380px] flex items-center {schedAlign === 'left' ? 'justify-start' : schedAlign === 'right' ? 'justify-end' : 'justify-center'} overflow-hidden">
                  <div
                    use:autoScale={{
                      minSize: publicSettings.schedule_title_min_font_size ?? 32,
                      maxSize: publicSettings.schedule_title_max_font_size ?? 110,
                    }}
                    style="color: {activeTextColor};"
                    class="w-full font-black tracking-tight leading-tight drop-shadow-[0_4px_24px_rgba(0,0,0,0.95)] {schedAlign === 'left' ? 'text-left' : schedAlign === 'right' ? 'text-right' : 'text-center'}"
                  >
                    {ev.title}
                  </div>
                </div>

                <!-- Detalhes do Evento -->
                {#if ev.details}
                  <div
                    class="text-neutral-300 font-medium tracking-wide opacity-90 drop-shadow-[0_2px_12px_rgba(0,0,0,0.9)] max-w-3xl {schedAlign === 'left' ? 'text-left' : schedAlign === 'right' ? 'text-right' : 'text-center'}"
                    style="font-size: {publicSettings.schedule_details_font_size ?? 20}px;"
                  >
                    {ev.details}
                  </div>
                {/if}

                <!-- Identificador da Agenda no Rodapé -->
                {#if (publicSettings.schedule_show_footer !== false) && activeMedia?.title}
                  <div class="pt-4 border-t border-white/10 text-xs sm:text-sm text-neutral-400 uppercase tracking-widest font-semibold opacity-75 {schedAlign === 'left' ? 'text-left w-full' : schedAlign === 'right' ? 'text-right w-full' : 'text-center'}">
                    {activeMedia.title}
                  </div>
                {/if}
              </div>
            </div>
          {:else}
            <!-- Slide de Texto / Música / Bíblia Fiel 1:1 com PublicView -->
            <div
              class="w-full flex-1 h-full min-h-0 min-w-0 flex flex-col overflow-hidden animate-in fade-in duration-150 {alignH === 'left' ? 'text-left items-start' : alignH === 'right' ? 'text-right items-end' : alignH === 'justify' ? 'text-justify items-stretch' : 'text-center items-center'}"
            >
              <div
                class="flex flex-col justify-between w-full h-full flex-1 min-h-0 overflow-hidden {fillSpace ? 'w-full' : 'max-w-5xl'} {publicSettings.text_box_background ? 'bg-black/65 backdrop-blur-md rounded-3xl p-6 sm:p-10 md:p-14 border border-white/10 shadow-2xl transition-all' : ''}"
              >
                <div class="w-full flex-1 min-h-0 flex flex-col overflow-hidden {alignV === 'top' ? 'justify-start' : alignV === 'bottom' ? 'justify-end' : 'justify-center'}">
                  <div
                    use:autoScale={{
                      minSize: minFontSize,
                      maxSize: maxFontSize,
                    }}
                    style="color: {activeTextColor};"
                    class="w-full font-bold tracking-tight drop-shadow-[0_4px_24px_rgba(0,0,0,0.95)] {isScripture ? 'leading-snug' : 'leading-tight'} select-none {alignH === 'left' ? 'text-left' : alignH === 'right' ? 'text-right' : alignH === 'justify' ? 'text-justify' : 'text-center'} {publicSettings.word_wrap ? 'whitespace-normal break-words' : 'whitespace-nowrap'}"
                  >
                    {@html renderFormattedText(activeSlide.content)}
                  </div>

                  {#if isScripture && (publicSettings.scripture_show_reference !== false) && publicSettings.scripture_reference_position === 'below_text'}
                    {@const { ref, version } = getScriptureInfo(activeSlide.label, activeMedia?.artist_or_ref)}
                    <div
                      class="mt-6 flex items-center {alignH === 'left' ? 'justify-start' : alignH === 'right' ? 'justify-end' : 'justify-center'} gap-4 drop-shadow-[0_2px_12px_rgba(0,0,0,0.9)] shrink-0"
                    >
                      <span
                        style="color: {activeTextColor}; font-size: {Math.max(16, (publicSettings.scripture_reference_font_size ?? 28) * 0.9)}px;"
                        class="font-bold tracking-tight opacity-90"
                      >
                        {ref}
                      </span>
                      {#if version}
                        <span
                          style="font-size: {Math.max(11, Math.round((publicSettings.scripture_reference_font_size ?? 28) * 0.55))}px;"
                          class="px-3 py-1 rounded-md bg-white/15 border border-white/20 uppercase font-mono font-bold tracking-wider text-neutral-100 shadow-md"
                        >
                          {version}
                        </span>
                      {/if}
                    </div>
                  {/if}
                </div>

                {#if isScripture && (publicSettings.scripture_show_reference !== false) && (publicSettings.scripture_reference_position ?? 'footer') === 'footer'}
                  {@const { ref, version } = getScriptureInfo(activeSlide.label, activeMedia?.artist_or_ref)}
                  <div
                    class="w-full mt-auto pt-6 flex items-center justify-between gap-4 border-t border-white/10 shrink-0 drop-shadow-[0_2px_12px_rgba(0,0,0,0.9)]"
                  >
                    <span
                      style="color: {activeTextColor}; font-size: {publicSettings.scripture_reference_font_size ?? 28}px;"
                      class="font-bold tracking-tight"
                    >
                      {ref}
                    </span>
                    {#if version}
                      <span
                        style="font-size: {Math.max(12, Math.round((publicSettings.scripture_reference_font_size ?? 28) * 0.55))}px;"
                        class="px-4 py-1.5 rounded-lg bg-white/15 border border-white/20 uppercase font-mono font-bold tracking-wider text-neutral-100 shadow-md"
                      >
                        {version}
                      </span>
                    {/if}
                  </div>
                {:else if !isScripture && publicSettings.show_metadata && (activeMedia?.title || activeMedia?.artist_or_ref)}
                  <div class="text-neutral-300 text-2xl font-medium mt-6 opacity-80 drop-shadow-[0_2px_8px_rgba(0,0,0,0.9)]">
                    {activeMedia.title}{activeMedia.artist_or_ref ? ` — ${activeMedia.artist_or_ref}` : ''}
                  </div>
                {/if}
              </div>
            </div>
          {/if}
        {:else if !wallpaperPath}
          <!-- Sem mídia ao vivo e sem papel de parede -->
          <div class="flex flex-col items-center justify-center text-center text-neutral-500 gap-4">
            <img
              src={resolveMediaUrl('/branding/open-presenter-app-icon.svg')}
              alt="OpenPresenter"
              class="w-20 h-20 rounded-2xl shadow-xl opacity-80"
            />
            <span class="text-xl text-neutral-400 font-medium">Aguardando slide</span>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <!-- Indicador 16:9 discreto -->
  <span class="absolute top-1.5 right-1.5 text-[11px] leading-none text-neutral-200 bg-black/75 border border-white/15 px-1.5 py-0.5 rounded-none font-mono pointer-events-none z-20">
    16:9
  </span>
</div>
