---
"@books3d/core": patch
---

A book no longer freezes the page while its shaders compile the first time. On a cold shader cache (a first visit, a browser or driver update) wgpu's synchronous pipeline creation held every frame on the page for about two seconds on either backend. The engine now starts once on a throwaway canvas first, its pipelines compiled in the background (`createRenderPipelineAsync` on WebGPU, `KHR_parallel_shader_compile` on WebGL), so the real start finds them compiled: on a fast Mac the worst frame goes from 2.1–2.2 s to 0.2–0.3 s on WebGPU and from 2.1–2.5 s to 0.6 s on WebGL, most of that Chrome starting its first WebGL context. With the shaders already cached it costs about a tenth of a second before the book appears, and the first frames are smoother.
