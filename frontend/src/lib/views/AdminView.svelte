<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { createSetlistController, getSetlist } from '$lib/api/setlists';
  import { cn } from '$lib/utils';
  import {
    presentationState,
    mediaItemsList,
    activeSetlist,
    isWsConnected,
    connectedClients,
    initWebSocket,
    reconnectWebSocket,
    selectSlide,
    setDisplayMode,
    stopPresentation as wsStopPresentation,
    toggleBlackout,
    toggleClearText,
    removeSetlistItem,
    clearSetlistItems,
    renameSetlistItem,
    reorderSetlistItems,
    startTimer,
    pauseTimer,
    resetTimer,
    setTimer,
    quickPresentMedia,
    reloadOutputs,
  } from '$lib/ws';
  import { formatDuration, readHttpError } from '$lib/media';
  import type {
    MediaItem,
    MediaKind,
    Setlist,
    SetlistSummary,
    Slide,
    Song,
    ImageMediaItem,
    ParsedReference,
    BibleVersionSummary,
    BibleVerse,
  } from '$lib/types';
  import { renderFormattedText } from '$lib/markdown';
  import Button from '$lib/components/ui/Button.svelte';
  import Badge from '$lib/components/ui/Badge.svelte';
  import MediaItemRow from '$lib/components/ui/MediaItemRow.svelte';
  import CommandPalette from '$lib/components/CommandPalette.svelte';
  import SongEditorModal from '$lib/components/SongEditorModal.svelte';
  import SettingsModal, { type SettingsTab } from '$lib/components/SettingsModal.svelte';
  import TeamsModal from '$lib/components/TeamsModal.svelte';
  import SystemMetricsFooter from '$lib/components/SystemMetricsFooter.svelte';
  import SetlistModal from '$lib/components/SetlistModal.svelte';
  import QuickItemModal from '$lib/components/QuickItemModal.svelte';
  import { SECTION_HEADER_COLORS, resolveSectionColor } from '$lib/components/quick-item/defaults';
  import ScheduleEditorModal from '$lib/components/ScheduleEditorModal.svelte';
  import TimerEditorModal from '$lib/components/TimerEditorModal.svelte';
  import BottomPanel from '$lib/components/BottomPanel.svelte';
  import ImageSelectorModal from '$lib/components/ImageSelectorModal.svelte';
  import ImagePreviewModal from '$lib/components/ImagePreviewModal.svelte';
  import ShareOutputsModal from '$lib/components/ShareOutputsModal.svelte';
  import StagePreviewBox from '$lib/components/StagePreviewBox.svelte';
  import PublicPreviewBox from '$lib/components/PublicPreviewBox.svelte';
  import TimerControlPanel from '$lib/components/TimerControlPanel.svelte';
  import ContextMenu, { type MenuItem } from '$lib/components/ContextMenu.svelte';
  import { fetchUpdateCheck, type UpdateCheckResponse } from '$lib/updater';
  import {
    syncDisplaySettingsFromBackend,
    stageSettingsStore,
    publicSettingsStore,
    churchBrandStore,
  } from '$lib/displaySettings';
  import { refreshBibles } from '$lib/bibles';
  import { notifySuccess, notifyError } from '$lib/toast';
  import {
    themeStore,
    sectionsStore,
    previewLabelsStore,
    setlistViewModeStore,
    setSetlistViewMode,
    type SetlistViewMode,
    applyTheme,
    initAppTheme,
    getSectionStyle,
  } from '$lib/settings';
  import { resolveBackground } from '$lib/backgrounds';
  import { loadCustomItems, saveOrUpdateCustomItem } from '$lib/customItems';
  import {
    Search,
    MonitorPlay,
    Tv,
    Eye,
    EyeOff,
    Slash,
    ExternalLink,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ChevronsDownUp,
    ChevronsUpDown,
    ChevronUp,
    Wifi,
    WifiOff,
    Radio,
    Clock,
    Layers,
    LayoutGrid,
    Rows3,
    ListFilter,
    Plus,
    Play,
    Pause,
    RotateCcw,
    RefreshCw,
    Timer,
    Square,
    Settings,
    Music,
    Bookmark,
    FileText,
    BookOpen,
    ArrowUp,
    ArrowDown,
    ArrowUpToLine,
    Pencil,
    Edit3,
    Trash2,
    Check,
    CheckCircle2,
    Eraser,
    Filter,
    PanelLeftClose,
    PanelLeftOpen,
    PanelRightClose,
    PanelRightOpen,
    ImageIcon,
    Folder,
    QrCode,
    Sparkles,
    Globe,
    Cast,
    Smartphone,
    Laptop,
    ScrollText,
    Video,
    CalendarDays,
    Copy,
    Type,
    X,
    Users,
    Film,
    Volume2,
    VolumeX,
    Repeat1,
    Hourglass,
    AlertTriangle,
  } from 'lucide-svelte';
  import {
    initAudioPlayer,
    prepareTrack,
    playTrack,
    togglePlayTrack,
    stopTrack,
    resetTrack,
    seekTrack,
    setTrackVolume,
    toggleTrackMute,
    toggleTrackLoop,
    currentTrackStore,
    isAudioPlayingStore,
    audioCurrentTimeStore,
    audioDurationStore,
    audioVolumeStore,
    isAudioMutedStore,
    isAudioLoopingStore,
  } from '$lib/audioPlayer';
  import { castStore } from '$lib/cast';

  let selectedMediaId = $state<string>('song-1');
  let searchQuery = $state<string>('');
  let filterKind = $state<MediaKind | 'all'>('all');
  let showCategoryFilters = $state(false);
  let stageClock = $state<string>('');
  let isCommandPaletteOpen = $state(false);
  let isSongEditorOpen = $state(false);
  let isSettingsOpen = $state(false);
  let isTeamsModalOpen = $state(false);
  let isSetlistModalOpen = $state(false);
  let isQuickItemModalOpen = $state(false);
  let isScheduleEditorOpen = $state(false);
  let editingScheduleItem = $state<MediaItem | null>(null);
  let quickItemMode = $state<'header' | 'announcement'>('header');
  let isRenameModalOpen = $state(false);
  let isConfirmCloseAudioOpen = $state(false);
  let confirmModal = $state<{
    open: boolean;
    title: string;
    description: string;
    confirmLabel: string;
    onConfirm: (() => Promise<void> | void) | null;
  }>({
    open: false,
    title: '',
    description: '',
    confirmLabel: 'Confirmar',
    onConfirm: null,
  });
  let renameModalEl = $state<HTMLDivElement | null>(null);
  let renameInputEl = $state<HTMLInputElement | null>(null);
  let closeAudioModalEl = $state<HTMLDivElement | null>(null);
  let confirmModalEl = $state<HTMLDivElement | null>(null);
  let previousFocusedBeforeModal: HTMLElement | null = null;
  const isMacPlatform =
    typeof navigator !== 'undefined' && /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);
  const shortcutMod = isMacPlatform ? '⌘' : 'Ctrl+';
  let isAudioWidgetDismissed = $state(false);
  let lastActivePlaybackUrl = $state('');
  let isSetlistSelectorOpen = $state(false);
  let isAddMenuOpen = $state(false);
  let isImageSelectorOpen = $state(false);
  let imageSelectorMode = $state<'single' | 'folder'>('single');
  let isLowerThirdImageSelectorOpen = $state(false);
  let targetLowerThirdItem = $state<MediaItem | null>(null);
  let isShareOutputsOpen = $state(false);
  let shareOutputsTab = $state<'stage' | 'public' | 'remote' | 'lower' | 'cast'>('stage');
  let isConnectionsDropdownOpen = $state(false);
  let isOutputsMenuOpen = $state(false);
  let previewImage = $state<ImageMediaItem | null>(null);
  let isPreviewImageOpen = $state(false);

  // Controle de Sidebars Colapsáveis
  let isSetlistSidebarOpen = $state(true);
  let isPreviewSidebarOpen = $state(true);
  let isOutputControlsCollapsed = $state(
    typeof window !== 'undefined' && localStorage.getItem('output_controls_collapsed') === 'true'
  );

  function toggleOutputControlsCollapse() {
    isOutputControlsCollapsed = !isOutputControlsCollapsed;
    if (typeof window !== 'undefined') {
      localStorage.setItem('output_controls_collapsed', String(isOutputControlsCollapsed));
    }
  }

  let isPublicPreviewCollapsed = $state(
    typeof window !== 'undefined' && localStorage.getItem('public_preview_collapsed') === 'true'
  );

  function togglePublicPreviewCollapse() {
    isPublicPreviewCollapsed = !isPublicPreviewCollapsed;
    if (typeof window !== 'undefined') {
      localStorage.setItem('public_preview_collapsed', String(isPublicPreviewCollapsed));
    }
  }

  let isStagePreviewCollapsed = $state(
    typeof window !== 'undefined' && localStorage.getItem('stage_preview_collapsed') === 'true'
  );

  function toggleStagePreviewCollapse() {
    isStagePreviewCollapsed = !isStagePreviewCollapsed;
    if (typeof window !== 'undefined') {
      localStorage.setItem('stage_preview_collapsed', String(isStagePreviewCollapsed));
    }
  }

  // Modo do Editor e Mídia em Edição
  let songEditorMode = $state<'song' | 'text'>('song');
  let editingSong = $state<Song | null>(null);
  let editingItem = $state<MediaItem | null>(null);
  let editingSetlist = $state<Setlist | null>(null);
  let editingQuickItem = $state<MediaItem | null>(null);
  let renamingItemId = $state<string>('');
  let renamingItemTitle = $state<string>('');
  let settingsInitialTab = $state<SettingsTab>('appearance');
  let isTimerEditorOpen = $state(false);
  let editingTimerItem = $state<MediaItem | null>(null);
  let bottomPanelRequestedTab = $state<'songs' | 'images' | 'videos' | 'audios' | 'backgrounds' | 'bible' | 'others' | null>(null);
  let targetScriptureRef = $state<ParsedReference | null>(null);
  let draggedItemIndex = $state<number | null>(null);

  let setlistsList = $state<SetlistSummary[]>([]);
  let focusedSlideIndex = $state<number>(0);
  let numberBuffer = $state<string>('');
  let numberBufferTimer: ReturnType<typeof setTimeout> | null = null;
  let prevMediaId = $state<string>('');
  let prevActiveMediaId = $state<string>('');
  let updateInfo = $state<UpdateCheckResponse | null>(null);

  // Menu de Contexto
  let contextMenuOpen = $state(false);
  let contextMenuX = $state(0);
  let contextMenuY = $state(0);
  let contextMenuItems = $state<MenuItem[]>([]);

  // Estados de Colapso e Conclusão do Fluxo Contínuo (Estilo ProPresenter)
  let collapsedSectionIds = $state<Record<string, boolean>>({});
  let collapsedItemIds = $state<Record<string, boolean>>({});
  let completedSectionIds = $state<Record<string, boolean>>({});
  let completedItemIds = $state<Record<string, boolean>>({});

  onMount(() => {
    initWebSocket('admin');
    initAudioPlayer();
    initAppTheme();
    syncDisplaySettingsFromBackend();
    void setlists.refresh();
    void loadCustomItems();

    fetch('/api/connections')
      .then((res) => (res.ok ? res.json() : []))
      .then((data) => connectedClients.set(data))
      .catch(() => {});

    fetchUpdateCheck()
      .then((res) => {
        updateInfo = res;
      })
      .catch(() => {});

    // Inicializa seleção padrão com a primeira mídia
    if ($mediaItemsList.length > 0 && !selectedMediaId) {
      selectedMediaId = $mediaItemsList[0].id;
    }

    const interval = setInterval(() => {
      const now = new Date();
      stageClock = now.toLocaleTimeString('pt-BR', { hour12: false });
    }, 1000);

    return () => {
      clearInterval(interval);
      setlists.cancel();
    };
  });

  let setlistError = $state<string | null>(null);
  const setlists = createSetlistController(
    items => { setlistsList = items; },
    message => { setlistError = message; },
  );

  // Título da Setlist atual
  const currentSetlistTitle = $derived.by(() => {
    if ($activeSetlist && $activeSetlist.id === $presentationState.active_setlist_id) return $activeSetlist.title;
    const found = setlistsList.find((s) => s.id === $presentationState.active_setlist_id || s.is_active);
    return found?.title || 'Culto Principal';
  });

  // Filtro de mídias por busca e tipo
  const filteredMedia = $derived.by(() => {
    return $mediaItemsList.filter((item) => {
      const matchesSearch =
        searchQuery === '' ||
        item.title.toLowerCase().includes(searchQuery.toLowerCase()) ||
        (item.artist_or_ref && item.artist_or_ref.toLowerCase().includes(searchQuery.toLowerCase()));

      const matchesKind = filterKind === 'all' || item.kind === filterKind;
      return matchesSearch && matchesKind;
    });
  });

  // Itens visíveis na barra lateral da setlist respeitando seções recolhidas
  const visibleSetlistMedia = $derived.by(() => {
    const result: { item: MediaItem; inSection: boolean; isFirstInSection: boolean; sectionColor?: string }[] = [];
    let hasSection = false;
    let currentHeaderCollapsed = false;
    let currentSectionColor: string | undefined = undefined;
    let nextIsFirst = false;
    for (const item of filteredMedia) {
      if (item.kind === 'header') {
        hasSection = true;
        currentHeaderCollapsed = !!collapsedSectionIds[item.id];
        currentSectionColor = item.section_color;
        nextIsFirst = true;
        result.push({ item, inSection: false, isFirstInSection: false, sectionColor: item.section_color });
      } else if (!currentHeaderCollapsed) {
        result.push({ item, inSection: hasSection, isFirstInSection: nextIsFirst, sectionColor: currentSectionColor });
        nextIsFirst = false;
      }
    }
    return result;
  });

  interface SetlistSectionGroup {
    id: string;
    title: string;
    headerItem?: MediaItem;
    items: MediaItem[];
    totalSlides: number;
  }

  // Agrupamento da Setlist por Seções (Show Flow estilo ProPresenter)
  const setlistGroups = $derived.by<SetlistSectionGroup[]>(() => {
    const list = filteredMedia;
    const groups: SetlistSectionGroup[] = [];
    let currentGroup: SetlistSectionGroup = {
      id: '__initial__',
      title: 'Início do Culto',
      items: [],
      totalSlides: 0,
    };

    for (const item of list) {
      if (item.kind === 'header') {
        if (currentGroup.items.length > 0 || currentGroup.id !== '__initial__') {
          groups.push(currentGroup);
        }
        currentGroup = {
          id: item.id,
          title: item.title,
          headerItem: item,
          items: [],
          totalSlides: 0,
        };
      } else {
        currentGroup.items.push(item);
        currentGroup.totalSlides += item.slides ? item.slides.length : 0;
      }
    }

    if (currentGroup.items.length > 0 || currentGroup.id !== '__initial__' || groups.length === 0) {
      groups.push(currentGroup);
    }

    return groups.filter((g) => g.items.length > 0 || g.headerItem !== undefined);
  });

  const allFlowSectionsCollapsed = $derived(
    setlistGroups.length > 0 && setlistGroups.every((g) => !!collapsedSectionIds[g.id])
  );

  // Mídia selecionada para exibição no painel central
  const selectedMedia = $derived.by<MediaItem | undefined>(() => {
    if (
      $presentationState.quick_media &&
      $presentationState.quick_media.id === selectedMediaId
    ) {
      return $presentationState.quick_media;
    }
    return $mediaItemsList.find((m) => m.id === selectedMediaId) ?? $mediaItemsList[0];
  });

  // Mídia ativa ao vivo
  const liveMedia = $derived.by<MediaItem | undefined>(() => {
    const p = $presentationState;
    if (!p.active_media_id) return undefined;
    if (p.quick_media && p.quick_media.id === p.active_media_id) {
      return p.quick_media;
    }
    return $mediaItemsList.find((m) => m.id === p.active_media_id);
  });

  // Slide ativo ao vivo
  const liveSlide = $derived.by<Slide | undefined>(() => {
    const p = $presentationState;
    if (!liveMedia || p.active_slide_index === null || p.active_slide_index === undefined) {
      return undefined;
    }
    return liveMedia.slides[p.active_slide_index];
  });

  // Playback vinculado à música selecionada ou mídia ativa
  // Se estiver tocando ativamente, preserva a faixa em execução independente da seleção
  const activePlaybackUrl = $derived(
    $isAudioPlayingStore && $currentTrackStore?.url
      ? $currentTrackStore.url
      : selectedMedia?.audio_url ||
        (selectedMedia?.kind === 'audio' ? selectedMedia.slides[0]?.content : '') ||
        liveMedia?.audio_url ||
        $currentTrackStore?.url ||
        ''
  );

  const activePlaybackTitle = $derived(
    $isAudioPlayingStore && $currentTrackStore?.title
      ? $currentTrackStore.title
      : selectedMedia?.title ||
        liveMedia?.title ||
        $currentTrackStore?.title ||
        'Playback de Áudio'
  );

  const activePlaybackArtist = $derived(
    $isAudioPlayingStore && $currentTrackStore?.artist_or_ref
      ? $currentTrackStore.artist_or_ref
      : selectedMedia?.artist_or_ref ||
        liveMedia?.artist_or_ref ||
        $currentTrackStore?.artist_or_ref ||
        ''
  );

  // Reabre o widget caso a URL da faixa mude (ex: seleção de outra música com áudio)
  $effect(() => {
    if (activePlaybackUrl && activePlaybackUrl !== lastActivePlaybackUrl) {
      lastActivePlaybackUrl = activePlaybackUrl;
      isAudioWidgetDismissed = false;
    } else if (!activePlaybackUrl) {
      lastActivePlaybackUrl = '';
    }
  });

  // Garante que o widget reabra sempre que o áudio começar a reproduzir
  $effect(() => {
    if ($isAudioPlayingStore) {
      isAudioWidgetDismissed = false;
    }
  });

  const showHeaderAudioWidget = $derived(
    !isAudioWidgetDismissed && (!!activePlaybackUrl || $isAudioPlayingStore || !!$currentTrackStore)
  );

  // Pré-carrega metadados e duração automaticamente quando uma música com áudio é selecionada
  $effect(() => {
    if (
      !isAudioWidgetDismissed &&
      activePlaybackUrl &&
      !$isAudioPlayingStore &&
      (!$currentTrackStore || $currentTrackStore.url !== activePlaybackUrl)
    ) {
      prepareTrack(activePlaybackUrl, activePlaybackTitle, activePlaybackArtist);
    }
  });

  function handleToggleHeaderAudio() {
    if ($currentTrackStore && (!activePlaybackUrl || $currentTrackStore.url === activePlaybackUrl)) {
      togglePlayTrack();
    } else if (activePlaybackUrl) {
      playTrack(activePlaybackUrl, activePlaybackTitle, activePlaybackArtist);
    }
  }

  function handleStopHeaderAudio() {
    stopTrack();
  }

  function handleCloseAudioWidget() {
    if ($isAudioPlayingStore) {
      previousFocusedBeforeModal = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      isConfirmCloseAudioOpen = true;
      void tick().then(() => {
        closeAudioModalEl?.focus();
      });
    } else {
      executeCloseAudioWidget();
    }
  }

  function executeCloseAudioWidget() {
    isAudioWidgetDismissed = true;
    closeInlineModals();
    resetTrack();
  }

  // Próximo slide para o preview do stage
  const nextLiveSlide = $derived.by<Slide | undefined>(() => {
    const p = $presentationState;
    if (!liveMedia || p.active_slide_index === null || p.active_slide_index === undefined) {
      return undefined;
    }
    const nextIdx = p.active_slide_index + 1;
    if (nextIdx < liveMedia.slides.length) {
      return liveMedia.slides[nextIdx];
    }
    return undefined;
  });

  // Verifica se a mídia selecionada está ao vivo atualmente
  const isSelectedMediaLive = $derived.by(() => {
    return (
      $presentationState.active_media_id === selectedMedia?.id &&
      $presentationState.active_slide_index !== null &&
      $presentationState.active_slide_index !== undefined &&
      $presentationState.display_mode === 'live'
    );
  });

  const resolvedWallpaper = $derived(resolveBackground($presentationState.wallpaper_path));

  // Timer Global no Header
  const timer = $derived($presentationState.timer);
  const isTimerRunning = $derived(timer?.running ?? false);
  const isTimerOvertime = $derived((timer?.remaining_seconds ?? 0) <= 0 && isTimerRunning);
  const isTimerWarning = $derived(
    (timer?.remaining_seconds ?? 0) > 0 &&
      (timer?.remaining_seconds ?? 0) <= (timer?.warning_threshold_seconds || 60) &&
      isTimerRunning
  );

  function formatHeaderTimer(sec: number): { text: string; isNegative: boolean } {
    const isNegative = sec < 0;
    const abs = Math.abs(sec);
    const m = Math.floor(abs / 60);
    const s = abs % 60;
    const strM = String(m).padStart(2, '0');
    const strS = String(s).padStart(2, '0');
    return {
      text: `${isNegative ? '-' : ''}${strM}:${strS}`,
      isNegative,
    };
  }

  const formattedHeaderTimer = $derived(formatHeaderTimer(timer?.remaining_seconds ?? 0));

  // Sincroniza o slide focado e a mídia ativa com atualizações em tempo real e trocas de seleção
  $effect(() => {
    const liveMediaId = $presentationState.active_media_id;
    const liveSlideIdx = $presentationState.active_slide_index;

    // Se uma nova mídia entrar ao vivo no sistema (por este cliente, por outro operador ou pelo celular/remoto)
    if (liveMediaId && liveMediaId !== prevActiveMediaId) {
      prevActiveMediaId = liveMediaId;
      selectedMediaId = liveMediaId;
      if (liveSlideIdx !== null && liveSlideIdx !== undefined) {
        focusedSlideIndex = liveSlideIdx;
      }
    } else if (selectedMediaId !== prevMediaId) {
      prevMediaId = selectedMediaId;
      if (
        liveMediaId === selectedMediaId &&
        liveSlideIdx !== null &&
        liveSlideIdx !== undefined
      ) {
        focusedSlideIndex = liveSlideIdx;
      } else {
        focusedSlideIndex = 0;
      }
    } else if (
      liveMediaId === selectedMediaId &&
      liveSlideIdx !== null &&
      liveSlideIdx !== undefined &&
      focusedSlideIndex !== liveSlideIdx
    ) {
      // Quando o slide ao vivo muda em qualquer outro aparelho conectado, sincroniza o índice local imediatamente
      focusedSlideIndex = liveSlideIdx;
    }
  });

  function scrollToSlideCard(idx: number) {
    if (typeof document !== 'undefined' && selectedMedia) {
      const el = document.getElementById(`slide-card-${selectedMedia.id}-${idx}`);
      el?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
  }

  // Disparo e controle de apresentação
  function selectSlideForFocus(idx: number) {
    focusedSlideIndex = idx;
    scrollToSlideCard(idx);
  }

  function presentSlide(idx: number = focusedSlideIndex) {
    if (!selectedMedia || selectedMedia.slides.length === 0) return;
    const clamped = Math.max(0, Math.min(idx, selectedMedia.slides.length - 1));
    focusedSlideIndex = clamped;
    if (selectedMedia.kind === 'timer') {
      const dur = parseInt(
        selectedMedia.slides[clamped]?.content || selectedMedia.slides[0]?.content || '300',
        10
      );
      if (!isNaN(dur) && dur > 0) {
        setTimer(dur, selectedMedia.title, false);
        startTimer();
      }
    }
    selectSlide(selectedMedia.id, clamped);
    scrollToSlideCard(clamped);
  }

  function stopPresentation() {
    wsStopPresentation();
  }

  // Controle de Seções e Itens no Fluxo Contínuo ProPresenter
  function toggleCollapseSection(groupId: string) {
    collapsedSectionIds[groupId] = !collapsedSectionIds[groupId];
  }

  function toggleCollapseItem(itemId: string) {
    collapsedItemIds[itemId] = !collapsedItemIds[itemId];
  }

  function toggleCompleteSection(groupId: string) {
    const nextVal = !completedSectionIds[groupId];
    completedSectionIds[groupId] = nextVal;
    if (nextVal) {
      collapsedSectionIds[groupId] = true;
    }
  }

  function toggleCompleteItem(itemId: string) {
    completedItemIds[itemId] = !completedItemIds[itemId];
  }

  function expandAllFlowSections() {
    collapsedSectionIds = {};
    collapsedItemIds = {};
  }

  function collapseAllFlowSections() {
    const newCollapsedSections: Record<string, boolean> = {};
    for (const g of setlistGroups) {
      newCollapsedSections[g.id] = true;
    }
    collapsedSectionIds = newCollapsedSections;
  }

  // Apresentar uma Seção Inteira como Apresentação Contínua
  function presentEntireSection(group: SetlistSectionGroup) {
    if (!group.items || group.items.length === 0) {
      notifyError('Esta seção não possui itens para apresentar.');
      return;
    }

    const aggregatedSlides: Slide[] = [];
    for (const item of group.items) {
      if (item.slides && item.slides.length > 0) {
        for (const s of item.slides) {
          aggregatedSlides.push({
            ...s,
            id: `${item.id}-${s.id}`,
            label: `${item.title} • ${s.label}`,
          });
        }
      }
    }

    if (aggregatedSlides.length === 0) {
      notifyError('Nenhum slide disponível para apresentar nesta seção.');
      return;
    }

    const sectionMedia: MediaItem = {
      id: `section-${group.id}`,
      title: group.title,
      kind: 'announcement',
      artist_or_ref: `Seção (${group.items.length} itens • ${aggregatedSlides.length} slides)`,
      slides: aggregatedSlides,
    };

    quickPresentMedia(sectionMedia, 0);
    notifySuccess('Apresentando Seção', `Iniciada a projeção de "${group.title}" (${aggregatedSlides.length} slides em sequência).`);
  }

  // Navegação de slides
  function nextSlide() {
    if ($setlistViewModeStore === 'flow' && isSelectedMediaLive) {
      const currentMediaId = $presentationState.active_media_id;
      const currentSlideIdx = $presentationState.active_slide_index ?? 0;
      const currentMedia =
        $presentationState.quick_media?.id === currentMediaId
          ? $presentationState.quick_media
          : $mediaItemsList.find((m) => m.id === currentMediaId) || selectedMedia;

      if (currentMedia && currentSlideIdx < currentMedia.slides.length - 1) {
        selectSlide(currentMedia.id, currentSlideIdx + 1);
        return;
      }

      // Se não for super-apresentação agregada e acabou os slides da música/imagem, avança para o próximo item
      if (currentMedia && !currentMedia.id.startsWith('section-')) {
        const currentIndex = $mediaItemsList.findIndex((m) => m.id === currentMediaId);
        if (currentIndex !== -1) {
          for (let i = currentIndex + 1; i < $mediaItemsList.length; i++) {
            const nextItem = $mediaItemsList[i];
            if (nextItem.kind !== 'header' && nextItem.slides && nextItem.slides.length > 0) {
              selectedMediaId = nextItem.id;
              focusedSlideIndex = 0;
              selectSlide(nextItem.id, 0);
              return;
            }
          }
        }
      }
      return;
    }

    if (!selectedMedia || selectedMedia.slides.length === 0) return;
    const currentIdx =
      isSelectedMediaLive &&
      $presentationState.active_slide_index !== null &&
      $presentationState.active_slide_index !== undefined
        ? $presentationState.active_slide_index
        : focusedSlideIndex;

    if (currentIdx < selectedMedia.slides.length - 1) {
      const nextIdx = currentIdx + 1;
      focusedSlideIndex = nextIdx;
      if (isSelectedMediaLive) {
        selectSlide(selectedMedia.id, nextIdx);
      }
      scrollToSlideCard(nextIdx);
    }
  }

  function prevSlide() {
    if ($setlistViewModeStore === 'flow' && isSelectedMediaLive) {
      const currentMediaId = $presentationState.active_media_id;
      const currentSlideIdx = $presentationState.active_slide_index ?? 0;
      const currentMedia =
        $presentationState.quick_media?.id === currentMediaId
          ? $presentationState.quick_media
          : $mediaItemsList.find((m) => m.id === currentMediaId) || selectedMedia;

      if (currentMedia && currentSlideIdx > 0) {
        selectSlide(currentMedia.id, currentSlideIdx - 1);
        return;
      }

      // Se for o primeiro slide do item e não for agregador, voltar para o último slide do item anterior
      if (currentMedia && !currentMedia.id.startsWith('section-')) {
        const currentIndex = $mediaItemsList.findIndex((m) => m.id === currentMediaId);
        if (currentIndex > 0) {
          for (let i = currentIndex - 1; i >= 0; i--) {
            const prevItem = $mediaItemsList[i];
            if (prevItem.kind !== 'header' && prevItem.slides && prevItem.slides.length > 0) {
              const lastSlideIdx = prevItem.slides.length - 1;
              selectedMediaId = prevItem.id;
              focusedSlideIndex = lastSlideIdx;
              selectSlide(prevItem.id, lastSlideIdx);
              return;
            }
          }
        }
      }
      return;
    }

    if (!selectedMedia || selectedMedia.slides.length === 0) return;
    const currentIdx =
      isSelectedMediaLive &&
      $presentationState.active_slide_index !== null &&
      $presentationState.active_slide_index !== undefined
        ? $presentationState.active_slide_index
        : focusedSlideIndex;

    if (currentIdx > 0) {
      const prevIdx = currentIdx - 1;
      focusedSlideIndex = prevIdx;
      if (isSelectedMediaLive) {
        selectSlide(selectedMedia.id, prevIdx);
      }
      scrollToSlideCard(prevIdx);
    }
  }

  // Atalho rápido para seções da música
  function jumpToSection(key: string): boolean {
    if (!selectedMedia || selectedMedia.slides.length === 0) return false;
    const k = key.toLowerCase();

    const matchingConfig = $sectionsStore.find(
      (s) => s.shortcut && s.shortcut.toLowerCase() === k
    );

    const searchTerms: string[] = [];
    if (matchingConfig) {
      searchTerms.push(matchingConfig.name.toLowerCase(), matchingConfig.id.toLowerCase());
    }
    if (k === 'v') searchTerms.push('verso', 'verse', 'estrofe');
    if (k === 'r') searchTerms.push('refrão', 'refrao', 'chorus', 'coro');
    if (k === 'p') searchTerms.push('ponte', 'bridge');
    if (k === 'i') searchTerms.push('intro', 'início');
    if (k === 'f') searchTerms.push('final', 'outro', 'fim');

    if (searchTerms.length === 0) return false;

    const matchingIndices: number[] = [];
    selectedMedia.slides.forEach((slide, idx) => {
      const label = (slide.label || '').toLowerCase();
      if (searchTerms.some((term) => label.includes(term))) {
        matchingIndices.push(idx);
      }
    });

    if (matchingIndices.length === 0) return false;

    const currentIdx =
      isSelectedMediaLive &&
      $presentationState.active_slide_index !== null &&
      $presentationState.active_slide_index !== undefined
        ? $presentationState.active_slide_index
        : focusedSlideIndex;

    const nextIdx = matchingIndices.find((idx) => idx > currentIdx) ?? matchingIndices[0];
    focusedSlideIndex = nextIdx;
    if (isSelectedMediaLive) {
      selectSlide(selectedMedia.id, nextIdx);
    }
    scrollToSlideCard(nextIdx);
    return true;
  }

  // Buffer numérico para saltar para slide ordinal
  function appendNumberKey(digit: string) {
    if (numberBufferTimer) clearTimeout(numberBufferTimer);
    numberBuffer += digit;
    numberBufferTimer = setTimeout(() => {
      numberBuffer = '';
    }, 2500);
  }

  function submitNumberBuffer(): boolean {
    if (!numberBuffer) return false;
    const num = parseInt(numberBuffer, 10);
    numberBuffer = '';
    if (numberBufferTimer) {
      clearTimeout(numberBufferTimer);
      numberBufferTimer = null;
    }
    if (!isNaN(num) && selectedMedia && selectedMedia.slides.length > 0) {
      const targetIdx = Math.max(0, Math.min(num - 1, selectedMedia.slides.length - 1));
      presentSlide(targetIdx);
      return true;
    }
    return false;
  }

  function closeInlineModals() {
    isRenameModalOpen = false;
    isConfirmCloseAudioOpen = false;
    confirmModal.open = false;
    if (previousFocusedBeforeModal && document.contains(previousFocusedBeforeModal)) {
      previousFocusedBeforeModal.focus();
    }
    previousFocusedBeforeModal = null;
  }

  function openConfirmDialog(options: {
    title: string;
    description: string;
    confirmLabel?: string;
    onConfirm: () => Promise<void> | void;
  }) {
    previousFocusedBeforeModal = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    confirmModal = {
      open: true,
      title: options.title,
      description: options.description,
      confirmLabel: options.confirmLabel ?? 'Confirmar',
      onConfirm: options.onConfirm,
    };
    void tick().then(() => {
      confirmModalEl?.focus();
    });
  }

  // Atalhos de teclado globais
  function handleKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;

    const target = e.target instanceof HTMLElement ? e.target : null;
    const hasDomOverlay =
      typeof document !== 'undefined' &&
      document.querySelector('[role="dialog"], [role="alertdialog"], [role="menu"]') !== null;

    const hasModalOrMenu =
      contextMenuOpen ||
      isCommandPaletteOpen ||
      isSongEditorOpen ||
      isSettingsOpen ||
      isTeamsModalOpen ||
      isSetlistModalOpen ||
      isQuickItemModalOpen ||
      isScheduleEditorOpen ||
      isImageSelectorOpen ||
      isLowerThirdImageSelectorOpen ||
      isShareOutputsOpen ||
      isPreviewImageOpen ||
      isTimerEditorOpen ||
      isRenameModalOpen ||
      isConfirmCloseAudioOpen ||
      confirmModal.open ||
      isSetlistSelectorOpen ||
      isAddMenuOpen ||
      isConnectionsDropdownOpen ||
      isOutputsMenuOpen ||
      hasDomOverlay;

    // Atalho global do Command Palette (⌘K / Ctrl+K) apenas quando outro modal bloqueante não está aberto
    if ((e.metaKey || e.ctrlKey) && (e.key === 'k' || e.key === 'K')) {
      if (!hasModalOrMenu || isCommandPaletteOpen) {
        e.preventDefault();
        isCommandPaletteOpen = !isCommandPaletteOpen;
      }
      return;
    }

    // Atalho global para abrir a aba de Bíblia (⌘B / Ctrl+B ou F4) não deve disparar sobre modais
    if (((e.metaKey || e.ctrlKey) && (e.key === 'b' || e.key === 'B')) || e.key === 'F4') {
      if (!hasModalOrMenu) {
        e.preventDefault();
        handleOpenBibleTab();
      }
      return;
    }

    // Se algum modal, menu de contexto ou dropdown estiver aberto
    if (hasModalOrMenu) {
      if (e.key === 'Escape') {
        // SettingsModal gerencia sua própria pilha de diálogos, popovers e confirmação de alterações
        if (isSettingsOpen) {
          return;
        }
        // TeamsModal gerencia a própria pilha de submodais e confirmações (Escape fecha só o topo)
        if (isTeamsModalOpen) {
          return;
        }
        // SongEditorModal gerencia a própria pilha (descartar -> modal) e a confirmação de alterações
        if (isSongEditorOpen) {
          return;
        }
        // QuickItemModal gerencia a própria pilha (descartar -> modal) e confirmação de alterações
        if (isQuickItemModalOpen) {
          return;
        }
        e.preventDefault();
        contextMenuOpen = false;
        isCommandPaletteOpen = false;
        isSongEditorOpen = false;
        isTeamsModalOpen = false;
        isSetlistModalOpen = false;
        isQuickItemModalOpen = false;
        isScheduleEditorOpen = false;
        isImageSelectorOpen = false;
        isLowerThirdImageSelectorOpen = false;
        isShareOutputsOpen = false;
        isPreviewImageOpen = false;
        isTimerEditorOpen = false;
        isSetlistSelectorOpen = false;
        isAddMenuOpen = false;
        isConnectionsDropdownOpen = false;
        isOutputsMenuOpen = false;
        closeInlineModals();
      }
      return;
    }

    // Se estiver digitando em input, textarea, select ou contenteditable, ignorar atalhos de projeção
    if (
      target &&
      (target.matches('input, textarea, select') ||
        target.isContentEditable ||
        !!target.closest('[contenteditable="true"]'))
    ) {
      return;
    }

    const isInteractiveElement =
      !!target &&
      !!target.closest('button, a[href], select, summary, [role="button"], [role="menuitem"], [role="tab"]');

    // Tecla Escape: Para a apresentação apenas quando nenhum overlay está aberto
    if (e.key === 'Escape') {
      e.preventDefault();
      if (numberBuffer) {
        numberBuffer = '';
        if (numberBufferTimer) clearTimeout(numberBufferTimer);
        return;
      }
      stopPresentation();
      return;
    }

    // Tecla Enter em controle focado executa a ação nativa dele; só apresenta slide fora de controles interativos
    if (e.key === 'Enter') {
      if (isInteractiveElement) return;
      e.preventDefault();
      if (numberBuffer) {
        submitNumberBuffer();
      } else {
        presentSlide(focusedSlideIndex);
      }
      return;
    }

    // Barra de espaço em botão/controle focado executa ação nativa sem pular slide
    if (e.key === ' ' && isInteractiveElement) {
      return;
    }

    // Teclas 0-9 para buffer de número
    if (/^[0-9]$/.test(e.key)) {
      e.preventDefault();
      appendNumberKey(e.key);
      return;
    }

    // Atalhos Dedicados de Saída (sem conflito com seções ou números)
    // Blackout: Ponto (.) OU Alt+B OU F1
    if (e.key === '.' || e.key === 'F1' || (e.altKey && (e.key === 'b' || e.key === 'B'))) {
      e.preventDefault();
      toggleBlackout();
      return;
    }

    // Limpar Texto: Vírgula (,) OU Alt+C OU F2
    if (e.key === ',' || e.key === 'F2' || (e.altKey && (e.key === 'c' || e.key === 'C'))) {
      e.preventDefault();
      toggleClearText();
      return;
    }

    // Papel de Parede (Tela de Repouso): Barra (/) OU Alt+W OU F3
    if (e.key === '/' || e.key === 'F3' || (e.altKey && (e.key === 'w' || e.key === 'W'))) {
      e.preventDefault();
      setDisplayMode('cleartext');
      return;
    }

    // Letras para salto de seção
    if (!e.metaKey && !e.ctrlKey && !e.altKey && /^[a-zA-Z]$/.test(e.key)) {
      if (jumpToSection(e.key)) {
        e.preventDefault();
        return;
      }
    }

    if (e.key === 'ArrowRight' || e.key === 'PageDown' || e.key === ' ') {
      e.preventDefault();
      nextSlide();
    } else if (e.key === 'ArrowLeft' || e.key === 'PageUp') {
      e.preventDefault();
      prevSlide();
    }
  }

  // Ações de Setlist
  async function handleSwitchSetlist(setlistId: string) {
    isSetlistSelectorOpen = false;
    try {
      await setlists.activate(setlistId);
    } catch (error) {
      notifyError('Falha ao trocar setlist', error instanceof Error ? error.message : undefined);
    }
  }

  function handleOpenCreateSetlist() {
    isSetlistSelectorOpen = false;
    editingSetlist = null;
    isSetlistModalOpen = true;
  }

  async function handleOpenEditSetlist() {
    isSetlistSelectorOpen = false;
    const currentId = $presentationState.active_setlist_id;
    if (!currentId) return;
    try {
      const data = await getSetlist(currentId);
      if ($presentationState.active_setlist_id !== currentId) return;
      editingSetlist = data;
      isSetlistModalOpen = true;
    } catch (err) {
      notifyError('Falha ao carregar setlist', err instanceof Error ? err.message : undefined);
    }
  }

  async function handleDeleteSetlist() {
    isSetlistSelectorOpen = false;
    const currentId = $presentationState.active_setlist_id;
    if (!currentId) return;
    if (setlistsList.length <= 1) {
      notifyError('Ação indisponível', 'Não é possível excluir a única setlist existente.');
      return;
    }

    openConfirmDialog({
      title: 'Excluir setlist atual?',
      description: 'Esta setlist e a organização de seus itens serão removidas permanentemente.',
      confirmLabel: 'Excluir Setlist',
      onConfirm: async () => {
        try {
          await setlists.remove(currentId);
          notifySuccess('Setlist excluída');
        } catch (err) {
          console.error('Erro ao excluir setlist:', err);
          notifyError('Falha ao excluir setlist', err instanceof Error ? err.message : undefined);
        }
      },
    });
  }

  async function handleClearSetlist() {
    isSetlistSelectorOpen = false;
    if ($mediaItemsList.length === 0) return;

    openConfirmDialog({
      title: 'Limpar itens da setlist ativa?',
      description: 'Todos os itens serão removidos desta programação. As músicas e mídias originais continuam salvas na biblioteca.',
      confirmLabel: 'Limpar Setlist',
      onConfirm: async () => {
        try {
          await clearSetlistItems();
          selectedMediaId = '';
          notifySuccess('Setlist limpa');
        } catch (err) {
          console.error('Erro ao limpar itens da setlist:', err);
          notifyError('Falha ao limpar setlist');
        }
      },
    });
  }

  // Menu de Contexto nos Itens da Setlist
  function handleItemContextMenu(e: MouseEvent, item: MediaItem) {
    e.preventDefault();
    e.stopPropagation();

    contextMenuX = e.clientX;
    contextMenuY = e.clientY;

    const itemIndex = $mediaItemsList.findIndex((m) => m.id === item.id);

    contextMenuItems = [
      {
        id: 'pin_top',
        label: 'Fixar no topo',
        icon: ArrowUpToLine,
        disabled: itemIndex <= 0,
        onclick: () => handlePinToTop(item),
      },
      {
        id: 'move_up',
        label: 'Mover para cima',
        icon: ArrowUp,
        shortcut: 'Alt+↑',
        disabled: itemIndex <= 0,
        onclick: () => void handleMoveItem(item.id, -1),
      },
      {
        id: 'move_down',
        label: 'Mover para baixo',
        icon: ArrowDown,
        shortcut: 'Alt+↓',
        disabled: itemIndex === -1 || itemIndex >= $mediaItemsList.length - 1,
        onclick: () => void handleMoveItem(item.id, 1),
      },
      {
        id: 'div_reorder_item',
        divider: true,
      },
      {
        id: 'edit',
        label:
          item.kind === 'song'
            ? 'Editar Música'
            : item.kind === 'schedule'
              ? 'Editar Agenda'
              : item.kind === 'header'
                ? 'Editar Seção / Cor'
                : 'Editar',
        icon: Pencil,
        onclick: () => handleEditItem(item),
      },
      {
        id: 'rename',
        label: 'Renomear',
        icon: Edit3,
        onclick: () => handleOpenRename(item),
      },
    ];

    if (item.kind === 'header') {
      const currentColor = resolveSectionColor(item.section_color).toLowerCase();
      contextMenuItems.push(
        { id: 'div_section_color', divider: true },
        {
          id: 'section_color_picker',
          label: 'Cor da Seção',
          colorSwatches: SECTION_HEADER_COLORS.map((preset) => ({
            id: preset.id,
            label: preset.label,
            hex: preset.hex,
            active: currentColor === preset.hex.toLowerCase(),
            onclick: () => void handleUpdateSectionColor(item, preset.hex),
          })),
        }
      );
    }

    if (item.kind === 'image') {
      contextMenuItems.push({
        id: 'div_lower_img',
        divider: true,
      });
      contextMenuItems.push({
        id: 'select_lower_image',
        label: item.lower_image_url
          ? 'Alterar Imagem do Lower Third...'
          : 'Selecionar Imagem para Lower Third...',
        icon: ImageIcon,
        onclick: () => {
          targetLowerThirdItem = item;
          isLowerThirdImageSelectorOpen = true;
        },
      });
      if (item.lower_image_url) {
        contextMenuItems.push({
          id: 'remove_lower_image',
          label: 'Remover Imagem de Lower Third',
          icon: Trash2,
          onclick: async () => {
            const updated = { ...item, lower_image_url: undefined };
            const list = $mediaItemsList.map((m) => (m.id === item.id ? updated : m));
            await reorderSetlistItems(list);
          },
        });
      }
    }

    contextMenuItems.push(
      {
        id: 'div_1',
        divider: true,
      },
      {
        id: 'remove',
        label: 'Remover da Setlist',
        icon: Trash2,
        destructive: true,
        onclick: () => handleRemoveItem(item),
      }
    );

    contextMenuOpen = true;
  }

  // Menu de Contexto em Área Vazia da Setlist
  function handleEmptyContextMenu(e: MouseEvent) {
    e.preventDefault();
    contextMenuX = e.clientX;
    contextMenuY = e.clientY;

    contextMenuItems = [
      {
        id: 'add_song',
        label: 'Adicionar Música',
        icon: Music,
        onclick: () => (isCommandPaletteOpen = true),
      },
      {
        id: 'add_section',
        label: 'Adicionar Seção',
        icon: Bookmark,
        onclick: () => {
          quickItemMode = 'header';
          editingQuickItem = null;
          isQuickItemModalOpen = true;
        },
      },
      {
        id: 'add_schedule',
        label: 'Adicionar Agenda / Programação...',
        icon: CalendarDays,
        onclick: () => {
          editingScheduleItem = null;
          isScheduleEditorOpen = true;
        },
      },
      {
        id: 'add_text',
        label: 'Adicionar Texto Livre / Apresentação',
        icon: FileText,
        onclick: () => {
          songEditorMode = 'text';
          editingItem = null;
          editingSong = null;
          isSongEditorOpen = true;
        },
      },
      {
        id: 'add_image',
        label: 'Adicionar Imagens...',
        icon: ImageIcon,
        onclick: () => {
          imageSelectorMode = 'single';
          isImageSelectorOpen = true;
        },
      },
      {
        id: 'add_folder',
        label: 'Adicionar Pasta de Imagens...',
        icon: Folder,
        onclick: () => {
          imageSelectorMode = 'folder';
          isImageSelectorOpen = true;
        },
      },
      {
        id: 'div_empty_1',
        divider: true,
      },
      {
        id: 'add_scripture',
        label: 'Versículo Bíblico...',
        icon: BookOpen,
        shortcut: 'F4',
        onclick: () => handleOpenBibleTab(),
      },
    ];

    contextMenuOpen = true;
  }

  // Menu de Contexto nos Slides de Apresentação
  function handleSlideCardContextMenu(e: MouseEvent, slide: Slide, idx: number, item?: MediaItem) {
    e.preventDefault();
    e.stopPropagation();

    contextMenuX = e.clientX;
    contextMenuY = e.clientY;

    const targetMedia = item || selectedMedia;
    const isLive =
      $presentationState.active_media_id === targetMedia?.id &&
      $presentationState.active_slide_index === idx &&
      $presentationState.display_mode === 'live';

    const isBlackout = $presentationState.display_mode === 'blackout';
    const isClearText = $presentationState.display_mode === 'cleartext';

    contextMenuItems = [
      {
        id: 'slide-card-header',
        label: `${targetMedia ? targetMedia.title + ' • ' : ''}Slide #${idx + 1} (${slide.label || 'Slide'})`,
        disabled: true,
      },
      { id: 'sc-div-0', divider: true },
      {
        id: 'sc-present-live',
        label: isLive ? '✓ Ao Vivo no Telão' : 'Apresentar Agora (Ao Vivo)',
        icon: Play,
        disabled: isLive,
        onclick: () => {
          if (targetMedia) {
            selectedMediaId = targetMedia.id;
            focusedSlideIndex = idx;
            selectSlide(targetMedia.id, idx);
          }
        },
      },
      {
        id: 'sc-focus-slide',
        label: 'Focar Slide (Sem Projetar)',
        icon: Eye,
        onclick: () => {
          if (targetMedia) selectedMediaId = targetMedia.id;
          selectSlideForFocus(idx);
        },
      },
      { id: 'sc-div-1', divider: true },
      {
        id: 'sc-blackout',
        label: isBlackout ? 'Restaurar Projeção (Sair do Blackout)' : 'Blackout / Apagar Tela (F1 / .)',
        icon: EyeOff,
        onclick: () => toggleBlackout(),
      },
      {
        id: 'sc-clear-text',
        label: isClearText ? 'Restaurar Letra na Projeção' : 'Limpar Letra / Ocultar Texto (F2 / ,)',
        icon: Type,
        onclick: () => toggleClearText(),
      },
      { id: 'sc-div-2', divider: true },
      {
        id: 'sc-copy-text',
        label: 'Copiar Letra deste Slide',
        icon: Copy,
        onclick: () => {
          if (slide.content) {
            navigator.clipboard.writeText(slide.content);
            notifySuccess('Copiado', 'Letra do slide copiada para a área de transferência.');
          }
        },
      },
    ];

    if (targetMedia) {
      contextMenuItems.push({
        id: 'sc-edit-item',
        label:
          targetMedia.kind === 'song'
            ? 'Editar Música'
            : targetMedia.kind === 'schedule'
              ? 'Editar Agenda'
              : 'Editar Apresentação',
        icon: Pencil,
        onclick: () => handleEditItem(targetMedia),
      });
    }

    if (selectedMedia && selectedMedia.slides.length > 1) {
      contextMenuItems.push({ id: 'sc-div-3', divider: true });
      if (idx > 0) {
        contextMenuItems.push({
          id: 'sc-first-slide',
          label: 'Ir para o Primeiro Slide (Slide 1)',
          icon: ArrowUpToLine,
          onclick: () => presentSlide(0),
        });
      }
      if (idx < selectedMedia.slides.length - 1) {
        contextMenuItems.push({
          id: 'sc-next-slide',
          label: 'Próximo Slide (→ / Espaço)',
          icon: ChevronRight,
          onclick: () => nextSlide(),
        });
      }
      if (idx > 0) {
        contextMenuItems.push({
          id: 'sc-prev-slide',
          label: 'Slide Anterior (←)',
          icon: ChevronLeft,
          onclick: () => prevSlide(),
        });
      }
    }

    contextMenuOpen = true;
  }

  // Menu de Contexto na Área Vazia da Grade de Slides
  function handleSlidesGridContextMenu(e: MouseEvent) {
    if (!selectedMedia) return;
    e.preventDefault();
    e.stopPropagation();

    contextMenuX = e.clientX;
    contextMenuY = e.clientY;

    const isBlackout = $presentationState.display_mode === 'blackout';
    const isClearText = $presentationState.display_mode === 'cleartext';

    contextMenuItems = [
      {
        id: 'grid-header',
        label: `${selectedMedia.title} (${selectedMedia.slides.length} slides)`,
        disabled: true,
      },
      { id: 'grid-div-0', divider: true },
      {
        id: 'grid-present-start',
        label: 'Apresentar do Início (Slide 1)',
        icon: Play,
        onclick: () => presentSlide(0),
      },
      {
        id: 'grid-stop',
        label: 'Parar Apresentação (Esc)',
        icon: X,
        destructive: true,
        onclick: () => stopPresentation(),
      },
      { id: 'grid-div-1', divider: true },
      {
        id: 'grid-blackout',
        label: isBlackout ? 'Restaurar Projeção' : 'Blackout (F1 / .)',
        icon: EyeOff,
        onclick: () => toggleBlackout(),
      },
      {
        id: 'grid-cleartext',
        label: isClearText ? 'Restaurar Texto' : 'Limpar Texto (F2 / ,)',
        icon: Type,
        onclick: () => toggleClearText(),
      },
      { id: 'grid-div-2', divider: true },
      {
        id: 'grid-edit',
        label:
          selectedMedia.kind === 'song'
            ? 'Editar Música'
            : selectedMedia.kind === 'schedule'
              ? 'Editar Agenda'
              : 'Editar Apresentação',
        icon: Pencil,
        onclick: () => handleEditItem(selectedMedia),
      },
    ];

    contextMenuOpen = true;
  }

  function handlePinToTop(item: MediaItem) {
    const list = [...$mediaItemsList];
    const idx = list.findIndex((m) => m.id === item.id);
    if (idx > 0) {
      const [removed] = list.splice(idx, 1);
      list.unshift(removed);
      reorderSetlistItems(list);
    }
  }

  async function handleEditItem(item: MediaItem) {
    if (item.kind === 'song') {
      songEditorMode = 'song';
      try {
        const res = await fetch(`/api/songs/${item.id}`);
        if (res.ok) {
          editingSong = await res.json();
          editingItem = null;
          isSongEditorOpen = true;
          return;
        }
      } catch {}
      editingSong = {
        id: item.id,
        title: item.title,
        artist: item.artist_or_ref || '',
        sections: [],
        lyrics_raw: item.slides.map((s) => s.content).join('\n\n'),
        audio_url: item.audio_url,
      };
      editingItem = null;
      isSongEditorOpen = true;
    } else if (item.kind === 'header') {
      quickItemMode = 'header';
      editingQuickItem = item;
      isQuickItemModalOpen = true;
    } else if (item.kind === 'schedule') {
      editingScheduleItem = item;
      isScheduleEditorOpen = true;
    } else if (item.kind === 'timer') {
      editingTimerItem = item;
      isTimerEditorOpen = true;
    } else {
      // Apresentação de Texto Livre / Aviso
      songEditorMode = 'text';
      editingItem = item;
      editingSong = null;
      isSongEditorOpen = true;
    }
  }

  async function handleDropReorder(fromIndex: number | null, toIndex: number) {
    if (fromIndex === null || fromIndex === toIndex) return;
    const items = [...$mediaItemsList];
    const [moved] = items.splice(fromIndex, 1);
    items.splice(toIndex, 0, moved);
    draggedItemIndex = null;
    await reorderSetlistItems(items);
  }

  async function handleMoveItem(itemId: string, delta: -1 | 1) {
    const items = [...$mediaItemsList];
    const fromIdx = items.findIndex((m) => m.id === itemId);
    const toIdx = fromIdx + delta;
    if (fromIdx === -1 || toIdx < 0 || toIdx >= items.length) return;
    const [moved] = items.splice(fromIdx, 1);
    items.splice(toIdx, 0, moved);
    await reorderSetlistItems(items);
  }

  async function handleAddSongToSetlist(songId: string) {
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ song_id: songId }),
      });
      selectedMediaId = songId;
    } catch (err) {
      console.error('Erro ao adicionar música:', err);
    }
  }

  async function handlePresentSong(songId: string, slideIndex = 0) {
    await handleAddSongToSetlist(songId);
    focusedSlideIndex = slideIndex;
    selectSlide(songId, slideIndex);
  }

  async function handleEditSong(songId: string) {
    songEditorMode = 'song';
    try {
      const res = await fetch(`/api/songs/${songId}`);
      if (res.ok) {
        editingSong = await res.json();
        editingItem = null;
        isSongEditorOpen = true;
        return;
      }
    } catch (err) {
      console.error('Erro ao carregar música para edição:', err);
    }
  }

  function handlePresentImage(image: ImageMediaItem) {
    const item: MediaItem = {
      id: `img-${Date.now()}`,
      title: image.name,
      artist_or_ref: image.folder_name,
      kind: 'image',
      slides: [
        {
          id: 'slide-1',
          label: 'Imagem',
          content: image.url,
        },
      ],
    };
    selectedMediaId = item.id;
    focusedSlideIndex = 0;
    quickPresentMedia(item, 0);
  }

  function handleOpenPreviewImage(image: ImageMediaItem) {
    previewImage = image;
    isPreviewImageOpen = true;
  }

  async function handleAddImageToSetlist(image: ImageMediaItem) {
    const item: MediaItem = {
      id: `img-${Date.now()}`,
      title: image.name,
      artist_or_ref: image.folder_name,
      kind: 'image',
      slides: [
        {
          id: 'slide-1',
          label: 'Imagem',
          content: image.url,
        },
      ],
    };
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ item }),
      });
      selectedMediaId = item.id;
    } catch (err) {
      console.error('Erro ao adicionar imagem à setlist:', err);
    }
  }

  async function handleAddImageItems(items: MediaItem[]) {
    if (items.length === 0) return;

    let lastAddedId: string | null = null;

    for (const item of items) {
      try {
        const res = await fetch('/api/setlist/add', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ item }),
        });

        if (!res.ok) {
          const message = await readHttpError(res, 'Falha ao adicionar imagem à setlist');
          console.error('Erro ao adicionar imagem à setlist:', message);
          notifyError('Falha ao adicionar imagem à setlist', `"${item.title}": ${message}`);
          return;
        }

        lastAddedId = item.id;
      } catch (err) {
        console.error('Erro ao adicionar imagem à setlist:', err);
        notifyError(
          'Falha ao adicionar imagem à setlist',
          `Não foi possível adicionar "${item.title}". Verifique a conexão e tente novamente.`
        );
        return;
      }
    }

    if (lastAddedId) {
      selectedMediaId = lastAddedId;
    }

    notifySuccess(
      items.length === 1 ? 'Imagem adicionada à Setlist' : 'Imagens adicionadas à Setlist',
      items.length === 1
        ? `"${items[0].title}" foi adicionada à setlist.`
        : `${items.length} imagens foram adicionadas à setlist.`
    );
  }

  async function handleSelectLowerThirdImage(url: string) {
    if (!targetLowerThirdItem) return;
    const updated = { ...targetLowerThirdItem, lower_image_url: url };
    const list = $mediaItemsList.map((m) => (m.id === targetLowerThirdItem!.id ? updated : m));
    await reorderSetlistItems(list);
    targetLowerThirdItem = null;
  }

  function handlePresentScripture(item: MediaItem, slideIndex: number) {
    selectedMediaId = item.id;
    focusedSlideIndex = slideIndex;
    quickPresentMedia(item, slideIndex);
  }

  async function handleAddScriptureToSetlist(item: MediaItem) {
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ item }),
      });
      selectedMediaId = item.id;
    } catch (err) {
      console.error('Erro ao adicionar texto bíblico à setlist:', err);
    }
  }

  function handleOpenBibleTab() {
    targetScriptureRef = null;
    bottomPanelRequestedTab = 'bible';
    setTimeout(() => {
      bottomPanelRequestedTab = null;
    }, 150);
  }

  function handleOpenBibleFromPalette(ref: ParsedReference) {
    targetScriptureRef = ref;
    bottomPanelRequestedTab = 'bible';
    setTimeout(() => {
      bottomPanelRequestedTab = null;
    }, 150);
  }

  async function handlePresentScriptureFromPalette(ref: ParsedReference) {
    try {
      const biblesRes = await fetch('/api/bibles');
      if (!biblesRes.ok) return;
      const biblesList: BibleVersionSummary[] = await biblesRes.json();
      if (biblesList.length === 0) return;

      let targetBible = biblesList.find((b) => b.is_default) || biblesList[0];
      if (ref.version) {
        const found = biblesList.find(
          (b) =>
            b.abbreviation.toLowerCase() === ref.version!.toLowerCase() ||
            b.name.toLowerCase().includes(ref.version!.toLowerCase())
        );
        if (found) {
          targetBible = found;
        }
      }

      const versesRes = await fetch(
        `/api/bibles/${targetBible.id}/books/${ref.book_id}/chapters/${ref.chapter}/verses`
      );
      if (!versesRes.ok) return;
      const versesList: BibleVerse[] = await versesRes.json();
      if (versesList.length === 0) return;

      const slides: Slide[] = versesList.map((v) => ({
        id: `v-${v.verse}`,
        label: `${ref.book_abbreviation || ref.book_name} ${ref.chapter}:${v.verse}`,
        content: v.text,
        align_h: 'center',
        align_v: 'center',
      }));

      const scriptureItem: MediaItem = {
        id: `scripture-${ref.book_id}-${ref.chapter}-${Date.now()}`,
        title: `${ref.book_name} ${ref.chapter}`,
        artist_or_ref: targetBible.abbreviation,
        kind: 'scripture',
        slides,
        align_h: 'center',
        align_v: 'center',
      };

      const targetVerse = ref.verse_start || 1;
      const targetIndex = versesList.findIndex((v) => v.verse === targetVerse);
      const slideIdx = targetIndex >= 0 ? targetIndex : 0;

      selectedMediaId = scriptureItem.id;
      focusedSlideIndex = slideIdx;
      quickPresentMedia(scriptureItem, slideIdx);
    } catch (err) {
      console.error('Erro ao projetar passagem bíblica:', err);
    }
  }

  async function handleItemSaved(item: MediaItem) {
    try {
      await saveOrUpdateCustomItem(item);
      selectedMediaId = item.id;
    } catch (err) {
      console.error('Erro ao salvar item no catálogo Outros:', err);
      notifyError(
        'Falha ao salvar item',
        'Não foi possível salvar o item no catálogo Outros. Verifique a conexão e tente novamente.'
      );
    }
  }

  function handleOpenRename(item: MediaItem) {
    previousFocusedBeforeModal = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    renamingItemId = item.id;
    renamingItemTitle = item.title;
    isRenameModalOpen = true;
    void tick().then(() => {
      renameInputEl?.focus();
      renameInputEl?.select();
    });
  }

  async function handleSaveRename() {
    if (renamingItemId && renamingItemTitle.trim()) {
      await renameSetlistItem(renamingItemId, renamingItemTitle.trim());
    }
    closeInlineModals();
  }

  async function handleRemoveItem(item: MediaItem) {
    await removeSetlistItem(item.id);
    if (selectedMediaId === item.id) {
      selectedMediaId = $mediaItemsList.find((m) => m.id !== item.id)?.id || '';
    }
  }

  async function handleUpdateSectionColor(item: MediaItem, color: string) {
    const updated: MediaItem = { ...item, section_color: color };
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ item: updated }),
      });
      await saveOrUpdateCustomItem(updated);
    } catch (err) {
      console.error('Erro ao atualizar cor da seção:', err);
      notifyError(
        'Falha ao alterar cor',
        'Não foi possível salvar a nova cor da seção. Verifique a conexão e tente novamente.'
      );
    }
  }

  async function handleSaveQuickItem(item: MediaItem) {
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ item }),
      });
      await saveOrUpdateCustomItem(item);
      selectedMediaId = item.id;
    } catch (err) {
      console.error('Erro ao adicionar item:', err);
      notifyError(
        'Falha ao salvar item',
        'Não foi possível salvar o item no catálogo Outros. Verifique a conexão e tente novamente.'
      );
    }
  }

  async function handleSaveSchedule(item: MediaItem) {
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ item }),
      });
      await saveOrUpdateCustomItem(item);
      selectedMediaId = item.id;
    } catch (err) {
      console.error('Erro ao salvar agenda na setlist:', err);
      notifyError(
        'Falha ao salvar programação',
        'Não foi possível salvar a programação no catálogo Outros. Verifique a conexão e tente novamente.'
      );
    }
  }

  async function handleAddCustomItemToSetlist(item: MediaItem) {
    try {
      await fetch('/api/setlist/add', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ item }),
      });
      selectedMediaId = item.id;
      notifySuccess('Adicionado à Setlist', `"${item.title}" foi adicionado com sucesso.`);
    } catch (err) {
      console.error('Erro ao adicionar item à setlist:', err);
      notifyError('Erro', 'Não foi possível adicionar o item à setlist.');
    }
  }

  function handlePresentCustomItem(item: MediaItem, slideIndex: number = 0) {
    selectedMediaId = item.id;
    focusedSlideIndex = slideIndex;
    if (item.kind === 'timer') {
      const dur = parseInt(
        item.slides[slideIndex]?.content || item.slides[0]?.content || '300',
        10
      );
      if (!isNaN(dur) && dur > 0) {
        setTimer(dur, item.title, false);
        startTimer();
      }
    }
    quickPresentMedia(item, slideIndex);
  }

  async function handleSaveTimerItem(item: MediaItem) {
    try {
      await saveOrUpdateCustomItem(item);
    } catch (err) {
      console.error('Erro ao salvar cronômetro no catálogo Outros:', err);
      notifyError(
        'Falha ao salvar cronômetro',
        'Não foi possível salvar o cronômetro no catálogo Outros. Verifique a conexão e tente novamente.'
      );
      return;
    }
    notifySuccess('Cronômetro Salvo', `"${item.title}" salvo com sucesso.`);
  }

  async function handleAddTimerItemToSetlist(item: MediaItem) {
    try {
      await saveOrUpdateCustomItem(item);
    } catch (err) {
      console.error('Erro ao salvar cronômetro no catálogo Outros:', err);
      notifyError(
        'Falha ao salvar cronômetro',
        'Não foi possível salvar o cronômetro no catálogo Outros. Verifique a conexão e tente novamente.'
      );
      return;
    }
    await handleAddCustomItemToSetlist(item);
  }

  function handleOpenCreate() {
    songEditorMode = 'song';
    editingSong = null;
    isSongEditorOpen = true;
  }

  function handleImportSong(song: Song) {
    songEditorMode = 'song';
    editingSong = song;
    isSongEditorOpen = true;
  }

  function handleSongSaved(song: Song) {
    selectedMediaId = song.id;
  }

  function handleSetlistSaved(setlist: Setlist) {
    void setlists.refresh();
  }

  // Abertura de janelas de saída
  function openPublicWindow() {
    window.open('/public', 'OpenPresenterPublic', 'width=1280,height=720,menubar=no,toolbar=no,location=no');
  }

  function openStageWindow() {
    window.open('/stage', 'OpenPresenterStage', 'width=1280,height=720,menubar=no,toolbar=no,location=no');
  }

  function openLowerThirdWindow() {
    window.open('/lower-third', 'OpenPresenterLowerThird', 'width=1280,height=720,menubar=no,toolbar=no,location=no');
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="h-screen w-screen flex flex-col bg-background text-foreground overflow-hidden font-sans">
  <!-- Top Bar / Header Operacional -->
  <header class="h-14 border-b border-border bg-card/60 pl-4 pr-0 flex items-center justify-between gap-2 shrink-0">
    <h1 class="sr-only">OpenPresenter Minimal — Console do Operador</h1>

    <div class="flex items-center gap-2.5 shrink-0">
      <!-- Logo Oficial com Tamanho Nítido e Sem Duplicação -->
      <a href="/" class="flex items-center gap-2 group cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none rounded-md" title="OpenPresenter Minimal">
        <img
          src="/branding/open-presenter-app-icon.svg"
          alt="OpenPresenter"
          class="w-7 h-7 rounded-lg shadow-sm group-hover:scale-105 transition-transform shrink-0"
        />
        <div class="flex items-center text-lg leading-none font-sans select-none tracking-tight">
          <span class="font-bold text-foreground">Open</span><span class="font-normal text-muted-foreground ml-0.5">Presenter</span>
        </div>
      </a>
    </div>

    <!-- Busca Global e Command Palette -->
    <button
      type="button"
      onclick={() => (isCommandPaletteOpen = true)}
      aria-label={`Abrir busca global e paleta de comandos (${shortcutMod}K)`}
      class="flex items-center gap-2 h-8 px-3 rounded-lg bg-muted/40 hover:bg-muted/70 focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none border border-border text-xs text-muted-foreground hover:text-foreground transition-colors cursor-pointer w-40 sm:w-56 md:w-72 lg:w-80 justify-between mx-2"
    >
      <span class="flex items-center gap-2 truncate">
        <Search size={14} class="text-muted-foreground shrink-0" />
        <span class="truncate">Buscar música ou comando...</span>
      </span>
      <kbd class="px-1.5 py-0.5 rounded bg-background border border-border text-[11px] font-mono text-muted-foreground shrink-0">
        {shortcutMod}K
      </kbd>
    </button>

    <!-- Player de Playback / Áudio Superior -->
    {#if showHeaderAudioWidget}
      <div
        class="flex items-center gap-2 h-8 px-2.5 rounded-none bg-emerald-500/12 border border-emerald-600/35 dark:border-emerald-500/45 text-xs text-foreground transition-all shrink-0 max-w-xs sm:max-w-sm md:max-w-md shadow-xs mr-auto"
        title={`Playback: ${activePlaybackTitle}`}
      >
        <button
          type="button"
          onclick={handleToggleHeaderAudio}
          aria-label={$isAudioPlayingStore ? 'Pausar playback' : 'Reproduzir playback'}
          class="w-6 h-6 rounded-md bg-emerald-600 hover:bg-emerald-500 text-white font-bold flex items-center justify-center transition-colors cursor-pointer shrink-0 shadow-xs focus-visible:ring-2 focus-visible:ring-emerald-500 focus-visible:outline-none"
          title={$isAudioPlayingStore ? 'Pausar Playback' : 'Reproduzir Playback'}
        >
          {#if $isAudioPlayingStore}
            <Pause size={12} class="fill-current" />
          {:else}
            <Play size={12} class="fill-current" />
          {/if}
        </button>

        <button
          type="button"
          onclick={handleStopHeaderAudio}
          aria-label="Parar playback"
          class="w-6 h-6 rounded-md bg-muted hover:bg-muted/80 text-foreground border border-border flex items-center justify-center transition-colors cursor-pointer shrink-0 focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
          title="Parar Playback"
        >
          <Square size={11} class="fill-current" />
        </button>

        <!-- Botão Repetir Único (Loop) -->
        <button
          type="button"
          onclick={toggleTrackLoop}
          aria-pressed={$isAudioLoopingStore}
          aria-label={$isAudioLoopingStore ? 'Desativar repetir em loop' : 'Ativar repetir em loop'}
          class="w-6 h-6 rounded-md border flex items-center justify-center transition-colors cursor-pointer shrink-0 focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none {$isAudioLoopingStore ? 'bg-emerald-500/20 text-emerald-800 dark:text-emerald-300 border-emerald-600/40 dark:border-emerald-500/40 shadow-xs' : 'bg-muted hover:bg-muted/80 text-muted-foreground hover:text-foreground border-border'}"
          title={$isAudioLoopingStore ? 'Repetir Único: Ativado (Loop)' : 'Repetir Único: Desativado'}
        >
          <Repeat1 size={11} class={$isAudioLoopingStore ? 'text-emerald-700 dark:text-emerald-400' : ''} />
        </button>

        <div class="flex items-center gap-1.5 min-w-0 max-w-[110px] sm:max-w-[140px] truncate">
          <Music size={12} class="text-emerald-600 dark:text-emerald-400 shrink-0" />
          <span class="font-semibold text-xs text-foreground truncate">
            {activePlaybackTitle}
          </span>
        </div>

        <!-- Scrubber Progress Bar -->
        <div class="flex items-center gap-1.5 shrink-0">
          <input
            type="range"
            min="0"
            max={$audioDurationStore > 0 ? $audioDurationStore : 100}
            step="1"
            value={$audioCurrentTimeStore}
            oninput={(e) => seekTrack(Number((e.target as HTMLInputElement).value))}
            aria-label="Posição da reprodução de áudio"
            class="w-14 sm:w-20 md:w-24 h-1.5 accent-emerald-600 dark:accent-emerald-500 bg-muted rounded cursor-pointer"
            title="Avançar / Retroceder áudio"
          />
          <span class="font-mono text-[11px] text-muted-foreground tabular-nums shrink-0">
            {formatDuration($audioCurrentTimeStore)}/{formatDuration($audioDurationStore)}
          </span>
        </div>

        <!-- Volume e Mute -->
        <div class="hidden md:flex items-center gap-1 pl-1 border-l border-border/70 shrink-0">
          <button
            type="button"
            onclick={toggleTrackMute}
            aria-pressed={$isAudioMutedStore}
            aria-label={$isAudioMutedStore ? 'Ativar som' : 'Silenciar áudio'}
            class="w-6 h-6 rounded flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
            title={$isAudioMutedStore ? 'Ativar som' : 'Silenciar áudio'}
          >
            {#if $isAudioMutedStore}
              <VolumeX size={12} class="text-rose-600 dark:text-rose-400" />
            {:else}
              <Volume2 size={12} />
            {/if}
          </button>
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={$audioVolumeStore}
            oninput={(e) => setTrackVolume(Number((e.target as HTMLInputElement).value))}
            aria-label="Volume do áudio"
            class="w-10 h-1.5 accent-emerald-600 dark:accent-emerald-500 bg-muted rounded cursor-pointer"
            title={`Volume: ${Math.round($audioVolumeStore * 100)}%`}
          />
        </div>

        <!-- Botão Fechar Widget -->
        <button
          type="button"
          onclick={handleCloseAudioWidget}
          aria-label="Fechar player de áudio"
          class="w-6 h-6 rounded-md flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted transition-colors cursor-pointer shrink-0 ml-0.5 focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
          title="Fechar player de áudio"
        >
          <X size={12} />
        </button>
      </div>
    {/if}

    <!-- Status e Ações Rápidas -->
    <div class="flex items-stretch h-full gap-0 shrink-0">
      <!-- Widget de Cronômetro Global do Operador (aparece somente quando estiver rodando) -->
      {#if isTimerRunning}
        <div
          class={cn(
            'flex items-center gap-1.5 px-2.5 py-1 rounded-lg border transition-colors',
            isTimerOvertime
              ? 'bg-rose-500/15 border-rose-600/50 dark:border-rose-500/60 text-rose-800 dark:text-rose-200'
              : isTimerWarning
                ? 'bg-amber-500/15 border-amber-600/50 dark:border-amber-500/60 text-amber-800 dark:text-amber-200'
                : 'bg-primary/10 border-primary/40 text-primary'
          )}
          title={`Cronômetro: ${timer.label || 'Geral'} (Em execução)`}
        >
          <Timer
            size={13}
            class={isTimerOvertime
              ? 'text-rose-600 dark:text-rose-400'
              : isTimerWarning
                ? 'text-amber-600 dark:text-amber-400'
                : 'text-primary'}
          />
          <span class="font-mono text-xs font-semibold tabular-nums tracking-tight">
            {formattedHeaderTimer.text}
          </span>
          <div class="flex items-center gap-0.5 ml-1 pl-1 border-l border-border/60">
            <button
              type="button"
              onclick={pauseTimer}
              aria-label="Pausar cronômetro"
              class="w-6 h-6 flex items-center justify-center hover:bg-background/80 rounded text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
              title="Pausar Cronômetro"
            >
              <Pause size={12} />
            </button>
            <button
              type="button"
              onclick={resetTimer}
              aria-label="Reiniciar cronômetro"
              class="w-6 h-6 flex items-center justify-center hover:bg-background/80 rounded text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
              title="Reiniciar Cronômetro"
            >
              <RotateCcw size={12} />
            </button>
          </div>
        </div>
      {/if}

      <!-- Status WebSocket & Dropdown de Conexões Ativas -->
      <div class="relative flex items-stretch h-full">
        <button
          type="button"
          onclick={() => {
            isConnectionsDropdownOpen = !isConnectionsDropdownOpen;
            if (isConnectionsDropdownOpen) isOutputsMenuOpen = false;
          }}
          aria-label="Conexões ativas do WebSocket"
          aria-expanded={isConnectionsDropdownOpen}
          aria-haspopup="true"
          class="h-full flex items-center gap-1.5 px-3 rounded-none bg-muted/40 hover:bg-muted/70 focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary focus-visible:outline-none border-l border-border text-xs transition-colors cursor-pointer select-none"
          title="Ver conexões ativas do WebSocket"
        >
          {#if $isWsConnected}
            <Wifi size={13} class="text-emerald-600 dark:text-emerald-400" />
            <span class="text-emerald-700 dark:text-emerald-400 font-medium">Online</span>
            {#if $connectedClients.length > 0}
              <span class="text-[11px] px-1.5 py-0.5 bg-emerald-500/15 text-emerald-800 dark:text-emerald-300 rounded-none font-mono font-bold leading-none">
                {$connectedClients.length}
              </span>
            {/if}
          {:else}
            <WifiOff size={13} class="text-red-700 dark:text-red-400" />
            <span class="text-red-700 dark:text-red-400 font-medium">Desconectado</span>
          {/if}
        </button>

        {#if !$isWsConnected}
          <button
            type="button"
            onclick={() => reconnectWebSocket('admin')}
            aria-label="Reconectar WebSocket manualmente"
            title="Reconectar WebSocket imediatamente"
            class="h-7 px-2 rounded-full bg-red-500/15 hover:bg-red-500/25 border border-red-600/40 dark:border-red-500/40 text-red-700 dark:text-red-300 text-[11px] font-semibold flex items-center gap-1 transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-red-500 focus-visible:outline-none"
          >
            <RefreshCw size={11} />
            <span class="hidden sm:inline">Reconectar</span>
          </button>
        {/if}

        {#if isConnectionsDropdownOpen}
          <!-- Backdrop invisível para fechar ao clicar fora -->
          <div
            class="fixed inset-0 z-40"
            onclick={() => (isConnectionsDropdownOpen = false)}
            role="presentation"
          ></div>

          <!-- Dropdown com lista de conexões ativas -->
          <div
            class="absolute right-0 top-full mt-2 w-80 sm:w-96 rounded-xl border border-border bg-popover/95 backdrop-blur-md p-3 shadow-2xl z-50 text-xs text-popover-foreground select-none animate-in fade-in zoom-in-95 duration-100"
          >
            <div class="flex items-center justify-between pb-2 mb-2 border-b border-border">
              <div class="flex items-center gap-2">
                <Wifi size={14} class="text-emerald-600 dark:text-emerald-400" />
                <span class="font-bold text-foreground text-xs">Conexões WebSocket Ativas</span>
              </div>
              <span class="text-[11px] font-mono text-muted-foreground bg-muted px-1.5 py-0.5 rounded">
                {$connectedClients.length} {$connectedClients.length === 1 ? 'ativa' : 'ativas'}
              </span>
            </div>

            {#if $connectedClients.length === 0}
              <div class="py-4 text-center text-muted-foreground text-xs">
                Nenhuma outra conexão registrada no momento.
              </div>
            {:else}
              <div class="space-y-1.5 max-h-72 overflow-y-auto pr-0.5">
                {#each $connectedClients as conn (conn.id)}
                  <div class="flex items-center justify-between p-2 rounded-lg bg-card border border-border/80">
                    <div class="flex items-center gap-2 min-w-0">
                      <div class="w-6 h-6 rounded flex items-center justify-center shrink-0 {conn.client_type === 'public' ? 'bg-purple-500/15 text-purple-700 dark:text-purple-400' : conn.client_type === 'stage' ? 'bg-blue-500/15 text-blue-700 dark:text-blue-400' : conn.client_type === 'remote' ? 'bg-amber-500/15 text-amber-700 dark:text-amber-400' : conn.client_type === 'lower-third' || conn.client_type === 'lower' || conn.client_type === 'obs' ? 'bg-rose-500/15 text-rose-700 dark:text-rose-400' : 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-400'}">
                        {#if conn.client_type === 'public'}
                          <MonitorPlay size={13} />
                        {:else if conn.client_type === 'stage'}
                          <Tv size={13} />
                        {:else if conn.client_type === 'remote'}
                          <Smartphone size={13} />
                        {:else if conn.client_type === 'lower-third' || conn.client_type === 'lower' || conn.client_type === 'obs'}
                          <Radio size={13} />
                        {:else}
                          <Laptop size={13} />
                        {/if}
                      </div>
                      <div class="min-w-0">
                        <div class="flex items-center gap-1.5">
                          <span class="font-semibold text-foreground text-xs truncate">
                            {conn.client_type === 'public'
                              ? 'Projetor Público'
                              : conn.client_type === 'stage'
                                ? 'Monitor de Palco'
                                : conn.client_type === 'remote'
                                  ? 'Controle Remoto'
                                  : conn.client_type === 'lower-third' || conn.client_type === 'lower' || conn.client_type === 'obs'
                                    ? 'Transmissão (OBS)'
                                    : 'Painel Operador'}
                          </span>
                          <span class="text-[11px] font-mono px-1.5 py-0.5 rounded bg-muted text-muted-foreground">
                            {conn.route}
                          </span>
                        </div>
                        {#if conn.device_info}
                          <div class="text-[11px] text-muted-foreground font-medium truncate mt-0.5 flex items-center gap-1">
                            <span>{conn.device_info}</span>
                          </div>
                        {/if}
                        <div class="text-[11px] font-mono text-muted-foreground truncate">
                          IP: <span class="text-foreground">{conn.ip}</span>
                        </div>
                      </div>
                    </div>

                    <div class="text-[11px] font-mono text-muted-foreground shrink-0 text-right">
                      <div>às</div>
                      <div class="text-foreground font-semibold">{conn.connected_at}</div>
                    </div>
                  </div>
                {/each}
              </div>

              <!-- Atalho para Histórico & Logs -->
              <div class="pt-2 mt-2 border-t border-border">
                <button
                  type="button"
                  onclick={() => {
                    isConnectionsDropdownOpen = false;
                    settingsInitialTab = 'logs';
                    isSettingsOpen = true;
                  }}
                  class="w-full min-h-7 py-1.5 px-2 rounded-lg bg-muted hover:bg-muted/80 text-foreground flex items-center justify-center gap-1.5 font-medium transition-colors cursor-pointer text-[11px] focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                >
                  <ScrollText size={12} class="text-primary" />
                  <span>Ver Histórico e Logs de Auditoria</span>
                </button>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Menu Dropdown Central de Saídas & Transmissão -->
      <div class="relative flex items-stretch h-full">
        <Button
          variant="outline"
          size="sm"
          onclick={() => {
            isOutputsMenuOpen = !isOutputsMenuOpen;
            if (isOutputsMenuOpen) isConnectionsDropdownOpen = false;
          }}
          class="h-full px-3 rounded-none border-y-0 border-r-0 border-l border-border gap-1.5 text-xs {$castStore.isConnected ? 'bg-emerald-500/15 text-emerald-800 dark:text-emerald-300' : ''}"
          title="Telas de exibição e transmissão (Pública, Palco, OBS, Cast, Remoto)"
          aria-expanded={isOutputsMenuOpen}
          aria-haspopup="true"
        >
          {#if $castStore.isConnected}
            <Cast size={14} class="text-emerald-600 dark:text-emerald-400" />
          {:else}
            <MonitorPlay size={14} class="text-primary" />
          {/if}
          <span>Saídas</span>
          {#if $castStore.isConnected}
            <span class="w-1.5 h-1.5 rounded-full bg-emerald-600 dark:bg-emerald-400"></span>
          {/if}
          <ChevronDown size={12} class="opacity-60 transition-transform {isOutputsMenuOpen ? 'rotate-180' : ''}" />
        </Button>

        {#if isOutputsMenuOpen}
          <!-- Backdrop invisível para fechar ao clicar fora -->
          <div
            class="fixed inset-0 z-40"
            onclick={() => (isOutputsMenuOpen = false)}
            role="presentation"
          ></div>

          <!-- Dropdown com lista de saídas e transmissão -->
          <div
            class="absolute right-0 top-full mt-2 w-72 sm:w-80 rounded-xl border border-border bg-popover/95 backdrop-blur-md p-2 shadow-2xl z-50 text-xs text-popover-foreground select-none animate-in fade-in zoom-in-95 duration-100"
          >
            <!-- Cabeçalho do Dropdown -->
            <div class="px-2.5 py-1.5 mb-1.5 border-b border-border/60 flex items-center justify-between">
              <span class="font-bold text-foreground text-xs flex items-center gap-1.5">
                <MonitorPlay size={13} class="text-primary" />
                Telas & Transmissão
              </span>
              {#if $castStore.isConnected}
                <span class="text-[11px] px-1.5 py-0.5 rounded-full bg-emerald-500/15 text-emerald-800 dark:text-emerald-300 font-semibold flex items-center gap-1">
                  <span class="w-1.5 h-1.5 rounded-full bg-emerald-600 dark:bg-emerald-400"></span>
                  Cast Ativo
                </span>
              {/if}
            </div>

            <!-- Seção 1: Telas de Projeção (Janelas Locais) -->
            <div class="px-2.5 py-1 text-[11px] font-semibold text-muted-foreground uppercase tracking-wider">
              Telas do Computador
            </div>

            <div class="space-y-0.5">
              <!-- Tela Pública (Projetor) -->
              <button
                type="button"
                onclick={() => {
                  isOutputsMenuOpen = false;
                  openPublicWindow();
                }}
                class="w-full flex items-center justify-between p-2 rounded-lg hover:bg-muted/80 text-foreground transition-colors cursor-pointer text-left group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="p-1.5 rounded-md bg-primary/10 text-primary group-hover:bg-primary group-hover:text-primary-foreground transition-colors">
                    <MonitorPlay size={15} />
                  </div>
                  <div class="min-w-0">
                    <div class="font-medium text-xs text-foreground flex items-center gap-1.5">
                      <span>Projeção Pública</span>
                      <span class="text-[11px] text-muted-foreground font-mono">/public</span>
                    </div>
                    <div class="text-[11px] text-muted-foreground truncate">
                      Telão principal ou projetor da igreja
                    </div>
                  </div>
                </div>
                <ExternalLink size={13} class="text-muted-foreground group-hover:text-foreground shrink-0 opacity-60" />
              </button>

              <!-- Retorno de Palco (Stage) -->
              <button
                type="button"
                onclick={() => {
                  isOutputsMenuOpen = false;
                  openStageWindow();
                }}
                class="w-full flex items-center justify-between p-2 rounded-lg hover:bg-muted/80 text-foreground transition-colors cursor-pointer text-left group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="p-1.5 rounded-md bg-blue-500/10 text-blue-700 dark:text-blue-400 group-hover:bg-blue-600 group-hover:text-white transition-colors">
                    <Tv size={15} />
                  </div>
                  <div class="min-w-0">
                    <div class="font-medium text-xs text-foreground flex items-center gap-1.5">
                      <span>Retorno de Palco</span>
                      <span class="text-[11px] text-muted-foreground font-mono">/stage</span>
                    </div>
                    <div class="text-[11px] text-muted-foreground truncate">
                      Monitor com timer, relógio e próximo slide
                    </div>
                  </div>
                </div>
                <ExternalLink size={13} class="text-muted-foreground group-hover:text-foreground shrink-0 opacity-60" />
              </button>

              <!-- Lower Third (OBS Studio) -->
              <button
                type="button"
                onclick={() => {
                  isOutputsMenuOpen = false;
                  openLowerThirdWindow();
                }}
                class="w-full flex items-center justify-between p-2 rounded-lg hover:bg-muted/80 text-foreground transition-colors cursor-pointer text-left group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="p-1.5 rounded-md bg-purple-500/10 text-purple-700 dark:text-purple-400 group-hover:bg-purple-600 group-hover:text-white transition-colors">
                    <Video size={15} />
                  </div>
                  <div class="min-w-0">
                    <div class="font-medium text-xs text-foreground flex items-center gap-1.5">
                      <span>Lower Third (OBS)</span>
                      <span class="text-[11px] text-muted-foreground font-mono">/lower-third</span>
                    </div>
                    <div class="text-[11px] text-muted-foreground truncate">
                      Transparência alfa para transmissão e lives
                    </div>
                  </div>
                </div>
                <ExternalLink size={13} class="text-muted-foreground group-hover:text-foreground shrink-0 opacity-60" />
              </button>
            </div>

            <!-- Divisor -->
            <div class="my-1.5 border-t border-border/60"></div>

            <!-- Seção 2: Conexões Sem Fio & Compartilhamento -->
            <div class="px-2.5 py-1 text-[11px] font-semibold text-muted-foreground uppercase tracking-wider">
              Sem Fio & Dispositivos
            </div>

            <div class="space-y-0.5">
              <!-- Google Cast / Chromecast -->
              <button
                type="button"
                onclick={() => {
                  isOutputsMenuOpen = false;
                  shareOutputsTab = 'cast';
                  isShareOutputsOpen = true;
                }}
                class="w-full flex items-center justify-between p-2 rounded-lg hover:bg-muted/80 text-foreground transition-colors cursor-pointer text-left group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none {$castStore.isConnected ? 'bg-emerald-500/12 border border-emerald-600/35 dark:border-emerald-500/35' : ''}"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="p-1.5 rounded-md bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 group-hover:bg-emerald-600 group-hover:text-white transition-colors">
                    <Cast size={15} />
                  </div>
                  <div class="min-w-0">
                    <div class="font-medium text-xs text-foreground flex items-center gap-1.5">
                      <span>Transmitir via Google Cast</span>
                      {#if $castStore.isConnected}
                        <span class="text-[11px] text-emerald-700 dark:text-emerald-400 font-semibold">● Conectado</span>
                      {/if}
                    </div>
                    <div class="text-[11px] text-muted-foreground truncate">
                      {$castStore.isConnected ? 'Sessão ativa no Chromecast/TV' : 'Projeção sem fio para Smart TV'}
                    </div>
                  </div>
                </div>
                <ChevronRight size={13} class="text-muted-foreground group-hover:text-foreground shrink-0 opacity-60" />
              </button>

              <!-- Controle Remoto Mobile -->
              <button
                type="button"
                onclick={() => {
                  isOutputsMenuOpen = false;
                  shareOutputsTab = 'remote';
                  isShareOutputsOpen = true;
                }}
                class="w-full flex items-center justify-between p-2 rounded-lg hover:bg-muted/80 text-foreground transition-colors cursor-pointer text-left group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="p-1.5 rounded-md bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 group-hover:bg-emerald-600 group-hover:text-white transition-colors">
                    <Smartphone size={15} />
                  </div>
                  <div class="min-w-0">
                    <div class="font-medium text-xs text-foreground flex items-center gap-1.5">
                      <span>Controle Remoto Mobile</span>
                      <span class="text-[11px] text-muted-foreground font-mono">/remote</span>
                    </div>
                    <div class="text-[11px] text-muted-foreground truncate">
                      QR Code para operar louvor e Bíblia no celular
                    </div>
                  </div>
                </div>
                <ChevronRight size={13} class="text-muted-foreground group-hover:text-foreground shrink-0 opacity-60" />
              </button>

              <!-- Ver Todos os QR Codes & Links -->
              <button
                type="button"
                onclick={() => {
                  isOutputsMenuOpen = false;
                  shareOutputsTab = 'stage';
                  isShareOutputsOpen = true;
                }}
                class="w-full flex items-center justify-between p-2 rounded-lg hover:bg-muted/80 text-foreground transition-colors cursor-pointer text-left group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="p-1.5 rounded-md bg-muted text-muted-foreground group-hover:bg-foreground group-hover:text-background transition-colors">
                    <QrCode size={15} />
                  </div>
                  <div class="min-w-0">
                    <div class="font-medium text-xs text-foreground">
                      Compartilhar Saídas na Rede
                    </div>
                    <div class="text-[11px] text-muted-foreground truncate">
                      Ver links e QR Codes para tablets e notebooks
                    </div>
                  </div>
                </div>
                <ChevronRight size={13} class="text-muted-foreground group-hover:text-foreground shrink-0 opacity-60" />
              </button>
            </div>
          </div>
        {/if}
      </div>

      <!-- Botão Equipe & Escala (Teams) -->
      <Button
        variant="outline"
        size="sm"
        onclick={() => (isTeamsModalOpen = true)}
        class="h-full px-3 rounded-none border-y-0 border-r-0 border-l border-border gap-1.5 text-xs hover:bg-purple-500/15 text-purple-700 dark:text-purple-300"
        title="Equipe de Mídia & Escala de Culto"
      >
        <Users size={14} class="text-purple-600 dark:text-purple-400" />
        {#if $previewLabelsStore}
          <span class="hidden md:inline">Equipe</span>
        {/if}
      </Button>

      <!-- Botão Configurações -->
      <Button
        variant="outline"
        size="sm"
        aria-label="Configurações"
        onclick={() => {
          settingsInitialTab = 'appearance';
          isSettingsOpen = true;
        }}
        class="h-full px-3 rounded-none border-y-0 border-r-0 border-l border-border gap-1.5 text-xs"
        title="Configurações (Aparência, Pastas, Atalhos, Atualizações)"
      >
        <Settings size={14} class="text-muted-foreground" />
        {#if $previewLabelsStore}
          <span class="hidden md:inline">Configurações</span>
        {/if}
      </Button>

      <!-- Badge / Botão de Atualização Disponível -->
      {#if updateInfo?.update_available}
        <button
          type="button"
          onclick={() => {
            settingsInitialTab = 'about';
            isSettingsOpen = true;
          }}
          class="h-full flex items-center gap-1.5 px-3 rounded-none bg-emerald-500/15 hover:bg-emerald-500/25 border-l border-border text-emerald-800 dark:text-emerald-300 text-xs font-semibold transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-emerald-500 focus-visible:outline-none"
          title="Nova versão v{updateInfo.latest_version} disponível! Clique para ver e atualizar."
        >
          <Sparkles size={13} class="text-emerald-600 dark:text-emerald-400" />
          {#if $previewLabelsStore}
            <span class="hidden sm:inline">Nova Versão</span>
          {/if}
          v{updateInfo.latest_version}
        </button>
      {/if}
    </div>
  </header>

  <!-- Workspace Principal de 3 Colunas -->
  <div class="flex-1 flex overflow-hidden">
    <!-- COLUNA 1: SIDEBAR DE MÍDIAS / SETLIST (Esquerda) -->
    {#if isSetlistSidebarOpen}
      <aside class="w-60 xl:w-72 2xl:w-80 border-r border-border bg-card/30 flex flex-col shrink-0">
        <!-- Cabeçalho da Setlist com Seletor e Ações -->
        <div class="p-3 border-b border-border space-y-2.5">
          <div class="flex items-center justify-between">
            <!-- Dropdown Seletor de Setlist -->
            <div class="relative min-w-0 flex-1 mr-2">
              <button
                type="button"
                onclick={() => {
                  isSetlistSelectorOpen = !isSetlistSelectorOpen;
                  if (isSetlistSelectorOpen) void setlists.refresh();
                }}
                aria-label="Alternar ou gerenciar Setlists"
                aria-expanded={isSetlistSelectorOpen}
                aria-haspopup="true"
                class="w-full flex items-center justify-between gap-1.5 px-2.5 py-1.5 rounded-md bg-card hover:bg-muted focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none border border-border text-left transition-colors cursor-pointer group"
                title="Alternar ou gerenciar Setlists"
              >
                <div class="flex items-center gap-1.5 min-w-0">
                  <Layers size={14} class="text-emerald-600 dark:text-emerald-400 shrink-0" />
                  <span class="text-xs font-bold text-foreground truncate">
                    {currentSetlistTitle}
                  </span>
                </div>
                <ChevronDown size={13} class="text-muted-foreground group-hover:text-foreground shrink-0" />
              </button>

              <!-- Dropdown Menu de Setlists -->
              {#if isSetlistSelectorOpen}
                <div
                  class="fixed inset-0 z-30"
                  onclick={() => (isSetlistSelectorOpen = false)}
                  role="presentation"
                ></div>
                <div
                  class="absolute left-0 top-full mt-1 w-64 rounded-xl border border-border bg-popover/95 backdrop-blur-md p-1.5 shadow-2xl z-40 text-xs text-popover-foreground select-none animate-in fade-in zoom-in-95 duration-100"
                >
                  <div class="px-2 py-1 text-[11px] font-semibold text-muted-foreground uppercase tracking-wider">
                    Setlists Cadastradas
                  </div>

                  <div class="max-h-48 overflow-y-auto space-y-0.5 py-1">
                    {#if setlistError}
                      <div role="alert" class="px-2 text-xs text-destructive">
                        {setlistError}
                        <button type="button" class="min-h-7 underline" onclick={setlists.refresh}>Tentar novamente</button>
                      </div>
                    {/if}
                    {#each setlistsList as s (s.id)}
                      <button
                        type="button"
                        onclick={() => handleSwitchSetlist(s.id)}
                        aria-label={`Selecionar setlist ${s.title}`}
                        class={cn(
                          'w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-left transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none',
                          ($presentationState.active_setlist_id ? s.id === $presentationState.active_setlist_id : s.is_active)
                            ? 'bg-muted text-emerald-700 dark:text-emerald-400 font-semibold'
                            : 'hover:bg-muted/70 text-foreground/90 hover:text-foreground'
                        )}
                      >
                        <div class="min-w-0">
                          <div class="truncate text-xs">{s.title}</div>
                          {#if s.description}
                            <div class="text-[11px] text-muted-foreground truncate">{s.description}</div>
                          {/if}
                        </div>

                        {#if ($presentationState.active_setlist_id ? s.id === $presentationState.active_setlist_id : s.is_active)}
                          <Check size={13} class="text-emerald-600 dark:text-emerald-400 shrink-0 ml-1.5" />
                        {/if}
                      </button>
                    {/each}
                  </div>

                  <div class="h-[1px] bg-border my-1"></div>

                  <button
                    type="button"
                    onclick={handleOpenCreateSetlist}
                    aria-label="Criar nova setlist"
                    class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-left text-foreground hover:bg-muted focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <Plus size={13} class="text-emerald-600 dark:text-emerald-400" />
                    <span>+ Nova Setlist</span>
                  </button>

                  <button
                    type="button"
                    onclick={handleOpenEditSetlist}
                    aria-label="Editar detalhes da setlist atual"
                    class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-left text-foreground hover:bg-muted focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <Settings size={13} class="text-muted-foreground" />
                    <span>Editar Setlist Atual...</span>
                  </button>

                  <button
                    type="button"
                    disabled={$mediaItemsList.length === 0}
                    onclick={handleClearSetlist}
                    aria-label="Limpar todos os itens da setlist ativa"
                    class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-left text-foreground hover:bg-muted hover:text-amber-700 dark:hover:text-amber-300 focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer disabled:opacity-40 disabled:pointer-events-none"
                  >
                    <Eraser size={13} class="text-amber-600 dark:text-amber-400" />
                    <span>Limpar Itens da Setlist</span>
                  </button>

                  {#if setlistsList.length > 1}
                    <button
                      type="button"
                      onclick={handleDeleteSetlist}
                      aria-label="Excluir setlist atual"
                      class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-left text-destructive hover:bg-destructive/15 hover:text-destructive focus-visible:ring-2 focus-visible:ring-destructive focus-visible:outline-none transition-colors cursor-pointer"
                    >
                      <Trash2 size={13} />
                      <span>Excluir Setlist</span>
                    </button>
                  {/if}
                </div>
              {/if}
            </div>

            <!-- Botão + com Menu Suspenso de Adição e Botão Fechar Sidebar -->
            <div class="relative shrink-0 flex items-center gap-1.5">
              <button
                type="button"
                title="Adicionar à Setlist"
                aria-label="Adicionar item à Setlist"
                aria-expanded={isAddMenuOpen}
                aria-haspopup="true"
                onclick={() => (isAddMenuOpen = !isAddMenuOpen)}
                class="w-8 h-8 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-700 dark:text-emerald-400 border border-emerald-600/35 dark:border-emerald-500/35 flex items-center justify-center transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-emerald-500 focus-visible:outline-none"
              >
                <Plus size={14} />
              </button>

              <button
                type="button"
                title="Recolher Setlist"
                aria-label="Recolher barra lateral da Setlist"
                onclick={() => (isSetlistSidebarOpen = false)}
                class="w-8 h-8 rounded-md hover:bg-muted text-muted-foreground hover:text-foreground border border-border flex items-center justify-center transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              >
                <PanelLeftClose size={14} />
              </button>

              <!-- Dropdown Menu do Botão + -->
              {#if isAddMenuOpen}
                <div
                  class="fixed inset-0 z-30"
                  onclick={() => (isAddMenuOpen = false)}
                  role="presentation"
                ></div>
                <div
                  class="absolute right-0 top-full mt-1.5 w-56 rounded-xl border border-border bg-popover/95 backdrop-blur-md p-1.5 shadow-2xl z-40 text-xs text-popover-foreground select-none animate-in fade-in zoom-in-95 duration-100"
                >
                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      isCommandPaletteOpen = true;
                    }}
                    aria-label="Adicionar Música via Paleta de Comandos"
                    class="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <span class="flex items-center gap-2.5">
                      <Music size={14} class="text-emerald-600 dark:text-emerald-400" />
                      <span>Música</span>
                    </span>
                    <kbd class="text-[11px] font-mono text-muted-foreground">{shortcutMod}K</kbd>
                  </button>

                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      quickItemMode = 'header';
                      editingQuickItem = null;
                      isQuickItemModalOpen = true;
                    }}
                    aria-label="Adicionar Seção ou Divisor"
                    class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <Bookmark size={14} class="text-cyan-600 dark:text-cyan-400" />
                    <span>Seção / Divisor</span>
                  </button>

                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      editingScheduleItem = null;
                      isScheduleEditorOpen = true;
                    }}
                    aria-label="Adicionar Agenda ou Programação dos Cultos"
                    class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <CalendarDays size={14} class="text-amber-600 dark:text-amber-400" />
                    <span>Agenda / Programação...</span>
                  </button>

                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      songEditorMode = 'text';
                      editingItem = null;
                      editingSong = null;
                      isSongEditorOpen = true;
                    }}
                    aria-label="Adicionar Texto Livre ou Apresentação"
                    class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <FileText size={14} class="text-amber-600 dark:text-amber-400" />
                    <span>Texto Livre / Apresentação</span>
                  </button>

                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      imageSelectorMode = 'single';
                      isImageSelectorOpen = true;
                    }}
                    aria-label="Adicionar Imagem à Setlist"
                    class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <ImageIcon size={14} class="text-primary" />
                    <span>Imagem...</span>
                  </button>

                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      imageSelectorMode = 'folder';
                      isImageSelectorOpen = true;
                    }}
                    aria-label="Adicionar Pasta de Imagens à Setlist"
                    class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <Folder size={14} class="text-primary" />
                    <span>Pasta de Imagens...</span>
                  </button>

                  <div class="h-[1px] bg-border my-1"></div>

                  <button
                    type="button"
                    onclick={() => {
                      isAddMenuOpen = false;
                      handleOpenBibleTab();
                    }}
                    aria-label="Abrir busca de Versículo Bíblico"
                    class="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-left hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none transition-colors cursor-pointer"
                  >
                    <span class="flex items-center gap-2.5">
                      <BookOpen size={14} class="text-amber-600 dark:text-amber-400" />
                      <span>Versículo Bíblico...</span>
                    </span>
                    <kbd class="text-[11px] font-mono text-muted-foreground">F4</kbd>
                  </button>
                </div>
              {/if}
            </div>
          </div>

          <!-- Barra de Busca com Input Group e Botão de Filtros -->
          <div class="relative flex items-center">
            <Search size={14} class="absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
            <input
              type="text"
              bind:value={searchQuery}
              aria-label="Filtrar itens da setlist"
              placeholder={`Filtrar setlist (ou ${shortcutMod}K p/ buscar)...`}
              class="w-full h-8 pl-8 pr-8 bg-card border border-border rounded-md text-xs text-foreground placeholder-muted-foreground focus:outline-none focus:border-emerald-500/60 focus:ring-1 focus:ring-emerald-500/40 transition-colors"
            />
            <!-- Botão Toggle de Filtro no Input Group -->
            <button
              type="button"
              onclick={() => (showCategoryFilters = !showCategoryFilters)}
              aria-label={showCategoryFilters ? 'Ocultar filtros de categoria' : 'Filtrar por categoria (Louvores, Bíblia, Agenda, Avisos)'}
              aria-expanded={showCategoryFilters}
              title={showCategoryFilters ? 'Ocultar filtros de categoria' : 'Filtrar por categoria (Louvores, Bíblia, Agenda, Avisos)'}
              class={cn(
                'absolute right-1 top-1/2 -translate-y-1/2 w-6 h-6 rounded flex items-center justify-center transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none',
                showCategoryFilters || filterKind !== 'all'
                  ? 'bg-emerald-500/20 text-emerald-700 dark:text-emerald-400 border border-emerald-600/40 dark:border-emerald-500/40'
                  : 'text-muted-foreground hover:text-foreground hover:bg-muted'
              )}
            >
              <Filter size={12} />
            </button>
          </div>

          <!-- Filtros por Categoria (Exibidos apenas quando o toggle estiver ativo) -->
          {#if showCategoryFilters}
            <div class="flex items-center gap-1 overflow-x-auto pb-0.5 animate-in fade-in slide-in-from-top-1 duration-150">
              {#each [
                { id: 'all', label: 'Todos' },
                { id: 'song', label: 'Louvores' },
                { id: 'scripture', label: 'Bíblia' },
                { id: 'schedule', label: 'Agenda' },
                { id: 'announcement', label: 'Avisos' },
              ] as tab}
                <button
                  type="button"
                  onclick={() => (filterKind = tab.id as any)}
                  aria-pressed={filterKind === tab.id}
                  aria-label={`Filtrar por ${tab.label}`}
                  class={cn(
                    'min-h-7 px-2.5 py-1 rounded text-[11px] font-medium transition-colors shrink-0 cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none',
                    filterKind === tab.id
                      ? 'bg-muted text-emerald-700 dark:text-emerald-300 font-semibold'
                      : 'text-muted-foreground hover:text-foreground hover:bg-muted/70'
                  )}
                >
                  {tab.label}
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <!-- Lista de Itens de Mídia com Reorganização Drag and Drop e Context Menu -->
        <div
          class="flex-1 overflow-y-auto p-0 space-y-0"
          role="region"
          aria-label="Lista de itens da setlist"
          oncontextmenu={handleEmptyContextMenu}
        >
          {#each visibleSetlistMedia as entry, idx (entry.item.id)}
            {@const item = entry.item}
            {@const realIndex = $mediaItemsList.findIndex((m) => m.id === item.id)}
            <MediaItemRow
              {item}
              index={realIndex === -1 ? idx : realIndex}
              selected={selectedMediaId === item.id}
              isLive={$presentationState.active_media_id === item.id}
              inSection={entry.inSection}
              isFirstInSection={entry.isFirstInSection}
              sectionColor={entry.sectionColor}
              collapsed={item.kind === 'header' ? !!collapsedSectionIds[item.id] : false}
              ontogglecollapse={item.kind === 'header' ? () => toggleCollapseSection(item.id) : undefined}
              onclick={() => (selectedMediaId = item.id)}
              oncontextmenu={(e) => handleItemContextMenu(e, item)}
              ondragstartitem={(e, i) => (draggedItemIndex = i)}
              ondropitem={(e, targetIdx) => handleDropReorder(draggedItemIndex, targetIdx)}
              onmoveup={() => void handleMoveItem(item.id, -1)}
              onmovedown={() => void handleMoveItem(item.id, 1)}
            />
          {:else}
            <div class="p-5 text-center text-xs text-muted-foreground space-y-3 border border-dashed border-border/80 rounded-lg m-1">
              {#if searchQuery.trim() || filterKind !== 'all'}
                <p>Nenhum item encontrado para o filtro atual.</p>
                <Button
                  variant="outline"
                  size="sm"
                  onclick={() => {
                    searchQuery = '';
                    filterKind = 'all';
                  }}
                  class="text-xs"
                >
                  Limpar filtros
                </Button>
              {:else}
                <p>Nenhum item na Setlist ativa.</p>
                <div class="flex flex-wrap items-center justify-center gap-1.5">
                  <Button
                    variant="outline"
                    size="sm"
                    onclick={() => (isCommandPaletteOpen = true)}
                    class="text-xs gap-1"
                  >
                    <Plus size={13} />
                    <span>Adicionar item</span>
                  </Button>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </aside>
    {:else}
      <!-- Rail Colapsado da Setlist -->
      <aside class="w-10 border-r border-border bg-card/40 flex flex-col items-center py-3 gap-4 shrink-0 select-none">
        <button
          type="button"
          onclick={() => (isSetlistSidebarOpen = true)}
          aria-label="Expandir barra lateral da Setlist"
          class="p-2 rounded-md hover:bg-muted text-muted-foreground hover:text-foreground transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
          title="Expandir Setlist"
        >
          <PanelLeftOpen size={16} />
        </button>
        <button
          type="button"
          onclick={() => (isSetlistSidebarOpen = true)}
          aria-label="Expandir barra lateral da Setlist"
          class="px-1.5 py-2 rounded-md hover:bg-muted text-[11px] uppercase font-bold tracking-widest text-muted-foreground [writing-mode:vertical-lr] rotate-180 cursor-pointer hover:text-foreground transition-colors focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
        >
          Setlist ({$mediaItemsList.length})
        </button>
      </aside>
    {/if}

    <!-- COLUNA 2: PAINEL CENTRAL DE SLIDES / PREVIEW -->
    <main class="flex-1 flex flex-col min-w-0 bg-background/80 overflow-hidden">
      <!-- Snippet Reutilizável de Renderização de Slide 16:9 -->
      {#snippet renderSlideCard(item: MediaItem, slide: Slide, idx: number)}
        {@const isLive =
          $presentationState.active_media_id === item.id &&
          $presentationState.active_slide_index === idx &&
          $presentationState.display_mode === 'live'}
        {@const isFocused = selectedMediaId === item.id && focusedSlideIndex === idx}
        {@const sectionStyle = getSectionStyle(slide.label, $sectionsStore)}

        <div
          id={`slide-card-${item.id}-${idx}`}
          class={cn(
            'group flex flex-col rounded-none border transition-colors duration-150 overflow-hidden select-none relative',
            isLive
              ? 'z-10 border-emerald-500 dark:border-emerald-400 bg-card'
              : isFocused
                ? 'z-10 border-sky-500 dark:border-sky-400 bg-card'
                : 'border-border bg-card/60 hover:bg-muted/70'
          )}
        >
          <button
            type="button"
            onclick={() => {
              selectedMediaId = item.id;
              selectSlideForFocus(idx);
            }}
            ondblclick={() => {
              selectedMediaId = item.id;
              focusedSlideIndex = idx;
              selectSlide(item.id, idx);
            }}
            oncontextmenu={(e) => handleSlideCardContextMenu(e, slide, idx, item)}
            aria-label={`Slide ${idx + 1}: ${slide.label}${isLive ? ' (Ao vivo)' : ''}`}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                selectedMediaId = item.id;
                focusedSlideIndex = idx;
                selectSlide(item.id, idx);
              }
            }}
            class="w-full flex flex-col text-left cursor-pointer focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary focus-visible:outline-none"
          >
            <!-- Cabeçalho do Cartão do Slide com Cores Customizadas de Seção -->
            <div
              class={cn(
                'w-full px-3 py-1.5 border-b flex items-center justify-between gap-2 text-xs',
                sectionStyle.bg,
                sectionStyle.border
              )}
            >
              <span class={cn('font-semibold flex items-center gap-1.5 min-w-0 truncate', sectionStyle.text)}>
                <span
                  class="min-w-5 h-5 px-1 rounded-full bg-black/55 text-white flex items-center justify-center text-[11px] font-mono shrink-0"
                >
                  {idx + 1}
                </span>
                <span class="truncate">{slide.label}</span>
              </span>

              <div class="flex items-center gap-1 shrink-0">
                {#if isLive}
                  <Badge variant="live" class="text-[11px] py-0 px-1.5">
                    AO VIVO
                  </Badge>
                {:else if isFocused}
                  <Badge variant="secondary" class="text-[11px] py-0 px-1.5 border-sky-600/40 dark:border-sky-500/40 text-sky-700 dark:text-sky-300 bg-sky-500/15">
                    FOCADO
                  </Badge>
                {/if}
              </div>
            </div>

            <!-- Conteúdo Visual do Slide (Proporção 16:9) -->
            {#if item.kind === 'image'}
              <div class="aspect-video w-full bg-neutral-950 flex items-center justify-center relative overflow-hidden">
                <img src={slide.content} alt={item.title} class="w-full h-full object-contain" />
                <span class="absolute bottom-1.5 right-2 text-[11px] text-neutral-200 font-mono bg-black/75 px-1.5 py-0.5 rounded">
                  Imagem 16:9
                </span>
              </div>
            {:else if item.kind === 'video'}
              <div class="aspect-video w-full bg-neutral-950 flex items-center justify-center relative overflow-hidden group/vid">
                <video src={slide.content} class="w-full h-full object-contain" preload="metadata" muted>
                  <track kind="captions" label="Visualização de vídeo" />
                </video>
                <div class="absolute inset-0 bg-black/30 flex items-center justify-center pointer-events-none">
                  <div class="w-10 h-10 rounded-full bg-purple-600/85 text-white flex items-center justify-center shadow-lg">
                    <Film size={18} />
                  </div>
                </div>
                <span class="absolute bottom-1.5 right-2 text-[11px] text-purple-200 font-mono bg-black/75 px-1.5 py-0.5 rounded border border-purple-500/40">
                  Vídeo 16:9
                </span>
              </div>
            {:else if item.kind === 'audio'}
              <div class="w-full bg-indigo-500/12 flex flex-col items-center justify-center relative overflow-hidden px-3 py-4 gap-2">
                <div class="w-11 h-11 rounded-2xl bg-indigo-500/20 border border-indigo-500/40 text-indigo-700 dark:text-indigo-300 flex items-center justify-center shadow-xs">
                  <Volume2 size={22} />
                </div>
                <p class="text-xs font-semibold text-foreground truncate max-w-full">{item.title}</p>
              </div>
            {:else if item.kind === 'timer'}
              {@const secs = parseInt(slide.content || '0', 10)}
              <div class="aspect-video w-full bg-rose-950/90 dark:bg-rose-950/50 border-t border-rose-500/25 flex flex-col items-center justify-center relative overflow-hidden p-3 gap-1">
                <div class="flex items-center gap-1.5 text-rose-200 font-semibold text-[11px] uppercase tracking-wider">
                  <Hourglass size={12} />
                  <span>{item.title || 'Cronômetro'}</span>
                </div>
                <div class="text-3xl sm:text-4xl font-mono font-black text-white tracking-tight">
                  {formatDuration(isNaN(secs) ? 0 : secs)}
                </div>
                {#if slide.lower_content}
                  <div class="text-[11px] text-rose-200/85 truncate max-w-[90%]">
                    {slide.lower_content}
                  </div>
                {/if}
              </div>
            {:else}
              <div class="aspect-video w-full p-4 flex flex-col bg-neutral-950 relative overflow-hidden">
                <div
                  class={cn(
                    'w-full h-full flex flex-col leading-tight',
                    (slide.align_h || item.align_h) === 'left'
                      ? 'text-left items-start'
                      : (slide.align_h || item.align_h) === 'right'
                        ? 'text-right items-end'
                        : (slide.align_h || item.align_h) === 'justify'
                          ? 'text-justify items-center'
                          : 'text-center items-center',
                    (slide.align_v || item.align_v) === 'top'
                      ? 'justify-start'
                      : (slide.align_v || item.align_v) === 'bottom'
                        ? 'justify-end'
                        : 'justify-center'
                  )}
                >
                  <div
                    class={cn(
                      'text-xs sm:text-sm font-semibold select-none leading-relaxed',
                      isLive
                        ? 'text-emerald-200'
                        : isFocused
                          ? 'text-white'
                          : 'text-neutral-100'
                    )}
                  >
                    {@html renderFormattedText(slide.content)}
                  </div>
                </div>

                <span class="absolute bottom-1.5 right-2 text-[11px] text-neutral-300/80 font-mono">
                  16:9
                </span>
              </div>
            {/if}
          </button>

          {#if item.kind === 'audio'}
            <div class="px-3 py-2 bg-indigo-500/10 border-t border-indigo-500/25 flex justify-center">
              <audio
                src={slide.content}
                controls
                aria-label={`Reproduzir prévia de áudio: ${item.title}`}
                class="w-full max-w-[230px] h-8"
                preload="none"
              ></audio>
            </div>
          {/if}
        </div>
      {/snippet}

      {#if $setlistViewModeStore === 'flow'}
        <!-- ========================================== -->
        <!-- MODO FLUXO CONTÍNUO (SHOW FLOW - PROPRESENTER) -->
        <!-- ========================================== -->
        <!-- Cabeçalho do Fluxo Contínuo -->
        <div class="h-14 px-3.5 border-b border-border bg-card/40 flex items-center justify-between shrink-0 gap-2 min-w-0">
          <div class="min-w-0 flex-1 flex items-center gap-2 overflow-hidden">
            <h2 class="text-sm font-bold text-foreground truncate leading-tight flex items-center gap-1.5 min-w-0">
              <Rows3 size={15} class="text-sky-600 dark:text-sky-400 shrink-0" />
              <span class="truncate">{currentSetlistTitle}</span>
            </h2>
            <Badge
              variant="outline"
              class="text-[11px] py-0 px-1.5 border-sky-600/35 dark:border-sky-500/35 text-sky-700 dark:text-sky-300 bg-sky-500/15 hidden xl:inline-flex shrink-0 whitespace-nowrap"
            >
              Fluxo Contínuo
            </Badge>
            <span class="text-xs text-muted-foreground hidden 2xl:inline shrink-0 whitespace-nowrap">
              ({setlistGroups.length} {setlistGroups.length === 1 ? 'seção' : 'seções'} • {$mediaItemsList.length} itens)
            </span>
          </div>

          <!-- Ações e Alternador de Modo -->
          <div class="flex items-center gap-1.5 shrink-0">
            <!-- Toggle Expandir / Recolher Todas as Seções -->
            <Button
              variant="secondary"
              size="icon"
              onclick={() => {
                if (allFlowSectionsCollapsed) {
                  expandAllFlowSections();
                } else {
                  collapseAllFlowSections();
                }
              }}
              aria-pressed={allFlowSectionsCollapsed}
              aria-label={allFlowSectionsCollapsed ? 'Expandir todas as seções' : 'Recolher todas as seções'}
              title={allFlowSectionsCollapsed ? 'Expandir todas as seções' : 'Recolher todas as seções'}
              class="h-8 w-8 shrink-0"
            >
              {#if allFlowSectionsCollapsed}
                <ChevronsUpDown size={15} />
              {:else}
                <ChevronsDownUp size={15} />
              {/if}
            </Button>

            <!-- Navegação Anterior / Parar / Próximo (visível apenas quando há apresentação ao vivo) -->
            {#if $presentationState.display_mode === 'live'}
              <div class="flex items-center gap-1.5">
                <Button
                  variant="secondary"
                  size="icon"
                  onclick={prevSlide}
                  aria-label="Slide anterior (Seta para a esquerda)"
                  title="Slide Anterior (←)"
                  class="h-8 w-8"
                >
                  <ChevronLeft size={14} />
                </Button>
                <Button
                  variant="destructive"
                  size="icon"
                  onclick={stopPresentation}
                  aria-label="Parar apresentação (Esc)"
                  title="Parar Projeção (Esc)"
                  class="h-8 w-8 shadow-sm"
                >
                  <Square size={12} class="fill-current" />
                </Button>
                <Button
                  variant="secondary"
                  size="icon"
                  onclick={nextSlide}
                  aria-label="Próximo slide (Seta para a direita ou barra de espaço)"
                  title="Próximo Slide (→ ou Espaço)"
                  class="h-8 w-8"
                >
                  <ChevronRight size={14} />
                </Button>
              </div>
            {/if}

            <div class="h-4 w-[1px] bg-border mx-1"></div>

            <!-- Seletor do Modo de Visualização -->
            <div class="flex items-center bg-muted/60 p-0.5 rounded-none border border-border">
              <button
                type="button"
                onclick={() => setSetlistViewMode('item')}
                aria-pressed={false}
                class="flex items-center gap-1 min-h-7 px-2.5 py-1 rounded-none text-xs font-medium transition-all cursor-pointer text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                title="Alternar para Modo Item Focado"
              >
                <LayoutGrid size={13} />
                <span class="hidden lg:inline">Focado</span>
              </button>
              <button
                type="button"
                onclick={() => setSetlistViewMode('flow')}
                aria-pressed={true}
                class="flex items-center gap-1 min-h-7 px-2.5 py-1 rounded-none text-xs font-semibold transition-all cursor-pointer bg-background text-foreground shadow-xs focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                title="Modo Fluxo Contínuo ProPresenter ativo"
              >
                <Rows3 size={13} class="text-sky-600 dark:text-sky-400" />
                <span class="hidden lg:inline">Fluxo</span>
              </button>
            </div>
          </div>
        </div>

        <!-- Conteúdo Rolável com as Seções e Itens em Linha Contínua -->
        <div class="flex-1 overflow-y-auto p-0 space-y-0">
          {#each setlistGroups as group (group.id)}
            {@const isSectionCompleted = !!completedSectionIds[group.id]}
            {@const isSectionCollapsed = !!collapsedSectionIds[group.id]}
            {@const groupColor = resolveSectionColor(group.headerItem?.section_color)}

            <section
              class={cn(
                'rounded-none border-b border-r-0 border-t-0 border-l-[3px] transition-colors duration-200 overflow-hidden',
                isSectionCompleted
                  ? 'border-b-emerald-600/40 dark:border-b-emerald-800/50 bg-card/40 opacity-80'
                  : 'border-b-border/80 bg-card/60'
              )}
              style={`border-left-color: ${isSectionCompleted ? `color-mix(in srgb, ${groupColor} 55%, transparent)` : groupColor}`}
            >
              <!-- BARRA DE CABEÇALHO DA SEÇÃO (Estilo ProPresenter Header Bar) -->
              <div
                role="group"
                aria-label={`Seção: ${group.title}`}
                oncontextmenu={(e) => {
                  if (group.headerItem) {
                    handleItemContextMenu(e, group.headerItem);
                  }
                }}
                class={cn(
                  'px-2.5 py-2 flex items-center justify-between gap-2 select-none transition-colors border-b text-foreground',
                  isSectionCompleted && 'bg-emerald-500/12 border-b-emerald-600/30 dark:border-b-emerald-900/40'
                )}
                style={!isSectionCompleted
                  ? `background-color: color-mix(in srgb, ${groupColor} 12%, transparent); border-bottom-color: color-mix(in srgb, ${groupColor} 30%, transparent)`
                  : undefined}
              >
                <div class="flex items-center gap-2 min-w-0 flex-1">
                  <button
                    type="button"
                    onclick={() => toggleCollapseSection(group.id)}
                    aria-expanded={!isSectionCollapsed}
                    aria-label={isSectionCollapsed ? `Expandir seção ${group.title}` : `Recolher seção ${group.title}`}
                    class="w-7 h-7 flex items-center justify-center rounded hover:bg-muted text-muted-foreground hover:text-foreground transition-colors cursor-pointer shrink-0 focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                    title={isSectionCollapsed ? 'Expandir Seção' : 'Recolher Seção'}
                  >
                    {#if isSectionCollapsed}
                      <ChevronRight size={16} />
                    {:else}
                      <ChevronDown size={16} />
                    {/if}
                  </button>

                  <div class="flex items-center gap-2 min-w-0">
                    <Bookmark size={15} class="shrink-0" style={`color: ${groupColor}`} />
                    <h3 class={cn('font-bold text-sm tracking-tight truncate', isSectionCompleted && 'line-through text-muted-foreground')}>
                      {group.title}
                    </h3>
                  </div>

                  <div class="flex items-center gap-1.5 shrink-0 ml-1">
                    <span class="text-[11px] font-mono text-muted-foreground bg-muted/80 border border-border/60 px-2 py-0.5 rounded">
                      {group.items.length} {group.items.length === 1 ? 'item' : 'itens'} • {group.totalSlides} slides
                    </span>
                    {#if isSectionCompleted}
                      <Badge variant="success" class="text-[11px] py-0 px-1.5 gap-1">
                        <Check size={11} /> Concluído
                      </Badge>
                    {/if}
                  </div>
                </div>

                <!-- Ações da Seção -->
                <div class="flex items-center gap-1 shrink-0">
                  <!-- Botão Apresentar Seção Inteira -->
                  <Button
                    variant="default"
                    size="icon"
                    onclick={() => presentEntireSection(group)}
                    disabled={group.items.length === 0 || group.totalSlides === 0}
                    aria-label={`Apresentar seção ${group.title} em sequência contínua`}
                    class="h-7 w-7 p-0 bg-emerald-600 hover:bg-emerald-500 text-white shadow-xs"
                    title="Apresentar toda esta seção em sequência contínua"
                  >
                    <Play size={12} class="fill-current" />
                  </Button>

                  <!-- Botão Marcar Concluído -->
                  <button
                    type="button"
                    onclick={() => toggleCompleteSection(group.id)}
                    aria-pressed={isSectionCompleted}
                    aria-label={isSectionCompleted ? `Desmarcar conclusão da seção ${group.title}` : `Marcar seção ${group.title} como concluída`}
                    class={cn(
                      'w-7 h-7 rounded-md border text-xs font-semibold flex items-center justify-center transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none',
                      isSectionCompleted
                        ? 'border-emerald-600/50 bg-emerald-500/15 text-emerald-800 dark:text-emerald-300 hover:bg-emerald-500/25'
                        : 'border-border bg-card text-muted-foreground hover:text-foreground hover:bg-muted'
                    )}
                    title={isSectionCompleted ? 'Marcar seção como não concluída' : 'Marcar seção como concluída (recolhe automaticamente)'}
                  >
                    <CheckCircle2 size={14} class={isSectionCompleted ? 'text-emerald-600 dark:text-emerald-400' : 'text-muted-foreground'} />
                  </button>
                </div>
              </div>

              <!-- ITENS DA SEÇÃO -->
              {#if !isSectionCollapsed}
                <div class="p-0 space-y-0">
                  {#each group.items as item (item.id)}
                    {@const isItemCompleted = !!completedItemIds[item.id]}
                    {@const isItemCollapsed = !!collapsedItemIds[item.id]}
                    {@const isItemLive = $presentationState.active_media_id === item.id && $presentationState.display_mode === 'live'}

                    <div
                      class={cn(
                        'rounded-none border-b border-r-0 border-t-0 border-l-[3px] transition-colors duration-150 overflow-hidden',
                        isItemLive
                          ? 'border-b-emerald-500 bg-card'
                          : isItemCompleted
                            ? 'border-b-border/70 bg-card/40 opacity-75'
                            : 'border-b-border bg-card'
                      )}
                      style={`border-left-color: color-mix(in srgb, ${groupColor} 45%, transparent)`}
                    >
                      <!-- BARRA DE CABEÇALHO DO ITEM (Estilo ProPresenter Item Bar) -->
                      <div class="px-3 py-2 bg-muted/40 border-b border-border flex items-center justify-between gap-2 select-none">
                        <div class="flex items-center gap-2 min-w-0">
                          <button
                            type="button"
                            onclick={() => toggleCollapseItem(item.id)}
                            aria-expanded={!isItemCollapsed}
                            aria-label={isItemCollapsed ? `Expandir slides de ${item.title}` : `Recolher slides de ${item.title}`}
                            class="w-6 h-6 rounded flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                            title={isItemCollapsed ? 'Expandir slides do item' : 'Recolher slides do item'}
                          >
                            {#if isItemCollapsed}
                              <ChevronRight size={14} />
                            {:else}
                              <ChevronDown size={14} />
                            {/if}
                          </button>

                          <div class="w-6 h-6 rounded-md flex items-center justify-center shrink-0 bg-muted text-foreground border border-border/60">
                            {#if item.kind === 'song'}
                              <Music size={12} class="text-sky-600 dark:text-sky-400" />
                            {:else if item.kind === 'scripture'}
                              <BookOpen size={12} class="text-amber-600 dark:text-amber-400" />
                            {:else if item.kind === 'image'}
                              <ImageIcon size={12} class="text-emerald-600 dark:text-emerald-400" />
                            {:else if item.kind === 'video'}
                              <Film size={12} class="text-purple-600 dark:text-purple-400" />
                            {:else if item.kind === 'audio'}
                              <Volume2 size={12} class="text-indigo-600 dark:text-indigo-400" />
                            {:else if item.kind === 'timer'}
                              <Hourglass size={12} class="text-rose-600 dark:text-rose-400" />
                            {:else}
                              <FileText size={12} class="text-muted-foreground" />
                            {/if}
                          </div>

                          <span class="font-bold text-xs text-foreground truncate {isItemCompleted ? 'line-through text-muted-foreground' : ''}">
                            {item.title}
                          </span>

                          {#if item.artist_or_ref}
                            <span class="text-[11px] text-muted-foreground truncate hidden sm:inline">
                              • {item.artist_or_ref}
                            </span>
                          {/if}

                          <span class="text-[11px] text-muted-foreground font-mono shrink-0 ml-1">
                            ({item.slides ? item.slides.length : 0} {item.slides && item.slides.length === 1 ? 'slide' : 'slides'})
                          </span>

                          {#if isItemLive}
                            <Badge variant="live" class="text-[11px] py-0 px-1.5">
                              NO AR
                            </Badge>
                          {/if}

                          {#if isItemCompleted}
                            <Badge variant="success" class="text-[11px] py-0 px-1.5">
                              ✓ Concluído
                            </Badge>
                          {/if}
                        </div>

                        <!-- Ações do Item -->
                        <div class="flex items-center gap-1 shrink-0">
                          <!-- Botão Projetar Item a partir do Slide 0 -->
                          {#if item.slides && item.slides.length > 0}
                            <Button
                              variant={isItemLive ? 'live' : 'secondary'}
                              size="icon"
                              onclick={() => {
                                selectedMediaId = item.id;
                                focusedSlideIndex = 0;
                                selectSlide(item.id, 0);
                              }}
                              aria-label={`Iniciar apresentação de ${item.title} no telão`}
                              class="h-7 w-7 p-0"
                              title="Iniciar apresentação deste item no telão"
                            >
                              <Play size={11} class="fill-current" />
                            </Button>
                          {/if}

                          <!-- Botão Marcar Item Concluído -->
                          <button
                            type="button"
                            onclick={() => toggleCompleteItem(item.id)}
                            aria-pressed={isItemCompleted}
                            aria-label={isItemCompleted ? `Desmarcar conclusão de ${item.title}` : `Marcar ${item.title} como concluído`}
                            class={cn(
                              'w-7 h-7 rounded border text-xs flex items-center justify-center transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none',
                              isItemCompleted
                                ? 'border-emerald-600/50 bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                                : 'border-border bg-card text-muted-foreground hover:text-foreground hover:bg-muted'
                            )}
                            title={isItemCompleted ? 'Desmarcar conclusão' : 'Marcar item como concluído'}
                          >
                            <Check size={12} />
                          </button>
                        </div>
                      </div>

                      <!-- GRADE DE SLIDES DO ITEM -->
                      {#if !isItemCollapsed}
                        <div class="p-0 bg-muted/20">
                          {#if item.slides && item.slides.length > 0}
                            <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-0">
                              {#each item.slides as slide, sIdx (slide.id)}
                                {@render renderSlideCard(item, slide, sIdx)}
                              {/each}
                            </div>
                          {:else}
                            <div class="p-3 text-center text-xs text-muted-foreground">
                              Nenhum slide disponível neste item.
                            </div>
                          {/if}
                        </div>
                      {/if}
                    </div>
                  {:else}
                    <div class="p-4 text-center text-xs text-muted-foreground border-t border-dashed border-border rounded-none">
                      Nenhum item nesta seção. Adicione itens através do painel da setlist ou menu de mídias.
                    </div>
                  {/each}
                </div>
              {/if}
            </section>
          {:else}
            <div class="p-12 text-center text-sm text-muted-foreground">
              Nenhuma mídia ou seção adicionada à programação. Adicione itens pela barra lateral ou menu inferior.
            </div>
          {/each}
        </div>
      {:else}
        <!-- ========================================== -->
        <!-- MODO ITEM FOCADO (TRADICIONAL) -->
        <!-- ========================================== -->
        {#if selectedMedia}
          <!-- Cabeçalho da Mídia Selecionada com Ações de Apresentação -->
          <div class="h-14 px-5 border-b border-border bg-card/40 flex items-center justify-between shrink-0 gap-3">
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <h2 class="text-base font-bold text-foreground truncate leading-tight">
                  {selectedMedia.title}
                </h2>
                <Badge variant="default" class="text-[11px] py-0 px-1.5">
                  {({
                    song: 'Louvor',
                    scripture: 'Bíblia',
                    header: 'Seção',
                    image: 'Imagem',
                    video: 'Vídeo',
                    audio: 'Áudio',
                    timer: 'Cronômetro',
                    schedule: 'Agenda',
                    text: 'Texto',
                    announcement: 'Aviso',
                    media: 'Mídia',
                  } as Record<string, string>)[selectedMedia.kind] ?? 'Mídia'}
                </Badge>
                {#if isSelectedMediaLive}
                  <Badge variant="live" class="text-[11px] py-0 px-1.5">
                    NO AR
                  </Badge>
                {/if}
                {#if selectedMedia.lower_image_url}
                  <Badge
                    variant="outline"
                    class="text-[11px] py-0 px-1.5 text-emerald-800 dark:text-emerald-300 border-emerald-600/35 dark:border-emerald-500/40 bg-emerald-500/15 gap-1 flex items-center"
                    title="Possui imagem alternativa para Lower Third"
                  >
                    <ImageIcon size={11} />
                    <span>Lower Third</span>
                  </Badge>
                {/if}
              </div>
              {#if selectedMedia.artist_or_ref}
                <p class="text-xs text-muted-foreground truncate mt-0.5">
                  {selectedMedia.artist_or_ref}
                </p>
              {/if}
            </div>

            <!-- Ações e Controles de Navegação -->
            <div class="flex items-center gap-1.5 shrink-0">
              <Button
                variant="secondary"
                size="icon"
                onclick={prevSlide}
                aria-label="Slide anterior (Seta para a esquerda)"
                title="Slide Anterior (←)"
                class="h-8 w-8"
              >
                <ChevronLeft size={14} />
              </Button>

              {#if isSelectedMediaLive && $presentationState.active_slide_index === focusedSlideIndex}
                <Button
                  variant="destructive"
                  size="icon"
                  onclick={stopPresentation}
                  aria-label="Parar apresentação (Esc)"
                  title="Parar Projeção (Esc)"
                  class="h-8 w-8 shadow-sm"
                >
                  <Square size={12} class="fill-current" />
                </Button>
              {:else}
                <Button
                  variant={isSelectedMediaLive ? 'live' : 'default'}
                  size="icon"
                  onclick={() => presentSlide(focusedSlideIndex)}
                  aria-label="Apresentar slide selecionado (Enter)"
                  title="Apresentar Slide Focado (Enter)"
                  class="h-8 w-8 shadow-sm"
                >
                  <Play size={12} class="fill-current" />
                </Button>
              {/if}

              <Button
                variant="secondary"
                size="icon"
                onclick={nextSlide}
                aria-label="Próximo slide (Seta para a direita ou barra de espaço)"
                title="Próximo Slide (→ ou Espaço)"
                class="h-8 w-8"
              >
                <ChevronRight size={14} />
              </Button>

              <div class="h-4 w-[1px] bg-border mx-1"></div>

              <!-- Seletor do Modo de Visualização -->
              <div class="flex items-center bg-muted/60 p-0.5 rounded-none border border-border">
                <button
                  type="button"
                  onclick={() => setSetlistViewMode('item')}
                  aria-pressed={true}
                  class="flex items-center gap-1 min-h-7 px-2.5 py-1 rounded-none text-xs font-semibold transition-all cursor-pointer bg-background text-foreground shadow-xs focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                  title="Modo Item Focado ativo"
                >
                  <LayoutGrid size={13} />
                  <span class="hidden lg:inline">Focado</span>
                </button>
                <button
                  type="button"
                  onclick={() => setSetlistViewMode('flow')}
                  aria-pressed={false}
                  class="flex items-center gap-1 min-h-7 px-2.5 py-1 rounded-none text-xs font-medium transition-all cursor-pointer text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
                  title="Alternar para Modo Fluxo Contínuo ProPresenter"
                >
                  <Rows3 size={13} />
                  <span class="hidden lg:inline">Fluxo</span>
                </button>
              </div>
            </div>
          </div>

          <!-- Grade de Slides do Item Selecionado (Aspect Ratio 16:9) -->
          <div
            class="flex-1 overflow-y-auto p-0"
            role="region"
            aria-label="Grade de slides"
            oncontextmenu={handleSlidesGridContextMenu}
          >
            <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-0">
              {#each selectedMedia.slides as slide, idx (slide.id)}
                {@render renderSlideCard(selectedMedia, slide, idx)}
              {/each}
            </div>
          </div>
        {:else}
          <div class="flex-1 flex flex-col items-center justify-center text-muted-foreground text-sm gap-3 p-6 text-center">
            <span>Selecione uma mídia na setlist para visualizar os slides.</span>
            <Button
              variant="outline"
              size="sm"
              onclick={() => setSetlistViewMode('flow')}
              class="gap-1.5 text-xs"
            >
              <Rows3 size={14} />
              <span>Ver no Fluxo Contínuo ProPresenter</span>
            </Button>
          </div>
        {/if}
      {/if}
    </main>

    <!-- COLUNA 3: PAINEL DE PREVIEWS (PUBLIC E STAGE - 16:9) -->
    {#if isPreviewSidebarOpen}
      <aside class="w-72 xl:w-80 2xl:w-96 border-l border-border bg-card/30 flex flex-col shrink-0 overflow-y-auto">
        <!-- Botões de Controle Global da Projeção e Botão Fechar Sidebar -->
        <div class="p-0 border-b border-border bg-card/60 shrink-0 transition-all">
          <div class="flex items-center justify-between px-3 py-2">
            <button
              type="button"
              onclick={toggleOutputControlsCollapse}
              aria-expanded={!isOutputControlsCollapsed}
              class="min-h-6 flex items-center gap-1.5 text-xs font-bold text-foreground hover:text-primary transition-colors cursor-pointer select-none group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none rounded-none"
              title={isOutputControlsCollapsed ? 'Expandir controle de saídas' : 'Recolher controle de saídas'}
            >
              <Radio size={14} class="text-emerald-600 dark:text-emerald-400 group-hover:text-primary transition-colors" />
              <span>Controle de Saídas</span>
              <ChevronDown size={13} class="text-muted-foreground group-hover:text-foreground transition-transform duration-200 {isOutputControlsCollapsed ? '-rotate-90' : ''}" />
            </button>
            <button
              type="button"
              onclick={() => (isPreviewSidebarOpen = false)}
              aria-label="Recolher painel de saídas"
              class="w-7 h-7 rounded-none hover:bg-muted text-muted-foreground hover:text-foreground flex items-center justify-center transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
              title="Recolher painel de saídas"
            >
              <PanelRightClose size={14} />
            </button>
          </div>

          {#if !isOutputControlsCollapsed}
            <div class="grid grid-cols-4 gap-0 border-t border-border animate-in fade-in duration-150">
              <!-- Botão Ao Vivo -->
              <Button
                variant={$presentationState.display_mode === 'live' && $presentationState.active_media_id ? 'live' : 'secondary'}
                size="sm"
                aria-pressed={$presentationState.display_mode === 'live' && Boolean($presentationState.active_media_id)}
                onclick={() => setDisplayMode('live')}
                class="min-h-8 text-[11px] px-1.5 rounded-none flex items-center justify-center gap-1 whitespace-nowrap"
                title="Colocar projeção ao vivo"
              >
                <Radio size={$previewLabelsStore ? 12 : 14} />
                {#if $previewLabelsStore}
                  <span class="truncate">Ao Vivo</span>
                {/if}
              </Button>

              <!-- Botão Parar Apresentação -->
              <Button
                variant="secondary"
                size="sm"
                onclick={stopPresentation}
                class="min-h-8 text-[11px] px-1.5 rounded-none border-l-0 hover:bg-destructive/15 hover:text-destructive flex items-center justify-center gap-1 whitespace-nowrap"
                title="Parar apresentação (Esc)"
              >
                <Square size={$previewLabelsStore ? 12 : 14} class="text-destructive" />
                {#if $previewLabelsStore}
                  <span class="truncate">Parar</span>
                {/if}
              </Button>

              <!-- Botão Blackout -->
              <Button
                variant={$presentationState.display_mode === 'blackout' ? 'destructive' : 'secondary'}
                size="sm"
                aria-pressed={$presentationState.display_mode === 'blackout'}
                onclick={toggleBlackout}
                class="min-h-8 text-[11px] px-1.5 rounded-none border-l-0 flex items-center justify-center gap-1 whitespace-nowrap"
                title="Blackout total (. ou Alt+B ou F1)"
              >
                <EyeOff size={$previewLabelsStore ? 12 : 14} />
                {#if $previewLabelsStore}
                  <span class="truncate">Blackout</span>
                {/if}
              </Button>

              <!-- Botão Só Fundo / Ocultar Texto -->
              <Button
                variant={$presentationState.display_mode === 'cleartext' ? 'default' : 'secondary'}
                size="sm"
                aria-pressed={$presentationState.display_mode === 'cleartext'}
                onclick={toggleClearText}
                class="min-h-8 text-[11px] px-1.5 rounded-none border-l-0 flex items-center justify-center gap-1 whitespace-nowrap"
                title="Ocultar texto / Só Fundo (, ou Alt+C ou / ou F2/F3)"
              >
                <ImageIcon size={$previewLabelsStore ? 12 : 14} />
                {#if $previewLabelsStore}
                  <span class="truncate">Só Fundo</span>
                {/if}
              </Button>
            </div>
          {/if}
        </div>

        <!-- PREVIEW PUBLIC (16:9) -->
        <div class="p-0 border-b border-border transition-all">
          <div class="h-9 flex items-stretch justify-between pl-3 pr-0 {!isPublicPreviewCollapsed ? 'border-b border-border' : ''}">
            <button
              type="button"
              onclick={togglePublicPreviewCollapse}
              aria-expanded={!isPublicPreviewCollapsed}
              class="min-h-6 flex items-center gap-1.5 text-xs font-bold text-foreground hover:text-primary transition-colors cursor-pointer select-none group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none rounded-none"
              title={isPublicPreviewCollapsed ? 'Expandir preview da tela pública' : 'Recolher preview da tela pública'}
            >
              <MonitorPlay size={14} class="text-emerald-600 dark:text-emerald-400 group-hover:text-primary transition-colors" />
              <span>Public (Projetor)</span>
              <ChevronDown size={13} class="text-muted-foreground group-hover:text-foreground transition-transform duration-200 {isPublicPreviewCollapsed ? '-rotate-90' : ''}" />
            </button>

            <div class="flex items-stretch gap-0 shrink-0">
              <button
                type="button"
                onclick={() => reloadOutputs('public')}
                aria-label="Recarregar tela pública (projetor) remotamente"
                class="w-9 h-full rounded-none flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none border-l border-border"
                title="Recarregar tela pública (projetor) remotamente"
              >
                <RefreshCw size={12} />
              </button>
              <span
                class="h-full px-2.5 inline-flex items-center text-[11px] font-semibold rounded-none border-l border-border {$presentationState.public_connected
                  ? 'bg-emerald-500/15 text-emerald-800 dark:text-emerald-300'
                  : 'bg-muted text-muted-foreground'}"
              >
                {$presentationState.public_connected ? 'Conectado' : 'Aguardando'}
              </span>
            </div>
          </div>

          {#if !isPublicPreviewCollapsed}
            <!-- Preview Fiel do Public (16:9) Espelhando a Projeção Real -->
            <div class="animate-in fade-in duration-150">
              <PublicPreviewBox
                publicSettings={$publicSettingsStore}
                churchBrand={$churchBrandStore}
                activeSlide={liveSlide}
                activeMedia={liveMedia}
                displayMode={$presentationState.display_mode}
                wallpaperPath={$presentationState.wallpaper_path}
                wallpaperMode={$presentationState.wallpaper_mode}
                resolvedWallpaper={resolvedWallpaper}
                timer={$presentationState.timer}
              />
            </div>
          {/if}
        </div>

        <!-- PREVIEW STAGE (16:9) -->
        <div class="p-0 border-b border-border transition-all">
          <div class="h-9 flex items-stretch justify-between pl-3 pr-0 {!isStagePreviewCollapsed ? 'border-b border-border' : ''}">
            <button
              type="button"
              onclick={toggleStagePreviewCollapse}
              aria-expanded={!isStagePreviewCollapsed}
              class="min-h-6 flex items-center gap-1.5 text-xs font-bold text-foreground hover:text-primary transition-colors cursor-pointer select-none group focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none rounded-none"
              title={isStagePreviewCollapsed ? 'Expandir preview do monitor de palco' : 'Recolher preview do monitor de palco'}
            >
              <Tv size={14} class="text-emerald-600 dark:text-emerald-400 group-hover:text-primary transition-colors" />
              <span>Stage (Retorno Palco)</span>
              <ChevronDown size={13} class="text-muted-foreground group-hover:text-foreground transition-transform duration-200 {isStagePreviewCollapsed ? '-rotate-90' : ''}" />
            </button>

            <div class="flex items-stretch gap-0 shrink-0">
              <button
                type="button"
                onclick={() => reloadOutputs('stage')}
                aria-label="Recarregar tela de retorno de palco remotamente"
                class="w-9 h-full rounded-none flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none border-l border-border"
                title="Recarregar tela de retorno de palco remotamente"
              >
                <RefreshCw size={12} />
              </button>
              <span
                class="h-full px-2.5 inline-flex items-center text-[11px] font-semibold rounded-none border-l border-border {$presentationState.stage_connected
                  ? 'bg-emerald-500/15 text-emerald-800 dark:text-emerald-300'
                  : 'bg-muted text-muted-foreground'}"
              >
                {$presentationState.stage_connected ? 'Conectado' : 'Aguardando'}
              </span>
            </div>
          </div>

          {#if !isStagePreviewCollapsed}
            <!-- Preview Fiel do Stage com Preset, Cores e Proporções em Tempo Real -->
            <div class="animate-in fade-in duration-150">
              <StagePreviewBox
                stageSettings={$stageSettingsStore}
                activeSlide={liveSlide}
                nextSlide={nextLiveSlide}
                activeMedia={liveMedia}
                timer={$presentationState.timer}
                stageClock={stageClock}
              />
            </div>
          {/if}
        </div>

        <!-- Painel de Controle de Timer & Mensagens de Palco -->
        <TimerControlPanel />
      </aside>
    {:else}
      <!-- Rail Colapsado de Previews -->
      <aside class="w-10 border-l border-border bg-card/40 flex flex-col items-center py-3 gap-4 shrink-0 select-none">
        <button
          type="button"
          onclick={() => (isPreviewSidebarOpen = true)}
          aria-label="Expandir painel de saídas e previews"
          class="p-2 rounded-md hover:bg-muted text-muted-foreground hover:text-foreground transition-colors cursor-pointer focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
          title="Expandir Previews de Saída"
        >
          <PanelRightOpen size={16} />
        </button>
        <button
          type="button"
          onclick={() => (isPreviewSidebarOpen = true)}
          aria-label="Expandir painel de saídas e previews"
          class="px-1.5 py-2 rounded-md hover:bg-muted text-[11px] uppercase font-bold tracking-widest text-muted-foreground [writing-mode:vertical-lr] cursor-pointer hover:text-foreground transition-colors focus-visible:ring-2 focus-visible:ring-primary focus-visible:outline-none"
        >
          Saídas (Public / Stage)
        </button>
      </aside>
    {/if}
  </div>

  <!-- Painel Inferior Colapsável e Redimensionável (Músicas, Imagens, Bíblias e Outros) -->
  <BottomPanel
    requestedTab={bottomPanelRequestedTab}
    targetScriptureRef={targetScriptureRef}
    activeSetlistItems={$mediaItemsList}
    onaddsongtosetlist={handleAddSongToSetlist}
    onpresentsong={handlePresentSong}
    onpresentimage={handlePresentImage}
    onpreviewimage={handleOpenPreviewImage}
    onaddimagetosetlist={handleAddImageToSetlist}
    onopensongeditor={handleOpenCreate}
    onopeneditsong={handleEditSong}
    onopenfolderconfig={() => {
      settingsInitialTab = 'files';
      isSettingsOpen = true;
    }}
    onpresentscripture={handlePresentScripture}
    onaddscripturetosetlist={handleAddScriptureToSetlist}
    onopenbibleconfig={() => {
      settingsInitialTab = 'bibles';
      isSettingsOpen = true;
    }}
    onadditemtosetlist={handleAddCustomItemToSetlist}
    onpresentitem={handlePresentCustomItem}
    onopenedititem={handleEditItem}
    onopentimereditor={(timerItem) => {
      editingTimerItem = timerItem || null;
      isTimerEditorOpen = true;
    }}
    onopenscheduleeditor={() => {
      editingScheduleItem = null;
      isScheduleEditorOpen = true;
    }}
    onopentexteditor={() => {
      songEditorMode = 'text';
      editingItem = null;
      editingSong = null;
      isSongEditorOpen = true;
    }}
    onopenquickitemeditor={(mode) => {
      quickItemMode = mode;
      editingQuickItem = null;
      isQuickItemModalOpen = true;
    }}
  />

  <!-- Footer de Telemetria de Hardware & Recursos do Sistema (CPU, RAM, GPU, Telas) -->
  <SystemMetricsFooter
    onOpenSettingsAbout={() => {
      settingsInitialTab = 'about';
      isSettingsOpen = true;
    }}
  />

  <!-- Floating Number Buffer HUD -->
  {#if numberBuffer}
    <div
      class="fixed bottom-12 left-1/2 -translate-x-1/2 z-50 px-4 py-2 bg-emerald-600 text-white font-mono font-bold text-base rounded-xl shadow-2xl flex items-center gap-2.5 border border-emerald-400/50"
    >
      <span class="text-xs uppercase tracking-wider text-emerald-200">Ir para slide:</span>
      <span class="text-lg underline decoration-2">{numberBuffer}</span>
      <span class="text-xs font-normal opacity-90">(Pressione Enter)</span>
    </div>
  {/if}

  <!-- Modal de Renomear Item -->
  {#if isRenameModalOpen}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 animate-in fade-in duration-100"
      onclick={closeInlineModals}
      role="presentation"
    >
      <div
        bind:this={renameModalEl}
        role="dialog"
        aria-modal="true"
        aria-labelledby="rename-modal-title"
        tabindex="-1"
        class="w-full max-w-sm rounded-xl border border-border bg-card text-foreground p-5 shadow-2xl space-y-4 focus:outline-none"
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => {
          if (e.key === 'Escape') closeInlineModals();
        }}
      >
        <h3 id="rename-modal-title" class="text-sm font-bold text-foreground">Renomear Item na Setlist</h3>
        <label for="rename-item-input" class="sr-only">Novo título do item</label>
        <input
          id="rename-item-input"
          bind:this={renameInputEl}
          type="text"
          bind:value={renamingItemTitle}
          class="w-full h-9 px-3 bg-background border border-border rounded-lg text-xs text-foreground focus:outline-none focus:border-primary focus:ring-1 focus:ring-primary/40"
          onkeydown={(e) => {
            if (e.key === 'Enter') void handleSaveRename();
            if (e.key === 'Escape') closeInlineModals();
          }}
        />
        <div class="flex justify-end gap-2">
          <Button variant="secondary" size="sm" onclick={closeInlineModals}>
            Cancelar
          </Button>
          <Button variant="default" size="sm" onclick={() => void handleSaveRename()} class="bg-emerald-600 hover:bg-emerald-500 text-white font-semibold">
            Salvar
          </Button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Modal de Confirmação para Fechar Player com Áudio em Reprodução -->
  {#if isConfirmCloseAudioOpen}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 animate-in fade-in duration-100"
      onclick={closeInlineModals}
      role="presentation"
    >
      <div
        bind:this={closeAudioModalEl}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="close-audio-modal-title"
        tabindex="-1"
        class="w-full max-w-md rounded-xl border border-border bg-card text-foreground p-5 shadow-2xl space-y-4 focus:outline-none"
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => {
          if (e.key === 'Escape') closeInlineModals();
        }}
      >
        <div class="flex items-start gap-3">
          <div class="p-2.5 rounded-full bg-amber-500/15 border border-amber-600/30 dark:border-amber-500/30 text-amber-700 dark:text-amber-400 shrink-0">
            <AlertTriangle size={20} />
          </div>
          <div class="space-y-1">
            <h3 id="close-audio-modal-title" class="text-sm font-bold text-foreground">Parar reprodução de áudio?</h3>
            <p class="text-xs text-muted-foreground leading-relaxed">
              A faixa <strong class="text-foreground font-semibold">"{activePlaybackTitle}"</strong> está sendo reproduzida no momento. Fechar o player irá parar a reprodução do áudio imediatamente.
            </p>
          </div>
        </div>

        <div class="flex justify-end gap-2 pt-2 border-t border-border">
          <Button
            variant="secondary"
            size="sm"
            onclick={closeInlineModals}
          >
            Cancelar
          </Button>
          <Button
            variant="destructive"
            size="sm"
            onclick={executeCloseAudioWidget}
            class="bg-rose-600 hover:bg-rose-500 text-white font-semibold flex items-center gap-1.5"
          >
            <Square size={12} class="fill-current" />
            Parar e Fechar
          </Button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Modal de Confirmação Genérico (Limpar / Excluir Setlist) -->
  {#if confirmModal.open}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 animate-in fade-in duration-100"
      onclick={closeInlineModals}
      role="presentation"
    >
      <div
        bind:this={confirmModalEl}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-action-title"
        tabindex="-1"
        class="w-full max-w-md rounded-xl border border-border bg-card text-foreground p-5 shadow-2xl space-y-4 focus:outline-none"
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => {
          if (e.key === 'Escape') closeInlineModals();
        }}
      >
        <div class="flex items-start gap-3">
          <div class="p-2.5 rounded-full bg-rose-500/15 border border-rose-600/30 dark:border-rose-500/30 text-rose-700 dark:text-rose-400 shrink-0">
            <AlertTriangle size={20} />
          </div>
          <div class="space-y-1">
            <h3 id="confirm-action-title" class="text-sm font-bold text-foreground">{confirmModal.title}</h3>
            <p class="text-xs text-muted-foreground leading-relaxed">
              {confirmModal.description}
            </p>
          </div>
        </div>

        <div class="flex justify-end gap-2 pt-2 border-t border-border">
          <Button variant="secondary" size="sm" onclick={closeInlineModals}>
            Cancelar
          </Button>
          <Button
            variant="destructive"
            size="sm"
            onclick={async () => {
              const action = confirmModal.onConfirm;
              closeInlineModals();
              await action?.();
            }}
            class="bg-rose-600 hover:bg-rose-500 text-white font-semibold"
          >
            {confirmModal.confirmLabel}
          </Button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Menu de Contexto Flutuante -->
  <ContextMenu
    open={contextMenuOpen}
    x={contextMenuX}
    y={contextMenuY}
    items={contextMenuItems}
    onclose={() => (contextMenuOpen = false)}
  />

  <!-- Modais Operacionais: Command Palette, Editor de Músicas, Setlist e Configurações -->
  <CommandPalette
    open={isCommandPaletteOpen}
    onclose={() => (isCommandPaletteOpen = false)}
    oncreatenew={handleOpenCreate}
    onimportsong={handleImportSong}
    onopenbible={handleOpenBibleFromPalette}
    onpresentscripture={handlePresentScriptureFromPalette}
  />

  <SongEditorModal
    open={isSongEditorOpen}
    mode={songEditorMode}
    initialSong={editingSong}
    initialItem={editingItem}
    onclose={() => {
      isSongEditorOpen = false;
      editingSong = null;
      editingItem = null;
    }}
    onsave={handleSongSaved}
    onsaveItem={handleItemSaved}
  />

  <SetlistModal
    open={isSetlistModalOpen}
    initialSetlist={editingSetlist}
    onclose={() => {
      isSetlistModalOpen = false;
      editingSetlist = null;
    }}
    onsave={handleSetlistSaved}
  />

  <QuickItemModal
    open={isQuickItemModalOpen}
    mode={quickItemMode}
    initialItem={editingQuickItem}
    onclose={() => {
      isQuickItemModalOpen = false;
      editingQuickItem = null;
    }}
    onsave={handleSaveQuickItem}
  />

  <ScheduleEditorModal
    open={isScheduleEditorOpen}
    initialItem={editingScheduleItem}
    onclose={() => {
      isScheduleEditorOpen = false;
      editingScheduleItem = null;
    }}
    onsave={handleSaveSchedule}
  />

  <TeamsModal
    open={isTeamsModalOpen}
    onclose={() => (isTeamsModalOpen = false)}
  />

  <SettingsModal
    open={isSettingsOpen}
    initialTab={settingsInitialTab}
    onclose={() => {
      isSettingsOpen = false;
      refreshBibles();
      if (typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent('openpresenter:songs-changed'));
      }
    }}
    onbibleschanged={() => {
      refreshBibles();
    }}
  />

  <ImageSelectorModal
    open={isImageSelectorOpen}
    initialMode={imageSelectorMode}
    onclose={() => (isImageSelectorOpen = false)}
    onadditems={handleAddImageItems}
  />

  <ImageSelectorModal
    open={isLowerThirdImageSelectorOpen}
    initialMode="single"
    allowFolders={false}
    title="Selecionar Imagem para Lower Third"
    subtitle={`Escolha uma imagem dedicada para ser exibida na saída do OBS (${targetLowerThirdItem?.title || ''})`}
    onclose={() => {
      isLowerThirdImageSelectorOpen = false;
      targetLowerThirdItem = null;
    }}
    onselectimage={handleSelectLowerThirdImage}
  />

  <ShareOutputsModal
    open={isShareOutputsOpen}
    initialTab={shareOutputsTab}
    onclose={() => (isShareOutputsOpen = false)}
  />

  <ImagePreviewModal
    open={isPreviewImageOpen}
    image={previewImage}
    onclose={() => {
      isPreviewImageOpen = false;
      previewImage = null;
    }}
    onpresent={handlePresentImage}
    onaddsetlist={handleAddImageToSetlist}
  />

  <TimerEditorModal
    open={isTimerEditorOpen}
    initialItem={editingTimerItem}
    onclose={() => {
      isTimerEditorOpen = false;
      editingTimerItem = null;
    }}
    onsave={handleSaveTimerItem}
    onaddtosetlist={handleAddTimerItemToSetlist}
  />
</div>
