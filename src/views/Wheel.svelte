<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, type WheelView } from "../lib/api";
  import Icon from "../components/Icon.svelte";

  let view = $state<WheelView | null>(null);
  let hovered = $state<number | null>(null);
  let shown = $state(false);

  const HUB = 58;
  const count = $derived(view?.slices.length ?? 0);
  const twoRings = $derived(count > 9);
  const split = $derived(count <= 9 ? count : Math.ceil(count * 0.4));
  const middle = $derived(twoRings ? 146 : 172);
  const outer = $derived(twoRings ? 236 : 172);
  const side = $derived(view?.side ?? 396);
  const c = $derived(side / 2);

  function place(i: number) {
    return i < split ? { ring: 0, slot: i, of: split } : { ring: 1, slot: i - split, of: count - split };
  }
  function radii(ring: number): [number, number] {
    return ring === 0 ? [HUB + 4, middle] : [middle + 4, outer];
  }
  /** Angles clockwise from 12 o'clock. */
  function span(i: number): [number, number] {
    const p = place(i);
    const step = (2 * Math.PI) / p.of;
    const offset = p.ring === 1 ? step / 2 : 0;
    return [p.slot * step + offset, (p.slot + 1) * step + offset];
  }
  function point(a: number, r: number, cx = c): [number, number] {
    return [cx + r * Math.sin(a), cx - r * Math.cos(a)];
  }
  function segment(i: number): string {
    const [s, e] = span(i);
    const [ri, ro] = radii(place(i).ring);
    const gap = 0.012, a0 = s + gap, a1 = e - gap;
    const steps = Math.max(6, Math.floor((a1 - a0) / 0.05));
    const pts: string[] = [];
    for (let k = 0; k <= steps; k++) pts.push(point(a0 + ((a1 - a0) * k) / steps, ro).join(","));
    for (let k = steps; k >= 0; k--) pts.push(point(a0 + ((a1 - a0) * k) / steps, ri).join(","));
    return `M${pts.join("L")}Z`;
  }
  function hit(x: number, y: number): number | null {
    const dx = x - c, dy = y - c, r = Math.hypot(dx, dy);
    if (!count || r <= HUB + 4 || r >= outer + 10) return null;
    let angle = Math.atan2(dx, -dy);
    if (angle < 0) angle += 2 * Math.PI;
    const ring = twoRings && r > middle + 2 ? 1 : 0;
    const slots = ring === 0 ? split : count - split;
    if (slots <= 0) return null;
    const step = (2 * Math.PI) / slots;
    let a = angle - (ring === 1 ? step / 2 : 0);
    if (a < 0) a += 2 * Math.PI;
    const slot = Math.min(slots - 1, Math.floor(a / step));
    return ring === 0 ? slot : split + slot;
  }

  const active = $derived(hovered !== null && view ? view.slices[hovered] : null);

  function pick(i: number | null, files: string[] = []) {
    if (i === null || !view) return;
    const s = view.slices[i];
    shown = false;
    api.wheelPick(view.mode, s.id, files.length ? files : view.files);
  }

  const order = ["convert", "tools", "actions"] as const;
  function onKey(e: KeyboardEvent) {
    if (!view?.clickable) return;
    const n = view.slices.length;
    if (e.key === "Escape") api.wheelHide();
    else if (["ArrowRight", "ArrowDown"].includes(e.key) && n) hovered = ((hovered ?? -1) + 1) % n;
    else if (["ArrowLeft", "ArrowUp"].includes(e.key) && n) hovered = ((hovered ?? 0) - 1 + n) % n;
    else if (e.key === "Enter") pick(hovered);
    else if (e.key === "Tab") {
      e.preventDefault();
      const next = order[(order.indexOf(view.mode) + (e.shiftKey ? 2 : 1)) % 3];
      hovered = null;
      api.wheelMode(next);
    } else return;
    e.preventDefault();
  }

  onMount(() => {
    api.wheelState().then((v) => { if (v) { view = v; shown = true; } });
    const offs = [
      listen<WheelView>("wheel", (e) => {
        const modeChanged = view?.mode !== e.payload.mode;
        view = e.payload;
        if (modeChanged) hovered = null;
        requestAnimationFrame(() => (shown = true));
      }),
      listen("wheel-hide", () => { shown = false; hovered = null; }),
      getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload;
        const scale = window.devicePixelRatio || 1;
        if (p.type === "over" || p.type === "enter") hovered = hit(p.position.x / scale, p.position.y / scale);
        else if (p.type === "leave") hovered = null;
        else if (p.type === "drop") pick(hit(p.position.x / scale, p.position.y / scale), p.paths);
      }),
    ];
    window.addEventListener("keydown", onKey);
    return () => { offs.forEach((o) => o.then((f) => f())); window.removeEventListener("keydown", onKey); };
  });
</script>

{#if view}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="wheel"
    class:shown
    style:width="{side}px"
    style:height="{side}px"
    onmousemove={(e) => view?.clickable && (hovered = hit(e.offsetX, e.offsetY))}
    onmouseleave={() => view?.clickable && (hovered = null)}
    onclick={(e) => {
      if (!view?.clickable) return;
      const i = hit(e.offsetX, e.offsetY);
      if (i !== null) pick(i);
      else if (Math.hypot(e.offsetX - c, e.offsetY - c) > outer) api.wheelHide();
    }}
  >
    <svg width={side} height={side} viewBox="0 0 {side} {side}" role="menu" aria-label="{view.mode} wheel">
      <defs>
        <linearGradient id="glow" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="#5a4bff" /><stop offset="1" stop-color="#13b8e0" />
        </linearGradient>
        <filter id="lift" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="0" stdDeviation="9" flood-color="#5a4bff" flood-opacity="0.65" /></filter>
      </defs>
      {#each view.slices as s, i (view.mode + s.id)}
        {@const [a0, a1] = span(i)}
        {@const mid = (a0 + a1) / 2}
        {@const on = hovered === i}
        {@const lift = on ? 9 : 0}
        {@const [ri, ro] = radii(place(i).ring)}
        <g class="seg" transform="translate({lift * Math.sin(mid)} {-lift * Math.cos(mid)})" filter={on ? "url(#lift)" : undefined} role="menuitem" aria-label={s.detail}>
          <path d={segment(i)} fill={on ? "url(#glow)" : "rgba(15,15,23,0.84)"} stroke={on ? "rgba(255,255,255,0.5)" : "rgba(255,255,255,0.12)"} stroke-width="1" />
        </g>
        {@const [lx, ly] = point(mid, (ri + ro) / 2)}
        <foreignObject x={lx + lift * Math.sin(mid) - 40} y={ly - lift * Math.cos(mid) - 22} width="80" height="44" pointer-events="none">
          <div class="label" class:on>
            {#if view.mode !== "convert"}<Icon id={s.kind} size={on ? 16 : 14} stroke={2.2} />{/if}
            <span>{s.label}</span>
          </div>
        </foreignObject>
      {/each}
      <circle cx={c} cy={c} r={HUB} fill="rgba(12,12,18,0.94)" stroke="url(#glow)" stroke-width="2" />
      <foreignObject x={c - HUB} y={c - HUB} width={HUB * 2} height={HUB * 2} pointer-events="none">
        <div class="hub">
          <span class="mode">{view.mode.toUpperCase()}</span>
          <span class="text">{active?.detail ?? view.note ?? view.headline}</span>
          {#if view.clickable && !active && view.slices.length}<span class="keys">← → ⏎ · tab</span>{/if}
        </div>
      </foreignObject>
    </svg>
  </div>
{/if}

<style>
  .wheel { position: relative; opacity: 0; transform: scale(0.6); transition: opacity 0.16s ease-out, transform 0.3s cubic-bezier(0.3, 1.4, 0.5, 1); }
  .wheel.shown { opacity: 1; transform: scale(1); }
  svg { display: block; overflow: visible; }
  .seg { transition: transform 0.18s cubic-bezier(0.3, 1.4, 0.5, 1); }
  .label {
    width: 80px; height: 44px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px;
    color: rgba(255, 255, 255, 0.86); font: 800 10.5px/1.1 ui-rounded, -apple-system, sans-serif; letter-spacing: 0.04em; text-align: center;
  }
  .label.on { color: white; }
  .label span { max-width: 74px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .hub { width: 100%; height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; padding: 12px; text-align: center; }
  .mode { font: 900 9px/1 ui-rounded, -apple-system, sans-serif; letter-spacing: 0.12em; color: #13b8e0; }
  .text { font: 600 10.5px/1.2 -apple-system, sans-serif; color: white; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; word-break: break-word; }
  .keys { font: 500 8.5px/1 ui-rounded, -apple-system, sans-serif; color: rgba(255, 255, 255, 0.45); margin-top: 2px; }
</style>
