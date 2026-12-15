/**
 * Compiles the engine's shaders in the background before the first book is built.
 *
 * wgpu creates its render pipelines (WebGPU) and links its programs (WebGL) synchronously, and a
 * browser compiling a shader it hasn't seen before (the system's shader cache is cold: a first visit,
 * a browser or driver update) does that work on the GPU process's main thread: every canvas and the
 * page's own drawing stop until it is done. For this engine that was about two seconds on a fast
 * Mac, on either backend.
 *
 * So the engine is first started on a throwaway canvas whose GPU context is intercepted, for that
 * context only: on WebGPU each pipeline goes to `createRenderPipelineAsync` (compiled off that
 * thread) and the engine gets an invalid one in its place, made at once; on WebGL the link-status
 * and other queries that would wait for a link answer at once, nothing ever uses a program, and
 * `KHR_parallel_shader_compile` says when the links are done. That dry run is thrown away. The
 * browser keeps what it compiled (its own and the system's shader caches are shared by every
 * context), so the real start finds them all compiled.
 */

/** Starts the engine on a canvas and returns what to free afterwards (or throws). */
type Start = (canvas: HTMLCanvasElement) => Promise<{ free(): void } | undefined>;

type GL = WebGL2RenderingContext | WebGLRenderingContext;
type Device = GPUDevice & Record<string, unknown>;

const warmed = new Map<string, Promise<void>>();

/**
 * Runs `start` on a throwaway canvas once per `key` (the build, and what kind of scene it draws), so
 * the shaders it compiles are compiled in the background. Resolves when they are; never rejects.
 */
export function warmShaders(key: string, start: Start): Promise<void> {
  let done = warmed.get(key);
  if (!done) {
    done = dryRun(start).catch(() => {});
    warmed.set(key, done);
  }
  return done;
}

async function dryRun(start: Start): Promise<void> {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 4;
  const pending: Promise<unknown>[] = [];
  let device: Device | undefined;
  let gl: GL | undefined;
  let programs: WebGLProgram[] = [];
  const getContext = canvas.getContext.bind(canvas) as (type: string, options?: unknown) => RenderingContext | null;
  // The engine asks for its context more than once: the same object comes back, intercepted once.
  (canvas as { getContext: unknown }).getContext = (type: string, options?: unknown) => {
    const context = getContext(type, options);
    if (type === "webgpu" && context && !device) interceptGPU(context as GPUCanvasContext, (d) => (device = d), pending);
    else if (type.startsWith("webgl") && context && context !== gl) {
      gl = context as GL;
      programs = interceptGL(gl);
    }
    return context;
  };
  let made: { free(): void } | undefined;
  try {
    made = await start(canvas);
  } catch {
    // The dry run's pipelines were invalid on purpose; what it compiled is still compiled.
  }
  if (device) {
    await Promise.all(pending);
    await device.popErrorScope().catch(() => null);
  }
  if (gl) await linked(gl, programs);
  try {
    made?.free();
  } catch {
    // Already gone with its device.
  }
  device?.destroy();
  gl?.getExtension("WEBGL_lose_context")?.loseContext();
}

/** The device configured on `context` makes its pipelines in the background from now on. */
function interceptGPU(context: GPUCanvasContext, found: (device: Device) => void, pending: Promise<unknown>[]): void {
  const configure = context.configure.bind(context);
  context.configure = (desc: GPUCanvasConfiguration) => {
    const device = desc.device as Device;
    found(device);
    // The invalid stand-ins' errors are caught here, not reported as the engine's own.
    device.pushErrorScope("validation");
    const render = device.createRenderPipeline.bind(device);
    device.createRenderPipeline = (d: GPURenderPipelineDescriptor) => {
      pending.push(device.createRenderPipelineAsync(d).catch(() => null));
      // No such entry point: invalid at once, and nothing compiled for it.
      return render({ ...d, vertex: { ...d.vertex, entryPoint: "__books3d_warm__" } });
    };
    const compute = device.createComputePipeline.bind(device);
    device.createComputePipeline = (d: GPUComputePipelineDescriptor) => {
      pending.push(device.createComputePipelineAsync(d).catch(() => null));
      return compute({ ...d, compute: { ...d.compute, entryPoint: "__books3d_warm__" } });
    };
    return configure(desc);
  };
}

/**
 * `gl` links its programs without waiting for them: what the engine asks of a program after linking
 * it is answered at once (linked, no log, no locations; the dry run never draws), and selecting,
 * setting or drawing with a program, which would make the browser finish its link there and then,
 * does nothing. Returns the programs it links, to wait for.
 */
function interceptGL(gl: GL): WebGLProgram[] {
  const programs: WebGLProgram[] = [];
  const g = gl as unknown as Record<string, unknown>;
  const link = gl.linkProgram.bind(gl);
  g.linkProgram = (p: WebGLProgram) => {
    programs.push(p);
    link(p);
  };
  g.getShaderParameter = (_: WebGLShader, pname: number) => (pname === gl.COMPILE_STATUS ? true : 0);
  g.getProgramParameter = (_: WebGLProgram, pname: number) => (pname === gl.LINK_STATUS ? true : 0);
  g.getShaderInfoLog = g.getProgramInfoLog = () => "";
  g.getUniformLocation = () => null;
  g.getAttribLocation = () => -1;
  // A real index (wgpu unwraps it); binding a block of a program never used does no harm.
  g.getUniformBlockIndex = () => 0;
  g.getActiveUniform = g.getActiveAttrib = () => null;
  const nothing = () => {};
  for (const name of [
    "useProgram",
    "uniformBlockBinding",
    "drawArrays",
    "drawElements",
    "drawArraysInstanced",
    "drawElementsInstanced",
    "drawRangeElements",
    "readPixels",
  ])
    g[name] = nothing;
  for (const name of Object.getOwnPropertyNames(Object.getPrototypeOf(gl) as object)) if (/^uniform(Matrix)?[1-4]/.test(name)) g[name] = nothing;
  return programs;
}

/**
 * Resolves once every program in `programs` has finished linking (at once without the extension). A
 * program the engine has since deleted answers null: it is done with too.
 */
function linked(gl: GL, programs: WebGLProgram[]): Promise<void> {
  const ext = gl.getExtension("KHR_parallel_shader_compile") as { COMPLETION_STATUS_KHR: number } | null;
  if (!ext || !programs.length) return Promise.resolve();
  const status = Object.getPrototypeOf(gl).getProgramParameter as GL["getProgramParameter"];
  const until = performance.now() + 10_000;
  return new Promise((done) => {
    const check = () => {
      if (performance.now() > until || programs.every((p) => status.call(gl, p, ext.COMPLETION_STATUS_KHR) !== false)) done();
      else setTimeout(check, 16);
    };
    check();
  });
}
