<script lang="ts">
  import { iconSvg, type IconStyle } from './icons';

  interface Props {
    name: string;
    style?: IconStyle;
    /** Width and height in pixels. */
    size?: number;
    /** Only for an icon that stands without text next to it. */
    label?: string;
  }

  let { name, style = 'line', size = 24, label }: Props = $props();
</script>

<!-- The SVG comes from this repository, never from data. -->
<span
  class="icon"
  style:width="{size}px"
  style:height="{size}px"
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}>{@html iconSvg(name, style)}</span
>

<style>
  .icon {
    display: inline-grid;
    flex: none;
  }

  .icon :global(svg) {
    width: 100%;
    height: 100%;
  }
</style>
