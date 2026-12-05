<script lang="ts">
  let { label, value = $bindable(), min = 0, max = 1, step = 0.01, format = (v: number) => String(v), reset }:
    { label: string; value: number; min?: number; max?: number; step?: number; format?: (v: number) => string; reset?: number } = $props();
</script>

<label class="slider">
  <div class="row">
    <span class="grow">{label}</span>
    <button type="button" class="value" title={reset !== undefined ? "Double-click to reset" : undefined} ondblclick={() => reset !== undefined && (value = reset)}>{format(value)}</button>
  </div>
  <input type="range" {min} {max} {step} bind:value />
</label>

<style>
  .slider { display: flex; flex-direction: column; gap: 4px; }
  .slider span { font-size: 12px; color: var(--muted); font-weight: 550; }
  .value { border: 0; background: none; padding: 0; font-variant-numeric: tabular-nums; font-size: 12px; color: var(--text); cursor: default; }
</style>
