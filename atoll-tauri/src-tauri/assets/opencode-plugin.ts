// The Atoll plugin for OpenCode.
//
// It forwards two things to the island: permission requests and the moment a
// session goes idle. If the island is not running, nothing happens and
// OpenCode asks in the terminal as usual.
//
// The island proves who it is with a secret that only this Windows user can
// read; the plugin sends it with every call.

import { Plugin } from "@opencode/plugin"
import { existsSync, readFileSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"

const BRIDGE_PORT = 47812

/** Where the island keeps its secret. */
function tokenPath(): string {
  if (process.env.ATOLL_BRIDGE_TOKEN) return process.env.ATOLL_BRIDGE_TOKEN
  const local = process.env.LOCALAPPDATA ?? join(homedir(), "AppData", "Local")
  return join(local, "Atoll", "bridge.token")
}

/** The secret, or an empty string when the island is not installed. */
function readToken(): string {
  try {
    const path = tokenPath()
    if (!existsSync(path)) return ""
    return readFileSync(path, "utf8").trim()
  } catch {
    return ""
  }
}

/** Talk to the island. Returns null when it does not answer. */
async function post(path: string, body: unknown, timeoutMs = 115_000): Promise<any> {
  const token = readToken()
  if (!token) return null
  const controller = new AbortController()
  const timer = setTimeout(() => controller.abort(), timeoutMs)
  try {
    const response = await fetch(`http://127.0.0.1:${BRIDGE_PORT}${path}`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-island-token": token },
      body: JSON.stringify(body),
      signal: controller.signal,
    })
    if (!response.ok) return null
    return await response.json()
  } catch {
    return null
  } finally {
    clearTimeout(timer)
  }
}

/** The payload of an event, whether it uses `data` or `properties`. */
function payload(event: any): any {
  return event?.data ?? event?.properties ?? {}
}

export default Plugin.define({
  id: "atoll",
  async setup(ctx) {
    const directory = ctx?.location?.directory ?? ""
    const project = directory.split(/[\\/]/).filter(Boolean).pop() ?? ""

    const controller = new AbortController()

    void (async () => {
      try {
        const stream = ctx.event.subscribe({
          types: ["permission.asked", "session.idle", "session.execution.failed"],
          signal: controller.signal,
        })
        for await (const event of stream) {
          const data = payload(event)

          if (event.type === "permission.asked") {
            const answer = await post("/permission", {
              id: data.id,
              sessionID: data.sessionID,
              action: data.action,
              resources: data.resources ?? [],
              message: data.message ?? "",
              project,
              agent: "opencode",
            })
            const decision = answer?.decision
            if (decision && data.sessionID && data.id) {
              try {
                await ctx.permission.reply({
                  sessionID: data.sessionID,
                  requestID: data.id,
                  decision,
                })
              } catch (error) {
                console.log("[atoll] the island's answer could not be sent:", error)
              }
            }
            continue
          }

          if (event.type === "session.idle") {
            const info = data.info ?? data
            void post(
              "/notify",
              {
                kind: "idle",
                title: "OpenCode",
                message: info?.summary ?? info?.title ?? "",
                project,
                agent: "opencode",
              },
              3_000,
            )
            continue
          }

          if (event.type === "session.execution.failed") {
            void post(
              "/notify",
              {
                kind: "error",
                title: "OpenCode",
                message: data?.message ?? "",
                project,
                agent: "opencode",
              },
              3_000,
            )
          }
        }
      } catch (error) {
        console.log("[atoll] the event stream stopped:", error)
      }
    })()

    return () => controller.abort()
  },
})
