<!-- CustomColorPicker of Style/Theme.swift: saturation from left to right and brightness from
     top to bottom in a square 280 × 200 of the hue, a scope where the colour is; under it the
     hue from red to red. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import type { HSB } from "./colors";

  let { color = $bindable(), label }: { color: HSB; label: string } = $props();

  const WIDTH = 280;
  const HEIGHT = 200;
  const clamp = (n: number) => Math.min(1, Math.max(0, n));

  function drag(event: PointerEvent, update: (x: number, y: number) => void) {
    const target = event.currentTarget as HTMLElement;
    const rect = target.getBoundingClientRect();
    target.setPointerCapture(event.pointerId);
    const move = (e: PointerEvent) => update(clamp((e.clientX - rect.left) / rect.width), clamp((e.clientY - rect.top) / rect.height));
    move(event);
    target.onpointermove = move;
    target.onpointerup = () => (target.onpointermove = null);
  }

  /** The arrow keys move the scope or the hue by 1 %, for the keyboard. */
  function keys(event: KeyboardEvent, axis: "square" | "hue") {
    const step = 0.01;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
    };
    const move = moves[event.key];
    if (!move) return;
    event.preventDefault();
    if (axis === "hue") color = { ...color, hue: clamp(color.hue + move[0]) };
    else color = { ...color, saturation: clamp(color.saturation + move[0]), brightness: clamp(color.brightness + move[1]) };
  }
</script>

<div class="picker">
  <div
    class="square"
    role="slider"
    tabindex="0"
    aria-label={label}
    aria-valuenow={Math.round(color.saturation * 100)}
    style:width="{WIDTH}px"
    style:height="{HEIGHT}px"
    style:--hue={`hsl(${color.hue * 360} 100% 50%)`}
    onpointerdown={(e) => drag(e, (x, y) => (color = { ...color, saturation: x, brightness: 1 - y }))}
    onkeydown={(e) => keys(e, "square")}
  >
    <span class="scope" style:left="{color.saturation * WIDTH - 1}px" style:top="{(1 - color.brightness) * HEIGHT - 1}px">
      <Symbol name="scope" size={16} />
    </span>
  </div>
  <div
    class="hue"
    role="slider"
    tabindex="0"
    aria-label={label}
    aria-valuenow={Math.round(color.hue * 360)}
    style:width="{WIDTH}px"
    onpointerdown={(e) => drag(e, (x) => (color = { ...color, hue: x }))}
    onkeydown={(e) => keys(e, "hue")}
  >
    <span class="thumb" style:left="{color.hue * WIDTH - 3}px"></span>
  </div>
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .square {
    position: relative;
    border-radius: 8px;
    background:
      linear-gradient(to bottom, transparent, #000),
      linear-gradient(to right, #fff, var(--hue));
    cursor: crosshair;
    touch-action: none;
  }
  .scope {
    position: absolute;
    display: flex;
    color: #fff;
    transform: translate(-50%, -50%);
    filter: drop-shadow(0 0 2px #000);
    pointer-events: none;
  }
  .hue {
    position: relative;
    height: 20px;
    border-radius: 6px;
    overflow: hidden;
    background: linear-gradient(to right, #f00, #ff0 16%, #0f0 33%, #0ff 50%, #00f 66%, #f0f 83%, #f00);
    touch-action: none;
  }
  .thumb {
    position: absolute;
    top: 1px;
    width: 2px;
    height: 18px;
    border-radius: 3px;
    background: #fff;
    box-shadow: 0 0 2px #000;
    pointer-events: none;
  }
</style>
