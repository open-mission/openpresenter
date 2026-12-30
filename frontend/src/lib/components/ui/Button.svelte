<script lang="ts">
  import { cn } from '$lib/utils';
  import type { Snippet } from 'svelte';

  interface Props {
    variant?: 'default' | 'secondary' | 'outline' | 'destructive' | 'ghost' | 'live' | 'subtle';
    size?: 'sm' | 'md' | 'lg' | 'icon';
    class?: string;
    disabled?: boolean;
    type?: 'button' | 'submit' | 'reset';
    title?: string;
    'aria-label'?: string;
    'aria-expanded'?: boolean | 'true' | 'false';
    'aria-haspopup'?: boolean | 'true' | 'false' | 'menu' | 'listbox' | 'tree' | 'grid' | 'dialog';
    'aria-controls'?: string;
    'aria-pressed'?: boolean | 'true' | 'false' | 'mixed';
    'aria-busy'?: boolean | 'true' | 'false';
    'aria-current'?: boolean | 'page' | 'step' | 'location' | 'date' | 'time' | 'true' | 'false';
    id?: string;
    onclick?: (e: MouseEvent) => void;
    children?: Snippet;
  }

  let {
    variant = 'default',
    size = 'md',
    class: className = '',
    disabled = false,
    type = 'button',
    title,
    'aria-label': ariaLabel,
    'aria-expanded': ariaExpanded,
    'aria-haspopup': ariaHasPopup,
    'aria-controls': ariaControls,
    'aria-pressed': ariaPressed,
    'aria-busy': ariaBusy,
    'aria-current': ariaCurrent,
    id,
    onclick,
    children,
  }: Props = $props();

  const variantClasses = {
    default: 'bg-primary text-primary-foreground hover:opacity-90 shadow-sm font-medium',
    secondary: 'bg-secondary text-secondary-foreground hover:bg-muted border border-border font-medium',
    outline: 'border border-border text-foreground hover:bg-muted hover:text-foreground',
    destructive: 'bg-destructive text-destructive-foreground hover:opacity-90 shadow-sm font-medium',
    ghost: 'text-muted-foreground hover:bg-muted hover:text-foreground',
    live: 'bg-primary text-primary-foreground font-semibold ring-2 ring-ring/60 shadow-md',
    subtle: 'bg-card text-foreground hover:bg-muted border border-border',
  };

  const sizeClasses = {
    sm: 'h-8 px-2.5 text-xs rounded-none',
    md: 'h-9 px-3.5 text-sm rounded-none',
    lg: 'h-11 px-6 text-base rounded-none',
    icon: 'h-9 w-9 p-0 flex items-center justify-center rounded-none',
  };
</script>

<button
  {id}
  {type}
  {title}
  {disabled}
  {onclick}
  aria-label={ariaLabel}
  aria-expanded={ariaExpanded}
  aria-haspopup={ariaHasPopup}
  aria-controls={ariaControls}
  aria-pressed={ariaPressed}
  aria-busy={ariaBusy}
  aria-current={ariaCurrent}
  class={cn(
    'inline-flex items-center justify-center gap-2 font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50 cursor-pointer select-none',
    variantClasses[variant],
    sizeClasses[size],
    className
  )}
>
  {#if children}
    {@render children()}
  {/if}
</button>
