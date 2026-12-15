// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import { warmShaders } from "./warm.ts";

/** A WebGL context that records what reaches the real methods. */
function fakeGL() {
  const real: string[] = [];
  const proto = {
    COMPILE_STATUS: 0x8b81,
    LINK_STATUS: 0x8b82,
    linkProgram: () => real.push("linkProgram"),
    getProgramParameter: () => real.push("getProgramParameter") && true,
    useProgram: () => real.push("useProgram"),
    drawArrays: () => real.push("drawArrays"),
    uniform1i: () => real.push("uniform1i"),
    getUniformBlockIndex: () => real.push("getUniformBlockIndex") && 7,
    getExtension: (name: string) => (name === "KHR_parallel_shader_compile" ? { COMPLETION_STATUS_KHR: 0x91b1 } : null),
  };
  return { gl: Object.create(proto) as WebGL2RenderingContext, real };
}

describe("warmShaders", () => {
  it("starts the engine once per key, on a canvas of its own", async () => {
    const start = vi.fn(async (_canvas: HTMLCanvasElement) => undefined);
    await Promise.all([warmShaders("a", start), warmShaders("a", start)]);
    await warmShaders("b", start);
    expect(start).toHaveBeenCalledTimes(2);
    expect(start.mock.calls[0][0]).toBeInstanceOf(HTMLCanvasElement);
  });

  it("never rejects, whatever the dry run does", async () => {
    await expect(warmShaders("throws", async () => Promise.reject(new Error("invalid pipeline")))).resolves.toBeUndefined();
  });

  it("links on WebGL without waiting for, selecting or drawing with a program", async () => {
    const { gl, real } = fakeGL();
    const free = vi.fn();
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation((() => gl) as never);
    await warmShaders("webgl", async (canvas) => {
      const c = canvas.getContext("webgl2") as WebGL2RenderingContext;
      expect(canvas.getContext("webgl2")).toBe(c);
      c.linkProgram({} as WebGLProgram);
      expect(c.getProgramParameter({} as WebGLProgram, c.LINK_STATUS)).toBe(true);
      expect(c.getUniformBlockIndex({} as WebGLProgram, "Globals")).toBe(0);
      c.useProgram(null);
      c.uniform1i(null, 0);
      c.drawArrays(0, 0, 3);
      return { free };
    });
    // The link itself, and afterwards only the non-blocking completion check.
    expect(real.filter((m) => m !== "getProgramParameter")).toEqual(["linkProgram"]);
    expect(free).toHaveBeenCalled();
  });
});
