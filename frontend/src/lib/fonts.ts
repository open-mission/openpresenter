import { readFileAsBase64, readHttpError } from './media';

export type FontCategory = 'sans-serif' | 'serif' | 'display' | 'handwriting' | 'monospace';
export type FontSource = 'system' | 'google' | 'local';
export type FontProviderId = 'google' | 'bunny' | 'fontshare';

export interface FontProviderConfig {
  id: FontProviderId;
  name: string;
  description: string;
  enabled: boolean;
  available: boolean;
}

export interface FontEntry {
  id: string;
  family: string;
  category: FontCategory;
  source: FontSource;
  weights?: string[];
  description?: string;
  /** CSS local (/api/media/files/fonts/<slug>.css) gerado ao instalar Google Font offline */
  localCssUrl?: string;
  /** URL do arquivo local (.ttf/.otf/.woff/.woff2) importado pelo usuário */
  localFileUrl?: string;
  /** Formato CSS para @font-face (truetype, opentype, woff, woff2) */
  localFormat?: string;
  /** Lista de arquivos em <media_dir>/fonts/ para limpeza ao remover */
  files?: string[];
  /** Indica se a fonte já está salva localmente e funciona 100% offline */
  offline?: boolean;
}

export interface InstalledFontsConfig {
  installed: FontEntry[];
  providers?: FontProviderConfig[];
}

export const DEFAULT_FONT_PROVIDERS: FontProviderConfig[] = [
  {
    id: 'google',
    name: 'Google Fonts',
    description: 'Baixa arquivos .woff2 localmente para uso 100% offline durante o culto.',
    enabled: true,
    available: true,
  },
  {
    id: 'bunny',
    name: 'Bunny Fonts',
    description: 'Provedor alternativo focado em privacidade (em breve).',
    enabled: false,
    available: false,
  },
  {
    id: 'fontshare',
    name: 'Fontshare',
    description: 'Tipografias editoriais gratuitas da Indian Type Foundry (em breve).',
    enabled: false,
    available: false,
  },
];

export const SYSTEM_FONTS: FontEntry[] = [
  {
    id: 'sys-default',
    family: '',
    category: 'sans-serif',
    source: 'system',
    offline: true,
    description: 'Fonte padrão do sistema operacional',
  },
  {
    id: 'sys-arial',
    family: 'Arial',
    category: 'sans-serif',
    source: 'system',
    offline: true,
    description: 'Clássica e altamente legível em qualquer telão',
  },
  {
    id: 'sys-georgia',
    family: 'Georgia',
    category: 'serif',
    source: 'system',
    offline: true,
    description: 'Serifada elegante para leitura bíblica e cultos solenes',
  },
  {
    id: 'sys-trebuchet',
    family: 'Trebuchet MS',
    category: 'sans-serif',
    source: 'system',
    offline: true,
    description: 'Humanista limpa e equilibrada',
  },
];

export const GOOGLE_FONTS_CATALOG: FontEntry[] = [
  { id: 'gf-inter', family: 'Inter', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '900'] },
  { id: 'gf-montserrat', family: 'Montserrat', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800', '900'] },
  { id: 'gf-poppins', family: 'Poppins', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800', '900'] },
  { id: 'gf-roboto', family: 'Roboto', category: 'sans-serif', source: 'google', weights: ['400', '500', '700', '900'] },
  { id: 'gf-open-sans', family: 'Open Sans', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800'] },
  { id: 'gf-lato', family: 'Lato', category: 'sans-serif', source: 'google', weights: ['400', '700', '900'] },
  { id: 'gf-raleway', family: 'Raleway', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800', '900'] },
  { id: 'gf-nunito', family: 'Nunito', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800', '900'] },
  { id: 'gf-work-sans', family: 'Work Sans', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '900'] },
  { id: 'gf-plus-jakarta-sans', family: 'Plus Jakarta Sans', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800'] },
  { id: 'gf-dm-sans', family: 'DM Sans', category: 'sans-serif', source: 'google', weights: ['400', '500', '700'] },
  { id: 'gf-outfit', family: 'Outfit', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '900'] },
  { id: 'gf-sora', family: 'Sora', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800'] },
  { id: 'gf-manrope', family: 'Manrope', category: 'sans-serif', source: 'google', weights: ['400', '600', '700', '800'] },
  { id: 'gf-space-grotesk', family: 'Space Grotesk', category: 'sans-serif', source: 'google', weights: ['400', '500', '700'] },
  { id: 'gf-oswald', family: 'Oswald', category: 'display', source: 'google', weights: ['400', '600', '700'] },
  { id: 'gf-bebas-neue', family: 'Bebas Neue', category: 'display', source: 'google', weights: ['400'] },
  { id: 'gf-anton', family: 'Anton', category: 'display', source: 'google', weights: ['400'] },
  { id: 'gf-abril-fatface', family: 'Abril Fatface', category: 'display', source: 'google', weights: ['400'] },
  { id: 'gf-righteous', family: 'Righteous', category: 'display', source: 'google', weights: ['400'] },
  { id: 'gf-playfair-display', family: 'Playfair Display', category: 'serif', source: 'google', weights: ['400', '600', '700', '900'] },
  { id: 'gf-merriweather', family: 'Merriweather', category: 'serif', source: 'google', weights: ['400', '700', '900'] },
  { id: 'gf-lora', family: 'Lora', category: 'serif', source: 'google', weights: ['400', '600', '700'] },
  { id: 'gf-crimson-pro', family: 'Crimson Pro', category: 'serif', source: 'google', weights: ['400', '600', '700'] },
  { id: 'gf-cinzel', family: 'Cinzel', category: 'serif', source: 'google', weights: ['400', '600', '700', '900'] },
  { id: 'gf-libre-baskerville', family: 'Libre Baskerville', category: 'serif', source: 'google', weights: ['400', '700'] },
  { id: 'gf-cormorant-garamond', family: 'Cormorant Garamond', category: 'serif', source: 'google', weights: ['400', '600', '700'] },
  { id: 'gf-dancing-script', family: 'Dancing Script', category: 'handwriting', source: 'google', weights: ['400', '600', '700'] },
  { id: 'gf-pacifico', family: 'Pacifico', category: 'handwriting', source: 'google', weights: ['400'] },
  { id: 'gf-great-vibes', family: 'Great Vibes', category: 'handwriting', source: 'google', weights: ['400'] },
  { id: 'gf-jetbrains-mono', family: 'JetBrains Mono', category: 'monospace', source: 'google', weights: ['400', '600', '700'] },
];

export const DEFAULT_INSTALLED_FONTS: InstalledFontsConfig = {
  installed: [],
  providers: DEFAULT_FONT_PROVIDERS,
};

export const FONT_CATEGORY_LABELS: Record<FontCategory | 'all', string> = {
  all: 'Todas',
  'sans-serif': 'Sans',
  serif: 'Serif',
  display: 'Display',
  handwriting: 'Manuscrita',
  monospace: 'Mono',
};

const FALLBACK_BY_CATEGORY: Record<FontCategory, string> = {
  'sans-serif': 'sans-serif',
  serif: 'serif',
  display: 'sans-serif',
  handwriting: 'cursive',
  monospace: 'monospace',
};

export function fontSlug(family: string): string {
  return family
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

export function deriveFontFamilyFromFilename(filename: string): string {
  const base = filename.replace(/\.(woff2?|ttf|otf)$/i, '');
  const clean = base
    .replace(/[-_](regular|bold|italic|medium|light|semibold|extrabold|black|thin|\d{3})$/i, '')
    .replace(/[-_]+/g, ' ')
    .trim();
  return clean || base || 'Fonte Importada';
}

export function buildGoogleFontUrl(family: string, weights?: string[]): string {
  const cleanFamily = family.trim();
  const encoded = encodeURIComponent(cleanFamily).replace(/%20/g, '+');
  if (weights && weights.length > 0) {
    return `https://fonts.googleapis.com/css2?family=${encoded}:wght@${weights.join(';')}&display=swap`;
  }
  return `https://fonts.googleapis.com/css2?family=${encoded}:wght@400;600;700;900&display=swap`;
}

export function loadLocalCssStylesheet(idSuffix: string, href: string): void {
  if (typeof document === 'undefined' || !href) return;
  const id = `op-local-font-css-${idSuffix}`;
  if (document.getElementById(id)) return;
  const link = document.createElement('link');
  link.id = id;
  link.rel = 'stylesheet';
  link.href = href;
  document.head.appendChild(link);
}

export function loadLocalFontFace(entry: FontEntry): void {
  if (typeof document === 'undefined' || !entry.localFileUrl || !entry.family) return;
  const id = `op-local-font-face-${fontSlug(entry.id || entry.family)}`;
  if (document.getElementById(id)) return;
  const style = document.createElement('style');
  style.id = id;
  const formatClause = entry.localFormat ? ` format('${entry.localFormat}')` : '';
  const safeFamily = entry.family.replace(/'/g, "\\'");
  style.textContent = `@font-face { font-family: '${safeFamily}'; src: url('${entry.localFileUrl}')${formatClause}; font-display: swap; }`;
  document.head.appendChild(style);
}

export function loadGoogleFontStylesheet(family: string, weights?: string[]): void {
  if (typeof document === 'undefined') return;
  const clean = family.trim();
  if (!clean) return;
  const id = `op-gfont-${fontSlug(clean)}`;
  if (document.getElementById(id)) return;
  const link = document.createElement('link');
  link.id = id;
  link.rel = 'stylesheet';
  link.href = buildGoogleFontUrl(clean, weights);
  link.dataset.opFont = clean;
  document.head.appendChild(link);
}

export function ensureFontsLoaded(
  installed: FontEntry[],
  activeFamily?: string | null
): void {
  if (typeof document === 'undefined') return;
  for (const font of installed) {
    if (font.localCssUrl) {
      // Prefere sempre CSS offline salvo em disco
      loadLocalCssStylesheet(fontSlug(font.family || font.id), font.localCssUrl);
    } else if (font.localFileUrl) {
      // Arquivo local (.ttf/.otf/.woff/.woff2) via @font-face
      loadLocalFontFace(font);
    } else if (font.source === 'google' && font.family) {
      // Fallback apenas para fontes antigas ainda sem download local
      loadGoogleFontStylesheet(font.family, font.weights);
    }
  }
  if (activeFamily && activeFamily.trim()) {
    const clean = activeFamily.trim().toLowerCase();
    const isInstalledLocal = installed.some(
      (f) => f.family.toLowerCase() === clean && (f.localCssUrl || f.localFileUrl)
    );
    const isSystem = SYSTEM_FONTS.some((f) => f.family.toLowerCase() === clean);
    if (!isInstalledLocal && !isSystem) {
      const known = GOOGLE_FONTS_CATALOG.find((f) => f.family.toLowerCase() === clean);
      loadGoogleFontStylesheet(activeFamily, known?.weights);
    }
  }
}

export async function installGoogleFontOffline(
  family: string,
  weights?: string[]
): Promise<{ css_url: string; files: string[]; offline: boolean }> {
  const res = await fetch('/api/media/fonts/install-google', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ family, weights }),
  });
  if (!res.ok) {
    throw new Error(await readHttpError(res, 'Falha ao baixar fonte para uso offline'));
  }
  return res.json();
}

export async function uploadLocalFontFile(
  file: File,
  category: FontCategory = 'sans-serif'
): Promise<FontEntry> {
  const b64 = await readFileAsBase64(file);
  const res = await fetch('/api/media/fonts/upload', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ filename: file.name, content_base64: b64 }),
  });
  if (!res.ok) {
    throw new Error(await readHttpError(res, 'Falha ao importar arquivo de fonte'));
  }
  const data: { url: string; filename: string; format: string } = await res.json();
  const family = deriveFontFamilyFromFilename(file.name);
  const entry: FontEntry = {
    id: `local-${fontSlug(data.filename)}`,
    family,
    category,
    source: 'local',
    localFileUrl: data.url,
    localFormat: data.format,
    files: [data.filename],
    offline: true,
    description: `Arquivo local (${data.format})`,
  };
  loadLocalFontFace(entry);
  return entry;
}

export async function deleteFontFiles(files?: string[]): Promise<void> {
  if (!files || files.length === 0) return;
  for (const filename of files) {
    try {
      await fetch(`/api/media/fonts/${encodeURIComponent(filename)}`, {
        method: 'DELETE',
      });
    } catch {
      // Ignora erro individual de limpeza
    }
  }
}

export function getFontDisplayName(font: FontEntry): string {
  return font.family || 'Padrão do Sistema';
}

export function fontStackFor(family?: string | null, category?: FontCategory): string | undefined {
  const clean = family?.trim();
  if (!clean) return undefined;
  const resolvedCat =
    category ||
    GOOGLE_FONTS_CATALOG.find((f) => f.family.toLowerCase() === clean.toLowerCase())?.category ||
    SYSTEM_FONTS.find((f) => f.family.toLowerCase() === clean.toLowerCase())?.category ||
    'sans-serif';
  return `'${clean.replace(/'/g, '')}', ${FALLBACK_BY_CATEGORY[resolvedCat]}`;
}
