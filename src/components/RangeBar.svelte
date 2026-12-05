<script lang="ts">
  import { clock, parseClock } from "../lib/api";

  /** Pick a start and end inside [0, duration]. Optional extra marks (cut points or ranges). */
  let { duration, start = $bindable(), end = $bindable(), current = $bindable(0), marks = [], ranges = [] }:
    { duration: number; start: number; end: number; current?: number; marks?: number[]; ranges?: [number, number][] } = $props();

  let bar: HTMLDivElement | undefined = $state();
  let dragging: "start" | "end" | "seek" | null = null;
  const pct = (t: number) => `${(duration > 0 ? t / duration : 0) * 100}%`;

  function timeAt(e: PointerEvent) {
    const r = bar!.getBoundingClientRect();
    return Math.min(duration, Math.max(0, ((e.clientX - r.left) / r.width) * duration));
  }
  function down(e: PointerEvent) {
    const t = timeAt(e);
    const which = (e.target as HTMLElement).dataset.knob as "start" | "end" | undefined;
    dragging = which ?? "seek";
    bar!.setPointerCapture(e.pointerId);
    if (dragging === "seek") current = t;
  }
  function moveTo(e: PointerEvent) {
    if (!dragging) return;
    const t = Math.round(timeAt(e) * 10) / 10;
    if (dragging === "start") { start = Math.min(t, end - 0.1); current = start; }
    else if (dragging === "end") { end = Math.max(t, start + 0.1); current = end; }
    else current = t;
  }
  function field(which: "start" | "end", text: string) {
    const v = parseClock(text);
    if (v === null) return;
    if (which === "start") start = Math.min(Math.max(0, v), end - 0.1);
    else end = Math.max(Math.min(duration, v), start + 0.1);
  }
</script>

<div class="range">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="bar" bind:this={bar} onpointerdown={down} onpointermove={moveTo} onpointerup={() => (dragging = null)}>
    {#each ranges as [a, b], i (i)}<div class="band" style:left={pct(a)} style:width="calc({pct(b)} - {pct(a)})"></div>{/each}
    <div class="sel" style:left={pct(start)} style:width="calc({pct(end)} - {pct(start)})"></div>
    {#each marks as m, i (i)}<div class="mark" style:left={pct(m)}></div>{/each}
    <div class="playhead" style:left={pct(current)}></div>
    <span class="knob" data-knob="start" style:left={pct(start)}></span>
    <span class="knob" data-knob="end" style:left={pct(end)}></span>
  </div>
  <div class="row times">
    <label class="field"><span>Start</span><input class="input mono" value={clock(start)} onchange={(e) => field("start", e.currentTarget.value)} /></label>
    <span class="grow center small muted">Length {clock(end - start)} · at {clock(current)}</span>
    <label class="field"><span>End</span><input class="input mono" value={clock(end)} onchange={(e) => field("end", e.currentTarget.value)} /></label>
  </div>
</div>

<style>
  .range { display: flex; flex-direction: column; gap: 10px; }
  .bar { position: relative; height: 40px; border-radius: 9px; background: var(--panel-2); border: 1px solid var(--line); cursor: pointer; touch-action: none; }
  .sel { position: absolute; top: 0; bottom: 0; background: rgba(90, 75, 255, 0.22); border-top: 2px solid var(--indigo); border-bottom: 2px solid var(--indigo); pointer-events: none; }
  .band { position: absolute; top: 6px; bottom: 6px; background: rgba(239, 75, 92, 0.45); border-radius: 4px; pointer-events: none; }
  .mark { position: absolute; top: -3px; bottom: -3px; width: 2px; margin-left: -1px; background: var(--bad); pointer-events: none; }
  .playhead { position: absolute; top: -4px; bottom: -4px; width: 2px; margin-left: -1px; background: var(--text); pointer-events: none; }
  .knob { position: absolute; top: 50%; width: 14px; height: 30px; margin: -15px 0 0 -7px; border-radius: 5px; background: var(--glow); box-shadow: 0 2px 6px rgba(0, 0, 0, 0.25); cursor: ew-resize; }
  .times input { width: 104px; }
  .center { text-align: center; }
</style>
