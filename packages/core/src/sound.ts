/**
 * The book's sound, made in the browser with Web Audio (no recordings): a paper rustle while a leaf
 * moves, louder the faster it turns; a light settle as a leaf lands on its stack; a riffle as leaves
 * turning together go over, one tick a leaf; a muted thump as the boards shut or the front board
 * lands open. Off unless asked for. The AudioContext is made at the first press or key after sound
 * is turned on (browsers only let one start from a gesture), suspended while the page is hidden, and
 * everything is kept quiet.
 */

/** What the engine reports each frame (`BookView.cues`). */
const SPEED = 0;
const LANDINGS = 1;
const LANDING_SPEED = 2;
const CHUNK = 3;
const CHUNK_OVER = 4;
const COVER = 5;

/** The loudest anything gets (the master gain). */
const VOLUME = 0.5;
/** Cues start this far ahead (s): a ramp from a moment already past jumps, and clicks. */
const AHEAD = 0.01;

type AudioCtor = typeof AudioContext;

export class Sound {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private noise: AudioBuffer | null = null;
  /** The rustle: a looping noise through a band-pass, its gain following the leaves' speed. */
  private rustle: { src: AudioBufferSourceNode; band: BiquadFilterNode; gain: GainNode } | null = null;
  private quietSince = 0;
  private on = false;
  /** The last frame's cues, to see what changed. */
  private landings = -1;
  private chunk = 0;
  private passed = 0;
  private cover = -1;

  constructor(private readonly target: EventTarget = window) {}

  /** Sound on or off. On, the context starts at the next press or key (or now, inside one). */
  set(on: boolean): void {
    if (on === this.on) return;
    this.on = on;
    if (on) {
      if ((navigator as Navigator & { userActivation?: { isActive: boolean } }).userActivation?.isActive) this.start();
      this.target.addEventListener("pointerdown", this.start, true);
      this.target.addEventListener("keydown", this.start, true);
      document.addEventListener("visibilitychange", this.visibility);
    } else {
      this.stopListening();
      document.removeEventListener("visibilitychange", this.visibility);
      this.stopRustle();
      void this.ctx?.suspend().catch(() => {});
    }
  }

  get enabled(): boolean {
    return this.on;
  }

  private stopListening(): void {
    this.target.removeEventListener("pointerdown", this.start, true);
    this.target.removeEventListener("keydown", this.start, true);
  }

  /** Makes (or resumes) the context: called from a gesture. */
  private readonly start = (): void => {
    if (!this.on) return;
    if (!this.ctx) {
      const Ctor = (window.AudioContext ?? (window as unknown as { webkitAudioContext?: AudioCtor }).webkitAudioContext) as AudioCtor | undefined;
      if (!Ctor) {
        this.stopListening();
        return;
      }
      const ctx = new Ctor();
      this.ctx = ctx;
      this.master = ctx.createGain();
      this.master.gain.value = VOLUME;
      this.master.connect(ctx.destination);
      // Two seconds of white noise, the stuff of every cue.
      const n = ctx.sampleRate * 2;
      this.noise = ctx.createBuffer(1, n, ctx.sampleRate);
      const data = this.noise.getChannelData(0);
      for (let i = 0; i < n; i++) data[i] = Math.random() * 2 - 1;
    }
    if (this.ctx.state === "suspended" && document.visibilityState === "visible") void this.ctx.resume().catch(() => {});
    if (this.ctx.state === "running") this.stopListening();
  };

  private readonly visibility = (): void => {
    if (!this.ctx) return;
    if (document.visibilityState === "hidden") {
      this.stopRustle();
      void this.ctx.suspend().catch(() => {});
    } else if (this.on) void this.ctx.resume().catch(() => {});
  };

  /** Whether cues can sound now. */
  private live(): AudioContext | null {
    return this.on && this.ctx?.state === "running" && document.visibilityState === "visible" ? this.ctx : null;
  }

  /** One frame of the engine's cues. */
  frame(cues: ArrayLike<number>): void {
    const ctx = this.live();
    const landings = cues[LANDINGS];
    const chunk = cues[CHUNK];
    const over = chunk > 0 ? Math.round(cues[CHUNK_OVER] * chunk) : 0;
    const cover = cues[COVER];
    if (ctx) {
      this.rustleAt(ctx, cues[SPEED]);
      if (this.landings >= 0 && landings !== this.landings) this.settle(ctx, cues[LANDING_SPEED]);
      // A riffle: a tick for each leaf of a chunk that has gone over since the last frame.
      if (chunk > 0 && chunk === this.chunk && over > this.passed) this.riffle(ctx, over - this.passed, chunk);
      // The boards: the front board down on the table (it lands at speed), or shut (they ease shut).
      if (this.cover >= 0 && cover !== this.cover && (cover === 0 || cover === 1)) this.thump(ctx, cover === 1 ? 1 : 0.7);
    }
    this.landings = landings;
    this.passed = chunk === this.chunk ? Math.max(this.passed, over) : over;
    this.chunk = chunk;
    this.cover = cover;
  }

  /** The rustle follows the leaves' speed (radians a second); it stops a while after they do. */
  private rustleAt(ctx: AudioContext, speed: number): void {
    const level = Math.min(1, speed / 7);
    if (level < 0.01) {
      if (this.rustle) {
        this.rustle.gain.gain.setTargetAtTime(0, ctx.currentTime, 0.04);
        if (ctx.currentTime - this.quietSince > 0.5) this.stopRustle();
      }
      return;
    }
    this.quietSince = ctx.currentTime;
    if (!this.rustle && this.noise && this.master) {
      const src = ctx.createBufferSource();
      src.buffer = this.noise;
      src.loop = true;
      src.loopStart = Math.random();
      const band = ctx.createBiquadFilter();
      band.type = "bandpass";
      band.Q.value = 0.8;
      const gain = ctx.createGain();
      gain.gain.value = 0;
      src.connect(band).connect(gain).connect(this.master);
      src.start(ctx.currentTime, Math.random() * 1.5);
      this.rustle = { src, band, gain };
    }
    if (!this.rustle) return;
    const t = ctx.currentTime;
    // Faster paper hisses higher; a little flutter keeps it from sounding like a steady hiss.
    this.rustle.band.frequency.setTargetAtTime(900 + 2600 * level, t, 0.05);
    const flutter = 0.75 + 0.5 * Math.random();
    this.rustle.gain.gain.setTargetAtTime(0.05 * level ** 1.5 * flutter, t, 0.03);
  }

  private stopRustle(): void {
    if (!this.rustle) return;
    try {
      this.rustle.src.stop();
    } catch {
      // Already stopped.
    }
    this.rustle.src.disconnect();
    this.rustle = null;
  }

  /** A burst of filtered noise at `at`: `ms` long, through `type` at `hz`, peaking at `peak`. */
  private burst(ctx: AudioContext, at: number, ms: number, type: BiquadFilterType, hz: number, peak: number, q = 0.7): void {
    if (!this.noise || !this.master) return;
    const src = ctx.createBufferSource();
    src.buffer = this.noise;
    const filter = ctx.createBiquadFilter();
    filter.type = type;
    filter.frequency.value = hz;
    filter.Q.value = q;
    const gain = ctx.createGain();
    const end = at + ms / 1000;
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(peak, at + Math.min(0.004, ms / 4000));
    gain.gain.exponentialRampToValueAtTime(0.0001, end);
    src.connect(filter).connect(gain).connect(this.master);
    src.start(at, Math.random() * 1.8, ms / 1000 + 0.02);
  }

  /** A low tone at `at` falling from `from` to `to` Hz over `ms`. */
  private tone(ctx: AudioContext, at: number, from: number, to: number, ms: number, peak: number): void {
    if (!this.master) return;
    const osc = ctx.createOscillator();
    osc.frequency.setValueAtTime(from, at);
    osc.frequency.exponentialRampToValueAtTime(to, at + ms / 1000);
    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(peak, at + 0.005);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + ms / 1000);
    osc.connect(gain).connect(this.master);
    osc.start(at);
    osc.stop(at + ms / 1000 + 0.02);
  }

  /** A leaf settling onto its stack: a soft pat, firmer the faster it came. */
  private settle(ctx: AudioContext, speed: number): void {
    const k = 0.4 + 0.6 * Math.min(1, speed / 3);
    const t = ctx.currentTime + AHEAD;
    this.burst(ctx, t, 90, "lowpass", 1400, 0.09 * k);
    this.tone(ctx, t, 190, 120, 60, 0.03 * k);
  }

  /** `n` leaves of a chunk of `count` going over within this frame: short ticks, spread across it. */
  private riffle(ctx: AudioContext, n: number, count: number): void {
    const t = ctx.currentTime + AHEAD;
    const ticks = Math.min(n, 6);
    // A big bunch ticks quieter, so the whole of it doesn't get louder than a few leaves.
    const peak = 0.07 / Math.sqrt(Math.max(1, count / 8));
    for (let i = 0; i < ticks; i++) {
      this.burst(
        ctx,
        t + (i * 0.016) / ticks + Math.random() * 0.003,
        14 + Math.random() * 10,
        "highpass",
        2200 + Math.random() * 1800,
        peak * (0.7 + 0.3 * Math.random()),
      );
    }
  }

  /** The boards: a muted thump (a low tone dropping, and dull noise), `k` its weight. */
  private thump(ctx: AudioContext, k: number): void {
    const t = ctx.currentTime + AHEAD;
    this.tone(ctx, t, 95, 52, 170, 0.18 * k);
    this.burst(ctx, t, 120, "lowpass", 420, 0.12 * k);
  }

  destroy(): void {
    this.set(false);
    void this.ctx?.close().catch(() => {});
    this.ctx = null;
  }
}
