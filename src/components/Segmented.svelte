<script lang="ts" generics="T extends string | number">
  let { value = $bindable(), options, onchange }: { value: T; options: [T, string][]; onchange?: (v: T) => void } = $props();
</script>

<div class="segmented" role="radiogroup">
  {#each options as [v, label] (v)}
    <button type="button" role="radio" aria-checked={value === v} class:on={value === v} onclick={() => { value = v; onchange?.(v); }}>{label}</button>
  {/each}
</div>
