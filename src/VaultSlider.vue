<script setup lang="ts">
import { ref, computed, watch, onMounted, onBeforeUnmount } from "vue";
import { KeyRound, Lock, LockOpen, ChevronRight, GripVertical } from "@lucide/vue";
import MagicText from "./MagicText.vue";

export type SliderState = "idle" | "unlocking" | "unlocked" | "error";

const props = withDefaults(
  defineProps<{
    label: string;
    busyLabel: string;
    unlockedLabel: string;
    state?: SliderState;
    disabled?: boolean;
  }>(),
  {
    state: "idle",
    disabled: false,
  },
);

const emit = defineEmits<{
  trigger: [];
  progress: [number];
}>();

const trackRef = ref<HTMLElement>();
const maxTravel = ref(240);
const x = ref(0);
const dragging = ref(false);
const shaking = ref(false);
const hinting = ref(false);
const gliding = ref(false);

let raf = 0;
let velocity = 0;
let startClientX = 0;
let startX = 0;
let moved = false;
let hintTimer: number | undefined;
let resizeObs: ResizeObserver | undefined;

const HANDLE_WIDTH = 62;
const TRACK_PAD = 6;
const THRESHOLD = 0.78;
const TICKS = 14;

const progress = computed(() =>
  maxTravel.value > 0 ? Math.min(1, Math.max(0, x.value / maxTravel.value)) : 0,
);

watch(progress, (v) => emit("progress", v));

function measure() {
  const el = trackRef.value;
  if (!el) return;
  const travel = Math.max(40, el.clientWidth - HANDLE_WIDTH - TRACK_PAD * 2);
  const ratio = maxTravel.value > 0 ? x.value / maxTravel.value : 0;
  maxTravel.value = travel;
  if (!dragging.value && !gliding.value) {
    if (props.state === "unlocking" || props.state === "unlocked") {
      x.value = travel;
    } else if (ratio > 0) {
      x.value = Math.min(travel, ratio * travel);
    }
  }
}

function stopAnim() {
  if (raf) {
    cancelAnimationFrame(raf);
    raf = 0;
  }
  gliding.value = false;
}

function springTo(target: number, onArrive?: () => void) {
  stopAnim();
  const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  if (reduce) {
    x.value = target;
    velocity = 0;
    onArrive?.();
    return;
  }
  let last = performance.now();
  const stiffness = 340;
  const damping = 28;
  const tick = (now: number) => {
    const dt = Math.min(0.032, Math.max(0.001, (now - last) / 1000));
    last = now;
    const accel = (target - x.value) * stiffness - velocity * damping;
    velocity += accel * dt;
    const next = x.value + velocity * dt;
    if (next <= 0) {
      x.value = 0;
      if (target === 0 && Math.abs(velocity) < 12) {
        velocity = 0;
        raf = 0;
        onArrive?.();
        return;
      }
      velocity = -velocity * 0.2;
    } else if (next >= maxTravel.value) {
      x.value = maxTravel.value;
      if (target >= maxTravel.value && Math.abs(velocity) < 12) {
        velocity = 0;
        raf = 0;
        onArrive?.();
        return;
      }
      velocity = -velocity * 0.16;
    } else {
      x.value = next;
    }
    if (Math.abs(target - x.value) < 0.5 && Math.abs(velocity) < 10) {
      x.value = target;
      velocity = 0;
      raf = 0;
      onArrive?.();
      return;
    }
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
}

/** Glissement fluide chorégraphié de gauche à droite (utilisé par Entrée ou le trousseau). */
function glideToLock(durationMs = 620): Promise<void> {
  return new Promise((resolve) => {
    stopAnim();
    measure();
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
    const from = x.value;
    const to = maxTravel.value;
    if (reduce || Math.abs(to - from) < 2) {
      x.value = to;
      resolve();
      return;
    }
    gliding.value = true;
    const remainingRatio = Math.max(0.28, (to - from) / Math.max(1, to));
    const dur = Math.round(durationMs * remainingRatio);
    const start = performance.now();
    // Courbe douce accélérée puis amortie dans la serrure
    const ease = (t: number) =>
      t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;

    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / dur);
      x.value = from + (to - from) * ease(t);
      if (t >= 1) {
        x.value = to;
        raf = 0;
        gliding.value = false;
        resolve();
        return;
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
  });
}

/** Petite impulsion visuelle si l'utilisateur clique sur le rail sans glisser la poignée. */
function nudgeHint() {
  if (props.disabled || props.state !== "idle" || dragging.value || gliding.value) return;
  hinting.value = true;
  clearTimeout(hintTimer);
  const start = performance.now();
  const amp = Math.min(34, maxTravel.value * 0.14);
  stopAnim();
  const tick = (now: number) => {
    const t = Math.min(1, (now - start) / 420);
    // Impulsion vers la droite puis retour élastique à gauche
    x.value = Math.sin(t * Math.PI) * amp * (1 - t * 0.25);
    if (t >= 1) {
      x.value = 0;
      raf = 0;
      return;
    }
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
  hintTimer = window.setTimeout(() => {
    hinting.value = false;
  }, 520);
}

function onTrackClick(e: MouseEvent) {
  if (props.disabled || props.state !== "idle") return;
  if ((e.target as HTMLElement)?.closest(".vault-handle")) return;
  nudgeHint();
}

function onHandleDown(e: PointerEvent) {
  if (props.disabled || props.state === "unlocking" || props.state === "unlocked") return;
  if (e.button !== 0) return;
  e.stopPropagation();
  stopAnim();
  measure();
  dragging.value = true;
  moved = false;
  startClientX = e.clientX;
  startX = x.value;
  velocity = 0;
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}

function onHandleMove(e: PointerEvent) {
  if (!dragging.value) return;
  const dx = e.clientX - startClientX;
  if (Math.abs(dx) > 6) moved = true;
  const next = Math.min(maxTravel.value, Math.max(0, startX + dx));
  velocity = (next - x.value) * 32;
  x.value = next;
}

function finishHandle(e: PointerEvent) {
  if (!dragging.value) return;
  dragging.value = false;
  try {
    (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
  } catch {
    // Capture déjà relâchée
  }
  if (!moved) {
    // Un clic simple sans glisser invite à glisser au lieu de sauter l'animation.
    nudgeHint();
    return;
  }
  if (progress.value >= THRESHOLD) {
    void glideToLock(220).then(() => emit("trigger"));
  } else {
    springTo(0);
  }
}

function bounceError() {
  shaking.value = true;
  springTo(0);
  window.setTimeout(() => {
    shaking.value = false;
  }, 460);
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    emit("trigger");
  }
}

watch(
  () => props.state,
  (next) => {
    if (next === "error") {
      bounceError();
    } else if (next === "idle" && !dragging.value && !gliding.value) {
      springTo(0);
    }
  },
);

onMounted(() => {
  measure();
  if (trackRef.value) {
    resizeObs = new ResizeObserver(measure);
    resizeObs.observe(trackRef.value);
  }
});

onBeforeUnmount(() => {
  stopAnim();
  clearTimeout(hintTimer);
  resizeObs?.disconnect();
});

defineExpose({ glideToLock, bounceError });

const keyRotation = computed(() => {
  if (props.state === "unlocked") return 90;
  // Rotation fluide de la clé surtout sur la deuxième moitié du rail, comme dans un cylindre.
  const t = Math.max(0, (progress.value - 0.15) / 0.85);
  return Math.round(t * 90);
});

const textOpacity = computed(() => {
  if (props.state === "unlocking" || props.state === "unlocked") return 0;
  return Math.max(0, 1 - progress.value * 2.2);
});

const sparks = [0, 36, 72, 108, 144, 180, 216, 252, 288, 324];
</script>

<template>
  <div
    ref="trackRef"
    class="vault-slider"
    :class="[
      `is-${state}`,
      {
        'is-dragging': dragging,
        'is-gliding': gliding,
        'is-shaking': shaking,
        'is-hinting': hinting,
        'is-near': progress >= THRESHOLD,
      },
    ]"
    role="slider"
    tabindex="0"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="Math.round(progress * 100)"
    :aria-disabled="disabled || state === 'unlocking' || state === 'unlocked'"
    :aria-label="state === 'unlocking' ? busyLabel : state === 'unlocked' ? unlockedLabel : label"
    @click="onTrackClick"
    @keydown="onKeyDown"
  >
    <!-- Graduations mécaniques qui s'allument au passage de la clé -->
    <div class="vault-ticks" aria-hidden="true">
      <i
        v-for="n in TICKS"
        :key="n"
        :class="{ lit: progress >= n / (TICKS + 1) || state === 'unlocked' }"
      />
    </div>

    <!-- Traînée lumineuse qui suit la capsule clé -->
    <div
      class="vault-trail"
      :style="{
        width: `${Math.round(x + HANDLE_WIDTH + TRACK_PAD)}px`,
        opacity: state === 'idle' ? 0.16 + progress * 0.84 : 1,
      }"
      aria-hidden="true"
    >
      <span class="vault-trail-edge" />
    </div>

    <!-- Balayage lumineux au moment où le coffre s'ouvre -->
    <span v-if="state === 'unlocked'" class="vault-sweep" aria-hidden="true" />

    <!-- Libellé miroitant + chevrons directeurs -->
    <div class="vault-prompt" :style="{ opacity: textOpacity }" aria-hidden="true">
      <span class="vault-shimmer"><MagicText :text="label" /></span>
      <span class="vault-chevrons">
        <ChevronRight :size="14" />
        <ChevronRight :size="14" />
        <ChevronRight :size="14" />
      </span>
    </div>

    <!-- Statut pendant l'ouverture / ouvert -->
    <div
      v-if="state === 'unlocking' || state === 'unlocked'"
      class="vault-status"
      aria-live="polite"
    >
      {{ state === "unlocked" ? unlockedLabel : busyLabel }}
    </div>

    <!-- Chambre de serrure magnétique à droite -->
    <div
      class="vault-chamber"
      :class="{ armed: progress >= THRESHOLD || state === 'unlocking' }"
      :style="{ opacity: state === 'unlocked' || progress > 0.94 ? 0 : 0.52 + progress * 0.48 }"
      aria-hidden="true"
    >
      <Lock :size="15" />
    </div>

    <!-- Capsule clé tactile (seule zone à attraper pour glisser) -->
    <div
      class="vault-handle"
      :style="{ transform: `translate3d(${x.toFixed(2)}px, 0, 0)` }"
      @pointerdown="onHandleDown"
      @pointermove="onHandleMove"
      @pointerup="finishHandle"
      @pointercancel="finishHandle"
    >
      <GripVertical v-if="state !== 'unlocked'" :size="13" class="vault-grip" aria-hidden="true" />
      <span
        class="vault-key-wrap"
        :style="{ transform: `rotate(${keyRotation}deg)` }"
        aria-hidden="true"
      >
        <LockOpen v-if="state === 'unlocked'" :size="19" class="vault-open-icon" />
        <KeyRound v-else :size="18" />
      </span>

      <span v-if="state === 'unlocking'" class="vault-pulse-ring" aria-hidden="true" />

      <!-- Double onde de choc + rayons lumineux à l'ouverture -->
      <span v-if="state === 'unlocked'" class="vault-shockwave" aria-hidden="true" />
      <span v-if="state === 'unlocked'" class="vault-shockwave second" aria-hidden="true" />
      <span
        v-for="deg in state === 'unlocked' ? sparks : []"
        :key="deg"
        class="vault-spark"
        :style="{ '--deg': `${deg}deg` }"
        aria-hidden="true"
      />
    </div>
  </div>
</template>

<style scoped>
.vault-slider {
  position: relative;
  display: flex;
  align-items: center;
  width: 100%;
  height: 56px;
  padding: 6px;
  border-radius: 17px;
  border: 1px solid var(--border);
  background: light-dark(
    color-mix(in oklab, var(--surface-1) 82%, rgb(0 0 0 / 0.07)),
    color-mix(in oklab, var(--surface-1) 70%, rgb(0 0 0 / 0.32))
  );
  box-shadow:
    inset 0 2px 8px rgb(0 0 0 / light-dark(0.09, 0.46)),
    0 1px 0 rgb(255 255 255 / light-dark(0.7, 0.07));
  overflow: hidden;
  user-select: none;
  touch-action: none;
  transition:
    border-color 200ms ease,
    box-shadow 260ms ease,
    background-color 200ms ease;
}

.vault-slider:hover:not(.is-unlocking):not(.is-unlocked) {
  border-color: color-mix(in oklab, var(--theme-accent, var(--accent)) 48%, var(--border));
}

.vault-slider.is-near:not(.is-unlocked) {
  border-color: color-mix(in oklab, var(--theme-c1, #38bdf8) 76%, var(--border));
  box-shadow:
    inset 0 2px 8px rgb(0 0 0 / light-dark(0.09, 0.46)),
    0 0 18px color-mix(in srgb, var(--theme-c1, #38bdf8) 22%, transparent);
}

.vault-slider.is-unlocked {
  border-color: color-mix(in oklab, #10b981 74%, var(--border));
  box-shadow:
    0 0 28px color-mix(in srgb, #10b981 36%, transparent),
    inset 0 1px 0 rgb(255 255 255 / 0.24);
}

.vault-slider.is-shaking {
  animation: vault-shake 420ms cubic-bezier(0.36, 0.07, 0.19, 0.97);
  border-color: color-mix(in oklab, var(--warm) 78%, transparent);
}

.vault-slider:focus-visible {
  outline: 2px solid var(--theme-accent, var(--accent));
  outline-offset: 3px;
}

/* Graduations de précision le long du rail */
.vault-ticks {
  position: absolute;
  left: 72px;
  right: 54px;
  bottom: 5px;
  display: flex;
  justify-content: space-between;
  pointer-events: none;
  z-index: 1;
}

.vault-ticks i {
  width: 2px;
  height: 4px;
  border-radius: 2px;
  background: rgb(var(--overlay) / 0.13);
  transition: background-color 140ms ease, transform 180ms ease;
}

.vault-ticks i.lit {
  background: color-mix(in oklab, var(--theme-accent, #38bdf8) 80%, #ffffff);
  transform: scaleY(1.45);
}

.vault-slider.is-unlocked .vault-ticks i.lit {
  background: #34d399;
}

/* Traînée d'énergie */
.vault-trail {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  border-radius: 16px;
  pointer-events: none;
  background: linear-gradient(
    90deg,
    color-mix(in srgb, var(--theme-c1, #2563eb) 22%, transparent) 0%,
    color-mix(in srgb, var(--theme-c2, #38bdf8) 46%, transparent) 100%
  );
  transition: background 240ms ease;
}

:root[data-palette="neutral"] .vault-trail {
  background: linear-gradient(
    90deg,
    rgb(var(--overlay) / 0.05) 0%,
    color-mix(in srgb, #38bdf8 30%, rgb(var(--overlay) / 0.14)) 100%
  );
}

.vault-trail-edge {
  position: absolute;
  right: 0;
  top: 6px;
  bottom: 6px;
  width: 24px;
  background: linear-gradient(90deg, transparent, rgb(255 255 255 / 0.18));
  pointer-events: none;
}

.vault-slider.is-unlocked .vault-trail {
  width: 100% !important;
  background: linear-gradient(
    90deg,
    color-mix(in srgb, #10b981 24%, transparent) 0%,
    color-mix(in srgb, #34d399 42%, transparent) 100%
  );
}

.vault-sweep {
  position: absolute;
  inset: 0;
  background: linear-gradient(105deg, transparent 20%, rgb(255 255 255 / 0.36) 50%, transparent 80%);
  transform: translateX(-100%);
  animation: vault-sweep 520ms cubic-bezier(0.16, 1, 0.3, 1) forwards;
  pointer-events: none;
  z-index: 3;
}

.vault-prompt {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding-left: 56px;
  padding-right: 46px;
  pointer-events: none;
  transition: opacity 80ms linear;
}

.vault-shimmer {
  font-size: 13px;
  font-weight: 560;
  letter-spacing: -0.01em;
  color: transparent;
  background: linear-gradient(
    110deg,
    light-dark(#52525b, #8b8b96) 0%,
    light-dark(#52525b, #8b8b96) 35%,
    light-dark(#09090b, #ffffff) 50%,
    light-dark(#52525b, #8b8b96) 65%,
    light-dark(#52525b, #8b8b96) 100%
  );
  background-size: 240% 100%;
  -webkit-background-clip: text;
  background-clip: text;
  animation: vault-shimmer 2.6s ease-in-out infinite;
  white-space: nowrap;
}

.vault-chevrons {
  display: inline-flex;
  align-items: center;
  color: var(--muted);
}

.vault-chevrons svg {
  margin-left: -7px;
  opacity: 0.22;
  animation: vault-chevron 1.5s ease-in-out infinite;
}

.vault-chevrons svg:first-child {
  margin-left: 0;
}

.vault-chevrons svg:nth-child(2) {
  animation-delay: 160ms;
}

.vault-chevrons svg:nth-child(3) {
  animation-delay: 320ms;
}

.vault-slider.is-hinting .vault-chevrons svg {
  color: var(--fg);
  opacity: 0.9;
}

.vault-status {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding-right: 60px;
  font-size: 13.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: var(--fg);
  pointer-events: none;
  animation: vault-fade-in 200ms ease-out;
}

.vault-slider.is-unlocked .vault-status {
  color: light-dark(#047857, #6ee7b7);
}

/* Chambre de serrure à droite */
.vault-chamber {
  position: absolute;
  right: 7px;
  width: 42px;
  height: 42px;
  display: grid;
  place-items: center;
  border-radius: 12px;
  border: 1px dashed rgb(var(--overlay) / 0.16);
  background: rgb(var(--overlay) / 0.03);
  color: var(--muted);
  pointer-events: none;
  transition: opacity 150ms ease, transform 180ms ease, border-color 180ms ease, color 180ms ease;
}

.vault-chamber.armed {
  border-style: solid;
  border-color: color-mix(in oklab, var(--theme-accent, #38bdf8) 72%, transparent);
  color: var(--theme-accent, var(--fg));
  transform: scale(1.06);
}

/* Capsule clé tactile */
.vault-handle {
  position: relative;
  z-index: 2;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 62px;
  height: 44px;
  padding: 0 10px 0 7px;
  border-radius: 12px;
  background: linear-gradient(
    180deg,
    light-dark(#2a2a36, #ffffff) 0%,
    light-dark(#15151d, #dcdce6) 100%
  );
  color: light-dark(#ffffff, #141418);
  border: 1px solid rgb(255 255 255 / light-dark(0.22, 0.65));
  box-shadow:
    0 5px 16px rgb(0 0 0 / 0.3),
    inset 0 1px 0 rgb(255 255 255 / 0.45);
  cursor: grab;
  will-change: transform;
  transition:
    box-shadow 200ms ease,
    background 220ms ease,
    border-color 200ms ease;
}

.vault-handle:hover {
  box-shadow:
    0 6px 20px rgb(0 0 0 / 0.36),
    0 0 0 1px color-mix(in oklab, var(--theme-accent, #38bdf8) 38%, transparent),
    inset 0 1px 0 rgb(255 255 255 / 0.55);
}

.vault-slider.is-dragging .vault-handle {
  cursor: grabbing;
  box-shadow:
    0 8px 24px rgb(0 0 0 / 0.42),
    0 0 16px color-mix(in srgb, var(--theme-c1, #38bdf8) 40%, transparent),
    inset 0 1px 0 rgb(255 255 255 / 0.55);
}

:root[data-palette]:not([data-palette="neutral"]) .vault-handle {
  background: linear-gradient(135deg, var(--theme-c1), var(--theme-c2));
  color: #ffffff;
  border-color: rgb(255 255 255 / 0.32);
  box-shadow:
    0 6px 18px color-mix(in srgb, var(--theme-c1) 48%, transparent),
    inset 0 1px 0 rgb(255 255 255 / 0.42);
}

.vault-slider.is-unlocked .vault-handle {
  cursor: default;
  background: linear-gradient(135deg, #10b981, #34d399);
  color: #052e1e;
  border-color: rgb(255 255 255 / 0.55);
  box-shadow:
    0 0 26px color-mix(in srgb, #10b981 70%, transparent),
    inset 0 1px 0 rgb(255 255 255 / 0.6);
}

.vault-grip {
  opacity: 0.42;
  flex: none;
}

.vault-key-wrap {
  display: grid;
  place-items: center;
  transition: transform 60ms linear;
}

.vault-slider.is-unlocked .vault-key-wrap {
  transform: rotate(0deg) scale(1.12) !important;
  transition: transform 280ms cubic-bezier(0.34, 1.56, 0.64, 1);
}

.vault-open-icon {
  animation: vault-pop 340ms cubic-bezier(0.34, 1.56, 0.64, 1);
}

.vault-pulse-ring {
  position: absolute;
  inset: -4px;
  border-radius: 15px;
  border: 2px solid color-mix(in oklab, var(--theme-accent, #38bdf8) 75%, #ffffff);
  opacity: 0.7;
  animation: vault-pulse 900ms ease-in-out infinite;
  pointer-events: none;
}

.vault-shockwave {
  position: absolute;
  inset: -2px;
  border-radius: 14px;
  border: 2px solid #34d399;
  pointer-events: none;
  animation: vault-shockwave 520ms cubic-bezier(0.16, 1, 0.3, 1) forwards;
}

.vault-shockwave.second {
  border-color: #a7f3d0;
  animation-delay: 90ms;
}

.vault-spark {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 7px;
  height: 2px;
  border-radius: 99px;
  background: #6ee7b7;
  pointer-events: none;
  transform: translate(-50%, -50%) rotate(var(--deg)) translateX(22px);
  animation: vault-spark 480ms cubic-bezier(0.16, 1, 0.3, 1) forwards;
}

@keyframes vault-shimmer {
  0% { background-position: 120% 0; }
  100% { background-position: -120% 0; }
}

@keyframes vault-chevron {
  0%, 100% { opacity: 0.2; transform: translateX(0); }
  50% { opacity: 0.9; transform: translateX(3px); }
}

@keyframes vault-sweep {
  to { transform: translateX(120%); }
}

@keyframes vault-pulse {
  0%, 100% { transform: scale(1); opacity: 0.75; }
  50% { transform: scale(1.08); opacity: 0.25; }
}

@keyframes vault-pop {
  0% { transform: scale(0.45) rotate(-28deg); opacity: 0; }
  100% { transform: scale(1) rotate(0deg); opacity: 1; }
}

@keyframes vault-shockwave {
  0% { transform: scale(1); opacity: 0.95; }
  100% { transform: scale(1.7, 2.2); opacity: 0; }
}

@keyframes vault-spark {
  0% {
    opacity: 1;
    transform: translate(-50%, -50%) rotate(var(--deg)) translateX(22px) scaleX(1.3);
  }
  100% {
    opacity: 0;
    transform: translate(-50%, -50%) rotate(var(--deg)) translateX(52px) scaleX(0.3);
  }
}

@keyframes vault-shake {
  0%, 100% { transform: translateX(0); }
  18% { transform: translateX(-7px); }
  36% { transform: translateX(6px); }
  54% { transform: translateX(-5px); }
  72% { transform: translateX(3px); }
}

@keyframes vault-fade-in {
  from { opacity: 0; transform: translateX(-8px); }
  to { opacity: 1; transform: translateX(0); }
}

@media (prefers-reduced-motion: reduce) {
  .vault-shimmer,
  .vault-chevrons svg,
  .vault-shockwave,
  .vault-spark,
  .vault-sweep,
  .vault-pulse-ring {
    animation: none;
  }
}
</style>
