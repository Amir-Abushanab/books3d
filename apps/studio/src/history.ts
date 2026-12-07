/**
 * Undo and redo as a timeline of snapshots of the whole studio (the feel, the design, the cover's
 * look, the pictures' placements and which picture each book has, by its id in IndexedDB). Each
 * version is a plain-JSON clone; restoring is main.ts's job. This keeps only the timeline, its
 * cursor and the coalescing of edits.
 *
 * A linear list of entries with a cursor at the current version: an edit made while the cursor is
 * behind the newest truncates what lay ahead. A run of edits to one knob (a slider's drag) is one
 * entry: it is committed once the pointer lets go, after a quiet spell, or when another knob is
 * turned.
 */

/** One version. */
interface Entry<S> {
  id: number;
  state: S;
  /** `state` as JSON, so an edit that changed nothing commits nothing. */
  json: string;
  /** What changed, for the history list ("droop", "Antique tome", "cover photo"). */
  label: string;
  /** Date.now() when committed. */
  time: number;
}

/** The timeline as the history list shows it. */
export interface HistoryState {
  canUndo: boolean;
  canRedo: boolean;
  entries: { id: number; label: string; time: number; current: boolean }[];
}

export class History<S> {
  private entries: Entry<S>[] = [];
  private cursor = -1;
  private nextId = 1;
  private pending: string | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly live: () => S,
    private readonly changed: () => void,
    /** A version was committed (its id), for its thumbnail. */
    private readonly committed: (id: number) => void = () => {},
    private readonly cap = 80,
    private readonly delay = 400,
  ) {}

  /** Starts the timeline afresh from the live state. */
  reset(label = "Start"): void {
    this.cancel();
    this.pending = null;
    this.entries = [this.entry(this.live(), label)];
    this.cursor = 0;
    this.changed();
    this.committed(this.entries[0].id);
  }

  /** A knob was turned: committed with its run (see the class comment). */
  edit(label: string): void {
    if (this.pending !== null && this.pending !== label) this.flush();
    this.pending = label;
    this.cancel();
    this.timer = setTimeout(() => this.flush(), this.delay);
  }

  get dirty(): boolean {
    return this.pending !== null;
  }

  /** Commits the run of edits under way, if any. */
  flush(): void {
    this.cancel();
    const label = this.pending;
    this.pending = null;
    if (label !== null) this.commit(label);
  }

  /** Records the live state as a new version (nothing if it is the current one). */
  commit(label: string): boolean {
    this.cancel();
    this.pending = null;
    const state = this.live();
    const json = JSON.stringify(state);
    if (this.entries[this.cursor]?.json === json) return false;
    this.entries.length = this.cursor + 1;
    this.entries.push({ ...this.entry(state, label), json });
    this.cursor = this.entries.length - 1;
    while (this.entries.length > this.cap) {
      this.entries.shift();
      this.cursor--;
    }
    this.changed();
    this.committed(this.entries[this.cursor].id);
    return true;
  }

  undo(): S | null {
    this.flush();
    return this.cursor > 0 ? this.go(this.cursor - 1) : null;
  }

  redo(): S | null {
    this.flush();
    return this.cursor < this.entries.length - 1 ? this.go(this.cursor + 1) : null;
  }

  /** Goes to the version `id` (nothing if it is gone, or current). */
  jump(id: number): S | null {
    this.flush();
    const i = this.entries.findIndex((e) => e.id === id);
    return i < 0 || i === this.cursor ? null : this.go(i);
  }

  state(): HistoryState {
    return {
      canUndo: this.cursor > 0,
      canRedo: this.cursor < this.entries.length - 1,
      entries: this.entries.map((e, i) => ({ id: e.id, label: e.label, time: e.time, current: i === this.cursor })),
    };
  }

  /** Whether version `id` is still in the timeline. */
  has(id: number): boolean {
    return this.entries.some((e) => e.id === id);
  }

  /** Version `id`'s state (not to be changed), for its thumbnail. */
  get(id: number): S | undefined {
    return this.entries.find((e) => e.id === id)?.state;
  }

  /** Every version's state, to know which pictures are still wanted. */
  all(): readonly S[] {
    return this.entries.map((e) => e.state);
  }

  private go(i: number): S {
    this.cursor = i;
    this.changed();
    return structuredClone(this.entries[i].state);
  }

  private entry(state: S, label: string): Entry<S> {
    const clone = structuredClone(state);
    return { id: this.nextId++, state: clone, json: JSON.stringify(clone), label, time: Date.now() };
  }

  private cancel(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
  }
}
