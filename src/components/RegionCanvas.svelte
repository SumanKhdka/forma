<script lang="ts">
  /** Draw rectangles over a picture. Regions are fractions (0…1) of the picture, top-left origin. */
  import type { Region } from "../lib/api";

  let { src, regions = $bindable(), multi = false, aspect = null, tint = "rgba(250, 100, 3, 0.22)", children }:
    { src: string; regions: Region[]; multi?: boolean; aspect?: number | null; tint?: string; children?: import("svelte").Snippet } = $props();

  let frame: HTMLDivElement | undefined = $state();
  let natural = $state({ w: 1, h: 1 });
  let action: { kind: "new" | "move" | "resize"; index: number; ox: number; oy: number; start: Region } | null = null;

  const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));

  function at(e: PointerEvent) {
    const r = frame!.getBoundingClientRect();
    return { x: clamp((e.clientX - r.left) / r.width), y: clamp((e.clientY - r.top) / r.height) };
  }

  /** Aspect is width ÷ height in pixels; convert to fraction space. */
  function fitAspect(reg: Region, anchor: { x: number; y: number }): Region {
    if (!aspect) return reg;
    const ratio = aspect * (natural.h / natural.w);
    let { w, h } = reg;
    if (w / h > ratio) w = h * ratio; else h = w / ratio;
    const x = reg.x < anchor.x ? anchor.x - w : anchor.x;
    const y = reg.y < anchor.y ? anchor.y - h : anchor.y;
    return { x: clamp(x), y: clamp(y), w: Math.min(w, 1 - clamp(x)), h: Math.min(h, 1 - clamp(y)) };
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    const p = at(e);
    const target = (e.target as HTMLElement).dataset;
    frame!.setPointerCapture(e.pointerId);
    if (target.handle !== undefined) {
      const i = +target.handle;
      action = { kind: "resize", index: i, ox: p.x, oy: p.y, start: { ...regions[i] } };
    } else if (target.region !== undefined) {
      const i = +target.region;
      action = { kind: "move", index: i, ox: p.x, oy: p.y, start: { ...regions[i] } };
    } else {
      const fresh = { x: p.x, y: p.y, w: 0.001, h: 0.001 };
      regions = multi ? [...regions, fresh] : [fresh];
      action = { kind: "new", index: regions.length - 1, ox: p.x, oy: p.y, start: fresh };
    }
  }

  function move(e: PointerEvent) {
    if (!action) return;
    const p = at(e);
    const { kind, index, ox, oy, start } = action;
    let next: Region;
    if (kind === "move") {
      next = { ...start, x: clamp(start.x + p.x - ox, 0, 1 - start.w), y: clamp(start.y + p.y - oy, 0, 1 - start.h) };
    } else {
      const ax = kind === "new" ? ox : start.x, ay = kind === "new" ? oy : start.y;
      next = { x: Math.min(ax, p.x), y: Math.min(ay, p.y), w: Math.abs(p.x - ax), h: Math.abs(p.y - ay) };
      next = fitAspect(next, { x: ax, y: ay });
    }
    regions = regions.map((r, i) => (i === index ? next : r));
  }

  function up() {
    if (action) regions = regions.filter((r) => r.w > 0.01 && r.h > 0.01);
    action = null;
  }
</script>

<div class="wrap">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="frame" bind:this={frame} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
    <img {src} alt="" draggable="false" onload={(e) => { const i = e.currentTarget as HTMLImageElement; natural = { w: i.naturalWidth, h: i.naturalHeight }; }} />
    {#if !multi && regions.length}
      <div class="shade" style:clip-path="polygon(0 0,100% 0,100% 100%,0 100%,0 0,{regions[0].x * 100}% {regions[0].y * 100}%,{regions[0].x * 100}% {(regions[0].y + regions[0].h) * 100}%,{(regions[0].x + regions[0].w) * 100}% {(regions[0].y + regions[0].h) * 100}%,{(regions[0].x + regions[0].w) * 100}% {regions[0].y * 100}%,{regions[0].x * 100}% {regions[0].y * 100}%)"></div>
    {/if}
    {#each regions as r, i (i)}
      <div class="region" data-region={i} style:left="{r.x * 100}%" style:top="{r.y * 100}%" style:width="{r.w * 100}%" style:height="{r.h * 100}%" style:background={multi ? tint : "transparent"}>
        <span class="handle" data-handle={i}></span>
        {#if multi}
          <button class="remove" aria-label="Remove area" onpointerdown={(e) => e.stopPropagation()} onclick={() => (regions = regions.filter((_, k) => k !== i))}>×</button>
        {/if}
      </div>
    {/each}
    {@render children?.()}
  </div>
</div>

<style>
  .wrap { display: grid; place-items: center; background: repeating-conic-gradient(var(--panel-2) 0 25%, var(--panel) 0 50%) 0 0 / 16px 16px; border-radius: 12px; padding: 12px; border: 1px solid var(--line); }
  .frame { position: relative; display: inline-block; cursor: crosshair; touch-action: none; max-width: 100%; }
  img { display: block; max-width: 100%; max-height: 52vh; user-select: none; -webkit-user-drag: none; }
  .shade { position: absolute; inset: 0; background: rgba(0, 0, 0, 0.5); pointer-events: none; }
  .region { position: absolute; border: 2px solid white; box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.4); cursor: move; }
  .handle { position: absolute; right: -6px; bottom: -6px; width: 12px; height: 12px; border-radius: 3px; background: white; box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.4); cursor: nwse-resize; }
  .remove { position: absolute; top: -10px; right: -10px; width: 20px; height: 20px; border-radius: 50%; border: 0; background: #ef4b5c; color: white; font-weight: 700; line-height: 1; cursor: pointer; }
</style>
