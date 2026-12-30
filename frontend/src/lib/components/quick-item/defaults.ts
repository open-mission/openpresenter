import type { QuickItemMode, QuickItemModeConfig } from './types';

export const DEFAULT_SECTION_COLOR = '#10b981';

export const SECTION_HEADER_COLORS = [
  { id: 'emerald', label: 'Esmeralda', hex: '#10b981' },
  { id: 'amber', label: 'Amarelo', hex: '#f59e0b' },
  { id: 'sky', label: 'Azul', hex: '#0ea5e9' },
  { id: 'violet', label: 'Violeta', hex: '#8b5cf6' },
  { id: 'rose', label: 'Rosa', hex: '#f43f5e' },
  { id: 'orange', label: 'Laranja', hex: '#f97316' },
  { id: 'teal', label: 'Turquesa', hex: '#14b8a6' },
  { id: 'slate', label: 'Cinza', hex: '#64748b' },
] as const;

export function resolveSectionColor(color?: string | null): string {
  if (!color || !color.trim()) return DEFAULT_SECTION_COLOR;
  return color.trim();
}

export const QUICK_ITEM_CONFIG: Record<QuickItemMode, QuickItemModeConfig> = {
  header: {
    titleNew: 'Nova Seção na Setlist',
    titleEdit: 'Editar Seção na Setlist',
    description: 'Cria um divisor visual para organizar sua programação',
    titleLabel: 'Nome da Seção',
    titlePlaceholder: 'Ex.: Momento de Louvor, Dízimos e Ofertas, Palavra Pastoral...',
    kindLabel: 'Divisor de Seção',
  },
  announcement: {
    titleNew: 'Novo Texto Livre / Aviso',
    titleEdit: 'Editar Texto Livre / Aviso',
    description: 'Cria slides de texto livre ou comunicados da equipe',
    titleLabel: 'Título do Aviso / Texto',
    titlePlaceholder: 'Ex.: Boas-Vindas aos Visitantes, Avisos da Semana...',
    kindLabel: 'Texto / Aviso',
  },
};
