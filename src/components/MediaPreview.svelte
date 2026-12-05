<script lang="ts">
  import { api, extOf, fileSrc, playable } from "../lib/api";

  /** Plays the file when the webview can, otherwise shows a still frame at `current`. */
  let { path, current = $bindable(0), video = true, element = $bindable() }:
    { path: string; current?: number; video?: boolean; element?: HTMLMediaElement } = $props();

  const canPlay = $derived(playable.has(extOf(path)));
  let still = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (canPlay || !video) return;
    const at = current;
    clearTimeout(timer);
    timer = setTimeout(() => api.videoFrame(path, at, 960).then((u) => (still = u)).catch(() => {}), 160);
  });
  $effect(() => {
    if (element && canPlay && Math.abs(element.currentTime - current) > 0.25) element.currentTime = current;
  });
</script>

{#if canPlay && video}
  <!-- svelte-ignore a11y_media_has_caption -->
  <video bind:this={element} src={fileSrc(path)} controls preload="metadata" ontimeupdate={(e) => (current = e.currentTarget.currentTime)}></video>
{:else if canPlay}
  <audio bind:this={element} src={fileSrc(path)} controls preload="metadata" ontimeupdate={(e) => (current = e.currentTarget.currentTime)}></audio>
{:else if video}
  <div class="still">{#if still}<img src={still} alt="Frame preview" />{:else}<span class="muted">Loading frame…</span>{/if}</div>
{:else}
  <p class="small muted">This format can't be previewed here, but the tool still works.</p>
{/if}

<style>
  video, .still { width: 100%; max-height: 46vh; border-radius: 12px; background: black; display: grid; place-items: center; min-height: 160px; }
  .still img { max-width: 100%; max-height: 46vh; display: block; }
  audio { width: 100%; }
</style>
