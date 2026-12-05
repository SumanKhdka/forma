<script lang="ts">
  import { baseName } from "../lib/api";
  import { formatFor } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import { X, GripVertical } from "lucide-svelte";

  let { files = $bindable(), ordered = false }: { files: string[]; ordered?: boolean } = $props();
  let dragFrom = $state<number | null>(null);

  function move(from: number, to: number) {
    if (from === to) return;
    const next = [...files];
    const [x] = next.splice(from, 1);
    next.splice(to, 0, x);
    files = next;
  }
</script>

<ul class:ordered>
  {#each files as file, i (file)}
    {@const f = formatFor(file)}
    <li
      draggable={ordered}
      class:dragging={dragFrom === i}
      ondragstart={(e) => { dragFrom = i; e.dataTransfer?.setData("text/plain", String(i)); }}
      ondragover={(e) => { if (dragFrom !== null) { e.preventDefault(); move(dragFrom, i); dragFrom = i; } }}
      ondragend={() => (dragFrom = null)}
    >
      {#if ordered}<span class="grip"><GripVertical size={14} /></span><span class="n">{i + 1}</span>{/if}
      <span class="fam"><Icon id={f?.family ?? "page"} size={14} /></span>
      <span class="grow ellipsis" title={file}>{baseName(file)}</span>
      {#if f}<span class="badge">{f.label}</span>{/if}
      {#if ordered}
        <button class="btn ghost small icon" aria-label="Move up" disabled={i === 0} onclick={() => move(i, i - 1)}>↑</button>
        <button class="btn ghost small icon" aria-label="Move down" disabled={i === files.length - 1} onclick={() => move(i, i + 1)}>↓</button>
      {/if}
      <button class="btn ghost small icon" aria-label="Remove {baseName(file)}" onclick={() => (files = files.filter((x) => x !== file))}><X size={14} /></button>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 4px; }
  li { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 6px 0 10px; border-radius: 9px; background: var(--panel); border: 1px solid var(--line); }
  .ordered li { cursor: grab; }
  li.dragging { opacity: 0.5; }
  .fam { color: var(--indigo); display: grid; }
  .grip { color: var(--faint); display: grid; }
  .n { font-size: 11px; font-weight: 700; color: var(--faint); width: 14px; text-align: right; }
</style>
