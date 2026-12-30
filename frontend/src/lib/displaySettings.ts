import { writable } from 'svelte/store';
import { readHttpError } from './media';
import { customItemsStore } from './customItems';
import type {
  PublicDisplaySettings,
  ChurchBrandSettings,
  StageDisplaySettings,
  LowerThirdSettings,
  SongSettings,
} from './types';
import type { BackgroundStylesMap } from './backgrounds';
import {
  DEFAULT_INSTALLED_FONTS,
  ensureFontsLoaded,
  type InstalledFontsConfig,
} from './fonts';

// Valores padrão
export const DEFAULT_PUBLIC_SETTINGS: PublicDisplaySettings = {
  fill_space: true,
  word_wrap: true,
  show_metadata: true,
  margin_top: 32,
  margin_bottom: 32,
  margin_horizontal: 48,
  image_fit: 'contain',
  image_fade_enabled: true,
  image_fade_duration_ms: 500,
  wallpaper_fit: 'contain',
  wallpaper_safe_margins: false,
  ignore_margins_for_media: true,
  darken_background: false,
  text_box_background: false,
  min_font_size: 24,
  max_font_size: 128,

  // Letras de Músicas
  lyrics_align_h: 'center',
  lyrics_align_v: 'center',
  lyrics_min_font_size: 24,
  lyrics_max_font_size: 128,

  // Textos Bíblicos
  scripture_align_h: 'center',
  scripture_align_v: 'center',
  scripture_min_font_size: 28,
  scripture_max_font_size: 140,
  scripture_fill_space: true,
  scripture_show_reference: true,
  scripture_reference_position: 'footer',
  scripture_reference_font_size: 28,

  // Agenda / Programação na Tela Pública
  schedule_box_background: true,
  schedule_bg_opacity: 65,
  schedule_max_width_percent: 80,
  schedule_padding: 'normal',
  schedule_title_min_font_size: 32,
  schedule_title_max_font_size: 110,
  schedule_day_font_size: 20,
  schedule_time_font_size: 20,
  schedule_details_font_size: 20,
  schedule_show_badges: true,
  schedule_show_footer: true,
  schedule_align_h: 'center',
  schedule_day_color: '#fcd34d',
  schedule_time_color: '#ffffff',
  schedule_badge_bg: true,

  // Cronômetro / Timer na Tela Pública
  timer_box_background: true,
  timer_bg_opacity: 65,
  timer_digits_font_size: 130,
  timer_title_font_size: 22,
  timer_message_font_size: 18,
  timer_text_color: '#ffffff',

  // Áudio na Tela Pública
  audio_show_waveform_on_public: false,

  // Fonte principal das apresentações ('' = padrão do sistema)
  presentation_font_family: '',
};

export const DEFAULT_CHURCH_BRAND: ChurchBrandSettings = {
  name: 'Igreja Local',
  logo_primary: '',
  logo_dark: '',
  logo_light: '',
  logo_full: '',
  show_logo_on_public: false,
  logo_variant: 'primary',
  logo_position: 'top-right',
  logo_opacity: 85,
  logo_size: 64,
  logo_margin_horizontal: 24,
  logo_margin_vertical: 24,
};

export const DEFAULT_STAGE_SETTINGS: StageDisplaySettings = {
  preset: 'modern-grid',
  stage_layout: 'stacked-rows',
  current_text_color: '#FFFFFF',
  next_text_color: '#FACC15',
  current_border_color: '#3B82F6',
  next_border_color: '#EAB308',
  timer_color: '#EF4444',
  clock_color: '#E5E7EB',
  font_size_scale: 1.0,
  min_font_size: 24,
  current_slide_percent: 50,
  next_slide_percent: 30,
  footer_time_percent: 20,

  // Letras de Músicas no Palco
  lyrics_min_font_size: 24,

  // Textos Bíblicos no Palco
  scripture_min_font_size: 24,
  scripture_text_color: '#FFFFFF',
  scripture_border_color: '#3B82F6',

  // Exibição do Relógio (Segundos e Data)
  clock_show_seconds: true,
  clock_show_date: true,

  // Tamanhos de Fonte das Informações de Palco
  clock_font_size: 48,
  timer_font_size: 56,
  alert_font_size: 28,
  standby_alert_font_size: 36,

  // Aviso para o Palco em Tela Cheia Temporária
  alert_fullscreen_flash: true,
  alert_flash_duration_seconds: 5,

  // Agenda / Programação no Palco
  stage_schedule_title_min_font_size: 28,
  stage_schedule_title_max_font_size: 180,
  stage_schedule_day_font_size: 18,
  stage_schedule_time_font_size: 18,
  stage_schedule_details_font_size: 18,
  stage_schedule_next_min_font_size: 18,
  stage_schedule_next_max_font_size: 120,
  stage_schedule_day_color: '#fcd34d',
  stage_schedule_time_color: '#ffffff',
  stage_schedule_badge_bg: true,
};

export const DEFAULT_LOWER_THIRD_SETTINGS: LowerThirdSettings = {
  enabled: true,
  theme: 'gradient',
  use_public_bg: true,
  bg_color: '#000000',
  bg_opacity: 75,
  text_color: '#ffffff',
  font_size: 32,
  scripture_font_size: 28,
  font_weight: 'bold',
  text_align: 'center',
  shadow_strength: 'strong',
  margin_bottom: 36,
  max_width_percent: 85,
  animation: 'fade',
  show_reference: true,
  image_display_mode: 'fullscreen',
  image_fit: 'contain',
  box_bg_type: 'color',
  box_bg_image_url: '',
  box_border_radius: 16,
  box_edge_fade: false,
  box_edge_fade_amount: 20,
};

export const DEFAULT_BACKGROUND_STYLES: BackgroundStylesMap = {
  defaultBackgroundId: undefined,
  customPresets: [],
  overrides: {},
};

export const DEFAULT_SONG_SETTINGS: SongSettings = {
  lines_per_slide: 2,
};

// Funções utilitárias de carregamento inicial do localStorage
function loadLocal<T>(key: string, fallback: T): T {
  if (typeof window === 'undefined') return fallback;
  try {
    const raw = localStorage.getItem(`open_presenter_${key}`);
    if (raw) return { ...fallback, ...JSON.parse(raw) };
  } catch (err) {
    console.warn(`Erro ao ler ${key} do localStorage:`, err);
  }
  return fallback;
}

function saveLocal<T>(key: string, value: T) {
  if (typeof window === 'undefined') return;
  try {
    localStorage.setItem(`open_presenter_${key}`, JSON.stringify(value));
  } catch (err) {
    console.warn(`Erro ao salvar ${key} no localStorage:`, err);
  }
}

// Stores reativas globais
export const publicSettingsStore = writable<PublicDisplaySettings>(
  loadLocal('public_settings', DEFAULT_PUBLIC_SETTINGS)
);

export const churchBrandStore = writable<ChurchBrandSettings>(
  loadLocal('church_brand', DEFAULT_CHURCH_BRAND)
);

export const stageSettingsStore = writable<StageDisplaySettings>(
  loadLocal('stage_settings', DEFAULT_STAGE_SETTINGS)
);

export const backgroundStylesStore = writable<BackgroundStylesMap>(
  loadLocal('background_styles', DEFAULT_BACKGROUND_STYLES)
);

export const lowerThirdSettingsStore = writable<LowerThirdSettings>(
  loadLocal('lower_third_settings', DEFAULT_LOWER_THIRD_SETTINGS)
);

export const songSettingsStore = writable<SongSettings>(
  loadLocal('song_settings', DEFAULT_SONG_SETTINGS)
);

export const installedFontsStore = writable<InstalledFontsConfig>(
  loadLocal('installed_fonts', DEFAULT_INSTALLED_FONTS)
);

// Garante carregamento automático das Google Fonts instaladas e da fonte ativa
if (typeof window !== 'undefined') {
  let latestInstalled = DEFAULT_INSTALLED_FONTS.installed;
  let latestActiveFamily = '';
  installedFontsStore.subscribe((cfg) => {
    latestInstalled = cfg?.installed ?? [];
    ensureFontsLoaded(latestInstalled, latestActiveFamily);
  });
  publicSettingsStore.subscribe((cfg) => {
    latestActiveFamily = cfg?.presentation_font_family ?? '';
    ensureFontsLoaded(latestInstalled, latestActiveFamily);
  });
}

// Sincronização com o Backend
export async function syncDisplaySettingsFromBackend() {
  if (typeof window === 'undefined') return;

  try {
    // 1. Public Settings
    const pubRes = await fetch('/api/settings/public_display');
    if (pubRes.ok) {
      const data = await pubRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        publicSettingsStore.set({ ...DEFAULT_PUBLIC_SETTINGS, ...parsed });
        saveLocal('public_settings', parsed);
      }
    }

    // 2. Church Brand
    const brandRes = await fetch('/api/settings/church_brand');
    if (brandRes.ok) {
      const data = await brandRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        churchBrandStore.set({ ...DEFAULT_CHURCH_BRAND, ...parsed });
        saveLocal('church_brand', parsed);
      }
    }

    // 3. Stage Settings
    const stageRes = await fetch('/api/settings/stage_display');
    if (stageRes.ok) {
      const data = await stageRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        stageSettingsStore.set({ ...DEFAULT_STAGE_SETTINGS, ...parsed });
        saveLocal('stage_settings', parsed);
      }
    }

    // 4. Background Styles & Custom CSS
    const bgRes = await fetch('/api/settings/background_styles_config');
    if (bgRes.ok) {
      const data = await bgRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        backgroundStylesStore.set({ ...DEFAULT_BACKGROUND_STYLES, ...parsed });
        saveLocal('background_styles', parsed);
      }
    }

    // 5. Lower Third Settings
    const ltRes = await fetch('/api/settings/lower_third_display');
    if (ltRes.ok) {
      const data = await ltRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        lowerThirdSettingsStore.set({ ...DEFAULT_LOWER_THIRD_SETTINGS, ...parsed });
        saveLocal('lower_third_settings', parsed);
      }
    }

    // 6. Song Settings
    const songRes = await fetch('/api/settings/song_settings');
    if (songRes.ok) {
      const data = await songRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        songSettingsStore.set({ ...DEFAULT_SONG_SETTINGS, ...parsed });
        saveLocal('song_settings', parsed);
      }
    }

    // 7. Installed Fonts (Google Fonts + custom)
    const fontsRes = await fetch('/api/settings/installed_fonts_config');
    if (fontsRes.ok) {
      const data = await fontsRes.json();
      if (data.value) {
        const parsed = JSON.parse(data.value);
        if (Array.isArray(parsed?.installed)) {
          installedFontsStore.set({ installed: parsed.installed });
          saveLocal('installed_fonts', { installed: parsed.installed });
        }
      }
    }
  } catch (err) {
    console.warn('Falha na sincronização inicial de settings:', err);
  }
}

async function postDisplaySetting(
  endpoint: string,
  payload: unknown,
  fallbackError: string
): Promise<void> {
  const res = await fetch(endpoint, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ value: JSON.stringify(payload) }),
  });
  if (!res.ok) {
    throw new Error(await readHttpError(res, fallbackError));
  }
}

// Funções de salvamento que atualizam Store, localStorage e Backend
export async function savePublicDisplaySettings(settings: PublicDisplaySettings) {
  publicSettingsStore.set(settings);
  saveLocal('public_settings', settings);
  await postDisplaySetting(
    '/api/settings/public_display',
    settings,
    'Falha ao salvar configurações da Tela Pública'
  );
}

export async function saveChurchBrandSettings(settings: ChurchBrandSettings) {
  churchBrandStore.set(settings);
  saveLocal('church_brand', settings);
  await postDisplaySetting(
    '/api/settings/church_brand',
    settings,
    'Falha ao salvar identidade visual da igreja'
  );
}

export async function saveStageDisplaySettings(settings: StageDisplaySettings) {
  stageSettingsStore.set(settings);
  saveLocal('stage_settings', settings);
  await postDisplaySetting(
    '/api/settings/stage_display',
    settings,
    'Falha ao salvar configurações do Monitor de Palco'
  );
}

export async function saveBackgroundStyles(styles: BackgroundStylesMap) {
  backgroundStylesStore.set(styles);
  saveLocal('background_styles', styles);
  await postDisplaySetting(
    '/api/settings/background_styles_config',
    styles,
    'Falha ao salvar estilos de fundo de letras'
  );
}

export async function saveLowerThirdSettings(settings: LowerThirdSettings) {
  lowerThirdSettingsStore.set(settings);
  saveLocal('lower_third_settings', settings);
  await postDisplaySetting(
    '/api/settings/lower_third_display',
    settings,
    'Falha ao salvar configurações de Lower Third'
  );
}

export async function saveSongSettings(settings: SongSettings) {
  songSettingsStore.set(settings);
  saveLocal('song_settings', settings);
  await postDisplaySetting(
    '/api/settings/song_settings',
    settings,
    'Falha ao salvar configurações de Músicas'
  );
}

export async function saveInstalledFonts(config: InstalledFontsConfig) {
  installedFontsStore.set(config);
  saveLocal('installed_fonts', config);
  await postDisplaySetting(
    '/api/settings/installed_fonts_config',
    config,
    'Falha ao salvar fontes instaladas'
  );
}

// Aplica atualizações de configuração recebidas via WebSocket em tempo real
export function handleSettingBroadcast(key: string, value: string | null) {
  if (!value) return;
  try {
    const parsed = JSON.parse(value);
    if (key === 'public_display') {
      publicSettingsStore.set({ ...DEFAULT_PUBLIC_SETTINGS, ...parsed });
      saveLocal('public_settings', parsed);
    } else if (key === 'church_brand') {
      churchBrandStore.set({ ...DEFAULT_CHURCH_BRAND, ...parsed });
      saveLocal('church_brand', parsed);
    } else if (key === 'stage_display') {
      stageSettingsStore.set({ ...DEFAULT_STAGE_SETTINGS, ...parsed });
      saveLocal('stage_settings', parsed);
    } else if (key === 'background_styles_config') {
      backgroundStylesStore.set({ ...DEFAULT_BACKGROUND_STYLES, ...parsed });
      saveLocal('background_styles', parsed);
    } else if (key === 'lower_third_display') {
      lowerThirdSettingsStore.set({ ...DEFAULT_LOWER_THIRD_SETTINGS, ...parsed });
      saveLocal('lower_third_settings', parsed);
    } else if (key === 'song_settings') {
      songSettingsStore.set({ ...DEFAULT_SONG_SETTINGS, ...parsed });
      saveLocal('song_settings', parsed);
    } else if (key === 'installed_fonts_config') {
      if (Array.isArray(parsed?.installed)) {
        installedFontsStore.set({ installed: parsed.installed });
        saveLocal('installed_fonts', { installed: parsed.installed });
      }
    } else if (key === 'custom_media_items') {
      if (Array.isArray(parsed)) {
        customItemsStore.set(parsed);
      }
    }
  } catch (e) {
    console.error('Falha ao aplicar configuração recebida via WebSocket:', e);
  }
}
