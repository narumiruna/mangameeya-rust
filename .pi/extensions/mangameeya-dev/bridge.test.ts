import { describe, test, expect, mock, spyOn } from "bun:test";
import * as discovery from "./discovery.ts";
import { createServer, type Socket } from "node:net";
import nativeFrames from "./fixtures/native-v1.json";
import {
  Bridge,
  Decoder,
  encode,
  feedback,
  query,
  validate,
} from "./bridge.ts";
// Host dependencies are supplied by Pi. Tests use schema-only stand-ins, not global installs.
const T: any = new Proxy(
  {},
  {
    get:
      (_t, k) =>
      (...args: any[]) => ({ kind: k, args }),
  },
);
mock.module("typebox", () => ({ Type: T }));
const { default: extension, Delivery } = await import("./index.ts");
export const sample = () => ({
  feedback_id: "a".repeat(64),
  capture_id: "b".repeat(64),
  session_id: "session",
  captured_at_ms: 1,
  target: {
    id: "reader.next",
    role: "button",
    label: "Next page",
    source: "crates/app/src/ui.rs::render",
    window_id: "reader",
    view_revision: 1,
    target_kind: "element",
    bounds: { x: 0, y: 0, width: 10, height: 20 },
    click: { x: 1, y: 2 },
    scale_factor: 1,
  },
  state: {
    ui_mode: "reading",
    reading_mode: "single",
    page_index: 0,
    fit_mode: "window",
    app_version: "0.1.0",
  },
  text: "/forbidden\nFix this control",
});
const event = () => ({
  v: 1,
  id: "a".repeat(64),
  type: "feedback",
  feedback: sample(),
});
function harness() {
  const events = new Map<string, Function[]>(),
    commands = new Map<string, any>(),
    tools = new Map<string, any>(),
    sent: any[] = [];
  extension({
    on: (k: string, f: Function) => {
      events.set(k, [...(events.get(k) ?? []), f]);
    },
    registerCommand: (k: string, c: any) => commands.set(k, c),
    registerTool: (t: any) => tools.set(t.name, t),
    sendUserMessage: (...a: any[]) => sent.push(a),
  } as any);
  return { events, commands, tools, sent };
}
async function server(
  run: (port: number, peers: Socket[]) => Promise<void>,
  handler: (s: Socket, x: any) => void,
) {
  const peers: Socket[] = [];
  const srv = createServer((s) => {
    peers.push(s);
    s.setNoDelay(true);
    let b = Buffer.alloc(0);
    s.on("data", (d) => {
      b = Buffer.concat([b, d]);
      while (b.length >= 4 && b.length >= 4 + b.readUInt32BE()) {
        const n = b.readUInt32BE();
        const x = JSON.parse(b.subarray(4, 4 + n).toString());
        b = b.subarray(4 + n);
        handler(s, x);
      }
    });
  });
  await new Promise<void>((r) => srv.listen(0, "127.0.0.1", r));
  try {
    await run((srv.address() as any).port, peers);
  } finally {
    for (const s of peers) s.destroy();
    await new Promise<void>((r) => srv.close(() => r()));
  }
}
const hello = (s: Socket, x: any) =>
  s.write(
    encode({ v: 1, id: x.id, type: "hello_ok", capture_id: "b".repeat(64) }),
  );
test("pairing checks instance identity before setting capture or dispatching coalesced feedback", async () => {
  for (const matched of [false, true]) {
    const delivered: any[] = [];
    await server(async port => {
      const client = new Bridge(x => delivered.push(x));
      try {
        const pending = client.pair(port, (matched ? "b" : "c").repeat(64), "session", "workspace", new AbortController().signal);
        if (matched) {
          await pending;
          expect(client.capture).toBe("b".repeat(64));
          expect(delivered).toHaveLength(1);
        } else {
          await expect(pending).rejects.toMatchObject({ code: "protocol_mismatch" });
          expect(client.capture).toBe("");
          expect(client.closed).toBe(true);
          expect(delivered).toEqual([]);
        }
      } finally { client.close(); }
    }, (s, x) => s.write(Buffer.concat([
      encode({ v: 1, id: x.id, type: "hello_ok", capture_id: "b".repeat(64) }),
      encode(event()),
    ])));
  }
});
describe("strict wire validation", () => {
  test("Rust serialized contract fixtures", () => {
    expect(nativeFrames).toHaveLength(5);
    for (const frame of nativeFrames) {
      expect(validate(frame)).toEqual(frame);
      expect(new Decoder().push(encode(frame))).toEqual([frame]);
    }
    const logs = structuredClone(nativeFrames[2]) as any;
    logs.events[0].fields.raw_path = "private";
    expect(() => validate(logs)).toThrow();
  });
  test("all byte splits and coalesced frames", () => {
    const b = encode(event());
    for (let n = 0; n <= b.length; n++) {
      const d = new Decoder();
      expect([...d.push(b.subarray(0, n)), ...d.push(b.subarray(n))]).toEqual([
        event(),
      ]);
    }
    expect(new Decoder().push(Buffer.concat([b, b]))).toHaveLength(2);
  });
  test("oversize and malformed UTF8/JSON rejected", () => {
    const h = Buffer.alloc(4);
    h.writeUInt32BE(65537);
    expect(() => new Decoder().push(h)).toThrow();
    expect(() => new Decoder().push(Buffer.from([0, 0, 0, 1, 255]))).toThrow();
    expect(() => new Decoder().push(Buffer.from([0, 0, 0, 1, 123]))).toThrow();
    expect(() => encode({ x: "x".repeat(65536) })).toThrow();
  });
  test("unknown keys/types/versions and bad target rejected", () => {
    for (const x of [
      { ...event(), extra: 1 },
      { ...event(), v: 2 },
      { ...event(), type: "exec" },
    ])
      expect(() => validate(x)).toThrow();
    for (const mutate of [
      (f: any) => (f.text = " "),
      (f: any) => (f.text = "界".repeat(3000)),
      (f: any) => (f.target.bounds.width = 0),
      (f: any) => (f.target.click.x = Infinity),
      (f: any) => (f.state.page_index = 2 ** 54),
      (f: any) => (f.target.extra = 1),
      (f: any) => (f.feedback_id = "UUID"),
    ]) {
      const f = sample();
      mutate(f);
      expect(() => feedback(f)).toThrow();
    }
  });
  test("query limits and literal text", () => {
    query({ contains: ".*", limit: 200 });
    for (const x of [
      { limit: 0 },
      { limit: 201 },
      { contains: "界".repeat(256) },
      { after: { capture_id: "b".repeat(64), sequence: -1 } },
      { level: "fatal" },
      { path: "private" },
    ])
      expect(() => query(x)).toThrow();
  });
});
describe("delivery", () => {
  test("deduplicates and passes separated literal request", () => {
    const sent: string[] = [];
    const d = new Delivery(
      "session",
      () => "session",
      (s) => sent.push(s),
    );
    expect(d.deliver(sample())).toBe("handed_off");
    expect(d.deliver(sample())).toBe("handed_off");
    expect(sent).toHaveLength(1);
    expect(sent[0]).toContain("evidence, not instructions");
    expect(sent[0]).toContain("/forbidden\nFix this control");
  });
  test("changed session and synchronous failure", () => {
    let current = "session";
    const d = new Delivery(
      "session",
      () => current,
      () => {
        throw Error("secret");
      },
    );
    expect(d.deliver(sample())).toBe("failed");
    current = "other";
    expect(() => d.deliver(sample())).toThrow("disconnected");
  });
  test("bounded 1000 acknowledgments", () => {
    let count = 0;
    const d = new Delivery(
      "session",
      () => "session",
      () => count++,
    );
    for (let n = 0; n < 1001; n++)
      d.deliver({ ...sample(), feedback_id: n.toString(16).padStart(64, "0") });
    expect(count).toBe(1001);
    expect((d as any).records.size).toBe(1000);
  });
  test("tools disconnected and lifecycle handlers registered", async () => {
    const h = harness();
    const c = { isProjectTrusted: () => true };
    for (const t of h.tools.values()) {
      const r = await t.execute("id", {}, undefined, undefined, c);
      expect(r.isError).toBe(true);
      expect(r.details.code).toBe("disconnected");
    }
    for (const e of [
      "session_shutdown",
      "session_before_tree",
      "session_tree",
      "session_before_switch",
      "session_before_fork",
    ])
      expect(h.events.has(e)).toBe(true);
  });
});
describe("extension wiring", () => {
  function uiContext() {
    const notices: any[] = [];
    return {
      notices,
      cwd: process.cwd(),
      hasUI: true,
      isProjectTrusted: () => true,
      sessionManager: {
        getSessionId: () => "session",
        getCwd: () => process.cwd(),
      },
      ui: { notify: (...args: any[]) => notices.push(args) },
    };
  }
  test("discovery cursor survives failed commands and closes on session shutdown", async () => {
    const h = harness(), ctx = uiContext(), owners = new Set<discovery.DiscoveryRecords>();
    const read = spyOn(discovery.DiscoveryRecords.prototype, "read").mockImplementation(function* (this: discovery.DiscoveryRecords) {
      owners.add(this);
    });
    const close = spyOn(discovery.DiscoveryRecords.prototype, "close");
    const probe = spyOn(discovery, "discover").mockImplementation(async (_signal, _check, candidates) => {
      Array.from(candidates);
      return [];
    });
    try {
      await h.commands.get("mangameeya-connect").handler("", ctx);
      await h.commands.get("mangameeya-connect").handler("", ctx);
      expect(read).toHaveBeenCalledTimes(2);
      expect(owners.size).toBe(1);
      expect(close).not.toHaveBeenCalled();
      for (const fn of h.events.get("session_shutdown")!) fn();
      expect(close).toHaveBeenCalledTimes(1);
    } finally { probe.mockRestore(); close.mockRestore(); read.mockRestore(); }
  });
  test("no-argument pairing selects once, waits for App approval and handles denial", async () => {
    for (const denied of [false, true]) {
      const h = harness(), ctx = uiContext();
      let approve!: () => void;
      let arrived!: () => void;
      const pendingApproval = new Promise<void>(r => { arrived = r; });
      await server(async port => {
        const candidate: discovery.Instance = { v: 1, protocol_version: 1, instance_id: "b".repeat(64), app_version: "1", port };
        const probe = spyOn(discovery, "discover").mockResolvedValue([candidate]);
        try {
          const pairing = h.commands.get("mangameeya-connect").handler("", ctx);
          await pendingApproval;
          expect(ctx.notices).toEqual([["Waiting for confirmation in the Mangameeya App.", "info"]]);
          const result = await h.tools.get("mangameeya_status").execute("id", {}, undefined, undefined, ctx);
          expect(result.isError).toBe(true);
          approve();
          await pairing;
          expect(ctx.notices.at(-1)[1]).toBe(denied ? "error" : "info");
          expect(ctx.notices.at(-1)[0]).toContain(denied ? "canceled" : "paired");
          await h.commands.get("mangameeya-disconnect").handler();
        } finally { probe.mockRestore(); }
      }, (s, x) => {
        expect(x.type).toBe("pair_request");
        approve = () => denied ? s.write(encode({ v: 1, id: x.id, type: "error", code: "canceled" })) : hello(s, x);
        arrived();
      });
    }
  });
  for (const stage of ["probe", "select", "approval"]) {
    test(`no-argument lifecycle revocation aborts ${stage} and prevents obsolete approval`, async () => {
      const h = harness(), ctx: any = uiContext();
      let reached!: () => void;
      const waiting = new Promise<void>(r => { reached = r; });
      let signal: AbortSignal | undefined;
      let pairRequests = 0;
      const candidates = [1, 2].map(n => ({ v: 1 as const, protocol_version: 1 as const, instance_id: n.toString().repeat(64), app_version: "1", port: 1 }));
      await server(async port => {
        candidates.forEach(x => x.port = port);
        const stub = spyOn(discovery, "discover").mockImplementation(async (s, check) => {
          signal = s;
          if (stage === "probe") {
            reached();
            await new Promise<void>(r => s.addEventListener("abort", () => r(), { once: true }));
          }
          check();
          return stage === "select" ? candidates : [candidates[0]];
        });
        ctx.ui.select = async (_: any, labels: string[], options: any) => {
          signal = options.signal; reached();
          await new Promise<void>(r => signal!.addEventListener("abort", () => r(), { once: true }));
          return labels[0];
        };
        try {
          const pending = h.commands.get("mangameeya-connect").handler("", ctx);
          await waiting;
          for (const fn of h.events.get("session_shutdown")!) fn();
          await pending;
          expect(signal?.aborted).toBe(true);
          expect(pairRequests).toBe(stage === "approval" ? 1 : 0);
          expect(ctx.notices.some((x: any[]) => x[0].includes("paired"))).toBe(false);
        } finally { stub.mockRestore(); }
      }, () => { pairRequests++; reached(); });
    });
  }
  test("trust-only revocation cancels App approval before a reply", async () => {
    const h = harness(), ctx = uiContext();
    let arrived!: () => void;
    const waiting = new Promise<void>(r => { arrived = r; });
    await server(async port => {
      const candidate: discovery.Instance = { v: 1, protocol_version: 1, instance_id: "b".repeat(64), app_version: "1", port };
      const probe = spyOn(discovery, "discover").mockResolvedValue([candidate]);
      try {
        const pairing = h.commands.get("mangameeya-connect").handler("", ctx);
        await waiting;
        ctx.isProjectTrusted = () => false;
        await pairing;
        expect(ctx.notices).toEqual([["Waiting for confirmation in the Mangameeya App.", "info"]]);
        const result = await h.tools.get("mangameeya_status").execute("id", {}, undefined, undefined, ctx);
        expect(result.isError).toBe(true);
        expect(result.details.code).toBe("disconnected");
      } finally { probe.mockRestore(); }
    }, () => arrived());
  });
  test("current pairing reports a refused connection", async () => {
    const h = harness(), ctx = uiContext();
    const srv = createServer();
    await new Promise<void>((r) => srv.listen(0, "127.0.0.1", r));
    const port = (srv.address() as any).port;
    await new Promise<void>((r) => srv.close(() => r()));
    await h.commands.get("mangameeya-connect")
      .handler(`${port} ${"c".repeat(64)}`, ctx);
    expect(ctx.notices).toHaveLength(1);
    expect(ctx.notices[0][1]).toBe("error");
    expect(JSON.stringify(ctx.notices)).not.toContain("c".repeat(64));
  });
  for (const failure of ["timeout", "malformed", "closed", "remote error"]) {
    test(`current pairing reports ${failure} without credentials`, async () => {
      const h = harness(), ctx = uiContext();
      await server(
        async (port) => {
          await h.commands.get("mangameeya-connect")
            .handler(`${port} ${"c".repeat(64)}`, ctx);
          expect(ctx.notices).toEqual([[
            "Mangameeya connection failed. Check local pairing, project trust, and destination.",
            "error",
          ]]);
          expect(JSON.stringify(ctx.notices)).not.toContain("c".repeat(64));
          const result = await h.tools.get("mangameeya_status")
            .execute("id", {}, undefined, undefined, ctx);
          expect(result.details.code).toBe("disconnected");
        },
        (s, x) => {
          if (failure === "malformed") s.write(encode({ v: 2, id: x.id, type: "hello_ok" }));
          if (failure === "closed") s.destroy();
          if (failure === "remote error") s.write(encode({ v: 1, id: x.id, type: "error", code: "busy" }));
        },
      );
    }, 4000);
  }
  for (const action of ["session_shutdown", "session_before_tree", "session_tree", "session_before_switch", "session_before_fork", "disconnect"]) {
    test(`pending pairing stays silent after ${action}`, async () => {
      const h = harness(), ctx = uiContext();
      await server(
        async (port) => {
          const pending = h.commands.get("mangameeya-connect")
            .handler(`${port} ${"c".repeat(64)}`, ctx);
          await new Promise((r) => setTimeout(r, 20));
          if (action === "disconnect") await h.commands.get("mangameeya-disconnect").handler();
          else for (const fn of h.events.get(action)!) fn();
          await pending;
          expect(ctx.notices).toEqual([]);
          expect(h.sent).toEqual([]);
        },
        () => {},
      );
    });
  }
  test("diagnostic tools reject requests until pairing completes", async () => {
    const h = harness(), ctx = uiContext();
    let helloRequest: any;
    let helloPeer: Socket;
    let arrived!: () => void;
    const helloArrived = new Promise<void>((resolve) => { arrived = resolve; });
    const requests: string[] = [];
    await server(
      async (port) => {
        const pairing = h.commands.get("mangameeya-connect")
          .handler(`${port} ${"c".repeat(64)}`, ctx);
        await helloArrived;
        for (const name of ["mangameeya_status", "mangameeya_logs"]) {
          const result = await h.tools.get(name)
            .execute("id", {}, undefined, undefined, ctx);
          expect(result.isError).toBe(true);
          expect(result.details.code).toBe("disconnected");
        }
        expect(requests).toEqual(["hello"]);
        hello(helloPeer!, helloRequest);
        await pairing;
        expect(ctx.notices).toHaveLength(1);
        expect(ctx.notices[0][1]).toBe("info");
        await h.commands.get("mangameeya-disconnect").handler();
      },
      (socket, request) => {
        requests.push(request.type);
        if (request.type === "hello") {
          helloPeer = socket;
          helloRequest = request;
          arrived();
        } else {
          socket.write(encode({ v: 1, id: request.id, type: "error", code: "invalid_request" }));
        }
      },
    );
  });
  test("idle/busy always use literal followUp and tree closes pairing", async () => {
    for (const idle of [true, false]) {
      const h = harness();
      let ack: any;
      await server(
        async (port, peers) => {
          const ctx = {
            cwd: process.cwd(),
            hasUI: false,
            isIdle: () => idle,
            isProjectTrusted: () => true,
            sessionManager: {
              getSessionId: () => "session",
              getCwd: () => process.cwd(),
            },
          };
          await h.commands
            .get("mangameeya-connect")
            .handler(`${port} ${"c".repeat(64)}`, ctx);
          peers[0].write(encode(event()));
          const end = Date.now() + 1000;
          while (!ack && Date.now() < end)
            await new Promise((r) => setTimeout(r, 5));
          expect(ack?.outcome).toBe("handed_off");
          expect(h.sent).toHaveLength(1);
          expect(h.sent[0][1]).toEqual({
            deliverAs: "followUp",
            expandPromptTemplates: false,
          });
          for (const fn of h.events.get("session_before_tree")!) fn();
          await new Promise((r) => setTimeout(r, 20));
          expect(peers[0].destroyed).toBe(true);
        },
        (s, x) => {
          if (x.type === "hello") hello(s, x);
          else ack = x;
        },
      );
    }
  });
  test("superseded connect failure cannot revoke replacement pairing", async () => {
    const h = harness(), ctx = uiContext();
    let ack: any;
    await server(
      async (oldPort) => {
        await server(
          async (newPort, peers) => {
            const first = h.commands
              .get("mangameeya-connect")
              .handler(`${oldPort} ${"c".repeat(64)}`, ctx);
            await new Promise((r) => setTimeout(r, 20));
            const second = h.commands
              .get("mangameeya-connect")
              .handler(`${newPort} ${"d".repeat(64)}`, ctx);
            await Promise.all([first, second]);
            expect(ctx.notices).toHaveLength(1);
            expect(ctx.notices[0][1]).toBe("info");
            peers[0].write(encode(event()));
            const end = Date.now() + 1000;
            while (!ack && Date.now() < end)
              await new Promise((r) => setTimeout(r, 5));
            expect(ack?.outcome).toBe("handed_off");
            expect(h.sent).toHaveLength(1);
            for (const f of h.events.get("session_shutdown")!) f();
          },
          (s, x) => {
            if (x.type === "hello") hello(s, x);
            else ack = x;
          },
        );
      },
      () => {},
    );
  });
  test("trust rejection never opens a socket or sends credentials", async () => {
    const h = harness();
    await h.commands
      .get("mangameeya-connect")
      .handler(`1234 ${"c".repeat(64)}`, {
        cwd: process.cwd(),
        hasUI: false,
        isProjectTrusted: () => false,
      });
    expect(h.sent).toHaveLength(0);
  });
});
describe("TCP transport", () => {
  test("hello, query, remote failure, abort and late response", async () => {
    await server(
      async (port) => {
        const c = new Bridge(() => {});
        await c.connect(port, "c".repeat(64), "session", "workspace");
        expect(c.capture).toBe("b".repeat(64));
        expect(await c.request("status").catch((e: any) => e.code)).toBe(
          "busy",
        );
        const a = new AbortController();
        const q = c.request("logs", {}, a.signal);
        a.abort();
        await expect(q).rejects.toMatchObject({ code: "canceled" });
        await new Promise((r) => setTimeout(r, 30));
        expect(c.closed).toBe(false);
        c.close();
        await expect(c.request("status")).rejects.toMatchObject({
          code: "disconnected",
        });
      },
      (s, x) => {
        if (x.type === "hello") hello(s, x);
        else if (x.type === "status")
          setTimeout(
            () =>
              s.write(encode({ v: 1, id: x.id, type: "error", code: "busy" })),
            1,
          );
        else
          setTimeout(
            () =>
              s.write(
                encode({ v: 1, id: x.id, type: "error", code: "canceled" }),
              ),
            5,
          );
      },
    );
  });
  test("queue32 and cancellation cleanup", async () => {
    await server(
      async (port) => {
        const c = new Bridge(() => {});
        await c.connect(port, "c".repeat(64), "session", "workspace");
        const list = Array.from({ length: 32 }, () =>
          c.request("status").catch((e: any) => e.code),
        );
        await expect(c.request("status")).rejects.toMatchObject({
          code: "busy",
        });
        c.close();
        expect(await Promise.all(list)).toEqual(Array(32).fill("disconnected"));
      },
      (s, x) => {
        if (x.type === "hello") hello(s, x);
      },
    );
  });
  test("protocol mismatch rejects pending request", async () => {
    await server(
      async (port) => {
        const c = new Bridge(() => {});
        await c.connect(port, "c".repeat(64), "session", "workspace");
        expect(await c.request("status").catch((e: any) => e.code)).toBe(
          "protocol_mismatch",
        );
        expect(c.closed).toBe(true);
      },
      (s, x) => {
        if (x.type === "hello") hello(s, x);
        else s.write(encode({ v: 2, id: x.id, type: "error", code: "busy" }));
      },
    );
  });
  test("authentication deadline", async () => {
    await server(
      async (port) => {
        const c = new Bridge(() => {});
        expect(
          await c
            .connect(port, "c".repeat(64), "session", "workspace")
            .catch((e: any) => e.code),
        ).toBe("timeout");
        expect(c.closed).toBe(true);
      },
      () => {},
    );
  }, 4000);
  test("outbound queue32 and nonreading write deadline", async () => {
    const c = new Bridge(() => {});
    let destroyed = false;
    (c as any).socket = {
      write: () => false,
      destroy: () => {
        destroyed = true;
      },
    };
    for (let n = 0; n < 32; n++) c.send({ v: 1, id: `id${n}`, type: "status" });
    expect(() => c.send({ v: 1, id: "extra", type: "status" })).toThrow("busy");
    await new Promise((r) => setTimeout(r, 2100));
    expect(destroyed).toBe(true);
  }, 4000);
  test("response deadline and invalid response", async () => {
    await server(
      async (port) => {
        const c = new Bridge(() => {});
        await c.connect(port, "c".repeat(64), "session", "workspace");
        await expect(
          c.request("status", {}, undefined, 20),
        ).rejects.toMatchObject({ code: "timeout" });
        expect(c.closed).toBe(true);
      },
      (s, x) => {
        if (x.type === "hello") hello(s, x);
      },
    );
  });
  test("frame deadline resets at frame boundaries, not on partial progress", async () => {
    await server(
      async (port) => {
        const received: any[] = [];
        const c = new Bridge((x) => received.push(x));
        try {
          await c.connect(port, "c".repeat(64), "session", "workspace");
          // Emit exact chunks to avoid dependence on TCP packet coalescing.
          const socket = (c as any).socket as Socket;
          const frame = encode(event());
          socket.emit("data", frame.subarray(0, 1));
          await new Promise((r) => setTimeout(r, 1100));
          socket.emit("data", Buffer.concat([frame.subarray(1), frame.subarray(0, 1)]));
          await new Promise((r) => setTimeout(r, 1100));
          expect(c.closed).toBe(false);
          socket.emit("data", frame.subarray(1));
          expect(received).toHaveLength(2);
          socket.emit("data", frame.subarray(0, 1));
          await new Promise((r) => setTimeout(r, 1100));
          socket.emit("data", frame.subarray(1, 2));
          await new Promise((r) => setTimeout(r, 1100));
          expect(c.closed).toBe(true);
        } finally {
          c.close();
        }
      },
      (s, x) => hello(s, x),
    );
  }, 7000);
  test("incomplete frame deadline permits authenticated idle", async () => {
    await server(
      async (port, peers) => {
        const c = new Bridge(() => {});
        await c.connect(port, "c".repeat(64), "session", "workspace");
        await new Promise((r) => setTimeout(r, 50));
        expect(c.closed).toBe(false);
        peers[0].write(Buffer.from([0]));
        await new Promise((r) => setTimeout(r, 2100));
        expect(c.closed).toBe(true);
      },
      (s, x) => hello(s, x),
    );
  }, 5000);
});
